//! Local CLI preferences stored beside the library: command aliases, named
//! filter contexts and the active context. These are per-device conveniences,
//! so they live in `cli.json` rather than `data.json` (which syncs and exports
//! across the Mac, phone and backups).

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::CommandFactory;
use serde::{Deserialize, Serialize};

use flowlist_core::paths::DataPaths;
use flowlist_core::persist;

pub const CONFIG_FILE: &str = "cli.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliConfig {
    /// Command prefix aliases, stored as argv tokens. Expansion happens before
    /// clap parses the command line.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub aliases: BTreeMap<String, Vec<String>>,
    /// Named filter expressions (`+work`, `project:Home and due:today`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contexts: BTreeMap<String, String>,
    /// Active context name; applied to task list/agenda/summary/report queries
    /// and filter-driven bulk commands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_context: Option<String>,
}

impl CliConfig {
    pub fn context_key(&self, name: &str) -> Option<String> {
        self.contexts
            .keys()
            .find(|key| key.eq_ignore_ascii_case(name.trim()))
            .cloned()
    }

    pub fn active_entry(&self) -> Option<(String, String)> {
        let active = self.active_context.as_deref()?;
        let key = self.context_key(active)?;
        self.contexts
            .get(&key)
            .map(|expression| (key.clone(), expression.clone()))
    }
}

pub fn path(paths: &DataPaths) -> PathBuf {
    paths.root.join(CONFIG_FILE)
}

pub fn load(paths: &DataPaths) -> CliConfig {
    std::fs::read(path(paths))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(paths: &DataPaths, config: &CliConfig) -> Result<()> {
    paths.ensure()?;
    persist::atomic::write_json(&path(paths), config)
        .with_context(|| format!("writing {}", path(paths).display()))
}

pub fn validate_name(name: &str, kind: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        bail!("{kind} name cannot be empty");
    }
    if name.starts_with('-') {
        bail!("{kind} name cannot start with a dash");
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
    {
        bail!("{kind} name may only use letters, numbers, `_`, `-` and `.`");
    }
    Ok(name.to_string())
}

pub fn builtin_command(name: &str) -> bool {
    crate::cli::Cli::command().get_subcommands().any(|command| {
        command.get_name() == name || command.get_all_aliases().any(|alias| alias == name)
    })
}

fn data_paths_from_args(args: &[OsString]) -> Option<DataPaths> {
    let mut explicit: Option<PathBuf> = None;
    let mut index = 1usize;
    while index < args.len() {
        let text = args[index].to_string_lossy();
        if text == "--" {
            break;
        }
        if text == "--data-dir" {
            if let Some(value) = args.get(index + 1) {
                explicit = Some(PathBuf::from(value));
                index += 2;
                continue;
            }
        } else if let Some(value) = text.strip_prefix("--data-dir=") {
            explicit = Some(PathBuf::from(value));
            index += 1;
            continue;
        } else if text == "--color" {
            index += 2;
            continue;
        }
        index += 1;
    }
    DataPaths::discover(explicit).ok()
}

fn option_takes_value(arg: &str) -> bool {
    matches!(
        arg,
        "--data-dir" | "--color" | "--open-task" | "--open-email" | "--toast-payload"
    )
}

/// Expand a user alias in the first command position before clap parses the
/// arguments. Global options before the command are preserved. Unknown or
/// cyclic aliases are left alone so clap still reports a useful error.
pub fn expand_args(args: Vec<OsString>) -> Vec<OsString> {
    let Some(paths) = data_paths_from_args(&args) else {
        return args;
    };
    let config = load(&paths);
    if config.aliases.is_empty() {
        return args;
    }

    let mut prefix: Vec<OsString> = Vec::new();
    let mut index = 0usize;
    if let Some(program) = args.first() {
        prefix.push(program.clone());
        index = 1;
    }
    while index < args.len() {
        let text = args[index].to_string_lossy().to_string();
        if text == "--" {
            prefix.push(args[index].clone());
            index += 1;
            break;
        }
        if option_takes_value(&text) {
            prefix.push(args[index].clone());
            index += 1;
            if index < args.len() {
                prefix.push(args[index].clone());
                index += 1;
            }
            continue;
        }
        if text.starts_with('-') {
            prefix.push(args[index].clone());
            index += 1;
            continue;
        }
        break;
    }
    let Some(command_arg) = args.get(index) else {
        return args;
    };
    let mut current = command_arg.to_string_lossy().to_string();
    if builtin_command(&current) {
        return args;
    }
    let mut rest: Vec<OsString> = args[index + 1..].to_vec();
    let mut seen: HashSet<String> = HashSet::new();
    let mut expanded = false;
    while !builtin_command(&current) {
        let Some(template) = config.aliases.get(&current) else {
            break;
        };
        if template.is_empty() || !seen.insert(current.clone()) {
            break;
        }
        let mut next = template[0].clone();
        let mut combined: Vec<OsString> = template[1..].iter().map(OsString::from).collect();
        combined.extend(rest);
        rest = combined;
        current = std::mem::take(&mut next);
        expanded = true;
    }
    if !expanded {
        return args;
    }
    prefix.push(OsString::from(current));
    prefix.extend(rest);
    prefix
}

/// Split one quoted command template into argv tokens. Supports single and
/// double quotes and backslash escapes outside single quotes.
pub fn split_command(input: &str) -> Result<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaping = false;
    let mut started = false;
    for ch in input.chars() {
        if escaping {
            current.push(ch);
            escaping = false;
            started = true;
            continue;
        }
        if let Some(active) = quote {
            if ch == active {
                quote = None;
            } else if ch == '\\' && active == '"' {
                escaping = true;
            } else {
                current.push(ch);
            }
            started = true;
            continue;
        }
        match ch {
            '\\' => {
                escaping = true;
                started = true;
            }
            '\'' | '"' => {
                quote = Some(ch);
                started = true;
            }
            ch if ch.is_whitespace() => {
                if started {
                    tokens.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            ch => {
                current.push(ch);
                started = true;
            }
        }
    }
    if escaping {
        bail!("command template ends with an escape");
    }
    if quote.is_some() {
        bail!("unterminated quote in command template");
    }
    if started {
        tokens.push(current);
    }
    if tokens.is_empty() {
        bail!("an alias needs a command");
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_and_finds_contexts_case_insensitively() {
        let dir = tempfile::tempdir().unwrap();
        let paths = DataPaths::new(dir.path().join("library"));
        let mut config = CliConfig::default();
        config.aliases.insert(
            "w".to_string(),
            vec!["list".to_string(), "+work".to_string()],
        );
        config
            .contexts
            .insert("Work".to_string(), "project:Work".to_string());
        config.active_context = Some("work".to_string());
        save(&paths, &config).unwrap();
        let loaded = load(&paths);
        assert_eq!(loaded, config);
        assert_eq!(loaded.context_key("work"), Some("Work".to_string()));
        assert_eq!(
            loaded.active_entry(),
            Some(("Work".to_string(), "project:Work".to_string()))
        );
    }

    #[test]
    fn command_templates_split_quotes_and_escapes() {
        assert_eq!(
            split_command("report run \"Sprint flow\"").unwrap(),
            vec!["report", "run", "Sprint flow"]
        );
        assert_eq!(
            split_command("list --filter 'project:Home and +today'").unwrap(),
            vec!["list", "--filter", "project:Home and +today"]
        );
        assert!(split_command("list 'unterminated").is_err());
        assert!(split_command("   ").is_err());
    }
}
