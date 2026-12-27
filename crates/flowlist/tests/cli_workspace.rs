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
            "Directory Hub",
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

#[test]
fn workspace_actor_flags_assignee_claim_filter_and_external_ref_round_trip() {
    let (_dir, root) = library();
    ok(&root, &["project", "add", "Approvals", "-q"]);
    json(&root, &["workspace", "init", "--name", "Accounts Team"]);
    json(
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
    json(
        &root,
        &["workspace", "member", "add", "7", "--name", "Submitter"],
    );
    let me = json(&root, &["workspace", "me", "42"]);
    assert_eq!(me["actor"]["id"], "42");
    assert_eq!(me["actor"]["provider"], "external");
    assert_eq!(me["actor"]["name"], "Reviewer");

    let linked = json(
        &root,
        &[
            "add",
            "Review purchase bill",
            "--project",
            "Approvals",
            "--assignee",
            "7",
            "--external-ref",
            "acme:ws-1:approval:123",
            "--external-ref-url",
            "https://example.test/review/123",
            "--external-ref-summary",
            "Review bill",
        ],
    );
    assert_eq!(linked["assignee"]["id"], "7");
    assert_eq!(linked["assignee"]["provider"], "external");
    assert_eq!(linked["assignee"]["name"], "Submitter");
    assert_eq!(linked["created_by"]["id"], "42");
    assert_eq!(linked["updated_by"]["id"], "42");
    assert_eq!(linked["external_ref"]["provider"], "acme");
    assert_eq!(linked["external_ref"]["workspace_id"], "ws-1");
    assert_eq!(linked["external_ref"]["entity_type"], "approval");
    assert_eq!(linked["external_ref"]["entity_id"], "123");
    assert_eq!(
        linked["external_ref"]["url"],
        "https://example.test/review/123"
    );
    assert_eq!(linked["external_ref"]["summary"], "Review bill");

    let unassigned = json(&root, &["add", "Open approval", "--project", "Approvals"]);
    assert!(unassigned.get("assignee").is_none());
    let unassigned_id = unassigned["id"].as_str().unwrap().to_string();

    let mine = json(
        &root,
        &[
            "add",
            "My approval task",
            "--project",
            "Approvals",
            "--assignee",
            "me",
        ],
    );
    assert_eq!(mine["assignee"]["id"], "42");
    assert_eq!(mine["assignee"]["name"], "Reviewer");

    let unassigned_count = json(
        &root,
        &[
            "list",
            "--project",
            "Approvals",
            "--assignee",
            "unassigned",
            "--count",
        ],
    );
    assert_eq!(unassigned_count["count"], 1);
    let mine_count = json(
        &root,
        &[
            "list",
            "--project",
            "Approvals",
            "--assignee",
            "me",
            "--count",
        ],
    );
    assert_eq!(mine_count["count"], 1);
    let actor_count = json(
        &root,
        &[
            "list",
            "--project",
            "Approvals",
            "--assignee",
            "7",
            "--count",
        ],
    );
    assert_eq!(actor_count["count"], 1);

    let claimed = json(&root, &["claim", &unassigned_id]);
    assert_eq!(claimed["claimed"][0], unassigned_id);
    assert_eq!(claimed["tasks"][0]["assignee"]["id"], "42");
    assert_eq!(claimed["tasks"][0]["updated_by"]["id"], "42");

    let edited = json(
        &root,
        &[
            "edit",
            &unassigned_id,
            "--assignee",
            "none",
            "--external-ref",
            "none",
        ],
    );
    assert!(edited.get("assignee").is_none());
    assert!(edited.get("external_ref").is_none());
    assert_eq!(edited["updated_by"]["id"], "42");

    let by_seven = json(
        &root,
        &[
            "--actor",
            "7",
            "add",
            "Created by seven",
            "--project",
            "Approvals",
        ],
    );
    assert_eq!(by_seven["created_by"]["id"], "7");
    assert_eq!(by_seven["updated_by"]["id"], "7");

    let linked_id = linked["id"].as_str().unwrap();
    let failed = run(&root, &["--json", "claim", linked_id, "--actor", "42"]);
    assert!(
        !failed.status.success(),
        "claimed by another actor should fail"
    );
}

#[test]
fn workspace_signed_handoff_links_actor_and_rotates_key() {
    let (_dir, root) = library();
    json(&root, &["workspace", "init", "--name", "Accounts Team"]);
    json(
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
    let key = json(&root, &["workspace", "handoff-key", "--rotate"]);
    let secret = key["secret"].as_str().unwrap();
    assert!(secret.starts_with("flwhsec_"));
    assert_eq!(key["algorithm"], "HMAC-SHA256");
    assert_eq!(key["token_prefix"], "flwh_");

    let issued = json(&root, &["workspace", "handoff-token", "42", "--ttl", "5m"]);
    let token = issued["token"].as_str().unwrap();
    let url = issued["url"].as_str().unwrap();
    assert!(token.starts_with("flwh_"));
    assert_eq!(url, format!("flowlist://link?token={token}"));
    assert_eq!(issued["actor"]["id"], "42");

    let cleared = json(&root, &["workspace", "me", "--clear"]);
    assert!(cleared["actor"].is_null());
    let linked = json(&root, &["workspace", "link", url]);
    assert_eq!(linked["actor"]["id"], "42");
    assert_eq!(linked["actor"]["name"], "Reviewer");
    assert!(linked["expires_at"].is_string());
    let me = json(&root, &["workspace", "me"]);
    assert_eq!(me["actor"]["id"], "42");
    assert!(me["linked_until"].is_string());

    let mut tampered = token.to_string();
    let last = tampered.pop().unwrap();
    tampered.push(if last == 'a' { 'b' } else { 'a' });
    let failed = run(&root, &["--json", "workspace", "link", &tampered]);
    assert!(!failed.status.success(), "tampered handoff token must fail");

    let rotated = json(&root, &["workspace", "handoff-key", "--rotate"]);
    assert_ne!(rotated["secret"].as_str().unwrap(), secret);
    let failed = run(&root, &["--json", "workspace", "link", token]);
    assert!(!failed.status.success(), "old key must invalidate tokens");

    let fresh = json(&root, &["workspace", "handoff-token", "42", "--ttl", "5m"]);
    let relinked = json(
        &root,
        &["workspace", "link", fresh["token"].as_str().unwrap()],
    );
    assert_eq!(relinked["actor"]["id"], "42");

    json(&root, &["workspace", "member", "remove", "42"]);
    let failed = run(
        &root,
        &[
            "--json",
            "workspace",
            "link",
            fresh["token"].as_str().unwrap(),
        ],
    );
    assert!(!failed.status.success(), "removed members cannot be linked");
}
