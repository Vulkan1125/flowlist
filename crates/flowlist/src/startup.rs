//! Start Flowlist at Windows sign-in.
//!
//! The installer no longer creates a Startup-folder shortcut; this module
//! owns the HKCU Run entry so Settings can turn startup on and off later.

#[derive(Clone, Debug)]
pub enum Status {
    Enabled { command: String },
    Disabled,
    Unavailable(String),
}

impl Status {
    pub fn enabled(&self) -> bool {
        matches!(self, Status::Enabled { .. })
    }
}

pub fn status() -> Status {
    #[cfg(windows)]
    {
        windows::status()
    }
    #[cfg(not(windows))]
    {
        Status::Unavailable("Startup is a Windows setting.".to_string())
    }
}

pub fn enable() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::enable()
    }
    #[cfg(not(windows))]
    {
        Err("Startup is a Windows setting.".to_string())
    }
}

pub fn disable() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::disable()
    }
    #[cfg(not(windows))]
    {
        Err("Startup is a Windows setting.".to_string())
    }
}

#[cfg(windows)]
mod windows {
    use super::Status;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "Flowlist";

    pub(super) fn status() -> Status {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) {
            Ok(key) => key,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Status::Disabled,
            Err(error) => return Status::Unavailable(error.to_string()),
        };
        match key.get_value::<String, _>(VALUE) {
            Ok(command) => Status::Enabled { command },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Status::Disabled,
            Err(error) => Status::Unavailable(error.to_string()),
        }
    }

    pub(super) fn enable() -> Result<(), String> {
        let exe = crate::cli_install::executable()?;
        let command = format!("\"{}\"", exe.display());
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(RUN_KEY)
            .map_err(|error| format!("Could not open the Run registry key: {error}"))?;
        key.set_value(VALUE, &command)
            .map_err(|error| format!("Could not enable startup: {error}"))
    }

    pub(super) fn disable() -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_WRITE) {
            Ok(key) => key,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(format!("Could not open the Run registry key: {error}")),
        };
        match key.delete_value(VALUE) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("Could not disable startup: {error}")),
        }
    }
}
