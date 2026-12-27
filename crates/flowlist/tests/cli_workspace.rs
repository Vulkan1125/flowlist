//! CLI coverage for the opt-in persistent Flowlist Workspace config.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn library() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    std::fs::create_dir_all(&root).unwrap();
    (dir, root)
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(root)
        .env("COLUMNS", "120")
        .env_remove("NO_COLOR")
        .env_remove("FLOWLIST_HOME")
        .env_remove("FLOWLIST_WORKSPACE_TOKEN")
        .args(args)
        .output()
        .expect("run flowlist")
}

fn ok(root: &Path, args: &[&str]) -> Output {
    let output = run(root, args);
    assert!(
        output.status.success(),
        "{args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut full = vec!["--json"];
    full.extend_from_slice(args);
    let output = run(root, &full);
    assert!(
        output.status.success(),
        "{args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "invalid JSON for {args:?}: {error}\n{}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

#[test]
fn personal_library_gets_no_workspace_config() {
    let (_dir, root) = library();
    ok(&root, &["add", "Personal task", "-q"]);
    ok(&root, &["list"]);
    assert!(!root.join("workspace.json").exists());
    assert!(!root.join("workspace-deliveries.json").exists());
}

#[test]
fn workspace_cli_manages_members_tokens_webhooks_and_redacts_secrets() {
    let (_dir, root) = library();
    ok(&root, &["project", "add", "Approvals", "-q"]);

    let init = json(&root, &["workspace", "init", "--name", "Accounts Team"]);
    assert_eq!(init["workspace"]["name"], "Accounts Team");
    assert!(root.join("workspace.json").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(root.join("workspace.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    let member = json(
        &root,
        &[
            "workspace",
            "member",
            "add",
            "42",
            "--name",
            "Reviewer",
            "--role",
            "admin",
        ],
    );
    assert_eq!(member["actor"]["id"], "42");
    assert_eq!(member["role"], "admin");
    assert_eq!(member["status"], "active");
    let members = json(&root, &["workspace", "member", "list"]);
    assert_eq!(members["members"].as_array().unwrap().len(), 1);

    let token = json(
        &root,
        &[
            "workspace",
            "token",
            "create",
            "--name",
            "InsightBooks Hub",
            "--project",
            "Approvals",
            "--scope",
            "tasks.read",
            "--scope",
            "tasks.create",
        ],
    );
    let raw = token["token"].as_str().unwrap();
    let token_id = token["token_id"].as_str().unwrap();
    assert!(raw.starts_with("flws_"));
    assert_eq!(token["scopes"].as_array().unwrap().len(), 2);
    let config_text = std::fs::read_to_string(root.join("workspace.json")).unwrap();
    assert!(!config_text.contains(raw), "raw token leaked into config");
    assert!(config_text.contains("token_hash"));
    let tokens = json(&root, &["workspace", "token", "list"]);
    let listed = &tokens["tokens"][0];
    assert_eq!(listed["id"], token_id);
    assert!(listed.get("token").is_none());
    assert!(listed.get("token_hash").is_none());
    assert!(listed["hint"].as_str().unwrap().starts_with("flws_"));

    let webhook = json(
        &root,
        &[
            "workspace",
            "webhook",
            "add",
            "https://example.test/hook",
            "--event",
            "task.created",
            "--event",
            "webhook.ping",
        ],
    );
    let secret = webhook["secret"].as_str().unwrap();
    assert!(secret.starts_with("whsec_"));
    let webhook_id = webhook["webhook"]["id"].as_str().unwrap();
    let listed = json(&root, &["workspace", "webhook", "list"]);
    assert_eq!(listed["webhooks"][0]["id"], webhook_id);
    assert!(listed["webhooks"][0].get("secret").is_none());
    let listed_text = serde_json::to_string(&listed).unwrap();
    assert!(!listed_text.contains(secret));

    let shown = json(&root, &["workspace", "show"]);
    assert_eq!(shown["members"].as_array().unwrap().len(), 1);
    assert_eq!(shown["tokens"].as_array().unwrap().len(), 1);
    assert_eq!(shown["webhooks"].as_array().unwrap().len(), 1);

    let deliveries = json(&root, &["workspace", "deliveries"]);
    assert_eq!(deliveries["deliveries"].as_array().unwrap().len(), 0);

    let revoked = json(&root, &["workspace", "token", "revoke", token_id]);
    assert!(revoked["revoked_at"].is_string());
    let removed = json(&root, &["workspace", "webhook", "remove", webhook_id]);
    assert_eq!(removed["id"], webhook_id);
    let removed_member = json(&root, &["workspace", "member", "remove", "42"]);
    assert_eq!(removed_member["status"], "removed");
}
