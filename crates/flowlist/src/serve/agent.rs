//! Launchd agent for the mobile server.
//!
//! Settings → Mobile and `flowlist serve --install-agent` share this module.
//! The agent runs the `serve` subcommand, so closing the window does not stop
//! syncing. It is per-user (`gui/<uid>`), needs no password, and is removed on
//! uninstall.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use flowlist_core::paths::DataPaths;

pub const LABEL: &str = "dev.flowlist.serve";

pub fn plist_path() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{LABEL}.plist")))
}

pub fn log_path() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("Logs")
        .join("Flowlist-serve.log"))
}

pub fn installed() -> bool {
    plist_path().map(|path| path.exists()).unwrap_or(false)
}

/// Whether launchd currently has the job loaded.
pub fn loaded() -> bool {
    let Ok(uid) = uid() else {
        return false;
    };
    Command::new("/bin/launchctl")
        .args(["print", &format!("gui/{uid}/{LABEL}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn install(paths: &DataPaths, port: u16) -> Result<PathBuf> {
    let binary = install_binary()?;
    let plist = plist_path()?;
    let log = log_path()?;
    if let Some(parent) = plist.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    if let Some(parent) = log.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let text = plist_text(&binary, &paths.root, &log, port);
    std::fs::write(&plist, text).with_context(|| format!("writing {}", plist.display()))?;

    let uid = uid()?;
    let _ = bootout(uid);
    // launchd needs a moment to release the old job. Without this retry a
    // toggle off/on can fail with "Bootstrap failed: 5: Input/output error".
    let mut loaded = false;
    for attempt in 0..6 {
        let status = Command::new("/bin/launchctl")
            .args([
                "bootstrap",
                &format!("gui/{uid}"),
                &plist.display().to_string(),
            ])
            .status()
            .context("running launchctl bootstrap")?;
        if status.success() {
            loaded = true;
            break;
        }
        if attempt < 5 {
            std::thread::sleep(Duration::from_millis(150 * (attempt + 1)));
        }
    }
    if !loaded {
        bail!(
            "launchctl could not load the server agent. Check {}.",
            log.display()
        );
    }
    let _ = Command::new("/bin/launchctl")
        .args(["enable", &format!("gui/{uid}/{LABEL}")])
        .status();
    Ok(plist)
}

/// The binary the installed agent will run, read back from its plist.
pub fn installed_binary() -> Option<PathBuf> {
    let text = std::fs::read_to_string(plist_path().ok()?).ok()?;
    program_from_plist(&text)
}

/// Whether the agent is installed *and* the app it points at still exists. A
/// plist left behind by a deleted, ejected or relocated app would otherwise
/// look like it is still starting.
pub fn healthy() -> bool {
    installed_binary().is_some_and(|binary| binary.is_file())
}

/// The executable the agent should run, preferring an installation macOS keeps
/// around. A binary inside `Flowlist.app` is ideal because the login item gets
/// the app's name and icon; a temporary location such as a mounted disk image
/// is not, because launchd would respawn a path that no longer exists.
pub(crate) fn install_binary() -> Result<PathBuf> {
    let exe = std::env::current_exe()
        .ok()
        .map(|path| std::fs::canonicalize(&path).unwrap_or(path));
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut installed = Vec::new();
    for root in [
        Some(PathBuf::from("/Applications")),
        home.map(|home| home.join("Applications")),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(binary) = app_binary_in(&root) {
            installed.push(binary);
        }
    }
    let dev = exe.as_deref().and_then(|exe| {
        exe.ancestors()
            .skip(1)
            .take(5)
            .find_map(|ancestor| app_binary_in(&ancestor.join("dist")))
    });
    let Some(exe) = exe else {
        return Ok(installed
            .into_iter()
            .next()
            .or(dev)
            .unwrap_or_else(|| PathBuf::from("flowlist")));
    };
    choose_binary(&exe, &installed, dev.as_deref())
}

/// Pick the agent binary. Kept separate from the environment so the preference
/// order stays testable: the app the user launched when it lives somewhere
/// durable, then any installed copy, then a repo build, and never a path that
/// is about to disappear.
fn choose_binary(exe: &Path, installed: &[PathBuf], dev: Option<&Path>) -> Result<PathBuf> {
    let bundled = in_app_bundle(exe);
    if bundled && ephemeral_reason(exe).is_none() && !is_repo_build(exe) {
        return Ok(exe.to_path_buf());
    }
    if let Some(binary) = installed.first() {
        return Ok(binary.clone());
    }
    if let Some(dev) = dev {
        return Ok(dev.to_path_buf());
    }
    if let Some(reason) = ephemeral_reason(exe) {
        bail!(
            "Flowlist is running from a temporary location ({reason}). Move Flowlist to the Applications folder, then turn Mobile access on again."
        );
    }
    Ok(exe.to_path_buf())
}

fn app_binary_in(root: &Path) -> Option<PathBuf> {
    let binary = root
        .join("Flowlist.app")
        .join("Contents")
        .join("MacOS")
        .join("flowlist");
    binary.is_file().then_some(binary)
}

fn in_app_bundle(path: &Path) -> bool {
    path.to_string_lossy().contains(".app/Contents/MacOS/")
}

/// A packaged build inside the repository, release or dev. It is replaced on
/// every package run, so it must never be pinned as the login item.
fn is_repo_build(path: &Path) -> bool {
    let text = path.to_string_lossy();
    text.contains("/dist/") && text.contains(".app/Contents/MacOS/")
}

/// Why launchd must not be pointed at this path, if it is about to vanish.
fn ephemeral_reason(path: &Path) -> Option<&'static str> {
    let text = path.to_string_lossy();
    if text.contains("/AppTranslocation/") {
        return Some("macOS relocated it to a temporary folder");
    }
    if text.contains("/Volumes/") {
        return Some("it is running from a mounted disk image");
    }
    if text.contains("/Downloads/") {
        return Some("it still sits in Downloads");
    }
    None
}

/// The first `ProgramArguments` string, i.e. the executable launchd runs.
pub(crate) fn program_from_plist(text: &str) -> Option<PathBuf> {
    let start = text.find("<key>ProgramArguments</key>")?;
    let rest = &text[start..];
    let opened = rest.find("<string>")? + "<string>".len();
    let rest = &rest[opened..];
    let end = rest.find("</string>")?;
    Some(PathBuf::from(xml_unescape(&rest[..end])))
}

/// The launchd plist for the mobile server. `AssociatedBundleIdentifiers`
/// attaches the agent to the Flowlist app bundle, so Login Items shows the app
/// name and icon instead of an anonymous command-line executable.
fn plist_text(binary: &Path, root: &Path, log: &Path, port: u16) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>AssociatedBundleIdentifiers</key>
    <array>
        <string>dev.flowlist.Flowlist</string>
    </array>
    <key>ProgramArguments</key>
    <array>
        <string>{binary}</string>
        <string>--data-dir</string>
        <string>{root}</string>
        <string>serve</string>
        <string>--port</string>
        <string>{port}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>ProcessType</key>
    <string>Background</string>
    <key>StandardOutPath</key>
    <string>{log}</string>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#,
        binary = xml(&binary.display().to_string()),
        root = xml(&root.display().to_string()),
        log = xml(&log.display().to_string()),
    )
}

