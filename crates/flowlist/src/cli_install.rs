//! Put the bundled `flowlist` executable on the user's PATH.
//!
//! On macOS the app bundle does not install its command-line binary, so this
//! module creates a symlink named `flowlist` in the first writable directory
//! already on PATH, preferring the user's own `~/.local/bin` so nothing needs
//! admin rights. On Windows there are no symlinks without extra privileges, so
//! it copies `flowlist.exe` into `%LOCALAPPDATA%\Flowlist\bin` and adds that
//! folder to the user's PATH. The Settings sheet and `flowlist install-cli`
//! share this module.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Installed {
    pub path: PathBuf,
    pub on_path: bool,
    pub replaced: bool,
}

#[derive(Clone, Debug)]
pub enum Status {
    Installed { path: PathBuf, on_path: bool },
    Missing,
}

/// The executable behind the current process, with symlinks resolved so the
/// link we create points at the real bundle and not at `~/.local/bin/flowlist`.
pub fn executable() -> Result<PathBuf, String> {
    let exe = env::current_exe().map_err(|error| format!("Cannot find the executable: {error}"))?;
    fs::canonicalize(&exe).map_err(|error| format!("Cannot resolve {}: {error}", exe.display()))
}

pub fn status() -> Status {
    #[cfg(unix)]
    {
        unix::status()
    }
    #[cfg(windows)]
    {
        windows::status()
    }
    #[cfg(not(any(unix, windows)))]
    {
        Status::Missing
    }
}

/// Every installed command that points at this executable.
pub fn links_for(exe: &Path) -> Vec<PathBuf> {
    #[cfg(unix)]
    {
        unix::links_for(exe)
    }
    #[cfg(windows)]
    {
        windows::links_for(exe)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = exe;
        Vec::new()
    }
}

/// Remove the command-line links without touching the app or the library.
pub fn remove() -> Result<Vec<PathBuf>, String> {
    #[cfg(unix)]
    {
        unix::remove()
    }
    #[cfg(windows)]
    {
        windows::remove()
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(Vec::new())
    }
}

/// Install or repair the command. Returns the chosen path and whether that
/// directory is currently on PATH.
pub fn install() -> Result<Installed, String> {
    #[cfg(unix)]
    {
        unix::install()
    }
    #[cfg(windows)]
    {
        windows::install()
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err("Installing the command is not supported on this platform.".to_string())
    }
}

/// Add the command's folder to the user's shell or environment PATH. The
/// returned string names where the change was made, for the Settings sheet.
pub fn add_to_path(dir: &Path) -> Result<String, String> {
    #[cfg(unix)]
    {
        unix::add_to_path(dir)
    }
    #[cfg(windows)]
    {
        windows::add_to_path(dir)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        Err("PATH changes are not supported on this platform.".to_string())
    }
}

fn path_dirs() -> Vec<PathBuf> {
    env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default()
}

