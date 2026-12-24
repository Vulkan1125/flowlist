//! At-rest encryption for locked folders and projects.
//!
//! A random 256-bit vault key encrypts the locked records. The key is wrapped
//! twice: once by an Argon2id key derived from the library passphrase and once
//! by an optional one-time recovery key. The passphrase and recovery key are
//! never stored, and the clear library only keeps opaque placeholders.

use std::collections::BTreeMap;

use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

use crate::error::{Error, Result};
use crate::ids::{BoardId, FolderId, ProjectId, TagId, TaskId};
use crate::model::{CardPlacement, Folder, Project, Tag, Task};

const VAULT_VERSION: u8 = 1;
const NONCE_LEN: usize = 24;
const KEY_LEN: usize = 32;
const RECOVERY_LEN: usize = 20;
const PAYLOAD_AAD: &[u8] = b"flowlist-vault-payload-v1";
const KEY_AAD: &[u8] = b"flowlist-vault-key-v1";
const RECOVERY_AAD: &[u8] = b"flowlist-vault-recovery-key-v1";

/// The decrypted vault key. Kept only in memory during an unlocked session.
#[derive(Clone)]
pub struct VaultKey(Box<[u8; KEY_LEN]>);

impl VaultKey {
    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(Box::new(bytes))
    }

    pub fn expose(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    /// Base64 form used only for the platform credential store.
    pub fn to_base64(&self) -> String {
        B64.encode(self.0.as_ref())
    }

    pub fn from_base64(value: &str) -> Result<Self> {
        let bytes = B64
            .decode(value.trim())
            .map_err(|_| Error::invalid("the stored vault key is not valid"))?;
        let array: [u8; KEY_LEN] = bytes
            .try_into()
            .map_err(|_| Error::invalid("the stored vault key has the wrong length"))?;
        Ok(Self::from_bytes(array))
    }
}

impl Drop for VaultKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for VaultKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VaultKey(***)")
    }
}

/// Parameters for the passphrase KDF. Stored alongside the wrapped key so a
/// future build can keep opening older vaults.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    #[serde(default = "default_algorithm")]
    pub algorithm: String,
    pub salt: String,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

fn default_algorithm() -> String {
    "argon2id".to_string()
}

impl KdfParams {
    fn new() -> Result<Self> {
        let mut salt = [0u8; 16];
        random_bytes(&mut salt)?;
        Ok(Self::default_params(B64.encode(salt)))
    }

    fn default_params(salt: String) -> Self {
        Self {
            algorithm: default_algorithm(),
            salt,
            memory_kib: 64 * 1024,
            iterations: 3,
            parallelism: 1,
        }
    }

    #[cfg(test)]
    fn fast() -> Result<Self> {
        let mut salt = [0u8; 16];
        random_bytes(&mut salt)?;
        Ok(Self {
            algorithm: default_algorithm(),
            salt: B64.encode(salt),
            memory_kib: 4 * 1024,
            iterations: 1,
            parallelism: 1,
        })
    }

    fn derive(&self, secret: &[u8]) -> Result<VaultKey> {
        if self.algorithm != "argon2id" {
            return Err(Error::invalid(format!(
                "unsupported vault key derivation: {}",
                self.algorithm
            )));
        }
        let salt = B64
            .decode(self.salt.trim())
            .map_err(|_| Error::invalid("the vault salt is invalid"))?;
        let params = Params::new(
            self.memory_kib.max(8),
            self.iterations.max(1),
            self.parallelism.max(1),
            Some(KEY_LEN),
        )
        .map_err(|_| Error::invalid("the vault key derivation parameters are invalid"))?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut key = [0u8; KEY_LEN];
        argon
            .hash_password_into(secret, &salt, &mut key)
            .map_err(|_| Error::invalid("could not derive the vault key"))?;
        Ok(VaultKey::from_bytes(key))
    }
}

/// Everything inside the vault. Folder and project records keep their full
/// shape because the clear database only stores opaque placeholders.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VaultPayload {
    #[serde(default)]
    pub folders: BTreeMap<FolderId, Folder>,
    #[serde(default)]
    pub projects: BTreeMap<ProjectId, Project>,
    #[serde(default)]
    pub tasks: BTreeMap<TaskId, Task>,
    /// Tags reachable only from locked items. Tags shared with the clear
    /// library stay in the clear database.
    #[serde(default)]
    pub tags: BTreeMap<TagId, Tag>,
    /// Per-board card placements for locked tasks, hidden from the clear
    /// database until the vault is unlocked.
    #[serde(default)]
    pub board_placements: BTreeMap<TaskId, BTreeMap<BoardId, CardPlacement>>,
}

