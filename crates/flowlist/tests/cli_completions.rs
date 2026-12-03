//! Completion scripts come from clap, so they track the real parser, and
//! `--install` writes them where each shell expects to find them.

use std::path::Path;
use std::process::{Command, Output};

fn run(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_flowlist"));
    command.args(args);
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("run the flowlist binary")
}

fn script(shell: &str) -> String {
    let output = run(&["completions", shell], &[]);
    assert!(output.status.success(), "{shell}: {output:?}");
    assert!(output.stderr.is_empty(), "{shell}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn text_at(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|_| panic!("{} was not written", path.display()))
}

#[test]
fn the_zsh_script_covers_commands_and_flags() {
    let text = script("zsh");
    assert!(text.starts_with("#compdef flowlist"), "{text}");
    for needle in [
        "agenda",
        "completions",
        "--hide-overdue",
        "--columns",
        "--format",
        "paste",
    ] {
        assert!(
            text.contains(needle),
            "{needle} missing from the zsh script"
        );
    }
    assert!(
        !text.contains("agendaa"),
        "only real command names are offered"
    );
}

#[test]
fn every_supported_shell_prints_a_script() {
    for (shell, needle) in [
        ("bash", "complete"),
        ("fish", "complete -c flowlist"),
        ("elvish", "flowlist"),
    ] {
        let text = script(shell);
        assert!(!text.trim().is_empty(), "{shell} script is empty");
        assert!(text.contains(needle), "{shell} script lacks {needle}");
        assert!(
            text.contains("agenda"),
            "{shell} script lacks the agenda command"
        );
    }
}

#[test]
fn an_unknown_shell_is_refused() {
    let output = run(&["completions", "nonsense"], &[]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("nonsense"), "{error}");
}

#[test]
fn install_detects_fish_and_writes_the_script() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().to_str().unwrap();
    let output = run(
        &["completions", "--install"],
        &[
            ("XDG_CONFIG_HOME", config),
            ("SHELL", "/opt/homebrew/bin/fish"),
        ],
    );
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("Wrote"),
        "{output:?}"
    );
    let path = dir.path().join("fish/completions/flowlist.fish");
    assert!(text_at(&path).contains("complete -c flowlist"));
}

#[test]
fn bash_install_uses_xdg_data_home() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().to_str().unwrap();
    let output = run(
        &["completions", "bash", "--install"],
        &[("XDG_DATA_HOME", data)],
    );
    assert!(output.status.success(), "{output:?}");
    let path = dir.path().join("bash-completion/completions/flowlist");
    assert!(text_at(&path).contains("complete"));
}

#[test]
fn zsh_install_uses_zfunc_and_mentions_fpath() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().to_str().unwrap();
    let output = run(&["completions", "zsh", "--install"], &[("HOME", home)]);
    assert!(output.status.success(), "{output:?}");
    let path = dir.path().join(".zfunc/_flowlist");
    assert!(text_at(&path).contains("#compdef flowlist"));
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("fpath"),
        "the user is told how to activate zsh: {output:?}"
    );
}

#[test]
fn elvish_install_asks_for_use() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().to_str().unwrap();
    let output = run(
        &["completions", "elvish", "--install"],
        &[("XDG_CONFIG_HOME", config)],
    );
    assert!(output.status.success(), "{output:?}");
    let path = dir.path().join("elvish/lib/flowlist.elv");
    assert!(text_at(&path).contains("flowlist"));
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("use flowlist"),
        "{output:?}"
    );
}

#[cfg(not(windows))]
#[test]
fn powershell_install_is_refused_with_guidance() {
    let output = run(&["completions", "powershell", "--install"], &[]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("$PROFILE"), "{error}");
}

#[cfg(windows)]
#[test]
fn powershell_install_writes_a_dot_sourced_snippet() {
    let dir = tempfile::tempdir().unwrap();
    let profile_root = dir.path().join("profile");
    let local = dir.path().join("local");
    let output = run(
        &["completions", "powershell", "--install"],
        &[
            ("USERPROFILE", profile_root.to_str().unwrap()),
            ("LOCALAPPDATA", local.to_str().unwrap()),
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let script = local.join("Flowlist/completions/flowlist.ps1");
    assert!(text_at(&script).to_lowercase().contains("flowlist"));
    let profile = profile_root
        .join("Documents/PowerShell/Microsoft.PowerShell_profile.ps1");
    assert!(text_at(&profile).contains("$env:LOCALAPPDATA"));
    assert!(text_at(&profile).contains("flowlist.ps1"));
}

#[test]
fn install_overwrites_a_stale_script() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().to_str().unwrap();
    let path = dir.path().join("fish/completions/flowlist.fish");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "stale").unwrap();
    let output = run(
        &["completions", "fish", "--install"],
        &[("XDG_CONFIG_HOME", config)],
    );
    assert!(output.status.success(), "{output:?}");
    assert!(text_at(&path).contains("complete -c flowlist"));
}

#[test]
fn an_unknown_login_shell_asks_for_one() {
    let dir = tempfile::tempdir().unwrap();
    let output = run(
        &["completions", "--install"],
        &[
            ("XDG_CONFIG_HOME", dir.path().to_str().unwrap()),
            ("SHELL", "/bin/tcsh"),
        ],
    );
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("could not tell your shell"), "{error}");
}

#[test]
fn install_needs_a_shell_or_the_flag() {
    let output = run(&["completions"], &[]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--install"),
        "{output:?}"
    );
}
