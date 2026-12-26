//! CLI coverage for the file-backed multi-replica sync commands.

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
        .args(args)
        .output()
        .expect("run flowlist")
}

fn ok(root: &Path, args: &[&str]) -> Output {
    let output = run(root, args);
    assert!(output.status.success(), "{args:?}\n{output:?}");
    output
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut full = vec!["--json"];
    full.extend(args.iter().copied().filter(|arg| *arg != "--json"));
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

fn task_ids(root: &Path, args: &[&str]) -> Vec<String> {
    let mut full = args.to_vec();
    full.push("--json");
    let value = json(root, &full);
    value["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().cloned().unwrap_or_default())
        .filter_map(|task| task["id"].as_str().map(ToString::to_string))
        .collect()
}

#[test]
fn sync_cli_enables_pushes_pulls_and_reports_status() {
    let (_dir_a, a) = library();
    let (_dir_b, b) = library();
    let (_dir_store, store) = library();
    let store_str = store.to_str().unwrap();

    let created = json(&a, &["add", "Plan launch", "--json"]);
    let id = created["id"].as_str().unwrap().to_string();

    let init_a = json(&a, &["sync", "init"]);
    assert_eq!(init_a["already_enabled"], false);
    assert_eq!(init_a["local_ops"], 1);
    let again = json(&a, &["sync", "init"]);
    assert_eq!(again["already_enabled"], true);

    let push = json(&a, &["sync", "push", "--store", store_str]);
    assert_eq!(push["accepted"], 1);
    assert_eq!(push["duplicates"], 0);
    assert_eq!(push["latest_order"], 1);

    let init_b = json(&b, &["sync", "init"]);
    assert_eq!(init_b["local_ops"], 0);
    let pull = json(&b, &["sync", "pull", "--store", store_str]);
    assert_eq!(pull["applied"], 1);
    assert_eq!(pull["conflicts"].as_array().unwrap().len(), 0);
    assert_eq!(task_ids(&b, &["list"]), vec![id.clone()]);

    ok(&b, &["done", &id, "-q"]);
    let push_b = json(&b, &["sync", "push", "--store", store_str]);
    assert!(push_b["accepted"].as_u64().unwrap() >= 1);
    let run_a = json(&a, &["sync", "run", "--store", store_str]);
    assert!(run_a["pull"]["applied"].as_u64().unwrap() >= 1);
    assert!(run_a["push"]["accepted"].as_u64().unwrap() == 0);
    let shown = json(&a, &["show", &id]);
    assert_eq!(shown["completed"], true);

    let status = json(&a, &["sync", "status", "--store", store_str]);
    assert_eq!(status["enabled"], true);
    assert!(status["local_ops"].as_u64().unwrap() >= 1);
    assert_eq!(status["store"]["latest_order"].as_u64().unwrap(), 2);

    let compact = json(&a, &["sync", "compact"]);
    assert_eq!(compact["removed"], 1);
    assert_eq!(compact["kept"], 0);
    assert_eq!(compact["pruned_through"], 1);
    assert_eq!(json(&a, &["sync", "status"])["local_ops"], 0);

    let text = ok(&a, &["sync", "status"]);
    assert!(
        String::from_utf8_lossy(&text.stdout).contains("Sync replica"),
        "{}",
        String::from_utf8_lossy(&text.stdout)
    );

    // TLS is required for the network transport.
    let bad = run(
        &a,
        &[
            "sync",
            "push",
            "--url",
            "http://127.0.0.1:1",
            "--token",
            "x",
        ],
    );
    assert!(!bad.status.success());
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("https://"),
        "{bad:?}"
    );
}

#[test]
fn sync_cli_compacts_store_and_rotates_token() {
    let (_dir_a, a) = library();
    let (_dir_b, b) = library();
    let (_dir_c, c) = library();
    let (_dir_store, store) = library();
    let store_str = store.to_str().unwrap();

    let first = json(&a, &["add", "Compact one", "--json"])["id"]
        .as_str()
        .unwrap()
        .to_string();
    json(&a, &["sync", "init"]);
    json(&a, &["sync", "push", "--store", store_str]);
    json(&a, &["sync", "pull", "--store", store_str]);

    json(&b, &["sync", "init"]);
    json(&b, &["sync", "pull", "--store", store_str]);

    let compacted = json(&a, &["sync", "compact-store", "--store", store_str]);
    assert_eq!(compacted["snapshot_order"], 1);
    assert_eq!(compacted["replicas"], 2);

    json(&c, &["sync", "init"]);
    let pull = json(&c, &["sync", "pull", "--store", store_str]);
    assert_eq!(pull["applied"], 1);
    assert_eq!(task_ids(&c, &["list"]), vec![first]);

    let second = json(&a, &["add", "Compact two", "--json"])["id"]
        .as_str()
        .unwrap()
        .to_string();
    json(&a, &["sync", "push", "--store", store_str]);
    let pull = json(&c, &["sync", "pull", "--store", store_str]);
    assert_eq!(pull["applied"], 1);
    assert!(task_ids(&c, &["list"]).contains(&second));

    let rotated = json(&a, &["sync", "rotate-token", "--store", store_str]);
    let token = rotated["token"].as_str().unwrap();
    assert!(token.len() > 16);
    let on_disk = std::fs::read_to_string(store.join("http-token")).unwrap();
    assert_eq!(on_disk.trim(), token);

    let phone = json(
        &a,
        &[
            "sync", "token", "add", "--store", store_str, "--name", "Phone",
        ],
    );
    assert_eq!(phone["name"], "Phone");
    assert!(phone["token"].as_str().unwrap().len() > 16);
    let listed = json(&a, &["sync", "token", "list", "--store", store_str]);
    let tokens = listed["tokens"].as_array().unwrap();
    assert_eq!(tokens.len(), 2);
    assert!(tokens.iter().all(|entry| entry.get("token").is_none()));
    let revoked = json(
        &a,
        &["sync", "token", "revoke", "--store", store_str, "Phone"],
    );
    assert_eq!(revoked["name"], "Phone");
    assert_eq!(
        json(&a, &["sync", "token", "list", "--store", store_str])["tokens"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // No auto-generated cert exists here, so rotate-cert reports nothing removed.
    let cert = json(&a, &["sync", "rotate-cert", "--store", store_str]);
    assert_eq!(cert["removed"], false);
    let status = json(&a, &["sync", "serve", "--store", store_str, "--status"]);
    assert!(status.get("installed").is_some());
}