impl VaultPayload {
    pub fn is_empty(&self) -> bool {
        self.folders.is_empty()
            && self.projects.is_empty()
            && self.tasks.is_empty()
            && self.tags.is_empty()
            && self.board_placements.is_empty()
    }
}

/// The encrypted vault envelope stored in `data.json` and history snapshots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vault {
    #[serde(default = "default_version")]
    pub version: u8,
    pub kdf: KdfParams,
    pub wrapped_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_wrapped_key: Option<String>,
    pub nonce: String,
    pub ciphertext: String,
    /// Optional clear titles for locked rows, stored only when the user turns
    /// on "Show locked item names". Keyed by container id string.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub public_names: BTreeMap<String, String>,
}

fn default_version() -> u8 {
    VAULT_VERSION
}

impl Vault {
    /// Create a fresh vault key wrapped by `passphrase`, plus an optional
    /// one-time recovery key. The payload starts empty.
    pub fn setup(
        passphrase: &str,
        with_recovery: bool,
    ) -> Result<(Self, VaultKey, Option<String>)> {
        Self::setup_with_kdf(passphrase, with_recovery, KdfParams::new()?)
    }

    fn setup_with_kdf(
        passphrase: &str,
        with_recovery: bool,
        kdf: KdfParams,
    ) -> Result<(Self, VaultKey, Option<String>)> {
        check_passphrase(passphrase)?;
        let key = random_vault_key()?;
        let wrapped_key = wrap_key(&kdf.derive(passphrase.as_bytes())?, &key, KEY_AAD)?;
        let (recovery_wrapped_key, recovery) = if with_recovery {
            let code = generate_recovery_code()?;
            let recovery_key = recovery_derive(&code)?;
            let wrapped = wrap_key(&recovery_key, &key, RECOVERY_AAD)?;
            (Some(wrapped), Some(code))
        } else {
            (None, None)
        };
        let mut vault = Self {
            version: VAULT_VERSION,
            kdf,
            wrapped_key,
            recovery_wrapped_key,
            nonce: String::new(),
            ciphertext: String::new(),
            public_names: BTreeMap::new(),
        };
        vault.encrypt_payload(&key, &VaultPayload::default())?;
        Ok((vault, key, recovery))
    }

    #[cfg(test)]
    pub fn setup_fast(
        passphrase: &str,
        with_recovery: bool,
    ) -> Result<(Self, VaultKey, Option<String>)> {
        Self::setup_with_kdf(passphrase, with_recovery, KdfParams::fast()?)
    }

    pub fn unlock_passphrase(&self, passphrase: &str) -> Result<VaultKey> {
        if passphrase.is_empty() {
            return Err(Error::invalid("Enter the passphrase"));
        }
        let kek = self.kdf.derive(passphrase.as_bytes())?;
        self.unwrap_key(&kek, &self.wrapped_key, KEY_AAD)
    }

    pub fn unlock_recovery(&self, code: &str) -> Result<VaultKey> {
        let wrapped = self
            .recovery_wrapped_key
            .as_deref()
            .ok_or_else(|| Error::invalid("This library has no recovery key"))?;
        let recovery_key = recovery_derive(code)?;
        self.unwrap_key(&recovery_key, wrapped, RECOVERY_AAD)
    }

