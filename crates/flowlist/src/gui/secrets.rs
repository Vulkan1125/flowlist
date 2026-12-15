//! Device-local secret storage for nearby map provider API keys.
//!
//! Keys live in the platform credential store (macOS Keychain, Windows
//! Credential Manager, Secret Service on Linux), never in the library,
//! session, exports or logs.

const SERVICE: &str = "dev.flowlist.Flowlist.nearby";

/// Human name for the device credential store, used in Settings copy.
#[cfg(target_os = "macos")]
pub(super) const STORE_LABEL: &str = "macOS Keychain";
#[cfg(target_os = "windows")]
pub(super) const STORE_LABEL: &str = "Windows Credential Manager";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(super) const STORE_LABEL: &str = "system keychain";

pub(super) fn set(account: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, account)
        .map_err(|error| format!("Could not open the credential store: {error}"))?;
    entry
        .set_password(value)
        .map_err(|error| format!("Could not save the key: {error}"))
}

pub(super) fn get(account: &str) -> Option<String> {
    let entry = keyring::Entry::new(SERVICE, account).ok()?;
    entry
        .get_password()
        .ok()
        .filter(|value| !value.trim().is_empty())
}

pub(super) fn delete(account: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, account)
        .map_err(|error| format!("Could not open the credential store: {error}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("Could not remove the key: {error}")),
    }
}
