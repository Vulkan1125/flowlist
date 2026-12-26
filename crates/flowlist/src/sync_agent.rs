//! Launchd agent for `flowlist sync serve`.
//!
//! Mirrors the mobile server agent so a Mac can keep serving its shared HTTPS
//! sync store after the window closes.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail};

pub const LABEL: &str = "dev.flowlist.sync";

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
        .join("Flowlist-sync.log"))
}

pub fn installed() -> bool {
    plist_path().map(|path| path.exists()).unwrap_or(false)
}

pub fn installed_store() -> Option<PathBuf> {
    let text = std::fs::read_to_string(plist_path().ok()?).ok()?;
    let args = program_arguments(&text);
    let store_index = args.iter().position(|arg| arg == "--store")?;
    args.get(store_index + 1).map(PathBuf::from)
}

pub fn installed_binary() -> Option<PathBuf> {
    let text = std::fs::read_to_string(plist_path().ok()?).ok()?;
    crate::serve::agent::program_from_plist(&text)
}

pub fn healthy() -> bool {
    installed_binary().is_some_and(|binary| binary.is_file())
}

pub fn loaded() -> bool {
    #[cfg(target_os = "macos")]
    {
        let Ok(uid) = crate::serve::agent::uid() else {
            return false;
        };
        return Command::new("/bin/launchctl")
            .args(["print", &format!("gui/{uid}/{LABEL}")])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

pub fn install(store: &Path, port: u16, bind: &str) -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let binary = crate::serve::agent::install_binary()?;
        let plist = plist_path()?;
        let log = log_path()?;
        if let Some(parent) = plist.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        if let Some(parent) = log.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let text = plist_text(&binary, store, port, bind, &log);
        std::fs::write(&plist, text).with_context(|| format!("writing {}", plist.display()))?;

        let uid = crate::serve::agent::uid()?;
        let _ = bootout(uid);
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
                "launchctl could not load the sync server agent. Check {}.",
                log.display()
            );
        }
        let _ = Command::new("/bin/launchctl")
            .args(["enable", &format!("gui/{uid}/{LABEL}")])
            .status();
        Ok(plist)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (store, port, bind);
        bail!(
            "The login-time sync server agent is macOS-only for now. Run `flowlist sync serve` to start it manually."
        )
    }
}

pub fn remove() -> Result<bool> {
    #[cfg(target_os = "macos")]
    {
        let plist = plist_path()?;
        let was_loaded = loaded();
        if let Ok(uid) = crate::serve::agent::uid() {
            let _ = bootout(uid);
        }
        let existed = plist.exists();
        if existed {
            std::fs::remove_file(&plist)
                .with_context(|| format!("removing {}", plist.display()))?;
        }
        Ok(existed || was_loaded)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(false)
    }
}

#[cfg(target_os = "macos")]
fn bootout(uid: u32) -> bool {
    Command::new("/bin/launchctl")
        .args(["bootout", &format!("gui/{uid}/{LABEL}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn program_arguments(text: &str) -> Vec<String> {
    let Some(start) = text.find("<key>ProgramArguments</key>") else {
        return Vec::new();
    };
    let rest = &text[start..];
    let Some(open) = rest.find("<array>") else {
        return Vec::new();
    };
    let rest = &rest[open + "<array>".len()..];
    let Some(close) = rest.find("</array>") else {
        return Vec::new();
    };
    let mut args = Vec::new();
    let mut body = &rest[..close];
    while let Some(start) = body.find("<string>") {
        let after = &body[start + "<string>".len()..];
        let Some(end) = after.find("</string>") else {
            break;
        };
        args.push(xml_unescape(&after[..end]));
        body = &after[end + "</string>".len()..];
    }
    args
}

fn xml_unescape(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn plist_text(binary: &Path, store: &Path, port: u16, bind: &str, log: &Path) -> String {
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
        <string>sync</string>
        <string>serve</string>
        <string>--store</string>
        <string>{store}</string>
        <string>--port</string>
        <string>{port}</string>
        <string>--bind</string>
        <string>{bind}</string>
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
        store = xml(&store.display().to_string()),
        bind = xml(bind),
        log = xml(&log.display().to_string()),
    )
}

pub fn describe() -> String {
    match plist_path() {
        Ok(path) => format!(
            "{} (store {})",
            path.display(),
            installed_store()
                .map(|store| store.display().to_string())
                .unwrap_or_else(|| "unknown".to_string())
        ),
        Err(_) => "LaunchAgent unavailable".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_runs_sync_serve_with_store_and_port() {
        let text = plist_text(
            Path::new("/Applications/Flowlist.app/Contents/MacOS/flowlist"),
            Path::new("/Users/me/Sync Store"),
            7788,
            "0.0.0.0",
            Path::new("/Users/me/Library/Logs/Flowlist-sync.log"),
        );
        assert!(text.contains("<string>dev.flowlist.sync</string>"));
        assert!(text.contains("<string>sync</string>"));
        assert!(text.contains("<string>--store</string>"));
        assert!(text.contains("<string>/Users/me/Sync Store</string>"));
        assert!(text.contains("<string>7788</string>"));
        assert!(text.contains("<string>0.0.0.0</string>"));
        let args = program_arguments(&text);
        assert!(args.contains(&"serve".to_string()));
    }
}
