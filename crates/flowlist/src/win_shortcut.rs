//! Keep the Windows Start-menu shortcut's AppUserModelID in step with the app.
//!
//! Windows only delivers toasts to a process whose AppUserModelID belongs to a
//! Start-menu shortcut. The installer creates the shortcut, but older versions
//! did not stamp the property, and a copied executable has no shortcut at all.
//! Repairing it from the running app makes both cases work.

use std::path::{Path, PathBuf};

const APP_ID: &str = "dev.flowlist.Flowlist";
const SHORTCUT_NAME: &str = "Flowlist.lnk";

pub fn ensure() -> Result<(), String> {
    let exe = crate::cli_install::executable()?;
    let appdata = std::env::var_os("APPDATA").ok_or_else(|| "APPDATA is not set".to_string())?;
    let path = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join(SHORTCUT_NAME);

    let installed = installed_beside(&exe);
    let target = path.exists().then(|| shortcut_target(&path)).flatten();
    let own_shortcut = target
        .as_ref()
        .is_some_and(|target| same_path(target, &exe));
    log(&format!(
        "ensure exe={} shortcut={} installed={installed} exists={} target={:?}",
        exe.display(),
        path.display(),
        path.exists(),
        target.as_ref().map(|path| path.display().to_string())
    ));
    if !installed && !own_shortcut {
        log("skipped: not an installed build and the shortcut is not ours");
        return Ok(());
    }
    match write_shortcut(&path, &exe) {
        Ok(()) => {
            log("shortcut written");
            Ok(())
        }
        Err(error) => {
            log(&format!("write failed: {error}"));
            Err(error)
        }
    }
}

fn log(message: &str) {
    use std::io::Write as _;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("flowlist-shortcut.log"))
    {
        let _ = writeln!(file, "{message}");
    }
}

/// `fs::canonicalize` on Windows returns a `\\?\` verbatim path while a
/// shortcut target is an ordinary path. Compare the normalised forms.
fn same_path(left: &Path, right: &Path) -> bool {
    normalise(left) == normalise(right)
}

fn normalise(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.replace('/', "\\").to_ascii_lowercase()
}

/// Shell link APIs reject the `\\?\` verbatim prefix `canonicalize` adds.
fn clean_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

fn shortcut_target(path: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::{HSTRING, Interface};

        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(
            &HSTRING::from(path.to_string_lossy().into_owned()),
            STGM_READ,
        )
        .ok()?;
        let mut buffer = [0u16; 1024];
        link.GetPath(&mut buffer, std::ptr::null_mut(), 0).ok()?;
        let len = buffer
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(buffer.len());
        Some(PathBuf::from(String::from_utf16_lossy(&buffer[..len])))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        None
    }
}

/// True when the executable lives in the per-user install directory the
/// installer uses. A random `target/debug` build should not add a Start-menu
/// entry.
fn installed_beside(exe: &Path) -> bool {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return false;
    };
    let install_dir = local.join("Programs").join("Flowlist");
    exe.parent()
        .is_some_and(|parent| same_path(parent, &install_dir))
}

#[cfg(target_os = "windows")]
fn write_shortcut(path: &Path, exe: &Path) -> Result<(), String> {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{GUID, HSTRING, Interface};

    // PKEY_AppUserModel_ID
    const AUMID_KEY: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
        pid: 5,
    };

    let exe = HSTRING::from(clean_path(exe));
    let target = HSTRING::from(clean_path(path));
    unsafe {
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| format!("Could not open the shortcut API: {error}"))?;
        link.SetPath(&exe)
            .map_err(|error| format!("Could not set the shortcut target: {error}"))?;
        link.SetArguments(&HSTRING::from(""))
            .map_err(|error| format!("Could not set the shortcut arguments: {error}"))?;
        link.SetDescription(&HSTRING::from("Flowlist"))
            .map_err(|error| format!("Could not set the shortcut description: {error}"))?;
        link.SetIconLocation(&exe, 0)
            .map_err(|error| format!("Could not set the shortcut icon: {error}"))?;

        let store: IPropertyStore = link
            .cast()
            .map_err(|error| format!("Could not open the shortcut properties: {error}"))?;
        let value = PROPVARIANT::from(APP_ID);
        store
            .SetValue(&AUMID_KEY, &value)
            .map_err(|error| format!("Could not set the AppUserModelID: {error}"))?;
        store
            .Commit()
            .map_err(|error| format!("Could not save the shortcut properties: {error}"))?;

        let file: IPersistFile = link
            .cast()
            .map_err(|error| format!("Could not save the shortcut: {error}"))?;
        file.Save(&target, true)
            .map_err(|error| format!("Could not save the shortcut: {error}"))?;
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn write_shortcut(_path: &Path, _exe: &Path) -> Result<(), String> {
    Ok(())
}