    fn unwrap_key(&self, wrapping_key: &VaultKey, wrapped: &str, aad: &[u8]) -> Result<VaultKey> {
        let bytes = B64
            .decode(wrapped.trim())
            .map_err(|_| Error::invalid("The passphrase or recovery key is not correct"))?;
        if bytes.len() < NONCE_LEN {
            return Err(Error::invalid("The stored vault key is damaged"));
        }
        let (nonce, ciphertext) = bytes.split_at(NONCE_LEN);
        let cipher = XChaCha20Poly1305::new((&wrapping_key.0[..]).into());
        let plain = cipher
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| Error::invalid("The passphrase or recovery key is not correct"))?;
        let array: [u8; KEY_LEN] = plain
            .as_slice()
            .try_into()
            .map_err(|_| Error::invalid("The stored vault key is damaged"))?;
        Ok(VaultKey::from_bytes(array))
    }

    pub fn encrypt_payload(&mut self, key: &VaultKey, payload: &VaultPayload) -> Result<()> {
        let plain = serde_json::to_vec(payload)?;
        let mut nonce = [0u8; NONCE_LEN];
        random_bytes(&mut nonce)?;
        let cipher = XChaCha20Poly1305::new((&key.0[..]).into());
        let ciphertext = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &plain,
                    aad: PAYLOAD_AAD,
                },
            )
            .map_err(|_| Error::invalid("could not encrypt the locked items"))?;
        let mut plain = plain;
        plain.zeroize();
        self.nonce = B64.encode(nonce);
        self.ciphertext = B64.encode(ciphertext);
        Ok(())
    }

    pub fn decrypt_payload(&self, key: &VaultKey) -> Result<VaultPayload> {
        let nonce = B64
            .decode(self.nonce.trim())
            .map_err(|_| Error::invalid("The vault nonce is damaged"))?;
        let ciphertext = B64
            .decode(self.ciphertext.trim())
            .map_err(|_| Error::invalid("The vault payload is damaged"))?;
        if nonce.len() != NONCE_LEN {
            return Err(Error::invalid("The vault nonce is damaged"));
        }
        let cipher = XChaCha20Poly1305::new((&key.0[..]).into());
        let plain = cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: PAYLOAD_AAD,
                },
            )
            .map_err(|_| Error::invalid("The vault could not be decrypted"))?;
        let payload: VaultPayload = serde_json::from_slice(&plain)
            .map_err(|_| Error::invalid("The vault payload is damaged"))?;
        Ok(payload)
    }

    /// Re-wrap the data key under a new passphrase without touching the
    /// encrypted payload.
    pub fn rewrap_passphrase(&mut self, key: &VaultKey, new_passphrase: &str) -> Result<()> {
        check_passphrase(new_passphrase)?;
        let kdf = KdfParams::new()?;
        let wrapped = wrap_key(&kdf.derive(new_passphrase.as_bytes())?, key, KEY_AAD)?;
        self.kdf = kdf;
        self.wrapped_key = wrapped;
        Ok(())
    }

    /// Wrap the vault key with a specific recovery code. Used when the fresh
    /// code was shown first and is only committed after the user confirms.
    pub fn rewrap_recovery_code(&mut self, key: &VaultKey, code: &str) -> Result<()> {
        let recovery_key = recovery_derive(code)?;
        self.recovery_wrapped_key = Some(wrap_key(&recovery_key, key, RECOVERY_AAD)?);
        Ok(())
    }

    /// Replace the recovery key with a freshly generated one and return it.
    pub fn regenerate_recovery(&mut self, key: &VaultKey) -> Result<String> {
        let code = generate_recovery_code()?;
        self.rewrap_recovery_code(key, &code)?;
        Ok(code)
    }
}

/// Passphrase policy shared by core, GUI and CLI.
pub fn check_passphrase(passphrase: &str) -> Result<()> {
    if passphrase.chars().count() < 8 {
        return Err(Error::invalid(
            "Use a passphrase with at least 8 characters",
        ));
    }
    if passphrase.trim().is_empty() {
        return Err(Error::invalid("Enter a passphrase"));
    }
    Ok(())
}

pub fn random_vault_key() -> Result<VaultKey> {
    let mut bytes = [0u8; KEY_LEN];
    random_bytes(&mut bytes)?;
    Ok(VaultKey::from_bytes(bytes))
}

fn wrap_key(wrapping_key: &VaultKey, key: &VaultKey, aad: &[u8]) -> Result<String> {
    let mut nonce = [0u8; NONCE_LEN];
    random_bytes(&mut nonce)?;
    let cipher = XChaCha20Poly1305::new((&wrapping_key.0[..]).into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: key.0.as_ref(),
                aad,
            },
        )
        .map_err(|_| Error::invalid("could not wrap the vault key"))?;
    let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(B64.encode(out))
}

/// Generate a fresh display-ready one-time recovery key. The caller is
/// responsible for wrapping the vault key with it.
pub fn generate_recovery_code() -> Result<String> {
    let mut bytes = [0u8; RECOVERY_LEN];
    random_bytes(&mut bytes)?;
    let encoded = base32_encode(&bytes);
    bytes.zeroize();
    let groups: Vec<String> = encoded
        .as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect();
    Ok(groups.join("-"))
}