pub fn remove() -> Result<bool> {
    let plist = plist_path()?;
    let was_loaded = loaded();
    if let Ok(uid) = uid() {
        let _ = bootout(uid);
    }
    let existed = plist.exists();
    if existed {
        std::fs::remove_file(&plist).with_context(|| format!("removing {}", plist.display()))?;
    }
    Ok(existed || was_loaded)
}

pub fn restart(paths: &DataPaths, port: u16) -> Result<PathBuf> {
    let _ = remove();
    install(paths, port)
}

fn bootout(uid: u32) -> bool {
    Command::new("/bin/launchctl")
        .args(["bootout", &format!("gui/{uid}/{LABEL}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub(crate) fn uid() -> Result<u32> {
    let output = Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .context("running id -u")?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim().parse::<u32>().context("reading the user id")
}

pub(crate) fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn xml_unescape(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

pub fn logs() -> Option<PathBuf> {
    log_path().ok().filter(|path| path.exists())
}

pub fn describe(root: &Path) -> String {
    match plist_path() {
        Ok(path) => format!("{} (library {})", path.display(), root.display()),
        Err(_) => "LaunchAgent unavailable".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escapes_paths() {
        assert_eq!(xml("/a&b/<c>"), "/a&amp;b/&lt;c&gt;");
    }

    #[test]
    fn recognises_app_bundle_executables() {
        assert!(in_app_bundle(Path::new(
            "/Applications/Flowlist.app/Contents/MacOS/flowlist"
        )));
        assert!(!in_app_bundle(Path::new(
            "/Users/me/Projects/flowlist/target/release/flowlist"
        )));
    }

    #[test]
    fn plist_associates_the_agent_with_the_app() {
        let text = plist_text(
            Path::new("/Applications/Flowlist.app/Contents/MacOS/flowlist"),
            Path::new("/Users/me/Library/Application Support/Flowlist"),
            Path::new("/Users/me/Library/Logs/Flowlist-serve.log"),
            7777,
        );
        assert!(text.contains("<key>AssociatedBundleIdentifiers</key>"));
        assert!(text.contains("<string>dev.flowlist.Flowlist</string>"));
        assert!(text.contains("<string>7777</string>"));
    }

    #[test]
    fn prefers_the_installed_app_over_a_repo_build() {
        let installed = PathBuf::from("/Applications/Flowlist.app/Contents/MacOS/flowlist");
        let dev = Path::new("/repo/dist/Flowlist.app/Contents/MacOS/flowlist");
        let chosen = choose_binary(dev, std::slice::from_ref(&installed), Some(dev)).unwrap();
        assert_eq!(chosen, installed);
    }

    #[test]
    fn keeps_a_running_app_installed_outside_the_repo() {
        let exe = Path::new("/Users/me/Apps/Flowlist.app/Contents/MacOS/flowlist");
        let installed = PathBuf::from("/Applications/Flowlist.app/Contents/MacOS/flowlist");
        assert_eq!(
            choose_binary(exe, &[installed], None).unwrap().as_path(),
            exe
        );
    }

    #[test]
    fn never_pins_a_mounted_disk_image() {
        let exe = Path::new("/Volumes/Flowlist/Flowlist.app/Contents/MacOS/flowlist");
        let installed = PathBuf::from("/Applications/Flowlist.app/Contents/MacOS/flowlist");
        assert_eq!(
            choose_binary(exe, &[installed], None).unwrap(),
            PathBuf::from("/Applications/Flowlist.app/Contents/MacOS/flowlist")
        );
        let error = choose_binary(exe, &[], None).unwrap_err().to_string();
        assert!(
            error.contains("Move Flowlist to the Applications folder"),
            "{error}"
        );
    }

    #[test]
    fn refuses_a_relocated_app() {
        let exe = Path::new(
            "/private/var/folders/xy/AppTranslocation/ABC/d/Flowlist.app/Contents/MacOS/flowlist",
        );
        assert!(choose_binary(exe, &[], None).is_err());
    }

    #[test]
    fn falls_back_to_a_repo_build_from_a_bare_binary() {
        let exe = Path::new("/Users/me/Projects/flowlist/target/release/flowlist");
        let dev = Path::new("/repo/dist/Flowlist.app/Contents/MacOS/flowlist");
        assert_eq!(choose_binary(exe, &[], Some(dev)).unwrap().as_path(), dev);
        assert_eq!(choose_binary(exe, &[], None).unwrap().as_path(), exe);
    }

    #[test]
    fn never_pins_a_repo_dev_build() {
        let exe = Path::new("/repo/dist/Flowlist Dev.app/Contents/MacOS/flowlist");
        let installed = PathBuf::from("/Applications/Flowlist.app/Contents/MacOS/flowlist");
        let chosen = choose_binary(exe, std::slice::from_ref(&installed), None).unwrap();
        assert_eq!(chosen, installed);
    }

    #[test]
    fn reads_the_agent_binary_back_from_the_plist() {
        let binary = Path::new("/Applications/Flowlist & Co.app/Contents/MacOS/flowlist");
        let text = plist_text(
            binary,
            Path::new("/Users/me/Library/Application Support/Flowlist"),
            Path::new("/Users/me/Library/Logs/Flowlist-serve.log"),
            7777,
        );
        assert_eq!(program_from_plist(&text).unwrap(), binary);
    }
}
