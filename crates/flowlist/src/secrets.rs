//! Device-local secrets: Nearby map provider API keys and the vault's
//! optional quick-unlock / CLI session copies.
//!
//! Secrets live in the platform credential store (macOS Keychain, Windows
//! Credential Manager, Secret Service on Linux), never in the library,
//! session, exports or logs.

use std::path::Path;

const MAP_SERVICE: &str = "dev.flowlist.Flowlist.nearby";
const VAULT_SERVICE: &str = "dev.flowlist.Flowlist.vault";

/// Human name for the device credential store, used in Settings copy.
#[cfg(target_os = "macos")]
pub(crate) const STORE_LABEL: &str = "macOS Keychain";
#[cfg(target_os = "windows")]
pub(crate) const STORE_LABEL: &str = "Windows Credential Manager";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) const STORE_LABEL: &str = "system keychain";

pub(crate) fn set(account: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(MAP_SERVICE, account)
        .map_err(|error| format!("Could not open the credential store: {error}"))?;
    entry
        .set_password(value)
        .map_err(|error| format!("Could not save the key: {error}"))
}

pub(crate) fn get(account: &str) -> Option<String> {
    let entry = keyring::Entry::new(MAP_SERVICE, account).ok()?;
    entry
        .get_password()
        .ok()
        .filter(|value| !value.trim().is_empty())
}

pub(crate) fn delete(account: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(MAP_SERVICE, account)
        .map_err(|error| format!("Could not open the credential store: {error}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("Could not remove the key: {error}")),
    }
}

fn library_tag(root: &Path) -> String {
    // A stable short tag for this library path. FNV-1a keeps it independent
    // of the Rust version and short enough for every credential store.
    let bytes = root.as_os_str().as_encoded_bytes();
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn vault_entry(root: &Path, kind: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(VAULT_SERVICE, &format!("{kind}:{}", library_tag(root)))
        .map_err(|error| format!("Could not open the credential store: {error}"))
}

fn vault_set(root: &Path, kind: &str, value: &str) -> Result<(), String> {
    vault_entry(root, kind)?
        .set_password(value)
        .map_err(|error| format!("Could not save to {}: {error}", STORE_LABEL))
}

fn vault_get(root: &Path, kind: &str) -> Option<String> {
    vault_entry(root, kind)
        .ok()?
        .get_password()
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn vault_delete(root: &Path, kind: &str) {
    if let Ok(entry) = vault_entry(root, kind) {
        let _ = entry.delete_credential();
    }
}

/// Save the vault data key under platform-store protection for quick unlock.
pub(crate) fn set_vault_key(root: &Path, key_base64: &str) -> Result<(), String> {
    vault_set(root, "vault-key", key_base64)
}

pub(crate) fn vault_key(root: &Path) -> Option<String> {
    vault_get(root, "vault-key")
}

pub(crate) fn delete_vault_key(root: &Path) {
    vault_delete(root, "vault-key");
}

/// Store a short-lived CLI unlock token. Only the CLI reads this; the GUI
/// has its own in-memory session and MCP never reads it.
pub(crate) fn set_cli_session(root: &Path, key_base64: &str, minutes: u64) -> Result<(), String> {
    let expires = chrono::Utc::now().timestamp().max(0) as u64 + minutes.max(1) * 60;
    vault_set(root, "cli-session", &format!("{key_base64}|{expires}"))
}

pub(crate) fn cli_session(root: &Path) -> Option<String> {
    let raw = vault_get(root, "cli-session")?;
    let (key, expires) = raw.rsplit_once('|')?;
    let expires = expires.parse::<u64>().ok()?;
    let now = chrono::Utc::now().timestamp().max(0) as u64;
    if now >= expires {
        vault_delete(root, "cli-session");
        return None;
    }
    Some(key.to_string())
}

pub(crate) fn clear_cli_session(root: &Path) {
    vault_delete(root, "cli-session");
}