/// Normalize a recovery key for display-independent comparison.
pub fn normalize_recovery_key(code: &str) -> String {
    code.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_uppercase())
        .map(|ch| match ch {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

fn recovery_derive(code: &str) -> Result<VaultKey> {
    let normalized = normalize_recovery_key(code);
    let bytes = base32_decode(&normalized)
        .ok_or_else(|| Error::invalid("The recovery key is not valid"))?;
    if bytes.len() != RECOVERY_LEN {
        return Err(Error::invalid("The recovery key is not valid"));
    }
    let mut hasher = Sha256::new();
    hasher.update(b"flowlist-vault-recovery-v1");
    hasher.update(&bytes);
    let digest = hasher.finalize();
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&digest);
    Ok(VaultKey::from_bytes(key))
}

const BASE32_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for ch in text.chars() {
        let index = BASE32_ALPHABET
            .iter()
            .position(|byte| *byte as char == ch)? as u32;
        buffer = (buffer << 5) | index;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

fn random_bytes(buffer: &mut [u8]) -> Result<()> {
    getrandom::fill(buffer)
        .map_err(|error| Error::invalid(format!("could not read system randomness: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Folder, Project, Task};

    #[test]
    fn passphrase_roundtrip_and_wrong_passphrase_fails() {
        let (mut vault, key, recovery) = Vault::setup_fast("correct horse", true).unwrap();
        let recovery = recovery.expect("recovery key");
        let mut payload = VaultPayload::default();
        payload.folders.insert(
            FolderId::from("01AAAAAAAAAAAAAAAAAAAAAAAA"),
            Folder::new("Private"),
        );
        vault.encrypt_payload(&key, &payload).unwrap();
        assert!(vault.ciphertext.len() > 20);

        let unlocked = vault.unlock_passphrase("correct horse").unwrap();
        assert_eq!(unlocked.expose(), key.expose());
        assert_eq!(vault.decrypt_payload(&unlocked).unwrap(), payload);

        assert!(vault.unlock_passphrase("wrong horse").is_err());
        assert!(
            vault
                .decrypt_payload(&VaultKey::from_bytes([9u8; KEY_LEN]))
                .is_err()
        );

        let via_recovery = vault.unlock_recovery(&recovery).unwrap();
        assert_eq!(via_recovery.expose(), key.expose());
    }

    #[test]
    fn tampering_fails_and_rewrap_keeps_payload() {
        let (mut vault, key, _) = Vault::setup_fast("first passphrase", true).unwrap();
        let mut payload = VaultPayload::default();
        payload.projects.insert(
            ProjectId::from("01BBBBBBBBBBBBBBBBBBBBBBBB"),
            Project::new("Secret"),
        );
        vault.encrypt_payload(&key, &payload).unwrap();
        let before = vault.decrypt_payload(&key).unwrap();

        let mut tampered = vault.clone();
        tampered.ciphertext.replace_range(
            0..1,
            if vault.ciphertext.starts_with('A') {
                "B"
            } else {
                "A"
            },
        );
        assert!(tampered.decrypt_payload(&key).is_err());

        vault.rewrap_passphrase(&key, "new passphrase").unwrap();
        assert!(vault.unlock_passphrase("first passphrase").is_err());
        let key2 = vault.unlock_passphrase("new passphrase").unwrap();
        assert_eq!(vault.decrypt_payload(&key2).unwrap(), before);

        let new_recovery = vault.regenerate_recovery(&key).unwrap();
        assert!(vault.recovery_wrapped_key.is_some());
        assert_eq!(
            vault.unlock_recovery(&new_recovery).unwrap().expose(),
            key.expose()
        );
    }

    #[test]
    fn recovery_key_format_is_grouped_and_normalizes_ambiguous_chars() {
        let code = generate_recovery_code().unwrap();
        let plain = normalize_recovery_key(&code);
        assert_eq!(plain.len(), 32);
        assert_eq!(code.split('-').count(), 8);
        let (_, key, _) = Vault::setup_fast("passphrase", true).unwrap();
        assert_eq!(
            recovery_derive(&plain).unwrap().expose(),
            recovery_derive(&code.to_lowercase()).unwrap().expose()
        );
        let _ = key;
    }

    #[test]
    fn passphrase_policy_rejects_short_values() {
        assert!(check_passphrase("short").is_err());
        assert!(check_passphrase("        ").is_err());
        assert!(check_passphrase("long enough").is_ok());
    }

    #[test]
    fn payload_tasks_are_opaque_inside_the_vault() {
        let (mut vault, key, _) = Vault::setup_fast("passphrase", false).unwrap();
        let mut payload = VaultPayload::default();
        let mut task = Task::new("Buy a gift");
        task.notes = "Hidden note".into();
        payload.tasks.insert(task.id.clone(), task);
        vault.encrypt_payload(&key, &payload).unwrap();
        let serialized = serde_json::to_string(&vault).unwrap();
        assert!(!serialized.contains("Buy a gift"));
        assert!(!serialized.contains("Hidden note"));
    }
}