fn same_dir(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    if let (Ok(left), Ok(right)) = (fs::canonicalize(left), fs::canonicalize(right)) {
        if left == right {
            return true;
        }
        #[cfg(windows)]
        if left
            .to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
        {
            return true;
        }
    }
    #[cfg(windows)]
    {
        let left = left.to_string_lossy();
        let right = right.to_string_lossy();
        left.trim_end_matches(['\\', '/'])
            .eq_ignore_ascii_case(right.trim_end_matches(['\\', '/']))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(unix)]
mod unix {
    use super::*;

    pub(super) fn status() -> Status {
        let Ok(exe) = executable() else {
            return Status::Missing;
        };
        let path_dirs = path_dirs();
        let home = env::var_os("HOME").map(PathBuf::from);
        for (dir, path_on) in candidate_dirs(&path_dirs) {
            let on_path = path_on
                || home
                    .as_deref()
                    .is_some_and(|home| shell_profile_has_dir(home, &dir));
            let link = dir.join("flowlist");
            if points_to(&link, &exe) {
                return Status::Installed {
                    path: link,
                    on_path,
                };
            }
        }
        Status::Missing
    }

    pub(super) fn links_for(exe: &Path) -> Vec<PathBuf> {
        let path_dirs = path_dirs();
        candidate_dirs(&path_dirs)
            .into_iter()
            .map(|(dir, _)| dir.join("flowlist"))
            .filter(|link| points_to(link, exe))
            .collect()
    }

    pub(super) fn remove() -> Result<Vec<PathBuf>, String> {
        let exe = executable()?;
        let mut removed = Vec::new();
        for link in links_for(&exe) {
            fs::remove_file(&link)
                .map_err(|error| format!("Could not remove {}: {error}", link.display()))?;
            removed.push(link);
        }
        Ok(removed)
    }

    pub(super) fn install() -> Result<Installed, String> {
        let exe = executable()?;
        let path_dirs = path_dirs();
        let home = env::var_os("HOME").map(PathBuf::from);
        let mut last_error: Option<String> = None;

        // Prefer a writable directory the user's shell already searches.
        // Launchd starts the GUI with a minimal PATH, so shell profiles count
        // too; otherwise the app would keep saying ~/.local/bin is not on PATH.
        for (dir, path_on) in candidate_dirs(&path_dirs) {
            let on_path = path_on
                || home
                    .as_deref()
                    .is_some_and(|home| shell_profile_has_dir(home, &dir));
            if !on_path || !dir.is_dir() {
                continue;
            }
            match install_into(&dir, &exe) {
                Ok(replaced) => {
                    return Ok(Installed {
                        path: dir.join("flowlist"),
                        on_path: true,
                        replaced,
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                    last_error = Some(format!("{} is not writable", dir.display()));
                }
                Err(error) => {
                    return Err(format!("Could not install into {}: {error}", dir.display()));
                }
            }
        }

        // No PATH directory is writable. Fall back to ~/.local/bin and tell the
        // caller if the user's shell still has to be told about it.
        let home = home.ok_or_else(|| "HOME is not set".to_string())?;
        let dir = home.join(".local").join("bin");
        fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
        let replaced = install_into(&dir, &exe).map_err(|error| {
            format!(
                "Could not install into {}: {error}{}",
                dir.display(),
                last_error
                    .as_deref()
                    .map(|previous| format!(" ({previous})"))
                    .unwrap_or_default()
            )
        })?;
        Ok(Installed {
            path: dir.join("flowlist"),
            on_path: path_dirs.iter().any(|candidate| same_dir(candidate, &dir))
                || shell_profile_has_dir(&home, &dir),
            replaced,
        })
    }

    /// True when a shell startup file already adds this folder to PATH. The
    /// Settings sheet lives in a Finder-launched process whose PATH is only
    /// `/usr/bin:/bin:/usr/sbin:/sbin`, not the user's login shell PATH.
    fn shell_profile_has_dir(home: &Path, dir: &Path) -> bool {
        shell_profiles(home).iter().any(|profile| {
            fs::read_to_string(profile)
                .map(|text| profile_mentions_dir(&text, dir, home))
                .unwrap_or(false)
        })
    }

    fn shell_profiles(home: &Path) -> Vec<PathBuf> {
        let mut files = vec![
            home.join(".zshrc"),
            home.join(".zprofile"),
            home.join(".zshenv"),
            home.join(".bashrc"),
            home.join(".bash_profile"),
            home.join(".profile"),
            home.join(".config/fish/config.fish"),
            home.join(".config/fish/fish_variables"),
        ];
        if let Ok(entries) = fs::read_dir(home.join(".config/fish/conf.d")) {
            let mut extra: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == "fish")
                })
                .collect();
            extra.sort();
            files.extend(extra);
        }
        files
    }

    fn profile_mentions_dir(text: &str, dir: &Path, home: &Path) -> bool {
        let dir_text = dir.to_string_lossy();
        if text.contains(dir_text.as_ref()) {
            return true;
        }
        let Ok(relative) = dir.strip_prefix(home) else {
            return false;
        };
        let relative = relative.to_string_lossy();
        if relative.is_empty() {
            return false;
        }
        ["$HOME/", "${HOME}/", "~/"]
            .iter()
            .any(|prefix| text.contains(&format!("{prefix}{relative}")))
    }

    /// Append a PATH line to the right shell startup file when the link lives
    /// outside PATH. Used by the Settings sheet only; the CLI prints the line
    /// instead of editing a shell profile without being asked.
    pub(super) fn add_to_path(dir: &Path) -> Result<String, String> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| "HOME is not set".to_string())?;
        let shell = env::var("SHELL").unwrap_or_default();
        let shell_name = Path::new(&shell)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        let (rc, line) = match shell_name {
            "fish" => (
                home.join(".config").join("fish").join("config.fish"),
                format!("fish_add_path \"{}\"", dir.display()),
            ),
            "bash" => {
                let rc = if home.join(".bashrc").exists() {
                    home.join(".bashrc")
                } else {
                    home.join(".bash_profile")
                };
                (rc, format!("export PATH=\"{}:$PATH\"", dir.display()))
            }
            _ => (
                home.join(".zshrc"),
                format!("export PATH=\"{}:$PATH\"", dir.display()),
            ),
        };
        let existing = fs::read_to_string(&rc).unwrap_or_default();
        if existing.lines().any(|entry| entry.trim() == line)
            || profile_mentions_dir(&existing, dir, &home)
        {
            return Ok(rc.display().to_string());
        }
        if let Some(parent) = rc.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        }
        let mut text = existing;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("\n# Flowlist command-line tool\n");
        text.push_str(&line);
        text.push('\n');
        fs::write(&rc, text)
            .map_err(|error| format!("Could not update {}: {error}", rc.display()))?;
        Ok(rc.display().to_string())
    }

    fn install_into(dir: &Path, exe: &Path) -> std::io::Result<bool> {
        let link = dir.join("flowlist");
        let mut replaced = false;
        if let Ok(metadata) = fs::symlink_metadata(&link) {
            if metadata.file_type().is_symlink() {
                if points_to(&link, exe) {
                    return Ok(false);
                }
                fs::remove_file(&link)?;
                replaced = true;
            } else {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "a regular file named flowlist already exists there",
                ));
            }
        }
        std::os::unix::fs::symlink(exe, &link)?;
        Ok(replaced)
    }

    fn points_to(link: &Path, exe: &Path) -> bool {
        let Ok(target) = fs::read_link(link) else {
            return false;
        };
        let target = if target.is_absolute() {
            target
        } else {
            link.parent().map(|dir| dir.join(&target)).unwrap_or(target)
        };
        match fs::canonicalize(&target) {
            Ok(target) => target == exe,
            Err(_) => target == exe,
        }
    }

    fn candidate_dirs(path_dirs: &[PathBuf]) -> Vec<(PathBuf, bool)> {
        let home = env::var_os("HOME").map(PathBuf::from);
        let mut dirs = Vec::new();
        if let Some(home) = &home {
            dirs.push(home.join(".local").join("bin"));
        }
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        if let Some(home) = &home {
            dirs.push(home.join("bin"));
        }
        dirs.into_iter()
            .map(|dir| {
                let on_path = path_dirs.iter().any(|candidate| same_dir(candidate, &dir));
                (dir, on_path)
            })
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn candidate_order_prefers_a_user_local_bin() {
            let home = env::var_os("HOME")
                .map(PathBuf::from)
                .expect("HOME is set in the test environment");
            let dirs = candidate_dirs(&[home.join(".local/bin")]);
            assert_eq!(dirs[0].0, home.join(".local/bin"));
            assert!(dirs[0].1);
            assert!(
                dirs.iter()
                    .any(|(dir, _)| dir == Path::new("/opt/homebrew/bin"))
            );
        }

        #[test]
        fn shell_profiles_count_as_being_on_path() {
            let home = Path::new("/Users/tester");
            let dir = home.join(".local/bin");
            assert!(profile_mentions_dir(
                "fish_add_path \"$HOME/.local/bin\"",
                &dir,
                home
            ));
            assert!(profile_mentions_dir(
                "export PATH=\"/Users/tester/.local/bin:$PATH\"",
                &dir,
                home
            ));
            assert!(profile_mentions_dir(
                "fish_add_path ~/.local/bin",
                &dir,
                home
            ));
            assert!(!profile_mentions_dir(
                "export PATH=\"/usr/local/bin:$PATH\"",
                &dir,
                home
            ));
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use winreg::RegKey;
    use winreg::RegValue;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ};

    const EXE_NAME: &str = "flowlist.exe";
    const PATH_KEY: &str = "Environment";
    const PATH_VALUE: &str = "Path";

    fn local_bin() -> Result<PathBuf, String> {
        let base = env::var_os("LOCALAPPDATA")
            .or_else(|| {
                env::var_os("USERPROFILE").map(|home| {
                    PathBuf::from(home)
                        .join("AppData")
                        .join("Local")
                        .into_os_string()
                })
            })
            .ok_or_else(|| "LOCALAPPDATA is not set".to_string())?;
        Ok(PathBuf::from(base).join("Flowlist").join("bin"))
    }

    fn target() -> Result<PathBuf, String> {
        Ok(local_bin()?.join(EXE_NAME))
    }

    pub(super) fn status() -> Status {
        let Ok(target) = target() else {
            return Status::Missing;
        };
        if target.is_file() {
            Status::Installed {
                path: target.clone(),
                on_path: path_has_dir(target.parent().unwrap_or(Path::new(""))),
            }
        } else {
            Status::Missing
        }
    }

    pub(super) fn links_for(_exe: &Path) -> Vec<PathBuf> {
        match target() {
            Ok(target) if target.is_file() => vec![target],
            _ => Vec::new(),
        }
    }

    pub(super) fn remove() -> Result<Vec<PathBuf>, String> {
        let target = target()?;
        if !target.exists() {
            return Ok(Vec::new());
        }
        fs::remove_file(&target)
            .map_err(|error| format!("Could not remove {}: {error}", target.display()))?;
        if let Some(dir) = target.parent() {
            let _ = fs::remove_dir(dir);
            let _ = remove_from_path(dir);
        }
        Ok(vec![target])
    }

    pub(super) fn install() -> Result<Installed, String> {
        let exe = executable()?;
        let dir = local_bin()?;
        fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
        let target = dir.join(EXE_NAME);
        let existed = target.is_file();
        let already_here = existed && same_dir(&target, &exe);
        if !already_here {
            fs::copy(&exe, &target).map_err(|error| {
                format!(
                    "Could not copy {} to {}: {error}",
                    exe.display(),
                    target.display()
                )
            })?;
        }
        let mut on_path = path_has_dir(&dir);
        if !on_path {
            on_path = add_to_path(&dir).is_ok();
        }
        Ok(Installed {
            path: target,
            on_path,
            replaced: existed && !already_here,
        })
    }

    pub(super) fn add_to_path(dir: &Path) -> Result<String, String> {
        let dir = dir.display().to_string();
        if path_has_dir(Path::new(&dir)) {
            return Ok("your user PATH".to_string());
        }
        let environment = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(PATH_KEY)
            .map_err(|error| format!("Could not open the user environment: {error}"))?
            .0;
        let (current, value_type) = match environment.get_raw_value(PATH_VALUE) {
            Ok(value) => (
                decode_utf16(&value.bytes),
                if value.vtype == REG_SZ {
                    REG_SZ
                } else {
                    REG_EXPAND_SZ
                },
            ),
            Err(_) => (String::new(), REG_EXPAND_SZ),
        };
        let new = if current.trim().is_empty() {
            dir
        } else {
            format!("{};{dir}", current.trim_end_matches(';'))
        };
        environment
            .set_raw_value(
                PATH_VALUE,
                &RegValue {
                    bytes: encode_utf16(&new),
                    vtype: value_type,
                },
            )
            .map_err(|error| format!("Could not update the user PATH: {error}"))?;
        broadcast_environment_change();
        Ok("your user PATH".to_string())
    }

    fn remove_from_path(dir: &Path) -> Result<(), String> {
        let environment = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(PATH_KEY, KEY_READ | KEY_WRITE)
            .map_err(|error| format!("Could not open the user environment: {error}"))?;
        let Ok(value) = environment.get_raw_value(PATH_VALUE) else {
            return Ok(());
        };
        let current = decode_utf16(&value.bytes);
        let entries: Vec<&str> = current
            .split(';')
            .filter(|entry| !entry.is_empty())
            .filter(|entry| !same_dir(Path::new(entry), dir))
            .collect();
        let new = entries.join(";");
        if new == current {
            return Ok(());
        }
        environment
            .set_raw_value(
                PATH_VALUE,
                &RegValue {
                    bytes: encode_utf16(&new),
                    vtype: if value.vtype == REG_SZ {
                        REG_SZ
                    } else {
                        REG_EXPAND_SZ
                    },
                },
            )
            .map_err(|error| format!("Could not update the user PATH: {error}"))?;
        broadcast_environment_change();
        Ok(())
    }

    fn path_has_dir(dir: &Path) -> bool {
        path_contains(&env::var("PATH").unwrap_or_default(), dir)
            || path_contains(&user_path(), dir)
    }

    fn user_path() -> String {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(PATH_KEY)
            .ok()
            .and_then(|key| key.get_raw_value(PATH_VALUE).ok())
            .map(|value| decode_utf16(&value.bytes))
            .unwrap_or_default()
    }

    fn path_contains(value: &str, dir: &Path) -> bool {
        value
            .split(';')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .any(|entry| same_dir(Path::new(entry), dir))
    }

    fn decode_utf16(bytes: &[u8]) -> String {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|unit| *unit != 0)
            .collect();
        String::from_utf16_lossy(&units)
    }

    fn encode_utf16(text: &str) -> Vec<u8> {
        text.encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect()
    }

    fn broadcast_environment_change() {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SendMessageTimeoutW(
                hwnd: isize,
                message: u32,
                wparam: usize,
                lparam: isize,
                flags: u32,
                timeout: u32,
                result: *mut usize,
            ) -> isize;
        }
        let parameter: Vec<u16> = "Environment\0".encode_utf16().collect();
        unsafe {
            let _ = SendMessageTimeoutW(
                0xffff, // HWND_BROADCAST
                0x001A, // WM_SETTINGCHANGE
                0,
                parameter.as_ptr() as isize,
                0x0002, // SMTO_ABORTIFHUNG
                1000,
                std::ptr::null_mut::<usize>() as *mut usize,
            );
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn path_entries_are_matched_across_separators_and_case() {
            let dir = Path::new(r"C:\Users\Me\AppData\Local\Flowlist\bin");
            assert!(path_contains(
                r"C:\Windows;C:\Users\Me\AppData\Local\Flowlist\bin",
                dir
            ));
            assert!(path_contains(
                r"c:\users\me\appdata\local\flowlist\bin;D:\Tools",
                dir
            ));
            assert!(!path_contains(r"C:\Windows;D:\Tools", dir));
            assert!(!path_contains("", dir));
        }

        #[test]
        fn utf16_values_round_trip_with_a_terminator() {
            let bytes = encode_utf16("C:\\A;B");
            assert_eq!(bytes.len(), "C:\\A;B".encode_utf16().count() * 2 + 2);
            assert_eq!(decode_utf16(&bytes), "C:\\A;B");
            assert_eq!(decode_utf16(&encode_utf16("")), "");
        }
    }
}
