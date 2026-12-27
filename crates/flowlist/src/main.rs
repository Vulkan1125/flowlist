#![recursion_limit = "512"]

//! Flowlist binary entry point.
//!
//! The same executable is the GUI, the CLI and the MCP server:
//! `flowlist` opens the app, `flowlist <command>` runs a command, and
//! `flowlist mcp` speaks Model Context Protocol on stdio.

mod app_icon;
mod cli;
mod cli_config;
mod cli_install;
mod uninstall;

#[cfg(feature = "gui")]
mod gui;

mod mcp;
mod presence;
mod render;
mod secrets;
mod serve;
#[cfg(target_os = "windows")]
mod single_instance;
mod startup;
mod sync_agent;
mod sync_https;
mod toast_payload;
#[cfg(target_os = "windows")]
mod win_shortcut;
mod workspace;
mod workspace_config;
mod workspace_handoff;
mod workspace_webhook;

fn main() {
    std::process::exit(cli::run());
}
