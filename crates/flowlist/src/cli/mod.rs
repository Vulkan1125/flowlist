//! Command-line interface. Every mutation goes through the same `Store` and
//! `Command` engine as the GUI, so the CLI is fully scriptable and undoable.

use std::collections::BTreeSet;
use std::io::{IsTerminal, Read};
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow, bail};
use chrono::{Datelike, Duration, Months, NaiveDate, Utc};
use clap::{Args, CommandFactory, Parser, Subcommand};
use serde_json::json;

use flowlist_core::archive::ArchiveDb;
use flowlist_core::command::{
    BoardColumnPatch, BoardPatch, Command as CoreCommand, ContainerPlacement, NewBoard, NewProject,
    ProjectPatch, SettingsPatch, TagPatch, TaskPatch, TaskPlacement,
};
use flowlist_core::db::{ContainerPosition, Db, Position};
use flowlist_core::ids::{
    BoardId, ChecklistId, ColumnId, ContainerId, FolderId, PerspectiveId, ProjectId, TagId, TaskId,
};
use flowlist_core::model::{
    Actor, BoardCardField, BoardColumn, BoardSwimlane, BuiltinPerspective, CardPosition,
    ColumnPosition, Condition, DefaultNotification, DueWindow, ExternalRef, FilterNode, GroupBy,
    IconSpec, Perspective, Priority, ProjectKind, ProjectStatus, RepeatRule, SortBy, TagStatus,
    Task, TaskAlert, TaskStatus, UdaDef, UdaType, WipPolicy,
};
use flowlist_core::parse::{
    parse_duration, parse_quick, parse_repeat, parse_stamp, with_default_time,
};
use flowlist_core::paths::DataPaths;
use flowlist_core::persist;
use flowlist_core::query::{self, Availability, Group, availability};
use flowlist_core::store::Store;
use flowlist_core::time::{Stamp, local_date, now};
use flowlist_core::{export, search, stats, taskpaper};

use crate::render;

mod calendar;
mod chart;

#[derive(Parser, Debug, Clone)]
#[command(
    name = "flowlist",
    version,
    about = "A fast, local-first task manager",
    long_about = "Flowlist keeps your tasks in one JSON library shared by the GUI, CLI and MCP server. \
Add tasks with quick-entry syntax, work in perspectives, and undo anything."
)]
pub struct Cli {
    /// Library directory (defaults to the platform data directory).
    #[arg(long, global = true, env = "FLOWLIST_HOME", value_name = "DIR")]
    pub data_dir: Option<PathBuf>,

    /// Emit machine-readable JSON.
    #[arg(long, global = true)]
    pub json: bool,

    /// Suppress success output; errors still reach stderr.
    #[arg(long, short = 'q', global = true)]
    pub quiet: bool,

    /// Colour: auto, always or never. NO_COLOR is honoured in auto.
    #[arg(long, global = true, value_name = "WHEN")]
    pub color: Option<String>,

    /// Workspace actor for this command (actor id or provider:id; defaults to `workspace me`).
    #[arg(long, global = true, env = "FLOWLIST_ACTOR", value_name = "ACTOR")]
    pub actor: Option<String>,

    /// Open the GUI and reveal this task (used by Windows toast activation).
    #[arg(long, global = true, hide = true, value_name = "ID")]
    pub open_task: Option<String>,

    /// Open the GUI and start importing this email (used by Open With).
    #[arg(
        long,
        global = true,
        hide = true,
        value_name = "PATH",
        action = clap::ArgAction::Append
    )]
    pub open_email: Vec<PathBuf>,

    /// Internal launch payload from a Windows toast click.
    #[arg(long, global = true, hide = true, value_name = "HEX")]
    pub toast_payload: Option<String>,

    #[command(subcommand)]
    pub command: Option<CliCommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum CliCommand {
    /// Add a task using quick-entry syntax.
    #[command(alias = "capture", alias = "a")]
    Add(AddArgs),
    /// Create a tree of tasks from an indented outline.
    Paste(PasteArgs),
    /// Show overdue, due-today and planned-today work.
    Agenda(AgendaArgs),
    /// Show a terminal calendar of due and planned work.
    #[command(alias = "cal")]
    Calendar(CalendarArgs),
    /// Show the change history, newest first.
    Log(LogArgs),
    /// Print a shell completion script, or install it for this shell.
    #[command(after_help = "Examples:
  flowlist completions fish            print the script to stdout
  flowlist completions --install       detect $SHELL and write it
  flowlist completions zsh --install   write the zsh script

fish and bash load the installed file in a new shell; zsh needs ~/.zfunc on
$fpath, elvish needs `use flowlist` in rc.elv, and PowerShell has no
per-command file (add the printed script to $PROFILE).")]
    Completions(CompletionsArgs),
    /// List tasks from a perspective, project, tag or saved filter.
    #[command(alias = "ls")]
    List(ListArgs),
    /// Short actionable list of the most urgent tasks available now.
    Next(UrgencyReportArgs),
    /// Available open tasks, started tasks first, then urgency.
    Ready(UrgencyReportArgs),
    /// Show everything about one task.
    #[command(alias = "info")]
    Show(ShowArgs),
    /// Mark tasks complete (or incomplete with --undo).
    #[command(alias = "complete")]
    Done(DoneArgs),
    /// Edit task fields; one or many ids, or a filter.
    Edit(EditArgs),
    /// Add a timestamped annotation to a task (or every filtered task).
    Annotate(AnnotateArgs),
    /// Remove an annotation by exact text or substring.
    Denotate(DenotateArgs),
    /// Mark tasks as active (started now).
    Start(BulkArgs),
    /// Clear the active marker from tasks.
    Stop(BulkArgs),
    /// Claim unassigned shared-workspace tasks as the current actor.
    Claim(BulkArgs),
    /// Clone a task with a fresh id.
    #[command(alias = "dup")]
    Duplicate(DuplicateArgs),
    /// Append words to a task title.
    Append(TitleAffixArgs),
    /// Prepend words to a task title.
    Prepend(TitleAffixArgs),
    /// Review this week's started and completed work.
    Timesheet(TimesheetArgs),
    /// Move tasks to Trash (or permanently delete them with `trash`).
    #[command(alias = "rm", alias = "delete")]
    Remove(RemoveArgs),
    /// Inspect Trash, restore tasks, delete them forever, or empty it.
    Trash(TrashArgs),
    /// Inspect, compact, restore or search the compacted archive.
    Archive(ArchiveArgs),
    /// Move tasks between the inbox, projects and parents.
    #[command(alias = "move")]
    Mv(MvArgs),
    /// Turn a task and its subtasks into a project.
    Convert(ConvertArgs),
    /// Manage checklist items inside a task.
    #[command(alias = "check")]
    Checklist(ChecklistArgs),
    /// Undo the last change.
    Undo(UndoArgs),
    /// Redo an undone change.
    Redo(UndoArgs),
    /// Unlock locked folders and projects for this terminal session.
    Unlock(UnlockArgs),
    /// Lock the terminal session, or reset a forgotten lock.
    Lock(LockArgs),
    /// Manage tags (contexts).
    Tag(TagArgs),
    /// List tags.
    Tags,
    /// Manage projects.
    #[command(alias = "proj")]
    Project(ProjectArgs),
    /// Manage folders.
    Folder(FolderArgs),
    /// Manage custom perspectives.
    Perspective(PerspectiveArgs),
    /// Manage kanban boards, columns and cards.
    #[command(alias = "boards", alias = "kanban")]
    Board(BoardArgs),
    /// Define and inspect user-defined task attributes (UDAs).
    Uda(UdaArgs),
    /// Review projects that are due.
    Review(ReviewArgs),
    /// Search tasks, projects, folders, tags and perspectives.
    Search(SearchArgs),
    /// Print library counters, with bars for due work and projects.
    Stats(StatsArgs),
    /// Count open and recently completed tasks by project, folder or tag.
    Summary(SummaryArgs),
    /// Added, completed and remaining tasks per day, week, month or year.
    History(PeriodReportArgs),
    /// Remaining open tasks at the end of each day, week, month or year.
    Burndown(PeriodReportArgs),
    /// Save and run named reports.
    Report(ReportArgs),
    /// Inspect the event ledger or compact old events into daily rollups.
    Ledger(LedgerArgs),
    /// Manage local CLI command aliases.
    Alias(AliasArgs),
    /// Define named filter contexts and choose the active context.
    Context(ContextArgs),
    /// Sync this library with other replicas through a file-backed store.
    Sync(SyncArgs),
    /// Read or change library-wide settings.
    Settings(SettingsArgs),
    /// Export the library as JSON or TaskPaper.
    Export(ExportArgs),
    /// Import a JSON or TaskPaper library.
    Import(ImportArgs),
    /// Diagnose (and optionally repair) the library.
    Doctor(DoctorArgs),
    /// Print the library location.
    Where,
    /// Put the flowlist executable on PATH.
    InstallCli,
    /// Remove the flowlist command from PATH.
    UninstallCli,
    /// Remove the app and its command, keeping or deleting the library.
    Uninstall(UninstallArgs),
    /// Serve the library to the Android app over the local network.
    Serve(ServeArgs),
    /// Serve shared tasks to an authorized integration client (Flowlist Workspace).
    Workspace(WorkspaceArgs),
    /// Run the MCP server on stdio.
    Mcp,
    /// Open the graphical application.
    Gui,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ServeArgs {
    /// Port to listen on (default 7777).
    #[arg(long)]
    pub port: Option<u16>,
    /// Interface to bind (default 0.0.0.0, so phones on the LAN can reach it).
    #[arg(long)]
    pub bind: Option<String>,
    /// Install and start the login-time background server.
    #[arg(long)]
    pub install_agent: bool,
    /// Stop and remove the login-time background server.
    #[arg(long)]
    pub uninstall_agent: bool,
    /// Print whether the server is running and the current pairing code.
    #[arg(long)]
    pub status: bool,
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceArgs {
    #[command(subcommand)]
    pub command: WorkspaceCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum WorkspaceCommand {
    /// Create a persistent workspace config beside the library.
    Init(WorkspaceInitArgs),
    /// Serve allow-listed shared projects over the scoped integration API.
    Serve(WorkspaceServeArgs),
    /// Manage workspace members mapped from external directory actors.
    Member(WorkspaceMemberArgs),
    /// Select the local workspace actor used for "me" and actor-attributed edits.
    Me(WorkspaceMeArgs),
    /// Show or rotate the shared HMAC key for signed identity handoff tokens.
    HandoffKey(WorkspaceHandoffKeyArgs),
    /// Issue a short-lived signed identity handoff token for an active member.
    HandoffToken(WorkspaceHandoffTokenArgs),
    /// Link this device from a signed handoff token or flowlist://link URL.
    Link(WorkspaceLinkArgs),
    /// Manage scoped service tokens (stored hashed).
    Token(WorkspaceTokenArgs),
    /// Manage signed outbound webhooks.
    Webhook(WorkspaceWebhookArgs),
    /// Show recent webhook deliveries and retry diagnostics.
    Deliveries(WorkspaceDeliveriesArgs),
    /// Show the public workspace configuration (no secrets).
    Show,
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceInitArgs {
    /// Workspace display name.
    #[arg(long, value_name = "NAME", default_value = "Flowlist Workspace")]
    pub name: String,
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceServeArgs {
    /// Port to listen on (default 3031).
    #[arg(long)]
    pub port: Option<u16>,
    /// Interface to bind (default 0.0.0.0; keep it on LAN/Tailscale).
    #[arg(long)]
    pub bind: Option<String>,
    /// Scoped service token for the integration client (or FLOWLIST_WORKSPACE_TOKEN).
    #[arg(long, env = "FLOWLIST_WORKSPACE_TOKEN", hide_env_values = true)]
    pub token: Option<String>,
    /// Project id/short id/name/path allowed for this token; repeat for more.
    #[arg(long = "project", value_name = "PROJECT")]
    pub projects: Vec<String>,
    /// Managed workspace config file (defaults to workspace.json when present).
    #[arg(long, value_name = "PATH")]
    pub config: Option<PathBuf>,
    /// Workspace display name returned by /api/v1/info in single-token mode.
    #[arg(long, default_value = "Flowlist Workspace")]
    pub name: String,
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceMemberArgs {
    #[command(subcommand)]
    pub command: WorkspaceMemberCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum WorkspaceMemberCommand {
    /// Add or reactivate a member mapped from an external identity provider.
    Add {
        #[arg(value_name = "ACTOR_ID")]
        actor_id: String,
        /// Display name snapshot shown in Flowlist.
        #[arg(long)]
        name: Option<String>,
        /// Identity provider (default external).
        #[arg(long, default_value = "external")]
        provider: String,
        /// owner | admin | member.
        #[arg(long, default_value = "member")]
        role: String,
    },
    /// List mapped workspace members.
    List,
    /// Remove a member so the integration can no longer act as them.
    Remove {
        #[arg(value_name = "ACTOR_ID")]
        actor_id: String,
        #[arg(long, default_value = "external")]
        provider: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceMeArgs {
    /// Actor id, member id/prefix, or provider:id. Omit to show the current choice.
    #[arg(value_name = "ACTOR")]
    pub actor: Option<String>,
    /// Identity provider used to resolve a plain member id.
    #[arg(long)]
    pub provider: Option<String>,
    /// Clear the local workspace actor.
    #[arg(long, conflicts_with = "actor")]
    pub clear: bool,
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceHandoffKeyArgs {
    /// Replace the current signing key; existing handoff tokens stop working.
    #[arg(long)]
    pub rotate: bool,
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceHandoffTokenArgs {
    /// Active member id, member prefix, or provider:id.
    #[arg(value_name = "ACTOR")]
    pub actor: String,
    /// Identity provider used for a plain actor id.
    #[arg(long)]
    pub provider: Option<String>,
    /// Token lifetime, for example 15m, 1h or 1d (max 7d).
    #[arg(long, default_value = "15m")]
    pub ttl: String,
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceLinkArgs {
    /// Handoff token, or a flowlist://link?token=... URL.
    #[arg(value_name = "TOKEN")]
    pub token: String,
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceTokenArgs {
    #[command(subcommand)]
    pub command: WorkspaceTokenCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum WorkspaceTokenCommand {
    /// Create a scoped service token; the secret is printed once.
    Create {
        #[arg(long)]
        name: String,
        /// Project id/short id/name/path in this token's allowlist; repeat for more.
        #[arg(long = "project", value_name = "PROJECT", required = true)]
        projects: Vec<String>,
        /// Scope: tasks.read | tasks.create | tasks.update | comments.create | webhooks.manage. Defaults to all.
        #[arg(long = "scope", value_name = "SCOPE")]
        scopes: Vec<String>,
    },
    /// List token metadata and hints (never secrets).
    List,
    /// Revoke a token so future requests fail.
    Revoke {
        #[arg(value_name = "TOKEN")]
        token: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceWebhookArgs {
    #[command(subcommand)]
    pub command: WorkspaceWebhookCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum WorkspaceWebhookCommand {
    /// Register a signed outgoing webhook; the signing secret is shown once.
    Add {
        #[arg(value_name = "URL")]
        url: String,
        /// Signing secret (generated when omitted).
        #[arg(long)]
        secret: Option<String>,
        /// Restrict events to a project id/short id/name/path; repeat for more.
        #[arg(long = "project", value_name = "PROJECT")]
        projects: Vec<String>,
        /// Event: task.created | task.updated | task.completed | task.reassigned | task.claimed | comment.created | webhook.ping. Defaults to all.
        #[arg(long = "event", value_name = "EVENT")]
        events: Vec<String>,
    },
    /// List registered webhooks without secrets.
    List,
    /// Remove a registered webhook.
    Remove {
        #[arg(value_name = "WEBHOOK")]
        webhook: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct WorkspaceDeliveriesArgs {
    /// Show at most this many recent deliveries.
    #[arg(long, default_value_t = 20)]
    pub limit: usize,
    /// Show only failed deliveries.
    #[arg(long)]
    pub failed: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct UninstallArgs {
    /// Keep the library, backups and history.
    #[arg(long, conflicts_with = "purge_data")]
    pub keep_data: bool,
    /// Delete the library, backups and history as well.
    #[arg(long, conflicts_with = "keep_data")]
    pub purge_data: bool,
    /// Do not ask for confirmation.
    #[arg(long, short = 'y')]
    pub yes: bool,
    /// Print what would be removed without removing it.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct AddArgs {
    /// Task text; supports `#tag`, `::Project`, `due:`, `planned:`, `est:`, `!`
    /// and `// note`.
    #[arg(value_name = "TEXT")]
    pub text: Vec<String>,
    /// File into a project (a path like `Work/Website` is created if needed).
    #[arg(long, short = 'p')]
    pub project: Option<String>,
    /// Attach a tag; repeat for several tags.
    #[arg(long = "tag", short = 't')]
    pub tags: Vec<String>,
    /// Date phrase; append an IANA zone (e.g. `2026-12-20 09:00 America/New_York`) to fix the moment. Dates float by default.
    #[arg(long)]
    pub due: Option<String>,
    #[arg(long)]
    pub defer: Option<String>,
    /// A planning date; it never changes availability. Dates float by default.
    #[arg(long)]
    pub planned: Option<String>,
    #[arg(long)]
    pub estimate: Option<String>,
    #[arg(long)]
    pub repeat: Option<String>,
    #[arg(long)]
    pub note: Option<String>,
    #[arg(long)]
    pub flag: bool,
    /// low | medium | high.
    #[arg(long)]
    pub priority: Option<String>,
    /// Make this a subtask of an existing task.
    #[arg(long)]
    pub parent: Option<String>,
    /// Opt this task into full-screen reminders.
    #[arg(long)]
    pub fullscreen: bool,
    /// Attach a file path or http(s) link; repeat for several attachments.
    #[arg(long = "attach")]
    pub attachments: Vec<String>,
    /// Alerts such as `due:-15m, defer` relative to the event.
    #[arg(long)]
    pub alerts: Option<String>,
    /// Remove a default notification: defer, planned, latest_start or due.
    #[arg(long = "remove-notification")]
    pub remove_notifications: Vec<String>,
    /// Add an absolute custom notification date/time.
    #[arg(long = "custom-notification")]
    pub custom_notifications: Vec<String>,
    /// Read the task text from stdin (one task; use `paste` for outlines).
    #[arg(long)]
    pub stdin: bool,
    /// Record the task as already completed (like Taskwarrior's `log`).
    #[arg(long, visible_alias = "log")]
    pub completed: bool,
    /// Depend on these task ids (comma-separated).
    #[arg(long, value_name = "IDS")]
    pub depends: Option<String>,
    /// Set a user-defined attribute (KEY=VALUE); repeat for several.
    #[arg(long = "uda", value_name = "KEY=VALUE")]
    pub udas: Vec<String>,
    /// Workspace assignee: actor id, provider:id, or `me`.
    #[arg(long)]
    pub assignee: Option<String>,
    /// Link to an external record: JSON object or provider:workspace_id:entity_type:entity_id.
    #[arg(long, value_name = "REF")]
    pub external_ref: Option<String>,
    /// URL attached to --external-ref.
    #[arg(long)]
    pub external_ref_url: Option<String>,
    /// Summary attached to --external-ref.
    #[arg(long)]
    pub external_ref_summary: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct PasteArgs {
    /// Read the outline from this file instead of stdin (`-` is stdin).
    #[arg(long, short = 'f', value_name = "PATH")]
    pub file: Option<PathBuf>,
    /// File the new roots into a project (a path like `Work/Website` is created).
    #[arg(long, short = 'p')]
    pub project: Option<String>,
    /// Attach a tag to each new root; repeat for several tags.
    #[arg(long = "tag", short = 't')]
    pub tags: Vec<String>,
    /// Make the outline's roots children of this task.
    #[arg(long)]
    pub parent: Option<String>,
    /// Print the tree without writing anything.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct CalendarArgs {
    /// First month to show, as YYYY-MM (default: this month).
    #[arg(value_name = "MONTH")]
    pub month: Option<String>,
    /// How many months to show (default: four, or fewer if the window is narrow).
    #[arg(long)]
    pub months: Option<usize>,
    /// Show ISO week numbers.
    #[arg(long)]
    pub weeks: bool,
    /// Restrict the calendar to a project (path or name).
    #[arg(long, short = 'p')]
    pub project: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct StatsArgs {
    /// Output shape: text, table or json.
    #[arg(long)]
    pub format: Option<String>,
    /// Draw bars even when output is piped.
    #[arg(long)]
    pub bars: bool,
    /// Never draw bars.
    #[arg(long)]
    pub no_bars: bool,
    /// Use # instead of block characters.
    #[arg(long)]
    pub ascii: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ReportArgs {
    #[command(subcommand)]
    pub command: ReportCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ReportCommand {
    /// Save a named report definition.
    Add(ReportAddArgs),
    /// Change a saved report.
    Edit(ReportEditArgs),
    /// List saved reports.
    #[command(alias = "ls")]
    List,
    /// Delete a saved report.
    Remove(ReportRemoveArgs),
    /// Run a saved report.
    #[command(alias = "show")]
    Run(ReportRunArgs),
}

#[derive(Args, Debug, Clone, Default)]
pub struct ReportAddArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
    /// summary | list | history | burndown | flow.
    #[arg(long, default_value = "summary")]
    pub kind: String,
    /// For summary: project|folder|tag. For history/burndown/flow: day|week|month|year.
    #[arg(long)]
    pub by: Option<String>,
    /// Buckets for history/burndown/flow (defaults by period).
    #[arg(long)]
    pub periods: Option<usize>,
    /// Board name or id for a flow report (defaults to the first board).
    #[arg(long)]
    pub board: Option<String>,
    /// Filter expression applied by summary/list reports.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Grouping for a list report.
    #[arg(long)]
    pub group: Option<String>,
    /// Sort order for a list report.
    #[arg(long)]
    pub sort: Option<String>,
    /// Columns for a list report, e.g. task,due,priority.
    #[arg(long)]
    pub columns: Option<String>,
    /// Include completed tasks in a list report.
    #[arg(long)]
    pub show_completed: bool,
    #[arg(long)]
    pub description: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ReportEditArgs {
    #[arg(value_name = "REPORT")]
    pub report: String,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long)]
    pub kind: Option<String>,
    #[arg(long)]
    pub by: Option<String>,
    #[arg(long)]
    pub periods: Option<usize>,
    /// Board name or id for a flow report.
    #[arg(long)]
    pub board: Option<String>,
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    #[arg(long)]
    pub group: Option<String>,
    #[arg(long)]
    pub sort: Option<String>,
    #[arg(long)]
    pub columns: Option<String>,
    #[arg(long)]
    pub show_completed: bool,
    #[arg(long)]
    pub hide_completed: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ReportRemoveArgs {
    #[arg(value_name = "REPORT")]
    pub report: String,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ReportRunArgs {
    #[arg(value_name = "REPORT")]
    pub report: String,
    /// Output shape: text | table | csv | json.
    #[arg(long)]
    pub format: Option<String>,
    /// Maximum rows for a list report.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Use ASCII glyphs in terminal charts.
    #[arg(long)]
    pub ascii: bool,
}

#[derive(Args, Debug, Clone)]
pub struct LedgerArgs {
    #[command(subcommand)]
    pub command: Option<LedgerCommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum LedgerCommand {
    /// Show raw event counts, rollups and compaction state.
    Show,
    /// Merge events older than the cutoff into daily rollups.
    Compact(LedgerCompactArgs),
}

#[derive(Args, Debug, Clone, Default)]
pub struct LedgerCompactArgs {
    /// Keep raw events from the last N days, including today (default 90).
    #[arg(long, conflicts_with = "before")]
    pub days: Option<u32>,
    /// Compact events before this local date (for example 2026-09-01).
    #[arg(long, conflicts_with = "days", value_name = "DATE")]
    pub before: Option<String>,
    /// Report what would be compacted without writing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug, Clone)]
pub struct AliasArgs {
    #[command(subcommand)]
    pub command: Option<AliasCommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum AliasCommand {
    /// List command aliases.
    #[command(alias = "ls")]
    List,
    /// Add or replace a command alias.
    Add(AliasAddArgs),
    /// Remove a command alias.
    #[command(alias = "rm")]
    Remove(AliasRemoveArgs),
}

#[derive(Args, Debug, Clone)]
pub struct AliasAddArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Quoted command template, for example: 'list --filter "+work"'
    #[arg(value_name = "COMMAND")]
    pub command: String,
}

#[derive(Args, Debug, Clone)]
pub struct AliasRemoveArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
}

#[derive(Args, Debug, Clone)]
pub struct ContextArgs {
    #[command(subcommand)]
    pub command: Option<ContextCommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ContextCommand {
    /// List contexts and mark the active one.
    #[command(alias = "ls")]
    List,
    /// Show the active context and its filter.
    Show,
    /// Define a named filter context.
    Add(ContextWriteArgs),
    /// Change a context's filter expression.
    Edit(ContextWriteArgs),
    /// Remove a context.
    #[command(alias = "rm")]
    Remove(ContextNameArgs),
    /// Make a context active for filtered task queries.
    #[command(alias = "on")]
    Use(ContextNameArgs),
    /// Clear the active context.
    #[command(alias = "off")]
    Clear,
}

#[derive(Args, Debug, Clone)]
pub struct ContextWriteArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Filter expression, quoted when it contains spaces.
    #[arg(value_name = "FILTER")]
    pub expression: String,
}

#[derive(Args, Debug, Clone)]
pub struct ContextNameArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
}

#[derive(Args, Debug, Clone)]
pub struct SyncArgs {
    #[command(subcommand)]
    pub command: Option<SyncCommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum SyncCommand {
    /// Enable sync on this library and record a baseline snapshot.
    Init,
    /// Show local replica status and optional store/server status.
    #[command(alias = "show")]
    Status(SyncStatusArgs),
    /// Send local operations to a sync store directory or HTTPS server.
    Push(SyncRemoteArgs),
    /// Apply operations from a sync store directory or HTTPS server.
    Pull(SyncRemoteArgs),
    /// Pull then push against a sync store or HTTPS server.
    #[command(alias = "sync")]
    Run(SyncRemoteArgs),
    /// Prune local operations already delivered to every known store.
    Compact,
    /// Replace a store's history with one baseline snapshot once replicas catch up.
    CompactStore(SyncRemoteArgs),
    /// Rotate the primary bearer token of an HTTPS sync store.
    RotateToken(SyncStoreDirArgs),
    /// Manage named device tokens for an HTTPS sync store.
    Token(SyncTokensArgs),
    /// Remove generated TLS material so the next server start creates fresh certs.
    RotateCert(SyncStoreDirArgs),
    /// Run an authenticated HTTPS sync server over a store directory.
    Serve(SyncServeArgs),
}

#[derive(Args, Debug, Clone, Default)]
pub struct SyncRemoteArgs {
    /// Shared sync store directory.
    #[arg(long, value_name = "DIR", conflicts_with = "url")]
    pub store: Option<PathBuf>,
    /// Base URL of an HTTPS sync server (must start with https://).
    #[arg(long, value_name = "URL", conflicts_with = "store")]
    pub url: Option<String>,
    /// Bearer token for an HTTPS sync server.
    #[arg(long, value_name = "TOKEN", env = "FLOWLIST_SYNC_TOKEN")]
    pub token: Option<String>,
    /// PEM CA certificate to trust for an HTTPS sync server.
    #[arg(long, value_name = "PEM")]
    pub ca_cert: Option<PathBuf>,
    /// Expected CA certificate SHA-256 fingerprint (also requires --ca-cert).
    #[arg(long, value_name = "HEX")]
    pub fingerprint: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct SyncStoreDirArgs {
    /// Sync store directory.
    #[arg(long, value_name = "DIR")]
    pub store: PathBuf,
}

#[derive(Args, Debug, Clone)]
pub struct SyncTokensArgs {
    #[command(subcommand)]
    pub command: SyncTokensCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum SyncTokensCommand {
    /// List named device tokens (values are not shown).
    #[command(alias = "ls")]
    List(SyncStoreDirArgs),
    /// Create a new named device token.
    Add(SyncTokenAddArgs),
    /// Revoke a token by id, prefix or name.
    Revoke(SyncTokenRevokeArgs),
}

#[derive(Args, Debug, Clone)]
pub struct SyncTokenAddArgs {
    #[arg(long, value_name = "DIR")]
    pub store: PathBuf,
    #[arg(long, value_name = "NAME")]
    pub name: String,
}

#[derive(Args, Debug, Clone)]
pub struct SyncTokenRevokeArgs {
    #[arg(long, value_name = "DIR")]
    pub store: PathBuf,
    /// Token id, unique id prefix or name.
    #[arg(value_name = "TOKEN")]
    pub target: String,
}

#[derive(Args, Debug, Clone, Default)]
pub struct SyncStatusArgs {
    #[command(flatten)]
    pub target: SyncRemoteArgs,
}

#[derive(Args, Debug, Clone)]
pub struct SyncServeArgs {
    /// Sync store directory to serve.
    #[arg(long, value_name = "DIR")]
    pub store: PathBuf,
    /// Port to listen on.
    #[arg(long, default_value_t = 7788)]
    pub port: u16,
    /// Interface to bind (default localhost; use 0.0.0.0 for LAN).
    #[arg(long, default_value = "127.0.0.1")]
    pub bind: String,
    /// Custom PEM certificate chain (requires --key).
    #[arg(long, value_name = "PEM")]
    pub cert: Option<PathBuf>,
    /// Custom PEM private key (requires --cert).
    #[arg(long, value_name = "PEM")]
    pub key: Option<PathBuf>,
    /// Extra hostname/IP SAN for the auto-generated server certificate; repeatable.
    #[arg(long = "hostname", value_name = "NAME")]
    pub hostname: Vec<String>,
    /// Install and start the login-time sync server agent (macOS).
    #[arg(long)]
    pub install_agent: bool,
    /// Stop and remove the login-time sync server agent.
    #[arg(long)]
    pub uninstall_agent: bool,
    /// Print whether the login-time agent is installed/loaded and its store.
    #[arg(long)]
    pub status: bool,
}

#[derive(Args, Debug, Clone)]
pub struct SummaryArgs {
    /// Group by: project (default), folder or tag.
    #[arg(long, default_value = "project", value_name = "BY")]
    pub by: String,
    /// Count recently completed tasks within this many days (default: library setting).
    #[arg(long)]
    pub days: Option<u32>,
    /// Restrict to tasks matching this filter expression.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Output shape: text | table | csv | json.
    #[arg(long)]
    pub format: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct PeriodReportArgs {
    /// Bucket size: day, week, month or year (aliases daily, weekly, monthly, annual).
    #[arg(long, default_value = "week", value_name = "BY")]
    pub by: String,
    /// Number of buckets ending with the current one.
    #[arg(long)]
    pub periods: Option<usize>,
    /// Output shape: text | table | csv | json.
    #[arg(long)]
    pub format: Option<String>,
    /// Use ASCII glyphs in terminal charts.
    #[arg(long)]
    pub ascii: bool,
}

#[derive(Args, Debug, Clone)]
pub struct CompletionsArgs {
    /// Shell to write for; with --install, defaults to $SHELL.
    #[arg(value_enum)]
    pub shell: Option<clap_complete::Shell>,
    /// Write the script to the shell's standard user location.
    #[arg(long)]
    pub install: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct AgendaArgs {
    /// Leave the overdue group out.
    #[arg(long)]
    pub hide_overdue: bool,
    /// Only tasks that are available now (not deferred or blocked).
    #[arg(long)]
    pub available: bool,
    /// Show at most N tasks across the groups, in agenda order.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Output shape: text, table, tsv or json.
    #[arg(long)]
    pub format: Option<String>,
    /// Alias for --format table.
    #[arg(long)]
    pub tidy: bool,
    /// Columns for the table or tsv output (see `list --columns help`).
    #[arg(long)]
    pub columns: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct LogArgs {
    /// Show at most N entries, newest first; 0 shows all.
    #[arg(long, default_value_t = 20)]
    pub limit: usize,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ListArgs {
    #[arg(long)]
    pub inbox: bool,
    #[arg(long)]
    pub today: bool,
    #[arg(long)]
    pub flagged: bool,
    #[arg(long)]
    pub forecast: bool,
    #[arg(long)]
    pub review: bool,
    #[arg(long)]
    pub completed: bool,
    /// List tasks currently in Trash.
    #[arg(long)]
    pub trash: bool,
    /// List tasks changed recently (the Changed perspective).
    #[arg(long)]
    pub changed: bool,
    /// List tasks that have attachments (files or links).
    #[arg(long)]
    pub attachments: bool,
    /// List tasks with an active full-screen reminder.
    #[arg(long)]
    pub fullscreen: bool,
    /// List the tasks of finished and dropped projects.
    #[arg(long)]
    pub archive: bool,
    /// Output shape: text | table | tsv | csv | json. Defaults to table on a
    /// terminal and text when piped.
    #[arg(long)]
    pub format: Option<String>,
    /// Alias for --format table.
    #[arg(long)]
    pub tidy: bool,
    /// Print one task id per line, nothing else.
    #[arg(long)]
    pub ids_only: bool,
    /// Print the number of matching tasks.
    #[arg(long)]
    pub count: bool,
    /// Columns for the table or tsv output: a comma list, or `default`,
    /// `minimal`, `all`. Read from FLOWLIST_TABLE_COLUMNS when omitted.
    /// `--columns help` prints the available names.
    #[arg(
        long,
        long_help = "Columns for the table or tsv output, in paint order: id, task, project, tags, due, defer, planned, est, priority, flag, urgency, uda:<name>. Presets: default, minimal, all. `task` is required. `--columns help` lists them; FLOWLIST_TABLE_COLUMNS supplies a default. Passing --columns implies --format table."
    )]
    pub columns: Option<String>,
    /// low | medium | high.
    #[arg(long)]
    pub priority: Option<String>,
    #[arg(long)]
    pub available: bool,
    #[arg(long = "tag", short = 't')]
    pub tag: Vec<String>,
    #[arg(long, short = 'p')]
    pub project: Option<String>,
    #[arg(long)]
    pub folder: Option<String>,
    #[arg(long, short = 'P')]
    pub perspective: Option<String>,
    #[arg(long, short = 's')]
    pub search: Option<String>,
    /// Filter by due window or date (`today`, `overdue`, `next7`, `2026-12-01`).
    #[arg(long)]
    pub due: Option<String>,
    /// Filter by planned window or date (`today`, `next7`, `2026-12-01`).
    #[arg(long)]
    pub planned: Option<String>,
    /// Workspace assignee filter: `me`, `unassigned`, or an actor id/provider:id.
    #[arg(long)]
    pub assignee: Option<String>,
    /// manual | due | defer | planned | name | flagged | estimate | created | completed |
    /// due_flagged | tag | added | changed | dropped | review | urgency | uda.<name>
    #[arg(long, default_value = "manual")]
    pub sort: String,
    /// none | project | folder | tag | tags_combined | due | defer | planned |
    /// completed | dropped | added | changed | review | flagged | estimate
    #[arg(long)]
    pub group: Option<String>,
    #[arg(long)]
    pub limit: Option<usize>,
    #[arg(long)]
    pub include_completed: bool,
    /// Filter expression, e.g. `project:Home +TODAY -waiting` (Taskwarrior-style).
    #[arg(long, short = 'f', value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Only tasks started with `start` (active).
    #[arg(long)]
    pub active: bool,
    /// Only tasks available now, with started tasks first (used by `ready`).
    #[arg(long)]
    pub ready: bool,
    /// Internal: the short actionable `next` report.
    #[arg(skip)]
    pub next_shortlist: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct DoneArgs {
    #[arg(value_name = "ID")]
    pub ids: Vec<String>,
    /// Complete or reopen every task matching this filter expression.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Include completed tasks when resolving --filter.
    #[arg(long)]
    pub include_completed: bool,
    /// Mark incomplete instead.
    #[arg(long)]
    pub undo: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct BulkArgs {
    #[arg(value_name = "ID")]
    pub ids: Vec<String>,
    /// Apply to every task matching this filter expression.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct AnnotateArgs {
    /// ID followed by text, or just text when --filter is given.
    #[arg(value_name = "ID/TEXT", required = true)]
    pub parts: Vec<String>,
    /// Annotate every task matching this filter expression.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct DenotateArgs {
    /// ID followed by optional text, or just text when --filter is given.
    #[arg(value_name = "ID/TEXT")]
    pub parts: Vec<String>,
    /// Remove the annotation from every task matching this filter expression.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Remove every annotation from the selected tasks.
    #[arg(long)]
    pub all: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct DuplicateArgs {
    #[arg(value_name = "ID")]
    pub id: String,
}

#[derive(Args, Debug, Clone, Default)]
pub struct TitleAffixArgs {
    #[arg(value_name = "ID/TEXT", required = true)]
    pub parts: Vec<String>,
    /// Apply to every task matching this filter expression.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct TimesheetArgs {
    /// How many weeks back to include (default 1, the current week).
    #[arg(long, default_value_t = 1)]
    pub weeks: u32,
}

#[derive(Args, Debug, Clone, Default)]
pub struct UrgencyReportArgs {
    /// Restrict to tasks matching this filter expression.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Maximum rows (default: up to 10 for next, 25 for ready; 0 shows every match).
    #[arg(long)]
    pub limit: Option<usize>,
    /// Output shape: text | table | tsv | json.
    #[arg(long)]
    pub format: Option<String>,
    /// Column list passed to the table renderer.
    #[arg(long)]
    pub columns: Option<String>,
    /// Include completed tasks in the report.
    #[arg(long)]
    pub include_completed: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct EditArgs {
    #[arg(value_name = "ID")]
    pub ids: Vec<String>,
    /// Edit every task matching this filter expression.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Include completed tasks when resolving --filter.
    #[arg(long)]
    pub include_completed: bool,
    /// Add a tag (repeatable); creates missing tags like `add --tag`.
    #[arg(long = "tag", short = 't')]
    pub tag: Vec<String>,
    /// Remove a tag by path or name (repeatable).
    #[arg(long = "remove-tag", alias = "untag")]
    pub remove_tag: Vec<String>,
    /// Add dependencies on these task ids (comma-separated; `none` clears all).
    #[arg(long)]
    pub depends: Option<String>,
    /// Remove dependencies on these task ids (comma-separated).
    #[arg(long = "remove-depends")]
    pub remove_depends: Option<String>,
    /// Set a user-defined attribute (KEY=VALUE); repeat for several.
    #[arg(long = "uda", value_name = "KEY=VALUE")]
    pub udas: Vec<String>,
    /// Clear a user-defined attribute by name.
    #[arg(long = "remove-uda", value_name = "NAME")]
    pub remove_udas: Vec<String>,
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long)]
    pub notes: Option<String>,
    /// A date phrase, or `none` to clear. Append an IANA zone to fix the moment; dates float by default.
    #[arg(long)]
    pub due: Option<String>,
    #[arg(long)]
    pub defer: Option<String>,
    /// A planning date, or `none` to clear. Dates float by default.
    #[arg(long)]
    pub planned: Option<String>,
    /// `30m`, `1h30m`, or `none`.
    #[arg(long)]
    pub estimate: Option<String>,
    #[arg(long)]
    pub flag: bool,
    #[arg(long)]
    pub unflag: bool,
    /// A repeat rule, or `none`.
    #[arg(long)]
    pub repeat: Option<String>,
    /// Project path, or `inbox` to clear.
    #[arg(long, short = 'p')]
    pub project: Option<String>,
    /// Parent task id, or `none` to clear.
    #[arg(long)]
    pub parent: Option<String>,
    #[arg(long)]
    pub sequential: bool,
    /// parallel | sequential | one_off.
    #[arg(long)]
    pub step_mode: Option<String>,
    /// Opt this task into full-screen reminders.
    #[arg(long)]
    pub fullscreen: bool,
    /// Turn full-screen reminders off.
    #[arg(long)]
    pub no_fullscreen: bool,
    /// low | medium | high; `none` clears it.
    #[arg(long)]
    pub priority: Option<String>,
    /// Attach a file path or http(s) link; repeat for several attachments.
    #[arg(long = "attach")]
    pub attachments: Vec<String>,
    /// Remove every attachment.
    #[arg(long)]
    pub clear_attachments: bool,
    /// Extra relative alerts such as `due:-15m, defer`; `none` clears them.
    #[arg(long)]
    pub alerts: Option<String>,
    /// Remove a default notification: defer, planned, latest_start or due.
    #[arg(long = "remove-notification")]
    pub remove_notifications: Vec<String>,
    /// Restore a previously removed default notification.
    #[arg(long = "restore-notification")]
    pub restore_notifications: Vec<String>,
    /// Add an absolute custom notification date/time.
    #[arg(long = "custom-notification")]
    pub custom_notifications: Vec<String>,
    /// Remove every absolute custom notification.
    #[arg(long)]
    pub clear_custom_notifications: bool,
    /// Workspace assignee: actor id, provider:id, `me`, or `none` to clear.
    #[arg(long)]
    pub assignee: Option<String>,
    /// Link to an external record: JSON object, provider:workspace_id:entity_type:entity_id, or `none` to clear.
    #[arg(long, value_name = "REF")]
    pub external_ref: Option<String>,
    /// URL attached to --external-ref.
    #[arg(long)]
    pub external_ref_url: Option<String>,
    /// Summary attached to --external-ref.
    #[arg(long)]
    pub external_ref_summary: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct ConvertArgs {
    #[arg(value_name = "ID")]
    pub id: String,
    /// Folder path for the new project; defaults to the task's folder.
    #[arg(long)]
    pub folder: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct TrashArgs {
    /// Restore these task ids (and their subtrees).
    #[arg(long, value_name = "ID")]
    pub restore: Vec<String>,
    /// Permanently delete these task ids (and their subtrees).
    #[arg(long, value_name = "ID")]
    pub delete: Vec<String>,
    /// Permanently delete every trashed task.
    #[arg(long)]
    pub empty: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ArchiveArgs {
    /// Restore these compacted project or task ids to the active library.
    #[arg(long, value_name = "ID")]
    pub restore: Vec<String>,
    /// Permanently delete these compacted project or task ids.
    #[arg(long, value_name = "ID")]
    pub delete: Vec<String>,
    /// Compact archived projects older than this many days.
    #[arg(long)]
    pub projects_days: Option<u32>,
    /// Compact completed tasks older than this many days.
    #[arg(long)]
    pub tasks_days: Option<u32>,
    /// Filter listed compacted items by text.
    #[arg(long, short = 's')]
    pub search: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct RemoveArgs {
    #[arg(value_name = "ID")]
    pub ids: Vec<String>,
    /// Move every task matching this filter expression to Trash.
    #[arg(long, value_name = "EXPR", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Move the whole repeating series to Trash, not just this occurrence.
    #[arg(long)]
    pub series: bool,
}

#[derive(Args, Debug, Clone)]
pub struct MvArgs {
    #[arg(value_name = "ID", required = true)]
    pub ids: Vec<String>,
    #[arg(long, short = 'p')]
    pub project: Option<String>,
    #[arg(long)]
    pub folder: Option<String>,
    #[arg(long)]
    pub parent: Option<String>,
    #[arg(long)]
    pub inbox: bool,
    #[arg(long)]
    pub before: Option<String>,
    #[arg(long)]
    pub after: Option<String>,
    #[arg(long)]
    pub start: bool,
}

#[derive(Args, Debug, Clone)]
pub struct UnlockArgs {
    /// Use the one-time recovery key instead of the passphrase.
    #[arg(long)]
    pub recovery: bool,
    /// How long this terminal stays unlocked (for example 15m or 1h).
    #[arg(long = "for", default_value = "15m")]
    pub duration: String,
}

#[derive(Args, Debug, Clone)]
pub struct LockArgs {
    /// Permanently delete locked items when the passphrase is forgotten.
    #[arg(long)]
    pub reset: bool,
    /// Confirm the destructive --reset operation.
    #[arg(long)]
    pub yes: bool,
}

#[derive(Args, Debug, Clone)]
pub struct UndoArgs {
    #[arg(long, default_value_t = 1)]
    pub steps: usize,
}

#[derive(Args, Debug, Clone)]
pub struct ChecklistArgs {
    #[command(subcommand)]
    pub command: ChecklistCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ChecklistCommand {
    /// List the checklist items of a task.
    #[command(alias = "ls")]
    List {
        #[arg(value_name = "TASK")]
        task: String,
        /// Hide completed items.
        #[arg(long)]
        hide_done: bool,
    },
    /// Append a checklist item (or insert it before an index).
    Add {
        #[arg(value_name = "TASK")]
        task: String,
        #[arg(value_name = "TITLE", required = true)]
        title: Vec<String>,
        /// Zero-based index to insert before.
        #[arg(long)]
        before: Option<usize>,
    },
    /// Rename an item or mark it complete/incomplete.
    #[command(alias = "edit")]
    Set {
        #[arg(value_name = "TASK")]
        task: String,
        #[arg(value_name = "ITEM")]
        item: String,
        #[arg(long)]
        title: Option<String>,
        /// Mark the item complete.
        #[arg(long)]
        done: bool,
        /// Mark the item incomplete.
        #[arg(long)]
        undone: bool,
    },
    /// Move an item to a zero-based index.
    #[command(alias = "mv")]
    Move {
        #[arg(value_name = "TASK")]
        task: String,
        #[arg(value_name = "ITEM")]
        item: String,
        #[arg(long)]
        to: usize,
    },
    /// Remove a checklist item.
    #[command(alias = "rm")]
    Remove {
        #[arg(value_name = "TASK")]
        task: String,
        #[arg(value_name = "ITEM")]
        item: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct TagArgs {
    #[command(subcommand)]
    pub command: TagCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum TagCommand {
    /// Create a tag (nested paths are created as needed).
    Add(TagAddArgs),
    /// Delete a tag.
    #[command(alias = "rm")]
    Remove { id: String },
    /// Edit a tag.
    Set(TagSetArgs),
}

#[derive(Args, Debug, Clone)]
pub struct TagAddArgs {
    #[arg(value_name = "PATH")]
    pub path: String,
    #[arg(long)]
    pub parent: Option<String>,
    /// available | blocked | on-hold
    #[arg(long)]
    pub status: Option<String>,
    #[arg(long, allow_hyphen_values = true)]
    pub lat: Option<f64>,
    #[arg(long, allow_hyphen_values = true)]
    pub lon: Option<f64>,
}

#[derive(Args, Debug, Clone)]
pub struct TagSetArgs {
    #[arg(value_name = "ID")]
    pub id: String,
    #[arg(long)]
    pub name: Option<String>,
    /// Parent tag path, or `none`.
    #[arg(long)]
    pub parent: Option<String>,
    /// available | blocked | on-hold
    #[arg(long)]
    pub status: Option<String>,
    #[arg(long, allow_hyphen_values = true)]
    pub lat: Option<f64>,
    #[arg(long, allow_hyphen_values = true)]
    pub lon: Option<f64>,
    #[arg(long)]
    pub clear_location: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ProjectArgs {
    #[command(subcommand)]
    pub command: ProjectCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ProjectCommand {
    Add(ProjectAddArgs),
    /// List projects.
    #[command(alias = "ls")]
    List {
        /// Include done, dropped and archived projects.
        #[arg(long)]
        closed: bool,
    },
    /// Set active | on-hold | done | dropped.
    Status {
        id: String,
        status: String,
    },
    /// Archive projects, or unarchive them with --undo.
    Archive {
        #[arg(value_name = "ID", required = true)]
        ids: Vec<String>,
        #[arg(long)]
        undo: bool,
    },
    /// Delete a project, moving its tasks to Trash.
    Delete {
        id: String,
    },
    /// Mark a project reviewed.
    Review {
        id: String,
        #[arg(long)]
        on: Option<String>,
    },
    /// Edit project fields.
    Edit(ProjectEditArgs),
    /// Move a project within its folder or to another folder.
    Move {
        id: String,
        /// Destination folder (a path); `none` moves it to the library root.
        #[arg(long)]
        folder: Option<String>,
        /// Place it before this project.
        #[arg(long, conflicts_with_all = ["after", "start"])]
        before: Option<String>,
        /// Place it after this project.
        #[arg(long, conflicts_with_all = ["start"])]
        after: Option<String>,
        /// Place it first in its folder.
        #[arg(long)]
        start: bool,
    },
}

#[derive(Args, Debug, Clone)]
pub struct ProjectAddArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
    #[arg(long)]
    pub folder: Option<String>,
    #[arg(long)]
    pub note: Option<String>,
    #[arg(long)]
    pub due: Option<String>,
    #[arg(long)]
    pub defer: Option<String>,
    #[arg(long)]
    pub planned: Option<String>,
    #[arg(long)]
    pub review_days: Option<u32>,
    #[arg(long)]
    pub sequential: bool,
    /// parallel | sequential | single_actions.
    #[arg(long)]
    pub kind: Option<String>,
    /// A named icon (project, star, rocket, …) or one emoji such as 🏃
    #[arg(long)]
    pub icon: Option<String>,
    /// auto | manual. Auto marks the project done with its last task.
    #[arg(long)]
    pub completion: Option<String>,
    /// Opt the project into full-screen reminders.
    #[arg(long)]
    pub fullscreen: bool,
    /// Attach a file path or http(s) link; repeat for several attachments.
    #[arg(long = "attach")]
    pub attachments: Vec<String>,
}

#[derive(Args, Debug, Clone)]
pub struct ProjectEditArgs {
    #[arg(value_name = "ID")]
    pub id: String,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub note: Option<String>,
    /// Folder path, or `none`.
    #[arg(long)]
    pub folder: Option<String>,
    #[arg(long)]
    pub due: Option<String>,
    #[arg(long)]
    pub defer: Option<String>,
    #[arg(long)]
    pub planned: Option<String>,
    #[arg(long)]
    pub review_days: Option<u32>,
    #[arg(long)]
    pub next_review: Option<String>,
    /// auto | manual. Auto marks the project done with its last task.
    #[arg(long)]
    pub completion: Option<String>,
    #[arg(long)]
    pub sequential: bool,
    /// parallel | sequential | single_actions.
    #[arg(long)]
    pub kind: Option<String>,
    /// A named icon (project, star, rocket, …) or one emoji such as 🏃
    #[arg(long)]
    pub icon: Option<String>,
    /// Opt the project into full-screen reminders.
    #[arg(long)]
    pub fullscreen: bool,
    /// Turn full-screen reminders off.
    #[arg(long)]
    pub no_fullscreen: bool,
    /// Attach a file path or http(s) link; repeat for several attachments.
    #[arg(long = "attach")]
    pub attachments: Vec<String>,
    /// Remove every attachment.
    #[arg(long)]
    pub clear_attachments: bool,
    /// Alerts such as `due:-15m, defer`; `none` clears them.
    #[arg(long)]
    pub alerts: Option<String>,
    /// Remove a default notification: defer, planned, latest_start or due.
    #[arg(long = "remove-notification")]
    pub remove_notifications: Vec<String>,
    /// Restore a previously removed default notification.
    #[arg(long = "restore-notification")]
    pub restore_notifications: Vec<String>,
    /// Add an absolute custom notification date/time.
    #[arg(long = "custom-notification")]
    pub custom_notifications: Vec<String>,
    /// Remove every absolute custom notification.
    #[arg(long)]
    pub clear_custom_notifications: bool,
}

#[derive(Args, Debug, Clone)]
pub struct FolderArgs {
    #[command(subcommand)]
    pub command: FolderCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum FolderCommand {
    Add {
        path: String,
        /// Opt every project and task in this folder into full-screen reminders.
        #[arg(long)]
        fullscreen: bool,
    },
    #[command(alias = "ls")]
    List,
    Rename {
        id: String,
        name: String,
    },
    /// Archive every project inside a folder, or unarchive them with --undo.
    Archive {
        id: String,
        #[arg(long)]
        undo: bool,
    },
    /// Delete a folder, its nested folders and their projects; tasks move to Trash.
    #[command(alias = "rm")]
    Remove {
        id: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct UdaArgs {
    #[command(subcommand)]
    pub command: UdaCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum UdaCommand {
    /// Define or update a user-defined attribute.
    Define(UdaDefineArgs),
    /// List defined UDAs and how many tasks use each one.
    #[command(alias = "ls")]
    List,
    /// Remove a UDA definition.
    Remove(UdaRemoveArgs),
}

#[derive(Args, Debug, Clone, Default)]
pub struct UdaDefineArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
    /// string | numeric | uuid | date | duration.
    #[arg(long = "type", default_value = "string")]
    pub kind: String,
    /// Human label shown in reports.
    #[arg(long)]
    pub label: Option<String>,
    /// Comma-separated allowed values for a string UDA.
    #[arg(long, value_name = "A,B,C")]
    pub values: Option<String>,
    /// Default value for newly created tasks.
    #[arg(long)]
    pub default: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct UdaRemoveArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Also remove this attribute's value from every task.
    #[arg(long)]
    pub purge: bool,
}

#[derive(Args, Debug, Clone)]
pub struct PerspectiveArgs {
    #[command(subcommand)]
    pub command: PerspectiveCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum PerspectiveCommand {
    Add(PerspectiveAddArgs),
    Edit(PerspectiveEditArgs),
    #[command(alias = "ls")]
    List,
    #[command(alias = "rm")]
    Remove {
        id: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct PerspectiveAddArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
    /// A JSON filter tree, e.g. '{"type":"condition","condition":{"type":"flagged","value":true}}'
    #[arg(long)]
    pub filter: Option<String>,
    /// none | project | folder | tag | tags_combined | due | defer | planned |
    /// completed | dropped | added | changed | review | flagged | estimate
    #[arg(long)]
    pub group_by: Option<String>,
    #[arg(long)]
    pub sort: Option<String>,
    /// none | project | folder | due | defer | planned | review | added | changed
    #[arg(long)]
    pub project_group: Option<String>,
    /// manual | name | due | defer | planned | review | created | added | changed
    #[arg(long)]
    pub project_sort: Option<String>,
    #[arg(long)]
    pub show_completed: bool,
    /// Keep this view above the saved views.
    #[arg(long)]
    pub pinned: bool,
    /// A named icon (pin, star, rocket, …) or one emoji such as 🏃
    #[arg(long)]
    pub icon: Option<String>,
    /// One-line description shown under the view title.
    #[arg(long, alias = "note")]
    pub description: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct PerspectiveEditArgs {
    #[arg(value_name = "ID")]
    pub id: String,
    #[arg(long)]
    pub name: Option<String>,
    /// A JSON filter tree.
    #[arg(long)]
    pub filter: Option<String>,
    #[arg(long)]
    pub group_by: Option<String>,
    #[arg(long)]
    pub sort: Option<String>,
    #[arg(long)]
    pub project_group: Option<String>,
    #[arg(long)]
    pub project_sort: Option<String>,
    #[arg(long)]
    pub show_completed: bool,
    #[arg(long)]
    pub hide_completed: bool,
    /// Keep this view above the saved views.
    #[arg(long)]
    pub pinned: bool,
    #[arg(long)]
    pub unpinned: bool,
    /// A named icon or one emoji; `none` clears it.
    #[arg(long)]
    pub icon: Option<String>,
    /// One-line description shown under the view title.
    #[arg(long, alias = "note")]
    pub description: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct BoardArgs {
    #[command(subcommand)]
    pub command: BoardCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum BoardCommand {
    /// List boards.
    #[command(alias = "ls")]
    List {
        /// Include archived boards.
        #[arg(long)]
        all: bool,
    },
    /// Show a board's columns and cards.
    Show(BoardShowArgs),
    /// Create a board.
    Add(BoardAddArgs),
    /// Edit board metadata, filter, swimlanes or card fields.
    Edit(BoardEditArgs),
    /// Delete a board and its placements.
    #[command(alias = "rm")]
    Remove {
        board: String,
        /// Skip the confirmation prompt.
        #[arg(long)]
        yes: bool,
    },
    /// Manage board columns.
    Column(BoardColumnArgs),
    /// Move a task to a column or reorder it within a column.
    Move(BoardMoveArgs),
    /// Create a task directly on a board column.
    AddTask(BoardAddTaskArgs),
    /// Add existing tasks to a board column from anywhere in the library.
    #[command(name = "add-tasks", alias = "add-existing")]
    AddTasks(BoardAddTasksArgs),
    /// Remove a task's explicit placement from a board.
    RemoveTask { board: String, task: String },
    /// Set or clear a card's colour on a board.
    #[command(name = "card-color", alias = "colour")]
    Color(BoardColorArgs),
}

#[derive(Args, Debug, Clone)]
pub struct BoardShowArgs {
    #[arg(value_name = "BOARD")]
    pub board: String,
    /// Show only this column (name or id).
    #[arg(long)]
    pub column: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct BoardAddArgs {
    #[arg(value_name = "NAME")]
    pub name: String,
    /// One-line board description.
    #[arg(long, alias = "note")]
    pub description: Option<String>,
    /// Taskwarrior-style filter expression; omitted means every task.
    #[arg(long)]
    pub filter: Option<String>,
    /// Comma-separated column names (default: Backlog,Doing,Done).
    #[arg(long, value_name = "A,B,C")]
    pub columns: Option<String>,
    /// Column to mark as Done; `none` disables automatic completion.
    #[arg(long, value_name = "NAME")]
    pub done_column: Option<String>,
    /// project | folder | tag | priority | flag | none.
    #[arg(long)]
    pub swimlane: Option<String>,
    /// Comma-separated card fields (project,tags,due,priority,...); `none` clears.
    #[arg(long, value_name = "FIELDS")]
    pub card_fields: Option<String>,
    /// A named icon or one emoji.
    #[arg(long)]
    pub icon: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct BoardEditArgs {
    #[arg(value_name = "BOARD")]
    pub board: String,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long, alias = "note")]
    pub description: Option<String>,
    /// Taskwarrior-style filter expression.
    #[arg(long)]
    pub filter: Option<String>,
    /// project | folder | tag | priority | flag | none.
    #[arg(long)]
    pub swimlane: Option<String>,
    /// Comma-separated card fields; `none` clears.
    #[arg(long, value_name = "FIELDS")]
    pub card_fields: Option<String>,
    #[arg(long)]
    pub archive: bool,
    #[arg(long)]
    pub unarchive: bool,
    /// A named icon, one emoji, or `none` to clear.
    #[arg(long)]
    pub icon: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct BoardColumnArgs {
    #[command(subcommand)]
    pub command: BoardColumnCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub enum BoardColumnCommand {
    /// Add a column to a board.
    Add(BoardColumnAddArgs),
    /// Edit a column's name, WIP limit, policy, color or description.
    Edit(BoardColumnEditArgs),
    /// Reorder a column.
    Move(BoardColumnMoveArgs),
    /// Remove a column, optionally moving its cards to another column.
    #[command(alias = "rm")]
    Remove(BoardColumnRemoveArgs),
}

#[derive(Args, Debug, Clone)]
pub struct BoardColumnAddArgs {
    pub board: String,
    pub name: String,
    #[arg(long, conflicts_with_all = ["after", "start", "end"])]
    pub before: Option<String>,
    #[arg(long, conflicts_with_all = ["start", "end"])]
    pub after: Option<String>,
    #[arg(long, conflicts_with_all = ["end"])]
    pub start: bool,
    #[arg(long)]
    pub end: bool,
    /// Work-in-progress limit; omit for unlimited.
    #[arg(long)]
    pub wip: Option<u32>,
    /// block | warn.
    #[arg(long)]
    pub wip_policy: Option<String>,
    #[arg(long = "column-color")]
    pub column_color: Option<String>,
    #[arg(long, alias = "note")]
    pub description: Option<String>,
    /// Mark this column as the board's Done column.
    #[arg(long)]
    pub done: bool,
}

#[derive(Args, Debug, Clone)]
pub struct BoardColumnEditArgs {
    pub board: String,
    pub column: String,
    #[arg(long)]
    pub name: Option<String>,
    /// Work-in-progress limit, or `none` to clear.
    #[arg(long)]
    pub wip: Option<String>,
    /// block | warn.
    #[arg(long)]
    pub wip_policy: Option<String>,
    /// Colour token, or `none` to clear.
    #[arg(long = "column-color")]
    pub column_color: Option<String>,
    #[arg(long, alias = "note")]
    pub description: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct BoardColumnMoveArgs {
    pub board: String,
    pub column: String,
    #[arg(long, conflicts_with_all = ["after", "start", "end"])]
    pub before: Option<String>,
    #[arg(long, conflicts_with_all = ["start", "end"])]
    pub after: Option<String>,
    #[arg(long, conflicts_with_all = ["end"])]
    pub start: bool,
    #[arg(long)]
    pub end: bool,
}

#[derive(Args, Debug, Clone)]
pub struct BoardColumnRemoveArgs {
    pub board: String,
    pub column: String,
    /// Move cards in this column to another column before removing it.
    #[arg(long)]
    pub move_to: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct BoardMoveArgs {
    pub board: String,
    pub task: String,
    pub column: String,
    #[arg(long, conflicts_with_all = ["bottom", "before", "after"])]
    pub top: bool,
    #[arg(long, conflicts_with_all = ["before", "after"])]
    pub bottom: bool,
    #[arg(long, conflicts_with_all = ["after"])]
    pub before: Option<String>,
    #[arg(long)]
    pub after: Option<String>,
    /// Exceed a Block WIP limit deliberately.
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug, Clone)]
pub struct BoardAddTaskArgs {
    pub board: String,
    pub column: String,
    #[command(flatten)]
    pub add: AddArgs,
    #[arg(long, conflicts_with_all = ["bottom", "before", "after"])]
    pub top: bool,
    #[arg(long, conflicts_with_all = ["before", "after"])]
    pub bottom: bool,
    #[arg(long, conflicts_with_all = ["after"])]
    pub before: Option<String>,
    #[arg(long)]
    pub after: Option<String>,
    /// Exceed a Block WIP limit deliberately.
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug, Clone)]
pub struct BoardAddTasksArgs {
    pub board: String,
    pub column: String,
    /// Task ids or prefixes to add (repeat or separate with spaces).
    #[arg(required = true, value_name = "TASK")]
    pub tasks: Vec<String>,
    #[arg(long, conflicts_with_all = ["bottom", "before", "after"])]
    pub top: bool,
    #[arg(long, conflicts_with_all = ["before", "after"])]
    pub bottom: bool,
    #[arg(long, conflicts_with_all = ["after"])]
    pub before: Option<String>,
    #[arg(long)]
    pub after: Option<String>,
    /// Exceed a Block WIP limit deliberately.
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug, Clone)]
pub struct BoardColorArgs {
    pub board: String,
    pub task: String,
    /// red, orange, amber, green, teal, blue, indigo, purple, pink, gray, #RRGGBB or none.
    #[arg(value_name = "COLOR")]
    pub value: String,
}

#[derive(Args, Debug, Clone, Default)]
pub struct SettingsArgs {
    #[command(subcommand)]
    pub command: Option<SettingsCommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum SettingsCommand {
    #[command(alias = "show")]
    Get,
    #[command(alias = "update")]
    Set(SettingsSetArgs),
}

#[derive(Args, Debug, Clone)]
pub struct SettingsSetArgs {
    /// KEY=VALUE pairs, for example trash_retention_days=30
    /// forecast_flagged=true default_due_time=17:00.
    #[arg(value_name = "KEY=VALUE", required = true)]
    pub values: Vec<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ReviewArgs {
    #[command(subcommand)]
    pub command: Option<ReviewCommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ReviewCommand {
    Done {
        id: String,
        #[arg(long)]
        on: Option<String>,
    },
}

#[derive(Args, Debug, Clone)]
pub struct SearchArgs {
    #[arg(value_name = "QUERY")]
    pub query: String,
    #[arg(long, default_value_t = 25)]
    pub limit: usize,
}

#[derive(Args, Debug, Clone)]
pub struct ShowArgs {
    /// Task id, or an unambiguous prefix.
    #[arg(value_name = "ID")]
    pub id: String,
    /// Include empty fields in the text view.
    #[arg(long)]
    pub all: bool,
    /// Leave the notes body out of the text view.
    #[arg(long)]
    pub no_notes: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ExportArgs {
    /// json | taskpaper
    #[arg(long, default_value = "taskpaper")]
    pub format: String,
    /// Write to a file instead of stdout.
    #[arg(long, short = 'o')]
    pub output: Option<PathBuf>,
    /// Write a timestamped copy of data.json into the backups directory.
    #[arg(long)]
    pub backup: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ImportArgs {
    #[arg(value_name = "FILE")]
    pub file: String,
    /// auto | json | taskpaper | eml
    #[arg(long, default_value = "auto")]
    pub format: String,
    /// Merge into the current library instead of replacing it.
    #[arg(long)]
    pub merge: bool,
}

#[derive(Args, Debug, Clone)]
pub struct DoctorArgs {
    /// Repair dangling references and re-index ordering arrays.
    #[arg(long)]
    pub fix: bool,
}

static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// 0 auto, 1 always, 2 never; set once from --color so run() can paint errors.
static COLOR: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Marks a failure that is not the caller's fault: a broken library, a failed
/// install, an internal invariant. The default for plain CLI messages is usage.
#[derive(Debug)]
struct Runtime(anyhow::Error);

impl std::fmt::Display for Runtime {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:#}", self.0)
    }
}

impl std::error::Error for Runtime {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

fn runtime_error(error: anyhow::Error) -> anyhow::Error {
    Runtime(error).into()
}

macro_rules! runtime {
    ($($arg:tt)*) => {
        return Err(runtime_error(anyhow!($($arg)*)))
    };
}

/// Print unless `--quiet` was given. Errors go to stderr and are unaffected.
macro_rules! inform {
    ($($arg:tt)*) => {{
        if !QUIET.load(std::sync::atomic::Ordering::Relaxed) {
            println!($($arg)*);
        }
    }};
}

#[derive(Clone, Copy)]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

/// Rust starts with SIGPIPE ignored, so a reader that quits turns the next
/// `println!` into a panic. Unix tools die quietly at that point instead.
#[cfg(unix)]
fn restore_sigpipe() {
    // SAFETY: SIG_DFL is a valid disposition, and this runs before any
    // threads or writers exist.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(windows)]
fn restore_sigpipe() {
    enable_ansi();
    install_broken_pipe_guard();
}

#[cfg(not(any(unix, windows)))]
fn restore_sigpipe() {}

/// Windows has no SIGPIPE. Rust turns a closed stdout into a panic; catch that
/// one panic and exit cleanly, the way a Unix tool dies at SIGPIPE.
#[cfg(windows)]
fn install_broken_pipe_guard() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if is_broken_pipe_message(panic_message(info)) {
            std::process::exit(0);
        }
        previous(info);
    }));
}

#[cfg(windows)]
fn panic_message<'a>(info: &'a std::panic::PanicHookInfo<'a>) -> &'a str {
    if let Some(message) = info.payload().downcast_ref::<String>() {
        message
    } else if let Some(message) = info.payload().downcast_ref::<&str>() {
        message
    } else {
        ""
    }
}

fn is_broken_pipe_message(message: &str) -> bool {
    message.contains("failed printing to stdout")
        && (message.contains("os error 232") || message.to_ascii_lowercase().contains("pipe"))
}

/// A writer that returns ERROR_BROKEN_PIPE directly reaches the anyhow path
/// instead of the panic path. Treat it as a clean stop too.
fn broken_pipe_error(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|error| error.kind() == std::io::ErrorKind::BrokenPipe)
    })
}

/// Windows Terminal understands ANSI, but older consoles need virtual-terminal
/// processing switched on. Pipes and redirected handles fail the call and are
/// left alone.
#[cfg(windows)]
fn enable_ansi() {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(handle: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    }
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    unsafe {
        for handle in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let handle = GetStdHandle(handle);
            let mut mode = 0;
            if !handle.is_null() && handle as isize != -1 && GetConsoleMode(handle, &mut mode) != 0
            {
                let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
        }
    }
}

pub fn run() -> i32 {
    restore_sigpipe();
    match try_run() {
        Ok(()) => 0,
        Err(error) if broken_pipe_error(&error) => 0,
        Err(error) => {
            let mode = COLOR.load(std::sync::atomic::Ordering::Relaxed);
            let enabled = match mode {
                1 => true,
                2 => false,
                _ => {
                    use std::io::IsTerminal as _;
                    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()
                }
            };
            if enabled {
                eprintln!("\x1b[31merror:\x1b[0m {error:#}");
            } else {
                eprintln!("error: {error:#}");
            }
            exit_code(&error)
        }
    }
}

/// 2 when the request was wrong, 1 when the library or the machine failed.
fn exit_code(error: &anyhow::Error) -> i32 {
    if error.chain().any(|cause| cause.is::<Runtime>()) {
        return 1;
    }
    for cause in error.chain() {
        if let Some(core) = cause.downcast_ref::<flowlist_core::Error>() {
            return if core.is_usage() { 2 } else { 1 };
        }
        if cause.is::<std::io::Error>() || cause.is::<serde_json::Error>() {
            return 1;
        }
    }
    2
}

fn try_run() -> Result<()> {
    let args = crate::cli_config::expand_args(std::env::args_os().collect());
    let mut cli = Cli::parse_from(args);
    if let Some(encoded) = cli.toast_payload.take()
        && let Some((root, task)) = crate::toast_payload::decode(&encoded)
    {
        cli.data_dir = Some(root);
        if task.is_some() {
            cli.open_task = task;
        }
    }
    let color = match cli.color.as_deref() {
        None | Some("auto") => ColorChoice::Auto,
        Some("always") => ColorChoice::Always,
        Some("never") => ColorChoice::Never,
        Some(other) => bail!("unknown color: {other} (auto, always or never)"),
    };
    COLOR.store(
        match color {
            ColorChoice::Auto => 0,
            ColorChoice::Always => 1,
            ColorChoice::Never => 2,
        },
        std::sync::atomic::Ordering::Relaxed,
    );
    if cli.quiet && cli.json {
        bail!("--quiet cannot be combined with --json");
    }
    QUIET.store(cli.quiet, std::sync::atomic::Ordering::Relaxed);
    let paint = Paint::new(cli.json, color);
    let Some(command) = cli.command.clone() else {
        return start_gui(&cli);
    };

    match command {
        CliCommand::Add(args) => cmd_add(&cli, args, &paint),
        CliCommand::Paste(args) => cmd_paste(&cli, args, &paint),
        CliCommand::Agenda(args) => cmd_agenda(&cli, args, &paint),
        CliCommand::Calendar(args) => cmd_calendar(&cli, args, &paint),
        CliCommand::Log(args) => cmd_log(&cli, args, &paint),
        CliCommand::Completions(args) => cmd_completions(args, &paint),
        CliCommand::List(args) => cmd_list(&cli, args, &paint),
        CliCommand::Next(args) => cmd_urgency_report(&cli, args, false, &paint),
        CliCommand::Ready(args) => cmd_urgency_report(&cli, args, true, &paint),
        CliCommand::Show(args) => cmd_show(&cli, args, &paint),
        CliCommand::Done(args) => cmd_done(&cli, args, &paint),
        CliCommand::Edit(args) => cmd_edit(&cli, args, &paint),
        CliCommand::Annotate(args) => cmd_annotate(&cli, args, &paint),
        CliCommand::Denotate(args) => cmd_denotate(&cli, args, &paint),
        CliCommand::Start(args) => cmd_start_stop(&cli, args, true, &paint),
        CliCommand::Stop(args) => cmd_start_stop(&cli, args, false, &paint),
        CliCommand::Claim(args) => cmd_claim(&cli, args, &paint),
        CliCommand::Duplicate(args) => cmd_duplicate(&cli, args, &paint),
        CliCommand::Append(args) => cmd_affix(&cli, args, false, &paint),
        CliCommand::Prepend(args) => cmd_affix(&cli, args, true, &paint),
        CliCommand::Timesheet(args) => cmd_timesheet(&cli, args, &paint),
        CliCommand::Remove(args) => cmd_remove(&cli, args, &paint),
        CliCommand::Trash(args) => cmd_trash(&cli, args, &paint),
        CliCommand::Archive(args) => cmd_archive(&cli, args, &paint),
        CliCommand::Mv(args) => cmd_mv(&cli, args, &paint),
        CliCommand::Convert(args) => cmd_convert(&cli, args, &paint),
        CliCommand::Checklist(args) => cmd_checklist(&cli, args, &paint),
        CliCommand::Undo(args) => cmd_undo(&cli, args, false, &paint),
        CliCommand::Redo(args) => cmd_undo(&cli, args, true, &paint),
        CliCommand::Unlock(args) => cmd_unlock(&cli, args, &paint),
        CliCommand::Lock(args) => cmd_lock(&cli, args, &paint),
        CliCommand::Tag(args) => cmd_tag(&cli, args, &paint),
        CliCommand::Tags => cmd_tags(&cli, &paint),
        CliCommand::Project(args) => cmd_project(&cli, args, &paint),
        CliCommand::Folder(args) => cmd_folder(&cli, args, &paint),
        CliCommand::Perspective(args) => cmd_perspective(&cli, args, &paint),
        CliCommand::Board(args) => cmd_board(&cli, args, &paint),
        CliCommand::Uda(args) => cmd_uda(&cli, args, &paint),
        CliCommand::Review(args) => cmd_review(&cli, args, &paint),
        CliCommand::Search(args) => cmd_search(&cli, args, &paint),
        CliCommand::Stats(args) => cmd_stats(&cli, args, &paint),
        CliCommand::Summary(args) => cmd_summary(&cli, args, &paint),
        CliCommand::History(args) => cmd_period_report(&cli, args, false, &paint),
        CliCommand::Burndown(args) => cmd_period_report(&cli, args, true, &paint),
        CliCommand::Report(args) => cmd_report(&cli, args, &paint),
        CliCommand::Ledger(args) => cmd_ledger(&cli, args, &paint),
        CliCommand::Alias(args) => cmd_alias(&cli, args, &paint),
        CliCommand::Context(args) => cmd_context(&cli, args, &paint),
        CliCommand::Sync(args) => cmd_sync(&cli, args, &paint),
        CliCommand::Settings(args) => cmd_settings(&cli, args, &paint),
        CliCommand::Export(args) => cmd_export(&cli, args),
        CliCommand::Import(args) => cmd_import(&cli, args, &paint),
        CliCommand::Doctor(args) => cmd_doctor(&cli, args, &paint),
        CliCommand::Where => cmd_where(&cli, &paint),
        CliCommand::InstallCli => cmd_install_cli(&paint),
        CliCommand::UninstallCli => cmd_uninstall_cli(&paint),
        CliCommand::Uninstall(args) => cmd_uninstall(&cli, args, &paint),
        CliCommand::Serve(args) => cmd_serve(&cli, args, &paint),
        CliCommand::Workspace(args) => cmd_workspace(&cli, args, &paint),
        CliCommand::Mcp => {
            let paths = DataPaths::discover(cli.data_dir.clone())?;
            crate::mcp::serve(paths)
        }
        CliCommand::Gui => start_gui(&cli),
    }
}

fn cmd_install_cli(paint: &Paint) -> Result<()> {
    match crate::cli_install::install() {
        Ok(installed) => {
            inform!("{} {}", paint.green("Installed"), installed.path.display());
            if !installed.on_path {
                let dir = installed.path.parent().unwrap_or(std::path::Path::new(""));
                #[cfg(windows)]
                {
                    inform!(
                        "{}",
                        paint.green(&format!("Add {} to your user PATH:", dir.display()))
                    );
                    inform!(
                        "  Add it under Settings → System → Environment Variables, then open a new PowerShell."
                    );
                }
                #[cfg(not(windows))]
                {
                    inform!(
                        "{}",
                        paint.green(&format!("Add {} to PATH:", dir.display()))
                    );
                    inform!("  export PATH=\"{}:$PATH\"", dir.display());
                }
            }
            inform!(
                "{}",
                paint.dim("Shell completions: flowlist completions --install")
            );
        }
        Err(error) => runtime!("{error}"),
    }
    Ok(())
}

fn cmd_serve(cli: &Cli, args: ServeArgs, paint: &Paint) -> Result<()> {
    let paths = DataPaths::discover(cli.data_dir.clone()).context("locating the library")?;
    let mobile = crate::serve::load_mobile(&paths.root);
    let port = args.port.unwrap_or(mobile.port);

    if args.install_agent {
        let plist = crate::serve::agent::install(&paths, port)?;
        println!(
            "{} {}",
            paint.green("Installed the mobile server at login:"),
            plist.display()
        );
        println!(
            "{}",
            paint.dim("It starts now and whenever you log in. Settings → Mobile controls it too.")
        );
        return Ok(());
    }
    if args.uninstall_agent {
        let removed = crate::serve::agent::remove()?;
        println!(
            "{}",
            if removed {
                paint.green("Removed the login-time mobile server.")
            } else {
                paint.dim("No login-time mobile server was installed.")
            }
        );
        return Ok(());
    }
    if args.status {
        return print_serve_status(&paths, &paint);
    }

    if crate::serve::running(&paths.root).is_some() {
        bail!(
            "a mobile server is already running for {}",
            paths.root.display()
        );
    }

    let options = crate::serve::parse_options(args.port, args.bind);
    let running = crate::serve::start(&paths, options)?;
    let info = running.info().clone();
    crate::serve::save_mobile(
        &paths.root,
        &crate::serve::MobileFile {
            port: info.port,
            ..crate::serve::load_mobile(&paths.root)
        },
    )?;

    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "port": info.port,
                "pairing_code": info.pairing_code,
                "addresses": crate::serve::addresses(),
                "library": paths.root,
            }))?
        );
    } else {
        println!("{}", paint.bold("Flowlist mobile server"));
        println!("  {}", paint.dim(&paths.root.display().to_string()));
        crate::serve::print_addresses(info.port);
        println!();
        println!(
            "  Pairing code {}  {}",
            paint.bold(&info.pairing_code),
            paint.dim("(valid for ten minutes)")
        );
        println!(
            "{}",
            paint
                .dim("Stop with Ctrl-C. Add --install-agent to keep it running after you log out.")
        );
    }
    running.wait();
    Ok(())
}

fn workspace_config_for(paths: &DataPaths) -> Result<crate::workspace_config::WorkspaceConfig> {
    let path = paths.workspace_config();
    crate::workspace_config::WorkspaceConfig::load_if_exists(&path)?.ok_or_else(|| {
        anyhow!(
            "no workspace config at {}; run `flowlist workspace init` first",
            path.display()
        )
    })
}

fn workspace_save_config(
    paths: &DataPaths,
    config: &mut crate::workspace_config::WorkspaceConfig,
) -> Result<()> {
    config.save(&paths.workspace_config())
}

fn workspace_resolve_projects(paths: &DataPaths, specs: &[String]) -> Result<BTreeSet<ProjectId>> {
    let store = Store::open(paths.clone()).context("opening the workspace library")?;
    let mut projects = BTreeSet::new();
    for spec in specs {
        projects.insert(crate::workspace::resolve_project_spec(store.db(), spec)?);
    }
    Ok(projects)
}

fn cmd_workspace(cli: &Cli, args: WorkspaceArgs, paint: &Paint) -> Result<()> {
    let paths = DataPaths::discover(cli.data_dir.clone()).context("locating the library")?;
    match args.command {
        WorkspaceCommand::Init(args) => {
            let config_path = paths.workspace_config();
            if config_path.is_file() {
                bail!(
                    "workspace config already exists at {}; remove it first to start over",
                    config_path.display()
                );
            }
            paths.ensure()?;
            let _store = Store::open(paths.clone()).context("opening the workspace library")?;
            let mut config = crate::workspace_config::WorkspaceConfig::new(args.name)?;
            config.save(&config_path)?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "config": config_path,
                        "workspace": config.public_value(),
                    }))?
                );
            } else {
                println!("{}", paint.bold("Flowlist Workspace created"));
                println!("  {}", paint.dim(&config.name));
                println!("  {}", paint.dim(&config_path.display().to_string()));
                println!(
                    "{}",
                    paint.dim(
                        "Next: add members, create a scoped token, then run `flowlist workspace serve`."
                    )
                );
            }
            Ok(())
        }
        WorkspaceCommand::Serve(args) => {
            let config_path = if let Some(path) = args.config.clone() {
                if args.token.is_some() || !args.projects.is_empty() {
                    bail!("--config cannot be combined with --token or --project");
                }
                Some(path)
            } else if args.token.is_none()
                && args.projects.is_empty()
                && paths.workspace_config().is_file()
            {
                Some(paths.workspace_config())
            } else {
                None
            };
            let managed = config_path.is_some();
            let options = crate::workspace::Options {
                port: args.port.unwrap_or(crate::workspace::DEFAULT_PORT),
                bind: args
                    .bind
                    .unwrap_or_else(|| crate::workspace::DEFAULT_BIND.to_string()),
                token: args.token.unwrap_or_default(),
                projects: args.projects,
                workspace_name: args.name,
                config: config_path.clone(),
            };
            let running = crate::workspace::start(&paths, options)?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "port": running.port,
                        "library": paths.root,
                        "config": config_path,
                        "mode": if managed { "managed" } else { "single-token" },
                    }))?
                );
            } else {
                println!("{}", paint.bold("Flowlist Workspace server"));
                println!("  {}", paint.dim(&paths.root.display().to_string()));
                println!("  Listening on port {}", running.port);
                if let Some(config) = &config_path {
                    println!("  Config {}", paint.dim(&config.display().to_string()));
                }
                println!(
                    "{}",
                    paint.dim("Scoped integration API only; personal libraries are not exposed.")
                );
            }
            running.wait();
            Ok(())
        }
        WorkspaceCommand::Member(args) => match args.command {
            WorkspaceMemberCommand::Add {
                actor_id,
                name,
                provider,
                role,
            } => {
                let mut config = workspace_config_for(&paths)?;
                let role: crate::workspace_config::MemberRole = role.parse()?;
                let actor =
                    flowlist_core::model::Actor::new(provider, actor_id, name.unwrap_or_default());
                let member = config.add_member(actor, role)?.clone();
                workspace_save_config(&paths, &mut config)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&member.public_value())?);
                } else {
                    println!(
                        "{} {} ({}) as {}",
                        paint.green("Member saved:"),
                        member.actor.display_name(),
                        paint.dim(&format!("{}:{}", member.actor.provider, member.actor.id)),
                        paint.bold(&member.role.to_string())
                    );
                }
                Ok(())
            }
            WorkspaceMemberCommand::List => {
                let config = workspace_config_for(&paths)?;
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "members": config.members.iter().map(|member| member.public_value()).collect::<Vec<_>>(),
                        }))?
                    );
                } else if config.members.is_empty() {
                    println!("{}", paint.dim("No workspace members mapped yet."));
                } else {
                    for member in &config.members {
                        println!(
                            "{}  {}  {}  {}",
                            member.actor.id,
                            paint.dim(&format!("{}:{}", member.actor.provider, member.actor.name)),
                            member.role,
                            member.status
                        );
                    }
                }
                Ok(())
            }
            WorkspaceMemberCommand::Remove { actor_id, provider } => {
                let mut config = workspace_config_for(&paths)?;
                let resolved = config.resolve_member_spec(&actor_id, Some(&provider))?;
                let member = config.remove_member(&provider, &resolved)?;
                workspace_save_config(&paths, &mut config)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&member.public_value())?);
                } else {
                    println!(
                        "{} {} ({})",
                        paint.green("Member removed:"),
                        member.actor.display_name(),
                        paint.dim(&format!("{}:{}", member.actor.provider, member.actor.id))
                    );
                }
                Ok(())
            }
        },
        WorkspaceCommand::Me(args) => {
            let mut config = workspace_config_for(&paths)?;
            if args.clear {
                config.clear_me();
                workspace_save_config(&paths, &mut config)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&json!({"actor": null}))?);
                } else {
                    println!("{}", paint.green("Cleared the local workspace actor."));
                }
                return Ok(());
            }
            if let Some(spec) = args.actor.as_deref() {
                let actor = config.resolve_actor(spec, args.provider.as_deref(), None)?;
                config.set_me(&actor)?;
                workspace_save_config(&paths, &mut config)?;
            }
            let current = config.me().cloned();
            let linked_until = config.linked_until();
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "actor": current,
                        "linked_until": linked_until.map(|at| at.to_rfc3339()),
                    }))?
                );
            } else if let Some(actor) = current {
                let suffix = linked_until
                    .map(|at| format!(" until {}", at.to_rfc3339()))
                    .unwrap_or_default();
                println!(
                    "{} {}{}",
                    paint.green("Workspace actor:"),
                    actor_detail_label(&actor),
                    paint.dim(&suffix)
                );
            } else {
                println!(
                    "{}",
                    paint.dim(
                        "No local workspace actor selected. Run `flowlist workspace me <ACTOR>`."
                    )
                );
            }
            Ok(())
        }
        WorkspaceCommand::HandoffKey(args) => {
            let mut config = workspace_config_for(&paths)?;
            let existing = config.handoff_secret().map(str::to_string);
            let secret = if args.rotate || existing.is_none() {
                let secret = config.rotate_handoff_secret();
                workspace_save_config(&paths, &mut config)?;
                secret
            } else {
                existing.expect("checked above")
            };
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "workspace_id": config.id,
                        "secret": secret,
                        "algorithm": "HMAC-SHA256",
                        "token_prefix": crate::workspace_handoff::TOKEN_PREFIX,
                    }))?
                );
            } else {
                println!("{}", paint.bold("Workspace handoff key"));
                println!("  Workspace {}", config.id);
                println!("  Secret {}", paint.bold(&secret));
                println!(
                    "{}",
                    paint.dim(
                        "Share this key only with the identity authority; keep workspace.json private."
                    )
                );
            }
            Ok(())
        }
        WorkspaceCommand::HandoffToken(args) => {
            let config = workspace_config_for(&paths)?;
            let actor = config.resolve_actor(&args.actor, args.provider.as_deref(), None)?;
            if config.active_member(&actor).is_none() {
                bail!(
                    "actor {} ({}) is not an active workspace member",
                    actor.id,
                    actor.provider
                );
            }
            let secret = config.handoff_secret().ok_or_else(|| {
                anyhow!(
                    "workspace has no handoff signing key; run `flowlist workspace handoff-key --rotate`"
                )
            })?;
            let minutes = flowlist_core::parse::parse_duration(args.ttl.trim())? as i64;
            let token =
                crate::workspace_handoff::issue_handoff_token(secret, &config.id, &actor, minutes)?;
            let expires_at = now() + Duration::minutes(minutes);
            let url = crate::workspace_handoff::link_url(&token);
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "workspace_id": config.id,
                        "token": token,
                        "url": url,
                        "actor": actor,
                        "expires_at": expires_at.to_rfc3339(),
                    }))?
                );
            } else {
                println!(
                    "{} {} {}",
                    paint.green("Handoff token for"),
                    actor_detail_label(&actor),
                    paint.dim(&format!("(valid until {})", expires_at.to_rfc3339()))
                );
                println!("  {}", paint.bold(&token));
                println!("  {}", paint.dim(&url));
            }
            Ok(())
        }
        WorkspaceCommand::Link(args) => {
            let mut config = workspace_config_for(&paths)?;
            let raw = crate::workspace_handoff::token_from_url(&args.token)
                .unwrap_or_else(|| args.token.trim().to_string());
            let verified = crate::workspace_handoff::link_config(&mut config, &raw)?;
            workspace_save_config(&paths, &mut config)?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "workspace_id": config.id,
                        "actor": verified.actor,
                        "expires_at": verified.expires_at.to_rfc3339(),
                    }))?
                );
            } else {
                println!(
                    "{} {} {}",
                    paint.green("Linked workspace actor"),
                    actor_detail_label(&verified.actor),
                    paint.dim(&format!("until {}", verified.expires_at.to_rfc3339()))
                );
            }
            Ok(())
        }
        WorkspaceCommand::Token(args) => match args.command {
            WorkspaceTokenCommand::Create {
                name,
                projects,
                scopes,
            } => {
                let mut config = workspace_config_for(&paths)?;
                let projects = workspace_resolve_projects(&paths, &projects)?;
                let scopes: BTreeSet<crate::workspace_config::TokenScope> = if scopes.is_empty() {
                    crate::workspace_config::TokenScope::ALL
                        .into_iter()
                        .collect()
                } else {
                    scopes
                        .iter()
                        .map(|scope| scope.parse())
                        .collect::<Result<_>>()?
                };
                let (token, raw) = config.add_token(&name, scopes, projects)?;
                workspace_save_config(&paths, &mut config)?;
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "token": raw,
                            "token_id": token.id,
                            "name": token.name,
                            "hint": token.token_hint,
                            "scopes": token.scopes,
                            "projects": token.projects,
                        }))?
                    );
                } else {
                    println!(
                        "{} {} {}",
                        paint.green("Created workspace token"),
                        paint.bold(&token.name),
                        paint.dim(&format!("({})", token.id))
                    );
                    println!("  {}", paint.bold(&raw));
                    println!(
                        "{}",
                        paint.dim(
                            "Store this secret now; only its hash is saved in workspace.json."
                        )
                    );
                    println!(
                        "  Scopes: {}",
                        token
                            .scopes
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
                Ok(())
            }
            WorkspaceTokenCommand::List => {
                let config = workspace_config_for(&paths)?;
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "tokens": config.tokens.iter().map(|token| token.public_value()).collect::<Vec<_>>(),
                        }))?
                    );
                } else if config.tokens.is_empty() {
                    println!("{}", paint.dim("No workspace tokens yet."));
                } else {
                    for token in &config.tokens {
                        let status = if token.is_active() {
                            paint.green("active")
                        } else {
                            paint.dim("revoked")
                        };
                        println!(
                            "{}  {}  {}  {}  {}",
                            token.id,
                            token.name,
                            token.token_hint,
                            status,
                            token
                                .scopes
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(",")
                        );
                    }
                }
                Ok(())
            }
            WorkspaceTokenCommand::Revoke { token } => {
                let mut config = workspace_config_for(&paths)?;
                let revoked = config.revoke_token(&token)?;
                workspace_save_config(&paths, &mut config)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&revoked.public_value())?);
                } else {
                    println!(
                        "{} {} ({})",
                        paint.green("Revoked workspace token"),
                        revoked.name,
                        paint.dim(&revoked.id)
                    );
                }
                Ok(())
            }
        },
        WorkspaceCommand::Webhook(args) => match args.command {
            WorkspaceWebhookCommand::Add {
                url,
                secret,
                projects,
                events,
            } => {
                let mut config = workspace_config_for(&paths)?;
                let projects = workspace_resolve_projects(&paths, &projects)?;
                let events: BTreeSet<crate::workspace_config::WebhookEvent> = events
                    .iter()
                    .map(|event| event.parse())
                    .collect::<Result<_>>()?;
                let (endpoint, secret) = config.add_webhook(&url, secret, events, projects)?;
                workspace_save_config(&paths, &mut config)?;
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "webhook": endpoint.public_value(),
                            "secret": secret,
                        }))?
                    );
                } else {
                    println!(
                        "{} {}",
                        paint.green("Registered webhook"),
                        paint.bold(&endpoint.id)
                    );
                    println!("  {}", endpoint.url);
                    println!("  Secret {}", paint.bold(&secret));
                    println!(
                        "{}",
                        paint
                            .dim("Store this signing secret now; `webhook list` never reveals it.")
                    );
                }
                Ok(())
            }
            WorkspaceWebhookCommand::List => {
                let config = workspace_config_for(&paths)?;
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "webhooks": config.webhooks.iter().map(|webhook| webhook.public_value()).collect::<Vec<_>>(),
                        }))?
                    );
                } else if config.webhooks.is_empty() {
                    println!("{}", paint.dim("No workspace webhooks yet."));
                } else {
                    for webhook in &config.webhooks {
                        println!(
                            "{}  {}  {}  {}",
                            webhook.id,
                            webhook.url,
                            webhook
                                .events
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(","),
                            if webhook.active {
                                paint.green("active")
                            } else {
                                paint.dim("inactive")
                            }
                        );
                    }
                }
                Ok(())
            }
            WorkspaceWebhookCommand::Remove { webhook } => {
                let mut config = workspace_config_for(&paths)?;
                let removed = config.remove_webhook(&webhook)?;
                workspace_save_config(&paths, &mut config)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&removed.public_value())?);
                } else {
                    println!(
                        "{} {} {}",
                        paint.green("Removed webhook"),
                        removed.id,
                        paint.dim(&removed.url)
                    );
                }
                Ok(())
            }
        },
        WorkspaceCommand::Deliveries(args) => {
            let path = paths.workspace_deliveries();
            let records = crate::workspace_webhook::read_deliveries(&path)?;
            let mut filtered: Vec<_> = records
                .iter()
                .filter(|record| {
                    !args.failed
                        || record.status == crate::workspace_webhook::DeliveryStatus::Failed
                })
                .collect();
            filtered.sort_by(|left, right| right.created_at.cmp(&left.created_at));
            filtered.truncate(args.limit);
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "path": path,
                        "deliveries": filtered.iter().map(|record| record.public_value()).collect::<Vec<_>>(),
                    }))?
                );
            } else if filtered.is_empty() {
                println!("{}", paint.dim("No webhook deliveries recorded."));
            } else {
                for record in filtered {
                    println!(
                        "{}  {}  {}  attempts {}/{}  {}",
                        record.id,
                        record.event,
                        record.status.slug(),
                        record.attempts,
                        record.max_attempts,
                        record
                            .last_error
                            .as_deref()
                            .unwrap_or(record.last_status.map(|_| "ok").unwrap_or(""))
                    );
                }
            }
            Ok(())
        }
        WorkspaceCommand::Show => {
            let config = workspace_config_for(&paths)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&config.public_value())?);
            } else {
                println!("{}", paint.bold(&config.name));
                println!(
                    "  {}",
                    paint.dim(&format!(
                        "id {}  config {}",
                        config.id,
                        paths.workspace_config().display()
                    ))
                );
                println!(
                    "  {} member(s), {} token(s), {} webhook(s)",
                    config.members.len(),
                    config.tokens.len(),
                    config.webhooks.len()
                );
            }
            Ok(())
        }
    }
}

fn print_serve_status(paths: &DataPaths, paint: &Paint) -> Result<()> {
    let agent = crate::serve::agent::installed();
    let healthy = crate::serve::agent::healthy();
    let running = crate::serve::running(&paths.root);
    if let Some(info) = running {
        let remaining = (info.pairing_expires_at - Utc::now().timestamp()).max(0);
        println!(
            "{} port {} {}",
            paint.green("Running"),
            info.port,
            paint.dim(&format!("(pairing code valid {}m)", remaining / 60))
        );
        println!("  Pairing code {}", paint.bold(&info.pairing_code));
        crate::serve::print_addresses(info.port);
    } else {
        println!("{}", paint.dim("Not running."));
    }
    println!(
        "  Login agent: {}",
        if !agent {
            paint.dim("not installed")
        } else if healthy {
            paint.green("installed")
        } else {
            paint.yellow("installed, but its app is missing — run --install-agent again")
        }
    );
    Ok(())
}

fn cmd_uninstall_cli(paint: &Paint) -> Result<()> {
    let removed =
        crate::cli_install::remove().map_err(|error| runtime_error(anyhow!("{error}")))?;
    if removed.is_empty() {
        inform!("{}", paint.dim("No flowlist command was installed."));
    } else {
        for path in removed {
            inform!("{} {}", paint.green("Removed"), path.display());
        }
    }
    Ok(())
}

fn cmd_uninstall(cli: &Cli, args: UninstallArgs, paint: &Paint) -> Result<()> {
    if !args.keep_data && !args.purge_data {
        bail!("choose --keep-data or --purge-data");
    }
    let root = DataPaths::discover(cli.data_dir.clone())
        .context("locating the library")?
        .root;
    let plan = crate::uninstall::plan(args.purge_data, &root);
    for line in crate::uninstall::describe(&plan) {
        inform!("{line}");
    }
    if args.dry_run {
        return Ok(());
    }
    if !args.yes {
        if !std::io::stdin().is_terminal() {
            bail!("refusing to uninstall without --yes in a non-interactive shell");
        }
        print!("Type 'uninstall' to continue: ");
        std::io::Write::flush(&mut std::io::stdout())?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if answer.trim() != "uninstall" {
            bail!("cancelled");
        }
    }
    crate::uninstall::schedule(&plan).map_err(|error| runtime_error(anyhow!("{error}")))?;
    inform!(
        "{}",
        paint.green("Flowlist is closing and the selected files will be removed.")
    );
    Ok(())
}

fn start_gui(cli: &Cli) -> Result<()> {
    #[cfg(feature = "gui")]
    {
        let paths = DataPaths::discover(cli.data_dir.clone())?;
        crate::gui::run(paths, cli.open_task.clone(), cli.open_email.clone())
    }
    #[cfg(not(feature = "gui"))]
    {
        let _ = cli;
        bail!(
            "this build was compiled without the GUI feature; use `cargo run` without --no-default-features"
        )
    }
}

fn open_store(cli: &Cli) -> Result<Store> {
    open_store_with_session(cli, true)
}

fn open_store_locked(cli: &Cli) -> Result<Store> {
    open_store_with_session(cli, false)
}

fn open_store_with_session(cli: &Cli, use_session: bool) -> Result<Store> {
    let paths = DataPaths::discover(cli.data_dir.clone()).context("locating the library")?;
    let mut store = Store::open(paths).context("opening the library")?;
    if use_session && store.has_vault() && !store.is_unlocked() {
        if let Some(encoded) = crate::secrets::cli_session(&store.paths().root)
            && let Ok(key) = flowlist_core::vault::VaultKey::from_base64(&encoded)
        {
            let _ = store.unlock_with_key(&key);
        }
    }
    if let Some(warning) = store.warning() {
        eprintln!("\x1b[33mwarning:\x1b[0m {warning}");
    }
    Ok(store)
}

fn optional_workspace_config(
    paths: &DataPaths,
) -> Option<crate::workspace_config::WorkspaceConfig> {
    crate::workspace_config::WorkspaceConfig::load_if_exists(&paths.workspace_config())
        .ok()
        .flatten()
}

fn resolve_cli_actor(
    cli: &Cli,
    config: Option<&crate::workspace_config::WorkspaceConfig>,
) -> Result<Option<Actor>> {
    if let Some(spec) = cli
        .actor
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let actor = match config {
            Some(config) => {
                let actor = config.resolve_actor(spec, None, None)?;
                if config.active_member(&actor).is_none() {
                    bail!(
                        "actor {} ({}) is not an active workspace member",
                        actor.id,
                        actor.provider
                    );
                }
                actor
            }
            None => crate::workspace_config::parse_actor_spec(spec, None, None)?,
        };
        return Ok(Some(actor));
    }
    Ok(config.and_then(|config| config.me().cloned()))
}

fn resolve_actor_arg(
    value: &str,
    config: Option<&crate::workspace_config::WorkspaceConfig>,
    current: Option<&Actor>,
) -> Result<Actor> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("me") {
        return current.cloned().ok_or_else(|| {
            anyhow!(
                "no workspace actor selected; run `flowlist workspace me <ACTOR>` or pass --actor"
            )
        });
    }
    match config {
        Some(config) => {
            let actor = config.resolve_actor(value, None, None)?;
            if config.active_member(&actor).is_none() {
                bail!(
                    "actor {} ({}) is not an active workspace member",
                    actor.id,
                    actor.provider
                );
            }
            Ok(actor)
        }
        None => crate::workspace_config::parse_actor_spec(value, None, None),
    }
}

fn parse_external_ref_arg(
    value: &str,
    url: Option<&str>,
    summary: Option<&str>,
) -> Result<ExternalRef> {
    let clean = value.trim();
    if clean.is_empty() {
        bail!("external reference cannot be empty");
    }
    let mut reference: ExternalRef = if clean.starts_with('{') {
        serde_json::from_str(clean).context("external reference must be a JSON object")?
    } else {
        let mut parts = clean.splitn(4, ':');
        let provider = parts.next().unwrap_or("").trim();
        let workspace_id = parts.next().unwrap_or("").trim();
        let entity_type = parts.next().unwrap_or("").trim();
        let entity_id = parts.next().unwrap_or("").trim();
        if provider.is_empty()
            || workspace_id.is_empty()
            || entity_type.is_empty()
            || entity_id.is_empty()
        {
            bail!(
                "--external-ref expects a JSON object or provider:workspace_id:entity_type:entity_id"
            );
        }
        ExternalRef {
            provider: provider.to_string(),
            workspace_id: workspace_id.to_string(),
            company_id: None,
            entity_type: entity_type.to_string(),
            entity_id: entity_id.to_string(),
            url: None,
            summary: None,
        }
    };
    if let Some(url) = url {
        reference.url = Some(url.trim().to_string()).filter(|value| !value.is_empty());
    }
    if let Some(summary) = summary {
        reference.summary = Some(summary.trim().to_string()).filter(|value| !value.is_empty());
    }
    reference.validate()?;
    Ok(reference)
}

fn filter_groups_by_assignee(
    db: &Db,
    groups: Vec<Group>,
    spec: &str,
    config: Option<&crate::workspace_config::WorkspaceConfig>,
    current: Option<&Actor>,
) -> Result<Vec<Group>> {
    let spec = spec.trim();
    enum Filter {
        Unassigned,
        Actor(Actor),
    }
    let filter = if spec.eq_ignore_ascii_case("unassigned") || spec.eq_ignore_ascii_case("none") {
        Filter::Unassigned
    } else if spec.eq_ignore_ascii_case("me") {
        let actor = current.cloned().ok_or_else(|| {
            anyhow!(
                "no workspace actor selected; run `flowlist workspace me <ACTOR>` or pass --actor"
            )
        })?;
        Filter::Actor(actor)
    } else {
        Filter::Actor(resolve_actor_arg(spec, config, current)?)
    };
    Ok(groups
        .into_iter()
        .filter_map(|mut group| {
            group.rows.retain(|row| {
                db.tasks.get(&row.id).is_some_and(|task| match &filter {
                    Filter::Unassigned => task.assignee.is_none(),
                    Filter::Actor(actor) => task
                        .assignee
                        .as_ref()
                        .is_some_and(|value| value.same_actor(actor)),
                })
            });
            (!group.rows.is_empty()).then_some(group)
        })
        .collect())
}

fn actor_detail_label(actor: &Actor) -> String {
    if actor.name.trim().is_empty() {
        format!("{}:{}", actor.provider, actor.id)
    } else {
        format!("{} ({}:{})", actor.name, actor.provider, actor.id)
    }
}

fn external_ref_detail_label(reference: &ExternalRef) -> String {
    let mut parts = vec![format!(
        "{}:{}:{}:{}",
        reference.provider, reference.workspace_id, reference.entity_type, reference.entity_id
    )];
    if let Some(company) = reference.company_id {
        parts.push(format!("company {company}"));
    }
    if let Some(summary) = reference
        .summary
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        parts.push(summary.to_string());
    }
    if let Some(url) = reference.url.as_deref().filter(|value| !value.is_empty()) {
        parts.push(url.to_string());
    }
    parts.join(" · ")
}

fn cmd_unlock(cli: &Cli, args: UnlockArgs, paint: &Paint) -> Result<()> {
    let paths = DataPaths::discover(cli.data_dir.clone()).context("locating the library")?;
    let mut store = Store::open(paths.clone()).context("opening the library")?;
    if store.warning().is_some() {
        // Warnings are non-fatal; keep stderr clean for scripts.
    }
    if !store.has_vault() {
        bail!("No locked folders or projects are set up.");
    }
    if args.recovery
        && store
            .vault()
            .is_some_and(|vault| vault.recovery_wrapped_key.is_none())
    {
        bail!("This library has no recovery key.");
    }
    let secret = if args.recovery {
        rpassword::prompt_password("Recovery key: ").context("could not read the recovery key")?
    } else {
        rpassword::prompt_password("Passphrase: ").context("could not read the passphrase")?
    };
    let clean = |error: flowlist_core::Error| {
        let text = error.to_string();
        anyhow!(
            text.strip_prefix("Invalid operation: ")
                .unwrap_or(&text)
                .to_string()
        )
    };
    let outcome = if args.recovery {
        store.unlock_recovery(&secret).map_err(clean)?
    } else {
        store.unlock(&secret).map_err(clean)?
    };
    let minutes = flowlist_core::parse::parse_duration(args.duration.trim())
        .map_err(|error| anyhow!("--for: {error}"))? as u64;
    if minutes == 0 {
        bail!("--for must be longer than zero");
    }
    let key = store
        .vault_key()
        .ok_or_else(|| anyhow!("the vault did not unlock"))?
        .to_base64();
    crate::secrets::set_cli_session(&paths.root, &key, minutes)
        .map_err(|error| anyhow!("{error}"))?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "unlocked": true,
                "folders": outcome.folders,
                "projects": outcome.projects,
                "tasks": outcome.tasks,
                "minutes": minutes,
            }))?
        );
    } else {
        let mut parts = Vec::new();
        let plural = |count: usize, one: &str, many: &str| {
            if count == 1 {
                format!("{count} {one}")
            } else {
                format!("{count} {many}")
            }
        };
        if outcome.folders > 0 {
            parts.push(plural(outcome.folders, "folder", "folders"));
        }
        if outcome.projects > 0 {
            parts.push(plural(outcome.projects, "project", "projects"));
        }
        if outcome.tasks > 0 {
            parts.push(plural(outcome.tasks, "task", "tasks"));
        }
        if parts.is_empty() {
            parts.push("locked items".to_string());
        }
        inform!(
            "{} {} for {} minute{}.",
            paint.green("Unlocked"),
            parts.join(", "),
            minutes,
            if minutes == 1 { "" } else { "s" }
        );
    }
    Ok(())
}

fn cmd_lock(cli: &Cli, args: LockArgs, paint: &Paint) -> Result<()> {
    let paths = DataPaths::discover(cli.data_dir.clone()).context("locating the library")?;
    if args.reset {
        if !args.yes {
            bail!(
                "flowlist lock --reset permanently deletes locked items and cannot be undone. Pass --yes to confirm."
            );
        }
        let mut store = open_store_locked(cli)?;
        let removed = store.reset_lock()?;
        crate::secrets::clear_cli_session(&paths.root);
        crate::secrets::delete_vault_key(&paths.root);
        if cli.json {
            inform!(
                "{}",
                serde_json::to_string_pretty(&json!({"reset": true, "deleted": removed}))?
            );
        } else {
            inform!(
                "{} {} locked item{} and removed the lock.",
                paint.green("Deleted"),
                removed,
                if removed == 1 { "" } else { "s" }
            );
        }
        return Ok(());
    }
    crate::secrets::clear_cli_session(&paths.root);
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({"locked": true}))?
        );
    } else {
        inform!("{}", paint.green("Locked."));
    }
    Ok(())
}

// ------------------------------------------------------------------ commands

fn parse_custom_notification(
    db: &Db,
    text: &str,
    reference: chrono::DateTime<Utc>,
) -> Result<Stamp> {
    let stamp = parse_stamp(text, reference)?;
    if stamp.has_time {
        return Ok(stamp);
    }
    let time = db
        .settings
        .default_custom_notification_time
        .unwrap_or_else(|| chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap());
    Ok(stamp.with_time(time))
}

fn task_from_add_args(
    cli: &Cli,
    store: &Store,
    args: AddArgs,
) -> Result<flowlist_core::command::NewTask> {
    let mut text = args.text.join(" ");
    if args.stdin {
        if !text.trim().is_empty() {
            bail!("choose a text argument or --stdin, not both");
        }
        if std::io::stdin().is_terminal() {
            bail!("--stdin needs piped text");
        }
        let mut buffer = String::new();
        std::io::stdin().read_to_string(&mut buffer)?;
        text = one_line(&buffer)?;
    } else if text.trim().is_empty() && !std::io::stdin().is_terminal() {
        let mut buffer = String::new();
        std::io::stdin().read_to_string(&mut buffer)?;
        text = one_line(&buffer)?;
    }
    if text.trim().is_empty() {
        bail!("no task text provided");
    }
    let reference = now();
    let mut entry = parse_quick(&text, reference)?;
    if let Some(project) = args.project {
        entry.project_path = Some(project);
    }
    entry.tag_paths.extend(args.tags);
    if let Some(due) = args.due {
        entry.due = Some(parse_stamp(&due, reference)?);
    }
    if let Some(planned) = args.planned {
        entry.planned = Some(parse_stamp(&planned, reference)?);
    }
    if let Some(defer) = args.defer {
        entry.defer = Some(parse_stamp(&defer, reference)?);
    }
    if let Some(estimate) = args.estimate {
        entry.estimate_min = Some(parse_duration(&estimate)?);
    }
    if let Some(repeat) = args.repeat {
        entry.repeat = Some(parse_repeat(&repeat, reference)?);
    }
    if args.flag {
        entry.flagged = true;
    }
    if let Some(note) = args.note {
        if !entry.notes.is_empty() {
            entry.notes.push('\n');
        }
        entry.notes.push_str(&note);
    }
    let settings = store.db().settings.clone();
    if let Some(stamp) = entry.due {
        entry.due = Some(with_default_time(stamp, settings.default_due_time));
    }
    if let Some(stamp) = entry.defer {
        entry.defer = Some(with_default_time(stamp, settings.default_defer_time));
    }
    let mut task = entry.into_new_task();
    if let Some(priority) = &args.priority {
        task.priority = Some(parse_priority(priority)?);
    }
    task.attachments = args
        .attachments
        .iter()
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
        .collect();
    if let Some(parent) = args.parent {
        task.parent = Some(store.db().resolve_task(&parent)?);
    }
    if let Some(alerts) = args.alerts {
        task.alerts = if alerts.eq_ignore_ascii_case("none") {
            Vec::new()
        } else {
            TaskAlert::parse_list(&alerts).map_err(|error| anyhow!(error))?
        };
    }
    for slug in &args.remove_notifications {
        let kind = DefaultNotification::from_slug(slug)
            .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
        task.removed_notifications.insert(kind);
    }
    for value in &args.custom_notifications {
        let stamp = parse_custom_notification(store.db(), value, reference)?;
        if !task
            .custom_notifications
            .iter()
            .any(|existing| existing.instant() == stamp.instant())
        {
            task.custom_notifications.push(stamp);
        }
    }
    task.custom_notifications
        .sort_by_key(|stamp| stamp.instant());
    if args.fullscreen {
        task.fullscreen_reminder = true;
    }
    if args.completed {
        task.completed = true;
        task.completed_at = Some(reference);
    }
    if let Some(depends) = &args.depends {
        task.depends = parse_dependency_ids(store.db(), depends)?;
    }
    if !args.udas.is_empty() {
        task.udas = parse_uda_pairs(&args.udas)?;
    }
    let workspace_config = optional_workspace_config(store.paths());
    let current_actor = resolve_cli_actor(cli, workspace_config.as_ref())?;
    if let Some(value) = &args.assignee
        && !value.trim().eq_ignore_ascii_case("none")
    {
        task.assignee = Some(resolve_actor_arg(
            value,
            workspace_config.as_ref(),
            current_actor.as_ref(),
        )?);
    }
    if let Some(value) = &args.external_ref {
        if !value.trim().eq_ignore_ascii_case("none") {
            task.external_ref = Some(parse_external_ref_arg(
                value,
                args.external_ref_url.as_deref(),
                args.external_ref_summary.as_deref(),
            )?);
        }
    } else if args.external_ref_url.is_some() || args.external_ref_summary.is_some() {
        bail!("--external-ref-url and --external-ref-summary require --external-ref");
    }
    if let Some(actor) = &current_actor {
        task.created_by = Some(actor.clone());
        task.updated_by = Some(actor.clone());
    }
    Ok(task)
}

fn cmd_add(cli: &Cli, args: AddArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let task = task_from_add_args(cli, &store, args)?;
    let outcome = store.execute(CoreCommand::CreateTask(task))?;
    let created = outcome
        .created
        .first()
        .cloned()
        .ok_or_else(|| runtime_error(anyhow!("the task was not created")))?;
    let id = store.db().resolve_task(&created)?;

    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&render::task_value(store.db(), &id))?
        );
    } else {
        let task = &store.db().tasks[&id];
        inform!(
            "{} {}  {}",
            paint.green("Added"),
            paint.cyan(task.id.short()),
            paint.bold(&task.title)
        );
    }
    Ok(())
}

/// One task's text from a pipe; a tree there is a `paste`, not an `add`.
fn one_line(text: &str) -> Result<String> {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if lines.len() > 1 {
        bail!("that is an outline; use `flowlist paste` for a tree of tasks");
    }
    Ok(lines
        .first()
        .map(|line| line.trim().to_string())
        .unwrap_or_default())
}

fn cmd_paste(cli: &Cli, args: PasteArgs, paint: &Paint) -> Result<()> {
    if args.project.is_some() && args.parent.is_some() {
        bail!("choose either --project or --parent, not both");
    }
    let text = match args.file.as_deref() {
        Some(path) if path != std::path::Path::new("-") => std::fs::read_to_string(path)
            .with_context(|| format!("could not read {}", path.display()))?,
        _ => {
            if std::io::stdin().is_terminal() {
                bail!("no outline on stdin; pipe one in or pass --file");
            }
            let mut buffer = String::new();
            std::io::stdin().read_to_string(&mut buffer)?;
            buffer
        }
    };
    let items = flowlist_core::outline::parse_outline(&text);
    if items.is_empty() {
        bail!("no tasks in that text");
    }
    if args.dry_run {
        for item in &items {
            println!("{}{}", "  ".repeat(item.depth), item.title);
        }
        return Ok(());
    }

    let mut tasks = flowlist_core::outline::new_tasks(&text);
    let mut store = open_store(cli)?;
    let parent = match &args.parent {
        Some(id) => Some(store.db().resolve_task(id)?),
        None => None,
    };
    for task in &mut tasks {
        if task.parent.is_some() {
            continue;
        }
        task.parent = parent.clone();
        if parent.is_none()
            && let Some(project) = &args.project
        {
            task.project_path = Some(project.clone());
        }
        for tag in &args.tags {
            if !task.tag_paths.contains(tag) {
                task.tag_paths.push(tag.clone());
            }
        }
    }
    let outcome = store.execute(CoreCommand::CreateTasks(tasks))?;
    let added = outcome.created.len();
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "label": outcome.label,
                "created": outcome.created,
                "added": added,
            }))?
        );
    } else {
        let destination = match (&args.project, &parent) {
            (Some(project), _) => format!(" to {project}"),
            (None, None) => " to Inbox".to_string(),
            (None, Some(id)) => format!(
                " under {}",
                store
                    .db()
                    .tasks
                    .get(id)
                    .map(|task| task.title.as_str())
                    .unwrap_or("the parent task")
            ),
        };
        inform!(
            "{}",
            paint.green(&format!(
                "Added {added} {}{destination}",
                if added == 1 { "task" } else { "tasks" }
            ))
        );
    }
    Ok(())
}

fn print_column_help() {
    println!("Columns, painted in the order you list them (task is required):");
    for (name, description) in [
        ("id", "short task id"),
        ("task", "status, indent and title"),
        ("project", "project path"),
        ("tags", "#tag paths"),
        ("due", "due date"),
        ("defer", "defer date"),
        ("planned", "planned date"),
        ("est", "estimate"),
        ("priority", "low, medium or high"),
        ("flag", "! when flagged"),
        ("urgency", "computed urgency score"),
        ("uda:<name>", "a user-defined attribute value"),
    ] {
        println!("  {name:<9} {description}");
    }
    println!();
    println!("Presets: default, minimal, all");
    println!("Default: export FLOWLIST_TABLE_COLUMNS=task,due,est");
}

fn cmd_list(cli: &Cli, args: ListArgs, paint: &Paint) -> Result<()> {
    if let Some(spec) = &args.columns
        && matches!(spec.trim().to_lowercase().as_str(), "help" | "columns")
    {
        print_column_help();
        return Ok(());
    }
    let mut store = open_store(cli)?;
    store.refresh()?;
    let at = now();
    let workspace_config = optional_workspace_config(store.paths());
    let current_actor = resolve_cli_actor(cli, workspace_config.as_ref())?;
    let db = store.db();
    let context = active_context_node(store.paths(), db)?;
    let sort_spec = args.sort.trim().to_ascii_lowercase();
    let uda_sort = sort_spec
        .strip_prefix("uda.")
        .or_else(|| sort_spec.strip_prefix("uda:"))
        .map(str::to_string);

    if args.review {
        let mut ids = query::review_projects(db, at);
        if let Some(project) = &args.project {
            let wanted = db
                .find_project_by_path(project)
                .or_else(|| db.find_project_by_name(project))
                .ok_or_else(|| anyhow!("project not found: {project}"))?;
            ids.retain(|id| id == &wanted);
        }
        if let Some(folder) = &args.folder {
            let folder = db
                .find_folder_path(folder)
                .ok_or_else(|| anyhow!("folder not found: {folder}"))?;
            ids.retain(|id| db.project_is_in_folder(id, &folder, true));
        }
        if let Some(query_text) = &args.search {
            let needle = query_text.to_lowercase();
            ids.retain(|id| {
                db.project_path(id).to_lowercase().contains(&needle)
                    || db
                        .projects
                        .get(id)
                        .is_some_and(|project| project.name.to_lowercase().contains(&needle))
            });
        }
        if let Some(limit) = args.limit {
            ids.truncate(limit);
        }
        if args.ids_only && args.count {
            bail!("choose --ids-only or --count, not both");
        }
        if args.ids_only {
            let ids: Vec<&str> = ids.iter().map(|id| id.short()).collect();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&json!(ids))?);
            } else {
                for id in ids {
                    println!("{id}");
                }
            }
            return Ok(());
        }
        if args.count {
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"count": ids.len()}))?
                );
            } else {
                println!("{}", ids.len());
            }
            return Ok(());
        }
        let json_output = cli.json
            || args
                .format
                .as_deref()
                .is_some_and(|format| format.eq_ignore_ascii_case("json"));
        if json_output {
            println!(
                "{}",
                serde_json::to_string_pretty(&render::project_values(db, &ids))?
            );
        } else if ids.is_empty() {
            println!("{}", paint.dim("No projects are due for review."));
        } else {
            println!("{}", paint.bold("Review"));
            for id in &ids {
                let project = &db.projects[id];
                println!(
                    "  {}  {}  {}",
                    paint.cyan(project.id.short()),
                    project.name,
                    paint.dim(&project.next_review.format("%b %-d").to_string())
                );
            }
        }
        return Ok(());
    }

    let builtin_view = if args.trash {
        Some(BuiltinPerspective::Trash)
    } else if args.today {
        Some(BuiltinPerspective::Today)
    } else if args.changed {
        Some(BuiltinPerspective::Changed)
    } else if args.fullscreen {
        Some(BuiltinPerspective::Fullscreen)
    } else if args.attachments {
        Some(BuiltinPerspective::Attachments)
    } else if args.archive {
        Some(BuiltinPerspective::Archive)
    } else if args.forecast {
        Some(BuiltinPerspective::Forecast)
    } else if args.inbox && !args.include_completed && !args.completed {
        Some(BuiltinPerspective::Inbox)
    } else {
        None
    };

    let groups: Vec<Group> = if let Some(view) = builtin_view {
        let mut groups = query::view(db, view, at);
        let mut conditions: Vec<Condition> = Vec::new();
        if args.inbox && !matches!(view, BuiltinPerspective::Inbox) {
            conditions.push(Condition::InInbox);
        }
        if args.flagged {
            conditions.push(Condition::Flagged { value: true });
        }
        if args.completed {
            conditions.push(Condition::Status {
                value: TaskStatus::Completed,
            });
        }
        for tag in &args.tag {
            let id = resolve_tag(db, tag)?;
            conditions.push(Condition::Tag {
                id,
                include_children: true,
            });
        }
        if let Some(project) = &args.project {
            let id = db
                .find_project_by_path(project)
                .or_else(|| db.find_project_by_name(project))
                .ok_or_else(|| anyhow!("project not found: {project}"))?;
            conditions.push(Condition::Project { id });
        }
        if let Some(folder) = &args.folder {
            let id = db
                .find_folder_path(folder)
                .ok_or_else(|| anyhow!("folder not found: {folder}"))?;
            conditions.push(Condition::Folder {
                id,
                include_children: true,
            });
        }
        if args.available {
            conditions.push(Condition::Status {
                value: TaskStatus::Available,
            });
        }
        if let Some(due) = &args.due {
            conditions.push(Condition::Due {
                window: parse_due_window(due, at)?,
            });
        }
        if let Some(planned) = &args.planned {
            conditions.push(Condition::Planned {
                window: parse_due_window(planned, at)?,
            });
        }
        if let Some(priority) = &args.priority {
            conditions.push(Condition::Priority {
                value: parse_priority(priority)?,
            });
        }
        if !conditions.is_empty() {
            let filter = FilterNode::all_conditions(conditions);
            groups = filter_groups_by_node(db, groups, &filter, at);
        }
        if let Some(group) = &args.group {
            let group_by = parse_group(group)?;
            let sort = if uda_sort.is_some() {
                SortBy::Manual
            } else {
                parse_sort(&args.sort)?
            };
            groups = query::regroup_sorted(db, groups, sort, group_by, at);
        } else if args.sort != "manual" || uda_sort.is_some() {
            let sort = if uda_sort.is_some() {
                SortBy::Manual
            } else {
                parse_sort(&args.sort)?
            };
            for group in &mut groups {
                query::sort::sort_rows(db, &mut group.rows, sort);
            }
        }
        groups
    } else if let Some(perspective) = &args.perspective {
        let id = resolve_perspective(db, perspective)?;
        query::custom(db, &db.perspectives[&id], at)
    } else {
        let mut conditions: Vec<Condition> = Vec::new();
        let mut show_completed = args.include_completed;
        if args.inbox {
            conditions.push(Condition::InInbox);
        }
        if args.flagged {
            conditions.push(Condition::Flagged { value: true });
        }
        if args.completed {
            conditions.push(Condition::Status {
                value: TaskStatus::Completed,
            });
            show_completed = true;
        }
        for tag in &args.tag {
            let id = resolve_tag(db, tag)?;
            conditions.push(Condition::Tag {
                id,
                include_children: true,
            });
        }
        if let Some(project) = &args.project {
            let id = db
                .find_project_by_path(project)
                .or_else(|| db.find_project_by_name(project))
                .ok_or_else(|| anyhow!("project not found: {project}"))?;
            conditions.push(Condition::Project { id });
        }
        if let Some(folder) = &args.folder {
            let id = db
                .find_folder_path(folder)
                .ok_or_else(|| anyhow!("folder not found: {folder}"))?;
            conditions.push(Condition::Folder {
                id,
                include_children: true,
            });
        }
        if args.available {
            conditions.push(Condition::Status {
                value: TaskStatus::Available,
            });
        }
        if let Some(due) = &args.due {
            conditions.push(Condition::Due {
                window: parse_due_window(due, at)?,
            });
        }
        if let Some(planned) = &args.planned {
            conditions.push(Condition::Planned {
                window: parse_due_window(planned, at)?,
            });
        }
        if let Some(priority) = &args.priority {
            conditions.push(Condition::Priority {
                value: parse_priority(priority)?,
            });
        }
        let filter = FilterNode::all_conditions(conditions);
        let sort = if uda_sort.is_some() {
            SortBy::Manual
        } else {
            parse_sort(&args.sort)?
        };
        let group_by = match &args.group {
            Some(value) => parse_group(value)?,
            None if args.inbox => GroupBy::None,
            None => GroupBy::Project,
        };
        query::run(db, &filter, sort, group_by, show_completed, at)
    };

    let mut groups = groups;
    if let Some((_, node)) = &context {
        groups = filter_groups_by_node(db, groups, node, at);
    }
    if let Some(expression) = &args.filter {
        let node = parse_filter_expr(db, expression)?;
        groups = filter_groups_by_node(db, groups, &node, at);
    }
    if args.active || args.ready || args.next_shortlist {
        groups = groups
            .into_iter()
            .map(|mut group| {
                group.rows.retain(|row| {
                    let Some(task) = db.tasks.get(&row.id) else {
                        return false;
                    };
                    if args.ready || args.next_shortlist {
                        if task.completed {
                            args.include_completed
                        } else {
                            availability::availability(db, &row.id, at).is_available()
                        }
                    } else {
                        !task.completed && task.started_at.is_some()
                    }
                });
                if args.ready && !args.next_shortlist {
                    // Sort by urgency once with a shared blocking map, then stable-sort
                    // started tasks ahead so the comparator does not rescore every pair.
                    query::sort::sort_rows(db, &mut group.rows, SortBy::Urgency);
                    group.rows.sort_by_key(|row| {
                        !db.tasks
                            .get(&row.id)
                            .is_some_and(|task| task.started_at.is_some())
                    });
                }
                group
            })
            .filter(|group| !group.rows.is_empty())
            .collect();
    }
    if let Some(name) = &uda_sort {
        for group in &mut groups {
            group
                .rows
                .sort_by(|left, right| compare_uda(db, &left.id, &right.id, name, at));
        }
    }
    if let Some(query_text) = &args.search {
        let wanted: std::collections::HashSet<TaskId> =
            search::task_ids(db, query_text, db.tasks.len().max(1))
                .into_iter()
                .collect();
        groups = groups
            .into_iter()
            .map(|mut group| {
                group.rows.retain(|row| wanted.contains(&row.id));
                group
            })
            .filter(|group| !group.rows.is_empty())
            .collect();
    }
    if let Some(assignee) = &args.assignee {
        groups = filter_groups_by_assignee(
            db,
            groups,
            assignee,
            workspace_config.as_ref(),
            current_actor.as_ref(),
        )?;
    }
    let total_matches: usize = groups.iter().map(|group| group.rows.len()).sum();
    if let Some(limit) = args.limit {
        let mut remaining = limit;
        groups = groups
            .into_iter()
            .filter_map(|mut group| {
                if remaining == 0 {
                    return None;
                }
                group.rows.truncate(remaining);
                remaining -= group.rows.len();
                (!group.rows.is_empty()).then_some(group)
            })
            .collect();
    }
    let shown_matches: usize = groups.iter().map(|group| group.rows.len()).sum();
    if args.next_shortlist {
        for group in &mut groups {
            group.title = "Next".to_string();
        }
    }

    if args.ids_only && args.count {
        bail!("choose --ids-only or --count, not both");
    }
    if args.ids_only {
        let ids: Vec<&str> = groups
            .iter()
            .flat_map(|group| group.rows.iter())
            .map(|row| row.id.short())
            .collect();
        if cli.json {
            println!("{}", serde_json::to_string_pretty(&json!(ids))?);
        } else {
            for id in ids {
                println!("{id}");
            }
        }
        return Ok(());
    }
    if args.count {
        let count: usize = groups.iter().map(|group| group.rows.len()).sum();
        if cli.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({"count": count}))?
            );
        } else {
            println!("{count}");
        }
        return Ok(());
    }
    let format = list_format(&args)?;
    if cli.json || format == ListFormat::Json {
        let mut value = render::groups_value(db, &groups);
        if args.next_shortlist
            && let Some(object) = value.as_object_mut()
        {
            object.insert("total".into(), json!(total_matches));
        }
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    if format == ListFormat::Table {
        print_table(db, &groups, at, paint, &requested_columns(&args)?);
        if args.next_shortlist {
            print_next_footer(paint, shown_matches, total_matches);
        }
        return Ok(());
    }
    if format == ListFormat::Tsv {
        print_tsv(db, &groups, &requested_columns(&args)?);
        return Ok(());
    }
    if format == ListFormat::Csv {
        print_csv(db, &groups, &requested_columns(&args)?);
        return Ok(());
    }

    if !print_text_groups(db, &groups, at, paint) {
        println!(
            "{}",
            paint.dim(if args.next_shortlist {
                "Nothing available to do right now."
            } else {
                "No tasks."
            })
        );
    }
    if args.next_shortlist {
        print_next_footer(paint, shown_matches, total_matches);
    }
    Ok(())
}

fn print_next_footer(paint: &Paint, shown: usize, total: usize) {
    if shown < total {
        println!();
        println!(
            "{}",
            paint.dim(&format!(
                "Showing {shown} of {total} available tasks · use --limit 0 to see all"
            ))
        );
    }
}

fn cmd_show(cli: &Cli, args: ShowArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    store.refresh()?;
    let id = match store.db().resolve_task(&args.id) {
        Ok(id) => id,
        Err(error) => {
            let db = store.db();
            let spec = args.id.trim();
            if !db.locked.is_empty() && !store.is_unlocked() {
                bail!(
                    "No unlocked task matches “{spec}”. Locked folders and projects stay hidden; run `flowlist unlock` first."
                );
            }
            if let Ok(project) = db.resolve_project(spec) {
                bail!(
                    "“{spec}” is a project ({}), not a task. `flowlist show` currently inspects tasks only.",
                    db.project_path(&project)
                );
            }
            if db.resolve_folder(spec).is_ok() {
                bail!(
                    "“{spec}” is a folder, not a task. `flowlist show` currently inspects tasks only."
                );
            }
            if db.resolve_tag(spec).is_ok() {
                bail!(
                    "“{spec}” is a tag, not a task. `flowlist show` currently inspects tasks only."
                );
            }
            if db.resolve_perspective(spec).is_ok() {
                bail!(
                    "“{spec}” is a perspective, not a task. `flowlist show` currently inspects tasks only."
                );
            }
            return Err(anyhow!("{error}"));
        }
    };
    let db = store.db();
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&render::task_detail_value(db, &id))?
        );
        return Ok(());
    }
    let task = db
        .tasks
        .get(&id)
        .ok_or_else(|| anyhow!("task not found: {id}"))?;
    let at = now();
    println!("{}", task_detail_text(db, &id, task, at, paint, &args));
    Ok(())
}

fn detail_stamp(stamp: &Stamp, at: chrono::DateTime<Utc>) -> String {
    format!("{} ({})", stamp.label(at), stamp.to_input_string())
}

fn detail_project_label(db: &Db, task: &Task) -> String {
    let Some(project_id) = db.effective_project(&task.id) else {
        return "Inbox".to_string();
    };
    let mut label = db.project_path(&project_id);
    let heading_title = task.heading.as_ref().and_then(|heading| {
        db.projects.get(&project_id).and_then(|project| {
            project
                .headings
                .iter()
                .find(|item| &item.id == heading)
                .map(|item| item.title.clone())
        })
    });
    if let Some(title) = heading_title {
        label.push_str(" › ");
        label.push_str(&title);
    }
    label
}

fn push_detail_field(
    lines: &mut Vec<String>,
    paint: &Paint,
    label: &str,
    value: Option<String>,
    all: bool,
) {
    let prefix = paint.dim(&format!("{label:<12} "));
    match value {
        Some(value) => lines.push(format!("{prefix}{value}")),
        None if all => lines.push(format!("{prefix}{}", paint.dim("—"))),
        None => {}
    }
}

fn task_detail_text(
    db: &Db,
    id: &TaskId,
    task: &Task,
    at: chrono::DateTime<Utc>,
    paint: &Paint,
    args: &ShowArgs,
) -> String {
    let all = args.all;
    let status = availability::availability(db, id, at);
    let state = if task.is_trashed() {
        "Trashed".to_string()
    } else if task.completed {
        "Completed".to_string()
    } else {
        match status {
            Availability::Deferred(_) | Availability::ProjectDeferred(_, _) => format!(
                "Open · {}",
                status
                    .detail(db)
                    .unwrap_or_else(|| status.label().to_string())
            ),
            _ => {
                let mut text = format!("Open · {}", status.label());
                if let Some(detail) = status.detail(db) {
                    text.push_str(&format!(" — {detail}"));
                }
                text
            }
        }
    };
    let painted_state = if task.is_trashed() {
        paint.dim(&state)
    } else if task.completed || matches!(status, Availability::Available) {
        paint.green(&state)
    } else {
        paint.yellow(&state)
    };

    let mut lines = vec![
        paint.bold(&format!("Task · {}", task.id.short())),
        task.title.clone(),
        String::new(),
    ];
    push_detail_field(&mut lines, paint, "Status", Some(painted_state), all);

    let project = detail_project_label(db, task);
    push_detail_field(&mut lines, paint, "Project", Some(project), all);

    push_detail_field(
        &mut lines,
        paint,
        "Assignee",
        task.assignee.as_ref().map(actor_detail_label),
        all,
    );
    push_detail_field(
        &mut lines,
        paint,
        "Created by",
        task.created_by.as_ref().map(actor_detail_label),
        all,
    );
    push_detail_field(
        &mut lines,
        paint,
        "Updated by",
        task.updated_by.as_ref().map(actor_detail_label),
        all,
    );
    push_detail_field(
        &mut lines,
        paint,
        "External",
        task.external_ref.as_ref().map(external_ref_detail_label),
        all,
    );

    let parent = task.parent.as_ref().map(|parent| {
        db.tasks
            .get(parent)
            .map(|parent_task| format!("{} ({})", parent_task.title, parent.short()))
            .unwrap_or_else(|| parent.short().to_string())
    });
    push_detail_field(&mut lines, paint, "Parent", parent, all);

    let mut tags: Vec<String> = task
        .tags
        .iter()
        .filter_map(|tag| render::tag_path(db, tag))
        .map(|path| format!("#{path}"))
        .collect();
    tags.sort();
    let tags = (!tags.is_empty()).then(|| tags.join("  "));
    push_detail_field(&mut lines, paint, "Tags", tags, all);

    let mut priority_parts = Vec::new();
    if let Some(priority) = task.priority {
        priority_parts.push(priority.label().to_string());
    }
    if task.flagged {
        priority_parts.push("Flagged".to_string());
    }
    let priority = (!priority_parts.is_empty()).then(|| priority_parts.join(" · "));
    push_detail_field(&mut lines, paint, "Priority", priority, all);

    let breakdown = flowlist_core::urgency::breakdown(db, task, at);
    let terms: Vec<String> = breakdown
        .terms
        .iter()
        .filter(|term| term.value.abs() >= 0.005)
        .map(|term| format!("{} {:.2}", term.name, term.value))
        .collect();
    let urgency = if terms.is_empty() {
        format!("{:.2}", flowlist_core::urgency::rounded(breakdown.total))
    } else {
        format!(
            "{:.2} = {}",
            flowlist_core::urgency::rounded(breakdown.total),
            terms.join(" · ")
        )
    };
    push_detail_field(&mut lines, paint, "Urgency", Some(urgency), all);

    let estimate = task.estimate_min.map(|minutes| {
        let human = flowlist_core::time::format_duration(minutes);
        if minutes >= 60 {
            format!("{human} ({minutes} min)")
        } else {
            human
        }
    });
    push_detail_field(&mut lines, paint, "Estimate", estimate, all);

    push_detail_field(
        &mut lines,
        paint,
        "Due",
        task.due.as_ref().map(|stamp| detail_stamp(stamp, at)),
        all,
    );
    push_detail_field(
        &mut lines,
        paint,
        "Defer",
        task.defer.as_ref().map(|stamp| detail_stamp(stamp, at)),
        all,
    );
    push_detail_field(
        &mut lines,
        paint,
        "Planned",
        task.planned.as_ref().map(|stamp| detail_stamp(stamp, at)),
        all,
    );
    push_detail_field(
        &mut lines,
        paint,
        "Repeat",
        task.repeat.as_ref().map(|rule| rule.description()),
        all,
    );

    let fullscreen = if task.fullscreen_reminder {
        Some("On".to_string())
    } else if all {
        Some("Off".to_string())
    } else {
        None
    };
    push_detail_field(&mut lines, paint, "Fullscreen", fullscreen, all);

    let alerts = (!task.alerts.is_empty()).then(|| TaskAlert::format_list(&task.alerts));
    push_detail_field(&mut lines, paint, "Alerts", alerts, all);

    let mut muted: Vec<&str> = task
        .removed_notifications
        .iter()
        .map(|kind| kind.slug())
        .collect();
    muted.sort();
    let muted = (!muted.is_empty()).then(|| muted.join(", "));
    push_detail_field(&mut lines, paint, "Muted", muted, all);

    let extra_alerts = (!task.custom_notifications.is_empty()).then(|| {
        task.custom_notifications
            .iter()
            .map(|stamp| stamp.to_input_string())
            .collect::<Vec<_>>()
            .join(", ")
    });
    push_detail_field(&mut lines, paint, "Extra alerts", extra_alerts, all);

    if let Some(started) = task.started_at {
        let started = started
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string();
        push_detail_field(&mut lines, paint, "Started", Some(started), true);
    } else if all {
        push_detail_field(&mut lines, paint, "Started", None, true);
    }

    if !task.depends.is_empty() || !task.annotations.is_empty() || all {
        lines.push(String::new());
        if !task.depends.is_empty() || all {
            lines.push(paint.bold(&format!("Depends on ({})", task.depends.len())));
            if task.depends.is_empty() {
                lines.push(format!("  {}", paint.dim("—")));
            }
            for dep in &task.depends {
                if let Some(dep_task) = db.tasks.get(dep) {
                    let state = if dep_task.completed {
                        paint.green("done")
                    } else if dep_task.is_trashed() {
                        paint.dim("trashed")
                    } else {
                        paint.yellow("open")
                    };
                    lines.push(format!(
                        "  {} {}  {}  {}",
                        paint.dim("↳"),
                        paint.cyan(dep_task.id.short()),
                        dep_task.title,
                        state
                    ));
                }
            }
        }
    }

    if !args.no_notes && (!task.notes.is_empty() || all) {
        lines.push(String::new());
        lines.push(paint.bold("Notes"));
        if task.notes.is_empty() {
            lines.push(format!("  {}", paint.dim("—")));
        } else {
            for line in task.notes.lines() {
                lines.push(format!("  {line}"));
            }
        }
    }

    if !task.annotations.is_empty() || all {
        lines.push(String::new());
        lines.push(paint.bold(&format!("Annotations ({})", task.annotations.len())));
        if task.annotations.is_empty() {
            lines.push(format!("  {}", paint.dim("—")));
        } else {
            for annotation in &task.annotations {
                let when = annotation
                    .at
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M")
                    .to_string();
                lines.push(format!("  {}  {}", paint.dim(&when), annotation.text));
            }
        }
    }

    if !task.udas.is_empty() || all {
        lines.push(String::new());
        lines.push(paint.bold(&format!("Attributes ({})", task.udas.len())));
        if task.udas.is_empty() {
            lines.push(format!("  {}", paint.dim("—")));
        } else {
            for (name, value) in &task.udas {
                let label = db
                    .settings
                    .udas
                    .get(name)
                    .map(|definition| definition.display_label())
                    .unwrap_or_else(|| name.clone());
                let shown = db
                    .settings
                    .udas
                    .get(name)
                    .filter(|definition| definition.kind == UdaType::Duration)
                    .and_then(|_| value.parse::<u32>().ok())
                    .map(flowlist_core::time::format_duration)
                    .unwrap_or_else(|| value.clone());
                lines.push(format!("  {}: {}", paint.dim(&label), shown));
            }
        }
    }

    let (done, total) = task.checklist_progress();
    if total > 0 || all {
        lines.push(String::new());
        lines.push(paint.bold(&format!("Checklist ({done}/{total})")));
        if task.checklist.is_empty() {
            lines.push(format!("  {}", paint.dim("—")));
        } else {
            for item in &task.checklist {
                if item.completed {
                    lines.push(format!(
                        "  {} {}",
                        paint.green("[x]"),
                        paint.dim(&item.title)
                    ));
                } else {
                    lines.push(format!("  {} {}", paint.dim("[ ]"), item.title));
                }
            }
        }
    }

    let children: Vec<&Task> = task
        .child_order
        .iter()
        .filter_map(|child| db.tasks.get(child))
        .collect();
    if !children.is_empty() || all {
        lines.push(String::new());
        lines.push(paint.bold(&format!("Subtasks ({})", children.len())));
        if children.is_empty() {
            lines.push(format!("  {}", paint.dim("—")));
        } else {
            for child in children {
                let child_status = availability::availability(db, &child.id, at);
                let marker = if child.completed {
                    paint.green("✓")
                } else {
                    match child_status {
                        Availability::Available => paint.green("○"),
                        Availability::Deferred(_) | Availability::ProjectDeferred(_, _) => {
                            paint.yellow("◷")
                        }
                        _ => paint.dim("⊘"),
                    }
                };
                let title = if child.completed {
                    paint.dim(&child.title)
                } else {
                    child.title.clone()
                };
                lines.push(format!(
                    "  {marker} {title}  {}",
                    paint.dim(child.id.short())
                ));
            }
        }
    }

    if !task.attachments.is_empty() || all {
        lines.push(String::new());
        lines.push(paint.bold(&format!("Attachments ({})", task.attachments.len())));
        if task.attachments.is_empty() {
            lines.push(format!("  {}", paint.dim("—")));
        } else {
            for attachment in &task.attachments {
                lines.push(format!("  {attachment}"));
            }
        }
    }

    let local_time = |date: chrono::DateTime<Utc>| {
        date.with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string()
    };
    lines.push(String::new());
    push_detail_field(
        &mut lines,
        paint,
        "Created",
        Some(local_time(task.created_at)),
        true,
    );
    push_detail_field(
        &mut lines,
        paint,
        "Modified",
        Some(local_time(task.modified_at)),
        true,
    );
    if let Some(completed_at) = task.completed_at {
        push_detail_field(
            &mut lines,
            paint,
            "Completed",
            Some(local_time(completed_at)),
            true,
        );
    } else if all {
        push_detail_field(&mut lines, paint, "Completed", None, true);
    }
    if let Some(trashed_at) = task.trashed_at {
        push_detail_field(
            &mut lines,
            paint,
            "Trashed",
            Some(local_time(trashed_at)),
            true,
        );
    } else if all {
        push_detail_field(&mut lines, paint, "Trashed", None, true);
    }

    lines.join("\n")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ListFormat {
    Text,
    Table,
    Tsv,
    Csv,
    Json,
}

fn list_format(args: &ListArgs) -> Result<ListFormat> {
    parse_output_format(args.format.as_deref(), args.tidy, args.columns.is_some())
}

/// The shared `--format`/`--tidy`/`--columns` rules.
fn parse_output_format(format: Option<&str>, tidy: bool, columns: bool) -> Result<ListFormat> {
    let requested = if tidy {
        Some("table".to_string())
    } else {
        format.map(|value| value.to_lowercase())
    };
    match requested.as_deref() {
        Some("json") => Ok(ListFormat::Json),
        Some("tsv") => Ok(ListFormat::Tsv),
        Some("csv") => Ok(ListFormat::Csv),
        Some("text") => {
            if columns {
                bail!("--columns needs a table; use --format table or --format tsv");
            }
            Ok(ListFormat::Text)
        }
        Some("table" | "tidy") => Ok(ListFormat::Table),
        Some(other) => bail!("unknown format: {other} (text, table, tsv, csv or json)"),
        None if columns => Ok(ListFormat::Table),
        None => Ok(ListFormat::Text),
    }
}

/// Terminal width for the table, from COLUMNS or a sensible default.
fn table_width() -> usize {
    if let Ok(value) = std::env::var("COLUMNS")
        && let Ok(columns) = value.parse::<usize>()
        && columns >= 40
    {
        return columns;
    }
    terminal_size::terminal_size()
        .map(|(width, _)| width.0 as usize)
        .filter(|width| *width >= 40)
        .unwrap_or(100)
}

fn display_width(text: &str) -> usize {
    use unicode_width::UnicodeWidthStr as _;
    text.width()
}

/// Cut a cell to a column width, ending in an ellipsis when it must.
fn fit_cell(text: &str, width: usize) -> String {
    use unicode_width::UnicodeWidthChar as _;
    if display_width(text) <= width {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let size = ch.width().unwrap_or(0);
        if used + size + 1 > width {
            break;
        }
        out.push(ch);
        used += size;
    }
    out.push('…');
    out
}

fn pad_cell(text: &str, width: usize) -> String {
    let mut out = text.to_string();
    let used = display_width(text);
    if used < width {
        out.push_str(&" ".repeat(width - used));
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TableColumn {
    Id,
    Task,
    Project,
    Tags,
    Due,
    Defer,
    Planned,
    Estimate,
    Priority,
    Flag,
    Urgency,
    /// A user-defined attribute column, spelled `uda:<name>`.
    Uda(String),
}

impl TableColumn {
    fn label(&self) -> String {
        match self {
            TableColumn::Id => "ID".to_string(),
            TableColumn::Task => "TASK".to_string(),
            TableColumn::Project => "PROJECT".to_string(),
            TableColumn::Tags => "TAGS".to_string(),
            TableColumn::Due => "DUE".to_string(),
            TableColumn::Defer => "DEFER".to_string(),
            TableColumn::Planned => "PLANNED".to_string(),
            TableColumn::Estimate => "EST".to_string(),
            TableColumn::Priority => "PRIORITY".to_string(),
            TableColumn::Flag => "FLAG".to_string(),
            TableColumn::Urgency => "URG".to_string(),
            TableColumn::Uda(name) => name.to_uppercase(),
        }
    }

    fn slug(&self) -> String {
        match self {
            TableColumn::Id => "id".to_string(),
            TableColumn::Task => "task".to_string(),
            TableColumn::Project => "project".to_string(),
            TableColumn::Tags => "tags".to_string(),
            TableColumn::Due => "due".to_string(),
            TableColumn::Defer => "defer".to_string(),
            TableColumn::Planned => "planned".to_string(),
            TableColumn::Estimate => "estimate".to_string(),
            TableColumn::Priority => "priority".to_string(),
            TableColumn::Flag => "flag".to_string(),
            TableColumn::Urgency => "urgency".to_string(),
            TableColumn::Uda(name) => format!("uda:{name}"),
        }
    }

    fn range(&self) -> (usize, usize) {
        match self {
            TableColumn::Id => (8, 8),
            TableColumn::Task => (20, 60),
            TableColumn::Project => (8, 26),
            TableColumn::Tags => (6, 30),
            TableColumn::Due | TableColumn::Defer | TableColumn::Planned => (8, 26),
            TableColumn::Estimate => (4, 8),
            TableColumn::Priority => (8, 10),
            TableColumn::Flag => (3, 3),
            TableColumn::Urgency => (5, 7),
            TableColumn::Uda(_) => (4, 24),
        }
    }

    fn right(&self) -> bool {
        matches!(self, TableColumn::Estimate | TableColumn::Urgency)
    }
}

fn parse_columns(spec: &str) -> Result<Vec<TableColumn>> {
    let spec = spec.trim();
    if spec.is_empty() {
        bail!("empty column list");
    }
    match spec.to_lowercase().as_str() {
        "default" => Ok(vec![
            TableColumn::Id,
            TableColumn::Task,
            TableColumn::Due,
            TableColumn::Estimate,
            TableColumn::Priority,
            TableColumn::Tags,
        ]),
        "minimal" => Ok(vec![TableColumn::Task, TableColumn::Due]),
        "all" => Ok(vec![
            TableColumn::Id,
            TableColumn::Task,
            TableColumn::Project,
            TableColumn::Tags,
            TableColumn::Due,
            TableColumn::Defer,
            TableColumn::Planned,
            TableColumn::Estimate,
            TableColumn::Priority,
            TableColumn::Flag,
            TableColumn::Urgency,
        ]),
        _ => {
            let mut columns = Vec::new();
            for name in spec.split(',') {
                let name = name.trim().to_lowercase();
                let column = if let Some(uda) = name
                    .strip_prefix("uda:")
                    .or_else(|| name.strip_prefix("uda."))
                {
                    if uda.trim().is_empty() {
                        bail!("uda column needs a name: uda:<name>");
                    }
                    TableColumn::Uda(uda.trim().to_string())
                } else {
                    match name.as_str() {
                        "id" => TableColumn::Id,
                        "task" | "title" => TableColumn::Task,
                        "project" => TableColumn::Project,
                        "tag" | "tags" => TableColumn::Tags,
                        "due" => TableColumn::Due,
                        "defer" => TableColumn::Defer,
                        "planned" | "plan" => TableColumn::Planned,
                        "est" | "estimate" => TableColumn::Estimate,
                        "priority" => TableColumn::Priority,
                        "flag" | "flagged" => TableColumn::Flag,
                        "urgency" | "urg" => TableColumn::Urgency,
                        other => bail!(
                            "unknown column: {other} (id, task, project, tags, due, defer, planned, est, priority, flag, urgency, uda:<name>)"
                        ),
                    }
                };
                if !columns.contains(&column) {
                    columns.push(column);
                }
            }
            Ok(columns)
        }
    }
}

/// The columns for the table or tsv output, from the flag or the environment.
fn requested_columns(args: &ListArgs) -> Result<Vec<TableColumn>> {
    columns_from(args.columns.as_deref())
}

fn columns_from(spec: Option<&str>) -> Result<Vec<TableColumn>> {
    let spec = spec
        .map(str::to_string)
        .or_else(|| std::env::var("FLOWLIST_TABLE_COLUMNS").ok());
    let columns = match spec {
        Some(spec) => parse_columns(&spec)?,
        None => parse_columns("default")?,
    };
    if !columns.contains(&TableColumn::Task) {
        bail!("the table needs a task column; add `task` to --columns");
    }
    Ok(columns)
}

struct TableRow {
    id: String,
    title: String,
    completed: bool,
    project: String,
    tags: String,
    due: String,
    defer: String,
    planned: String,
    estimate: String,
    priority: String,
    flag: String,
    urgency: String,
    udas: std::collections::BTreeMap<String, String>,
}

impl TableRow {
    fn value(&self, column: &TableColumn) -> String {
        match column {
            TableColumn::Id => self.id.clone(),
            TableColumn::Task => self.title.clone(),
            TableColumn::Project => self.project.clone(),
            TableColumn::Tags => self.tags.clone(),
            TableColumn::Due => self.due.clone(),
            TableColumn::Defer => self.defer.clone(),
            TableColumn::Planned => self.planned.clone(),
            TableColumn::Estimate => self.estimate.clone(),
            TableColumn::Priority => self.priority.clone(),
            TableColumn::Flag => self.flag.clone(),
            TableColumn::Urgency => self.urgency.clone(),
            TableColumn::Uda(name) => self.udas.get(name).cloned().unwrap_or_default(),
        }
    }
}

fn print_table(
    db: &Db,
    groups: &[Group],
    at: chrono::DateTime<Utc>,
    paint: &Paint,
    columns: &[TableColumn],
) {
    let width = table_width();
    let blockers: Option<std::collections::BTreeSet<TaskId>> = columns
        .iter()
        .any(|column| matches!(column, TableColumn::Urgency))
        .then(|| {
            availability::blocking_map(db)
                .into_keys()
                .collect::<std::collections::BTreeSet<_>>()
        });
    let mut sections: Vec<(String, Vec<TableRow>)> = Vec::new();
    for group in groups {
        let tasks: Vec<TableRow> = group
            .rows
            .iter()
            .filter_map(|row| {
                let task = db.tasks.get(&row.id)?;
                let marker = if task.completed {
                    "✓"
                } else {
                    match row.availability {
                        Availability::Available => "○",
                        Availability::Deferred(_) | Availability::ProjectDeferred(_, _) => "◷",
                        _ => "⊘",
                    }
                };
                Some(TableRow {
                    id: task.id.short().to_string(),
                    title: format!(
                        "{} {}{}{}",
                        marker,
                        "  ".repeat(row.depth as usize),
                        task.title,
                        if task.flagged { " !" } else { "" }
                    ),
                    completed: task.completed,
                    project: row
                        .project
                        .as_ref()
                        .map(|id| db.project_path(id))
                        .unwrap_or_default(),
                    tags: task
                        .tags
                        .iter()
                        .filter_map(|tag| {
                            db.tags
                                .get(tag)
                                .map(|tag| format!("#{}", db.tag_path(&tag.id)))
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                    due: task.due.map(|due| due.label(at)).unwrap_or_default(),
                    defer: task.defer.map(|stamp| stamp.label(at)).unwrap_or_default(),
                    planned: task
                        .planned
                        .map(|stamp| stamp.label(at))
                        .unwrap_or_default(),
                    estimate: task
                        .estimate_min
                        .map(flowlist_core::time::format_duration)
                        .unwrap_or_default(),
                    priority: task
                        .priority
                        .map(|value| value.label().to_string())
                        .unwrap_or_default(),
                    flag: if task.flagged {
                        "!".to_string()
                    } else {
                        String::new()
                    },
                    urgency: blockers
                        .as_ref()
                        .map(|blockers| {
                            format!(
                                "{:.2}",
                                flowlist_core::urgency::score_with_blocking(
                                    db,
                                    task,
                                    at,
                                    blockers.contains(&task.id)
                                )
                            )
                        })
                        .unwrap_or_default(),
                    udas: task.udas.clone(),
                })
            })
            .collect();
        if !tasks.is_empty() {
            sections.push((group.title.clone(), tasks));
        }
    }
    if sections.is_empty() {
        println!("{}", paint.dim("No tasks."));
        return;
    }
    let all: Vec<&TableRow> = sections.iter().flat_map(|(_, tasks)| tasks).collect();
    let mut widths: Vec<(TableColumn, usize)> = columns
        .iter()
        .map(|column| {
            let (minimum, maximum) = column.range();
            let natural = all
                .iter()
                .map(|task| display_width(&task.value(column)))
                .max()
                .unwrap_or(0);
            (column.clone(), natural.clamp(minimum, maximum))
        })
        .collect();
    let table_width_for = |widths: &[(TableColumn, usize)]| {
        widths.iter().map(|(_, width)| width + 2).sum::<usize>() + widths.len() + 1
    };
    while table_width_for(&widths) > width {
        let overflow = table_width_for(&widths) - width;
        if let Some((_, tags)) = widths
            .iter_mut()
            .find(|(column, _)| *column == TableColumn::Tags)
            && *tags > 12
        {
            *tags = tags.saturating_sub(overflow).max(12);
            continue;
        }
        if let Some((_, task)) = widths
            .iter_mut()
            .find(|(column, _)| *column == TableColumn::Task)
            && *task > 20
        {
            *task = task.saturating_sub(overflow).max(20);
            continue;
        }
        if widths.len() > 1 {
            widths.pop();
            continue;
        }
        break;
    }
    let column_widths: Vec<usize> = widths.iter().map(|(_, width)| *width).collect();
    let total = table_width_for(&widths);
    let bar = |value: &str| {
        if paint.is_enabled() {
            paint.dim(value)
        } else {
            value.to_string()
        }
    };
    let border =
        |left: &str, mid: &str, right: &str| grid_border(&column_widths, left, mid, right, &bar);
    let header: Vec<String> = widths
        .iter()
        .map(|(column, width)| {
            let text = if column.right() {
                format!("{:>width$}", column.label(), width = *width)
            } else {
                pad_cell(&column.label(), *width)
            };
            paint.bold(&text)
        })
        .collect();
    println!("{}", border("┌", "┬", "┐"));
    println!("{}", table_row(&header, &column_widths, &bar));
    for (title, tasks) in sections.into_iter() {
        println!("{}", border("├", "┴", "┤"));
        let inner = total - 4;
        let mut heading = fit_cell(&format!("{} · {}", title, tasks.len()), inner);
        if display_width(&heading) < inner {
            heading.push_str(&" ".repeat(inner - display_width(&heading)));
        }
        let mut line = String::new();
        line.push_str(&bar("│"));
        line.push(' ');
        line.push_str(&paint.bold(&heading));
        line.push(' ');
        line.push_str(&bar("│"));
        println!("{}", line);
        println!("{}", border("├", "┬", "┤"));
        for task in tasks {
            let mut cells = Vec::with_capacity(widths.len());
            for (column, width) in &widths {
                let value = task.value(column);
                let fitted = fit_cell(&value, *width);
                let text = if column.right() {
                    format!("{fitted:>width$}", width = *width)
                } else {
                    pad_cell(&fitted, *width)
                };
                cells.push(if *column == TableColumn::Task && task.completed {
                    paint.dim(&text)
                } else {
                    text
                });
            }
            println!("{}", table_row(&cells, &column_widths, &bar));
        }
    }
    println!("{}", border("└", "┴", "┘"));
}

fn grid_border(
    widths: &[usize],
    left: &str,
    mid: &str,
    right: &str,
    bar: &dyn Fn(&str) -> String,
) -> String {
    let mut line = String::new();
    line.push_str(left);
    for (index, width) in widths.iter().enumerate() {
        line.push_str(&"─".repeat(width + 2));
        if index + 1 < widths.len() {
            line.push_str(mid);
        }
    }
    line.push_str(right);
    bar(&line)
}

fn table_row(cells: &[String], widths: &[usize], bar: &dyn Fn(&str) -> String) -> String {
    let mut line = String::new();
    for (index, cell) in cells.iter().enumerate() {
        let width = widths.get(index).copied().unwrap_or(0);
        line.push_str(&bar("│"));
        line.push(' ');
        line.push_str(cell);
        let used = display_width(&strip_ansi(cell));
        if used < width {
            line.push_str(&" ".repeat(width - used));
        }
        line.push(' ');
    }
    line.push_str(&bar("│"));
    line
}

/// Display width of a cell that may carry colour escapes.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            for next in chars.by_ref() {
                if next == 'm' {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn compare_uda(
    db: &Db,
    left: &TaskId,
    right: &TaskId,
    name: &str,
    at: chrono::DateTime<Utc>,
) -> std::cmp::Ordering {
    let left = db.tasks.get(left).and_then(|task| task.udas.get(name));
    let right = db.tasks.get(right).and_then(|task| task.udas.get(name));
    let kind = db
        .settings
        .udas
        .get(name)
        .map(|definition| definition.kind)
        .unwrap_or(UdaType::String);
    match (left, right) {
        (None, None) => std::cmp::Ordering::Equal,
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(left), Some(right)) => match kind {
            UdaType::Numeric | UdaType::Duration => {
                let left: f64 = left.trim().parse().unwrap_or(f64::MAX);
                let right: f64 = right.trim().parse().unwrap_or(f64::MAX);
                left.total_cmp(&right)
            }
            UdaType::Date => {
                let left = flowlist_core::parse::parse_stamp(left, at)
                    .map(|stamp| stamp.instant())
                    .unwrap_or(at);
                let right = flowlist_core::parse::parse_stamp(right, at)
                    .map(|stamp| stamp.instant())
                    .unwrap_or(at);
                left.cmp(&right)
            }
            _ => left.to_lowercase().cmp(&right.to_lowercase()),
        },
    }
}

fn row_column_values(
    db: &Db,
    task: &Task,
    row: &flowlist_core::query::TaskRow,
    columns: &[TableColumn],
    at: chrono::DateTime<Utc>,
    blockers: &std::collections::BTreeSet<TaskId>,
) -> Vec<String> {
    columns
        .iter()
        .map(|column| match column {
            TableColumn::Id => task.id.short().to_string(),
            TableColumn::Task => format!(
                "{}{}{}",
                "  ".repeat(row.depth as usize),
                task.title,
                if task.flagged { " !" } else { "" }
            ),
            TableColumn::Project => row
                .project
                .as_ref()
                .map(|id| db.project_path(id))
                .unwrap_or_default(),
            TableColumn::Tags => task
                .tags
                .iter()
                .filter_map(|tag| {
                    db.tags
                        .get(tag)
                        .map(|tag| format!("#{}", db.tag_path(&tag.id)))
                })
                .collect::<Vec<_>>()
                .join(" "),
            TableColumn::Due => task.due.map(|due| due.label(at)).unwrap_or_default(),
            TableColumn::Defer => task.defer.map(|stamp| stamp.label(at)).unwrap_or_default(),
            TableColumn::Planned => task
                .planned
                .map(|stamp| stamp.label(at))
                .unwrap_or_default(),
            TableColumn::Estimate => task
                .estimate_min
                .map(flowlist_core::time::format_duration)
                .unwrap_or_default(),
            TableColumn::Priority => task
                .priority
                .map(|value| value.label().to_string())
                .unwrap_or_default(),
            TableColumn::Flag => {
                if task.flagged {
                    "!".to_string()
                } else {
                    String::new()
                }
            }
            TableColumn::Urgency => {
                format!(
                    "{:.2}",
                    flowlist_core::urgency::score_with_blocking(
                        db,
                        task,
                        at,
                        blockers.contains(&task.id)
                    )
                )
            }
            TableColumn::Uda(name) => task.udas.get(name).cloned().unwrap_or_default(),
        })
        .collect()
}

fn print_tsv(db: &Db, groups: &[Group], columns: &[TableColumn]) {
    let labels: Vec<String> = columns.iter().map(|column| column.label()).collect();
    println!("{}", labels.join("\t"));
    let at = now();
    let blockers: std::collections::BTreeSet<TaskId> = if columns
        .iter()
        .any(|column| matches!(column, TableColumn::Urgency))
    {
        availability::blocking_map(db).into_keys().collect()
    } else {
        Default::default()
    };
    for group in groups {
        if group.rows.is_empty() {
            continue;
        }
        println!("## {} · {}", group.title, group.rows.len());
        for row in &group.rows {
            let Some(task) = db.tasks.get(&row.id) else {
                continue;
            };
            let values = row_column_values(db, task, row, columns, at, &blockers);
            println!("{}", values.join("\t"));
        }
    }
}

fn csv_cell(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn print_csv(db: &Db, groups: &[Group], columns: &[TableColumn]) {
    let labels: Vec<String> = columns
        .iter()
        .map(|column| csv_cell(&column.label()))
        .collect();
    println!("{}", labels.join(","));
    let at = now();
    let blockers: std::collections::BTreeSet<TaskId> = if columns
        .iter()
        .any(|column| matches!(column, TableColumn::Urgency))
    {
        availability::blocking_map(db).into_keys().collect()
    } else {
        Default::default()
    };
    for group in groups {
        for row in &group.rows {
            let Some(task) = db.tasks.get(&row.id) else {
                continue;
            };
            let values: Vec<String> = row_column_values(db, task, row, columns, at, &blockers)
                .iter()
                .map(|value| csv_cell(value))
                .collect();
            println!("{}", values.join(","));
        }
    }
}

/// Group headings with their counts; one blank line between groups.
fn print_text_groups(db: &Db, groups: &[Group], at: chrono::DateTime<Utc>, paint: &Paint) -> bool {
    let mut printed = false;
    for group in groups {
        if group.rows.is_empty() {
            continue;
        }
        if printed {
            println!();
        }
        printed = true;
        println!(
            "{}",
            paint.bold(&format!("{} · {}", group.title, group.rows.len()))
        );
        for row in &group.rows {
            if let Some(task) = db.tasks.get(&row.id) {
                println!("{}", format_task_line(db, task, row, at, paint));
            }
        }
    }
    printed
}

fn format_task_line(
    db: &Db,
    task: &flowlist_core::model::Task,
    row: &flowlist_core::query::TaskRow,
    at: chrono::DateTime<Utc>,
    paint: &Paint,
) -> String {
    let marker = if task.completed {
        paint.green("✓")
    } else {
        match row.availability {
            Availability::Available => paint.green("○"),
            Availability::Deferred(_) | Availability::ProjectDeferred(_, _) => paint.yellow("◷"),
            _ => paint.dim("⊘"),
        }
    };
    let mut line = format!(
        "{}{} {}",
        "  ".repeat(row.depth as usize),
        marker,
        if task.completed {
            paint.dim(&task.title)
        } else {
            task.title.clone()
        }
    );
    if task.flagged {
        line.push_str(&format!(" {}", paint.yellow("!")));
    }
    if let Some(priority) = task.priority {
        line.push_str(&format!(
            " {}",
            paint.cyan(&format!("[{}]", priority.label()))
        ));
    }
    if let Some(due) = task.due {
        let text = format!("due {}", due.label(at));
        line.push_str(&format!("  {}", paint.yellow(&text)));
    }
    if let Some(defer) = task.defer {
        line.push_str(&format!(
            "  {}",
            paint.dim(&format!("defer {}", defer.label(at)))
        ));
    }
    if let Some(planned) = task.planned {
        line.push_str(&format!(
            "  {}",
            paint.dim(&format!("plan {}", planned.label(at)))
        ));
    }
    if let Some(estimate) = task.estimate_min {
        line.push_str(&format!(
            "  {}",
            paint.dim(&format!(
                "{}",
                flowlist_core::time::format_duration(estimate)
            ))
        ));
    }
    let (checklist_done, checklist_total) = task.checklist_progress();
    if checklist_total > 0 {
        line.push_str(&format!(
            "  {}",
            paint.dim(&format!("☑ {checklist_done}/{checklist_total}"))
        ));
    }
    for tag in &task.tags {
        if let Some(tag) = db.tags.get(tag) {
            line.push_str(&format!(
                "  {}",
                paint.cyan(&format!("#{}", db.tag_path(&tag.id)))
            ));
        }
    }
    line.push_str(&format!("  {}", paint.dim(task.id.short())));
    line
}

fn cmd_done(cli: &Cli, args: DoneArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let include_completed = args.undo || args.include_completed;
    let ids = {
        let context = active_context_node(store.paths(), store.db())?;
        resolve_targets(
            store.db(),
            &args.ids,
            args.filter.as_deref(),
            include_completed,
            context.as_ref().map(|(_, node)| node),
        )?
    };
    let completed = !args.undo;
    let outcome = store.execute(CoreCommand::CompleteTasks { ids, completed })?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "label": outcome.label,
                "created": outcome.created,
                "affected": outcome.affected,
                "message": outcome.message,
            }))?
        );
    } else if let Some(message) = outcome.message {
        inform!("{}", paint.green(&message));
    } else {
        inform!(
            "{} {}",
            paint.green(if completed { "Completed" } else { "Reopened" }),
            outcome.label
        );
    }
    Ok(())
}

fn cmd_convert(cli: &Cli, args: ConvertArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let id = store.db().resolve_task(&args.id)?;
    let folder = match &args.folder {
        Some(path) => Some(ensure_folder(&mut store, path)?),
        None => None,
    };
    let outcome = store.execute(CoreCommand::ConvertTaskToProject {
        id: id.clone(),
        folder,
    })?;
    let created = outcome.created.first().cloned().unwrap_or_default();
    let project = store.db().resolve_project(&created)?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&render::project_value(store.db(), &project))?
        );
    } else if let Some(message) = outcome.message {
        inform!(
            "{} {}  {}",
            paint.green(&message),
            paint.cyan(project.short()),
            store.db().project_path(&project)
        );
    } else {
        inform!(
            "{} {}  {}",
            paint.green("Converted to project"),
            paint.cyan(project.short()),
            store.db().project_path(&project)
        );
    }
    Ok(())
}

fn cmd_edit(cli: &Cli, args: EditArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let workspace_config = optional_workspace_config(store.paths());
    let current_actor = resolve_cli_actor(cli, workspace_config.as_ref())?;
    let reference = now();
    let ids = {
        let context = active_context_node(store.paths(), store.db())?;
        resolve_targets(
            store.db(),
            &args.ids,
            args.filter.as_deref(),
            args.include_completed,
            context.as_ref().map(|(_, node)| node),
        )?
    };
    if args.project.is_some() && args.parent.is_some() {
        bail!("choose either --project or --parent, not both");
    }
    if args.fullscreen && args.no_fullscreen {
        bail!("--fullscreen and --no-fullscreen cannot be used together");
    }
    let bulk = ids.len() > 1;
    let needs_single = !args.remove_notifications.is_empty()
        || !args.restore_notifications.is_empty()
        || args.clear_custom_notifications
        || !args.custom_notifications.is_empty()
        || !args.attachments.is_empty()
        || args.clear_attachments;
    if bulk && needs_single {
        bail!("notification and attachment edits apply to one task at a time");
    }
    let step_mode = match &args.step_mode {
        Some(mode) => Some(match mode.to_lowercase().as_str() {
            "parallel" => (false, false),
            "sequential" => (true, false),
            "one_off" | "one-off" | "checklist" => (false, true),
            other => bail!("unknown step mode: {other}"),
        }),
        None => None,
    };

    let mut patch = TaskPatch::default();
    if let Some(title) = args.title {
        patch.title = Some(title);
    }
    if let Some(notes) = args.notes {
        patch.notes = Some(notes);
    }
    patch.due = optional_stamp(&args.due, reference)?.map(|value| {
        value.map(|stamp| with_default_time(stamp, store.db().settings.default_due_time))
    });
    patch.defer = optional_stamp(&args.defer, reference)?.map(|value| {
        value.map(|stamp| with_default_time(stamp, store.db().settings.default_defer_time))
    });
    patch.planned = optional_stamp(&args.planned, reference)?;
    if let Some(estimate) = &args.estimate {
        patch.estimate_min = if estimate.eq_ignore_ascii_case("none") {
            Some(None)
        } else {
            Some(Some(parse_duration(estimate)?))
        };
    }
    if args.flag {
        patch.flagged = Some(true);
    }
    if args.unflag {
        patch.flagged = Some(false);
    }
    if let Some(priority) = &args.priority {
        patch.priority = if priority.eq_ignore_ascii_case("none") {
            Some(None)
        } else {
            Some(Some(parse_priority(priority)?))
        };
    }
    if let Some(alerts) = &args.alerts {
        patch.alerts = Some(if alerts.eq_ignore_ascii_case("none") {
            Vec::new()
        } else {
            TaskAlert::parse_list(alerts).map_err(|error| anyhow!(error))?
        });
    }
    let single_id = ids.first().cloned();
    if !needs_single {
        // Nothing that needs per-task state is set.
    } else {
        let id = single_id
            .clone()
            .ok_or_else(|| anyhow!("no task selected"))?;
        if !args.remove_notifications.is_empty() || !args.restore_notifications.is_empty() {
            if !args.remove_notifications.is_empty() && !args.restore_notifications.is_empty() {
                // Both may be combined in one edit as they touch the same set.
            }
            let mut removed = store
                .db()
                .tasks
                .get(&id)
                .map(|task| task.removed_notifications.clone())
                .unwrap_or_default();
            for slug in &args.remove_notifications {
                let kind = DefaultNotification::from_slug(slug)
                    .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
                removed.insert(kind);
            }
            for slug in &args.restore_notifications {
                let kind = DefaultNotification::from_slug(slug)
                    .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
                removed.remove(&kind);
            }
            patch.removed_notifications = Some(removed);
        }
        if args.clear_custom_notifications || !args.custom_notifications.is_empty() {
            let mut custom = if args.clear_custom_notifications {
                Vec::new()
            } else {
                store
                    .db()
                    .tasks
                    .get(&id)
                    .map(|task| task.custom_notifications.clone())
                    .unwrap_or_default()
            };
            for value in &args.custom_notifications {
                let stamp = parse_custom_notification(store.db(), value, reference)?;
                if !custom
                    .iter()
                    .any(|existing| existing.instant() == stamp.instant())
                {
                    custom.push(stamp);
                }
            }
            custom.sort_by_key(|stamp| stamp.instant());
            patch.custom_notifications = Some(custom);
        }
        if args.clear_attachments {
            patch.attachments = Some(Vec::new());
        } else if !args.attachments.is_empty() {
            let mut attachments = store
                .db()
                .tasks
                .get(&id)
                .map(|task| task.attachments.clone())
                .unwrap_or_default();
            for path in &args.attachments {
                let path = path.trim().to_string();
                if !path.is_empty() && !attachments.contains(&path) {
                    attachments.push(path);
                }
            }
            patch.attachments = Some(attachments);
        }
    }
    if let Some(repeat) = &args.repeat {
        patch.repeat = if repeat.eq_ignore_ascii_case("none") {
            Some(None)
        } else {
            Some(Some(parse_repeat(repeat, reference)?))
        };
    }
    if let Some(value) = &args.assignee {
        patch.assignee = if value.trim().eq_ignore_ascii_case("none") {
            Some(None)
        } else {
            Some(Some(resolve_actor_arg(
                value,
                workspace_config.as_ref(),
                current_actor.as_ref(),
            )?))
        };
    }
    if let Some(value) = &args.external_ref {
        if value.trim().eq_ignore_ascii_case("none") {
            if args.external_ref_url.is_some() || args.external_ref_summary.is_some() {
                bail!("--external-ref-url and --external-ref-summary require --external-ref");
            }
            patch.external_ref = Some(None);
        } else {
            patch.external_ref = Some(Some(parse_external_ref_arg(
                value,
                args.external_ref_url.as_deref(),
                args.external_ref_summary.as_deref(),
            )?));
        }
    } else if args.external_ref_url.is_some() || args.external_ref_summary.is_some() {
        bail!("--external-ref-url and --external-ref-summary require --external-ref");
    }
    if let Some(actor) = &current_actor {
        patch.updated_by = Some(Some(actor.clone()));
    }
    if let Some(project) = &args.project {
        patch.project = if project.eq_ignore_ascii_case("inbox") {
            Some(None)
        } else {
            Some(Some(
                store
                    .db()
                    .find_project_by_path(project)
                    .or_else(|| store.db().find_project_by_name(project))
                    .ok_or_else(|| anyhow!("project not found: {project}"))?,
            ))
        };
    }
    if let Some(parent) = &args.parent {
        patch.parent = if parent.eq_ignore_ascii_case("none") {
            Some(None)
        } else {
            Some(Some(store.db().resolve_task(parent)?))
        };
    }
    if args.sequential {
        patch.sequential = Some(true);
    }
    if args.fullscreen {
        patch.fullscreen_reminder = Some(true);
    } else if args.no_fullscreen {
        patch.fullscreen_reminder = Some(false);
    }
    if let Some(depends) = &args.depends {
        if depends.trim().eq_ignore_ascii_case("none") {
            patch.depends = Some(None);
        } else {
            patch.depends_add = parse_dependency_ids(store.db(), depends)?;
        }
    }
    if let Some(depends) = &args.remove_depends {
        if depends.trim().eq_ignore_ascii_case("none") {
            bail!("--remove-depends takes task ids");
        }
        patch.depends_remove = parse_dependency_ids(store.db(), depends)?;
    }
    if !args.udas.is_empty() {
        patch.udas = parse_uda_pairs(&args.udas)?;
    }
    patch.remove_udas = args.remove_udas.clone();
    let changed = ids.len();
    store.execute(CoreCommand::BatchUpdateTasks {
        ids: ids.clone(),
        patch,
        add_tags: args.tag.clone(),
        remove_tags: args.remove_tag.clone(),
    })?;
    if let Some((sequential, one_off)) = step_mode {
        for id in &ids {
            store.execute(CoreCommand::SetTaskStepMode {
                id: id.clone(),
                sequential,
                steps_one_off: one_off,
            })?;
        }
    }
    if cli.json {
        let value = if let Some(id) = single_id.filter(|_| changed == 1) {
            render::task_value(store.db(), &id)
        } else {
            let values: Vec<serde_json::Value> = ids
                .iter()
                .map(|id| render::task_value(store.db(), id))
                .collect();
            json!(values)
        };
        inform!("{}", serde_json::to_string_pretty(&value)?);
    } else if changed == 1 {
        inform!("{} {}", paint.green("Updated"), paint.cyan(ids[0].short()));
    } else {
        inform!("{} {} tasks", paint.green("Updated"), changed);
    }
    Ok(())
}

fn parse_text_targets(
    db: &Db,
    filter: Option<&str>,
    parts: &[String],
    context: Option<&FilterNode>,
) -> Result<(Vec<TaskId>, String)> {
    if let Some(expression) = filter {
        if parts.is_empty() {
            bail!("no text given");
        }
        let ids = resolve_targets(db, &[], Some(expression), false, context)?;
        Ok((ids, parts.join(" ")))
    } else {
        if parts.len() < 2 {
            bail!("usage: provide a task id and the text");
        }
        let ids = resolve_tasks(db, &parts[..1])?;
        Ok((ids, parts[1..].join(" ")))
    }
}

fn cmd_annotate(cli: &Cli, args: AnnotateArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let context = active_context_node(store.paths(), store.db())?;
    let (ids, text) = parse_text_targets(
        store.db(),
        args.filter.as_deref(),
        &args.parts,
        context.as_ref().map(|(_, node)| node),
    )?;
    let outcome = store.execute(CoreCommand::AnnotateTasks { ids, text })?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "label": outcome.label,
                "affected": outcome.affected,
                "message": outcome.message,
            }))?
        );
    } else if let Some(message) = outcome.message {
        inform!("{}", paint.green(&message));
    }
    Ok(())
}

fn cmd_denotate(cli: &Cli, args: DenotateArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let (ids, text) = if let Some(expression) = args.filter.as_deref() {
        let context = active_context_node(store.paths(), store.db())?;
        let ids = resolve_targets(
            store.db(),
            &[],
            Some(expression),
            false,
            context.as_ref().map(|(_, node)| node),
        )?;
        if args.parts.is_empty() && !args.all {
            bail!("name an annotation to remove or use --all");
        }
        (ids, (!args.all).then(|| args.parts.join(" ")))
    } else {
        let Some((id, rest)) = args.parts.split_first() else {
            bail!("usage: denotate <ID> [TEXT] or denotate --filter EXPR [TEXT]");
        };
        let ids = resolve_tasks(store.db(), std::slice::from_ref(id))?;
        if rest.is_empty() && !args.all {
            bail!("name an annotation to remove or use --all");
        }
        (ids, (!args.all).then(|| rest.join(" ")))
    };
    let outcome = store.execute(CoreCommand::DenotateTasks {
        ids,
        text,
        all: args.all,
    })?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "label": outcome.label,
                "affected": outcome.affected,
                "message": outcome.message,
            }))?
        );
    } else if let Some(message) = outcome.message {
        inform!("{}", paint.green(&message));
    }
    Ok(())
}

fn cmd_start_stop(cli: &Cli, args: BulkArgs, started: bool, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let ids = {
        let context = active_context_node(store.paths(), store.db())?;
        resolve_targets(
            store.db(),
            &args.ids,
            args.filter.as_deref(),
            false,
            context.as_ref().map(|(_, node)| node),
        )?
    };
    let outcome = store.execute(CoreCommand::SetTaskStarted { ids, started })?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "label": outcome.label,
                "affected": outcome.affected,
                "message": outcome.message,
            }))?
        );
    } else if let Some(message) = outcome.message {
        inform!("{}", paint.green(&message));
    }
    Ok(())
}

fn cmd_claim(cli: &Cli, args: BulkArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let workspace_config = optional_workspace_config(store.paths());
    let actor = resolve_cli_actor(cli, workspace_config.as_ref())?.ok_or_else(|| {
        anyhow!("no workspace actor selected; run `flowlist workspace me <ACTOR>` or pass --actor")
    })?;
    let ids = {
        let context = active_context_node(store.paths(), store.db())?;
        resolve_targets(
            store.db(),
            &args.ids,
            args.filter.as_deref(),
            false,
            context.as_ref().map(|(_, node)| node),
        )?
    };
    for id in &ids {
        store.execute(CoreCommand::ClaimTask {
            id: id.clone(),
            actor: actor.clone(),
        })?;
    }
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "actor": actor,
                "claimed": ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "tasks": ids.iter().map(|id| render::task_value(store.db(), id)).collect::<Vec<_>>(),
            }))?
        );
    } else if ids.is_empty() {
        inform!("{}", paint.dim("No matching tasks to claim."));
    } else {
        inform!(
            "{} {} {} as {}",
            paint.green("Claimed"),
            ids.len(),
            if ids.len() == 1 { "task" } else { "tasks" },
            actor_detail_label(&actor)
        );
    }
    Ok(())
}

fn cmd_duplicate(cli: &Cli, args: DuplicateArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let id = store.db().resolve_task(&args.id)?;
    let outcome = store.execute(CoreCommand::DuplicateTask { id })?;
    let created = outcome
        .created
        .first()
        .cloned()
        .ok_or_else(|| runtime_error(anyhow!("the task was not duplicated")))?;
    let new_id = store.db().resolve_task(&created)?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&render::task_value(store.db(), &new_id))?
        );
    } else {
        let task = &store.db().tasks[&new_id];
        inform!(
            "{} {}  {}",
            paint.green("Duplicated as"),
            paint.cyan(task.id.short()),
            paint.bold(&task.title)
        );
    }
    Ok(())
}

fn cmd_affix(cli: &Cli, args: TitleAffixArgs, prepend: bool, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let context = active_context_node(store.paths(), store.db())?;
    let (ids, text) = parse_text_targets(
        store.db(),
        args.filter.as_deref(),
        &args.parts,
        context.as_ref().map(|(_, node)| node),
    )?;
    let outcome = store.execute(CoreCommand::AppendToTitle { ids, text, prepend })?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "label": outcome.label,
                "affected": outcome.affected,
                "message": outcome.message,
            }))?
        );
    } else if let Some(message) = outcome.message {
        inform!("{}", paint.green(&message));
    }
    Ok(())
}

fn next_page_limit() -> usize {
    if !std::io::stdout().is_terminal() {
        return 10;
    }
    terminal_size::terminal_size()
        .map(|(_, height)| (height.0 as usize).saturating_sub(8).clamp(5, 10))
        .unwrap_or(10)
}

fn cmd_urgency_report(
    cli: &Cli,
    args: UrgencyReportArgs,
    ready: bool,
    paint: &Paint,
) -> Result<()> {
    let limit = match args.limit {
        None if ready => Some(25),
        None => Some(next_page_limit()),
        Some(0) => None,
        Some(value) => Some(value),
    };
    let list_args = ListArgs {
        filter: args.filter,
        include_completed: args.include_completed,
        ready,
        next_shortlist: !ready,
        sort: "urgency".to_string(),
        group: Some("none".to_string()),
        limit,
        format: args.format,
        columns: args.columns,
        ..ListArgs::default()
    };
    cmd_list(cli, list_args, paint)
}

fn cmd_timesheet(cli: &Cli, args: TimesheetArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let db = store.db();
    let at = now();
    let today = local_date(at);
    let start_days = db.settings.week_start().num_days_from_monday() as i64;
    let today_index = today.weekday().num_days_from_monday() as i64;
    let current_start = today - Duration::days((today_index - start_days).rem_euclid(7));
    let weeks = args.weeks.clamp(1, 52) as usize;
    let mut completed_by_week: Vec<Vec<&Task>> = vec![Vec::new(); weeks];
    let mut started_by_week: Vec<Vec<&Task>> = vec![Vec::new(); weeks];
    for task in db.tasks.values() {
        if task.is_trashed() {
            continue;
        }
        if task.completed {
            if let Some(stamp) = task.completed_at {
                let date = local_date(stamp);
                let start = date
                    - Duration::days(
                        (date.weekday().num_days_from_monday() as i64 - start_days).rem_euclid(7),
                    );
                let offset = (current_start - start).num_days();
                if offset >= 0 && offset % 7 == 0 {
                    let index = offset / 7;
                    if index >= 0 && index < weeks as i64 {
                        completed_by_week[index as usize].push(task);
                    }
                }
            }
        } else if let Some(stamp) = task.started_at {
            let date = local_date(stamp);
            let start = date
                - Duration::days(
                    (date.weekday().num_days_from_monday() as i64 - start_days).rem_euclid(7),
                );
            let offset = (current_start - start).num_days();
            if offset >= 0 && offset % 7 == 0 {
                let index = offset / 7;
                if index >= 0 && index < weeks as i64 {
                    started_by_week[index as usize].push(task);
                }
            }
        }
    }
    let mut json_weeks = Vec::new();
    let mut printed_any = false;
    for index in 0..weeks {
        let start = current_start - Duration::days(index as i64 * 7);
        let end = start + Duration::days(6);
        let mut completed = std::mem::take(&mut completed_by_week[index]);
        completed.sort_by_key(|task| task.completed_at);
        let mut started = std::mem::take(&mut started_by_week[index]);
        started.sort_by_key(|task| task.started_at);
        let has_rows = !completed.is_empty() || !started.is_empty();
        printed_any |= has_rows;
        if cli.json {
            json_weeks.push(json!({
                "start": start.to_string(),
                "end": end.to_string(),
                "completed": completed.iter().map(|task| render::task_value(db, &task.id)).collect::<Vec<_>>(),
                "started": started.iter().map(|task| render::task_value(db, &task.id)).collect::<Vec<_>>(),
            }));
        } else {
            let label = format!(
                "Week of {} – {}",
                start.format("%-d %b"),
                end.format("%-d %b %Y")
            );
            inform!("{}", paint.bold(&label));
            if !has_rows {
                inform!("  {}", paint.dim("Nothing logged."));
            }
            for task in &started {
                let when = task
                    .started_at
                    .map(|stamp| {
                        stamp
                            .with_timezone(&chrono::Local)
                            .format("%a %-d %b %H:%M")
                            .to_string()
                    })
                    .unwrap_or_default();
                inform!(
                    "  {} {}  {}  {}",
                    paint.cyan("▶"),
                    paint.dim(&when),
                    task.title,
                    paint.dim(task.id.short())
                );
            }
            for task in &completed {
                let when = task
                    .completed_at
                    .map(|stamp| {
                        stamp
                            .with_timezone(&chrono::Local)
                            .format("%a %-d %b %H:%M")
                            .to_string()
                    })
                    .unwrap_or_default();
                inform!(
                    "  {} {}  {}  {}",
                    paint.green("✓"),
                    paint.dim(&when),
                    task.title,
                    paint.dim(task.id.short())
                );
            }
            if index + 1 < weeks {
                inform!("");
            }
        }
    }
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({ "weeks": json_weeks }))?
        );
    } else if !printed_any {
        inform!(
            "{}",
            paint.dim("No started or completed tasks in this range.")
        );
    }
    Ok(())
}

fn cmd_remove(cli: &Cli, args: RemoveArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let ids = {
        let context = active_context_node(store.paths(), store.db())?;
        resolve_targets(
            store.db(),
            &args.ids,
            args.filter.as_deref(),
            false,
            context.as_ref().map(|(_, node)| node),
        )?
    };
    let count = ids.len();
    let outcome = if args.series {
        store.execute(CoreCommand::DeleteTaskSeries { ids })?
    } else {
        store.execute(CoreCommand::DeleteTasks { ids })?
    };
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(
                &json!({"deleted": count, "series": args.series, "message": outcome.message})
            )?
        );
    } else if let Some(message) = outcome.message {
        inform!("{}", paint.red(&message));
    } else {
        inform!("{} {} to Trash", paint.red("Moved"), count);
    }
    Ok(())
}

fn cmd_trash(cli: &Cli, args: TrashArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let mut acted = false;
    let mut restored: Vec<String> = Vec::new();
    let mut deleted: Vec<String> = Vec::new();
    let mut messages: Vec<String> = Vec::new();
    let mut emptied = false;
    if !args.restore.is_empty() {
        let ids = resolve_tasks(store.db(), &args.restore)?;
        let outcome = store.execute(CoreCommand::RestoreTasks { ids })?;
        messages.extend(outcome.message.clone());
        restored.extend(outcome.affected.iter().cloned());
        if !cli.json {
            inform!(
                "{}",
                paint.green(&outcome.message.unwrap_or_else(|| "Restored".to_string()))
            );
        }
        acted = true;
    }
    if !args.delete.is_empty() {
        let ids = resolve_tasks(store.db(), &args.delete)?;
        let outcome = store.execute(CoreCommand::PurgeTasks { ids })?;
        messages.extend(outcome.message.clone());
        deleted.extend(outcome.affected.iter().cloned());
        if !cli.json {
            inform!(
                "{}",
                paint.red(&outcome.message.unwrap_or_else(|| "Deleted".to_string()))
            );
        }
        acted = true;
    }
    if args.empty {
        let outcome = store.execute(CoreCommand::PurgeExpiredTrash { before: now() })?;
        messages.extend(outcome.message.clone());
        deleted.extend(outcome.affected.iter().cloned());
        emptied = true;
        if !cli.json {
            inform!(
                "{}",
                paint.red(
                    &outcome
                        .message
                        .unwrap_or_else(|| "Emptied Trash".to_string())
                )
            );
        }
        acted = true;
    }
    if acted {
        if cli.json {
            inform!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "ok": true,
                    "restored": restored,
                    "deleted": deleted,
                    "emptied": emptied,
                    "messages": messages,
                }))?
            );
        }
        return Ok(());
    }

    store.refresh()?;
    let db = store.db();
    let at = now();
    let groups = query::view(db, BuiltinPerspective::Trash, at);
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&render::groups_value(db, &groups))?
        );
        return Ok(());
    }
    let mut printed = false;
    for group in &groups {
        for row in &group.rows {
            if let Some(task) = db.tasks.get(&row.id) {
                printed = true;
                inform!("{}", format_task_line(db, task, row, at, paint));
            }
        }
    }
    if !printed {
        inform!("{}", paint.dim("Trash is empty."));
    } else {
        inform!(
            "{}",
            paint.dim("restore with `flowlist trash --restore ID` · empty with `--empty`")
        );
    }
    Ok(())
}

fn cmd_archive(cli: &Cli, args: ArchiveArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let mut messages: Vec<String> = Vec::new();
    let mut acted = false;
    if args.projects_days.is_some() || args.tasks_days.is_some() {
        store.refresh()?;
        let plan = flowlist_core::archive_rules::plan(
            store.db(),
            now(),
            args.projects_days,
            args.tasks_days,
        );
        if plan.is_empty() {
            messages.push("Nothing to compact right now".to_string());
            acted = true;
        } else {
            let outcome = store.execute(CoreCommand::CompactArchive {
                projects: plan.projects,
                tasks: plan.tasks,
            })?;
            messages.push(outcome.message.unwrap_or(outcome.label));
            acted = true;
        }
    }
    let resolve = |store: &Store, specs: &[String]| -> Result<(Vec<ProjectId>, Vec<TaskId>)> {
        let mut projects: Vec<ProjectId> = Vec::new();
        let mut tasks: Vec<TaskId> = Vec::new();
        for spec in specs {
            match store.archive().db.resolve_item(spec)? {
                flowlist_core::archive::ArchiveItem::Project(id) => {
                    if !projects.contains(&id) {
                        projects.push(id);
                    }
                }
                flowlist_core::archive::ArchiveItem::Task(id) => {
                    if !tasks.contains(&id) {
                        tasks.push(id);
                    }
                }
            }
        }
        Ok((projects, tasks))
    };
    if !args.restore.is_empty() {
        let (projects, tasks) = resolve(&store, &args.restore)?;
        let outcome = store.execute(CoreCommand::RestoreArchive { projects, tasks })?;
        messages.push(outcome.message.unwrap_or(outcome.label));
        acted = true;
    }
    if !args.delete.is_empty() {
        let (projects, tasks) = resolve(&store, &args.delete)?;
        let outcome = store.execute(CoreCommand::DeleteArchive { projects, tasks })?;
        messages.push(outcome.message.unwrap_or(outcome.label));
        acted = true;
    }
    if acted {
        if cli.json {
            inform!(
                "{}",
                serde_json::to_string_pretty(&json!({"ok": true, "messages": messages}))?
            );
        } else {
            for message in messages {
                inform!("{}", paint.green(&message));
            }
        }
        return Ok(());
    }

    store.refresh()?;
    let archive = &store.archive().db;
    let (projects, tasks) = archive.search(args.search.as_deref().unwrap_or(""));
    if cli.json {
        let project_values: Vec<serde_json::Value> = projects
            .iter()
            .map(|entry| {
                let (done, total) = ArchiveDb::project_progress(entry);
                json!({
                    "id": entry.project.id.to_string(),
                    "short_id": entry.project.id.short(),
                    "name": entry.project.name,
                    "folder_path": entry.folder_path,
                    "status": entry.project.status.label(),
                    "status_key": entry.project.status.slug(),
                    "tags": entry.tag_names,
                    "done": done,
                    "total": total,
                    "archived_at": entry.archived_at.to_rfc3339(),
                    "finished_at": ArchiveDb::project_finished_at(entry).to_rfc3339(),
                })
            })
            .collect();
        let task_values: Vec<serde_json::Value> = tasks
            .iter()
            .map(|entry| {
                json!({
                    "id": entry.task.id.to_string(),
                    "short_id": entry.task.id.short(),
                    "title": entry.task.title,
                    "project_path": entry.project_path,
                    "tags": entry.tag_names,
                    "completed_at": entry.task.completed_at.map(|at| at.to_rfc3339()),
                    "archived_at": entry.archived_at.to_rfc3339(),
                    "descendants": entry.descendants.len(),
                })
            })
            .collect();
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "projects": project_values,
                "tasks": task_values,
            }))?
        );
        return Ok(());
    }
    if projects.is_empty() && tasks.is_empty() {
        if args.search.is_some() {
            inform!("{}", paint.dim("No compacted items match."));
        } else {
            inform!("{}", paint.dim("The compacted archive is empty."));
        }
        return Ok(());
    }
    if !projects.is_empty() {
        inform!("{}", paint.dim("Compacted projects"));
        for entry in &projects {
            let (done, total) = ArchiveDb::project_progress(entry);
            let location = if entry.folder_path.is_empty() {
                "Library".to_string()
            } else {
                entry.folder_path.clone()
            };
            inform!(
                "  {}  {}  · {}  · {}/{} done  · {}",
                paint.dim(entry.project.id.short()),
                entry.project.name,
                paint.dim(&location),
                done,
                total,
                entry.project.status.label()
            );
        }
    }
    if !tasks.is_empty() {
        if !projects.is_empty() {
            inform!("");
        }
        inform!("{}", paint.dim("Compacted completed tasks"));
        for entry in &tasks {
            let project = entry
                .project_path
                .clone()
                .unwrap_or_else(|| "Inbox".to_string());
            let when = entry
                .task
                .completed_at
                .map(|at| {
                    flowlist_core::time::local_date(at)
                        .format("%Y-%m-%d")
                        .to_string()
                })
                .unwrap_or_default();
            inform!(
                "  {}  {}  · {}  · completed {}",
                paint.dim(entry.task.id.short()),
                entry.task.title,
                paint.dim(&project),
                when
            );
        }
    }
    inform!(
        "{}",
        paint.dim("restore with `flowlist archive --restore ID` · delete with `--delete ID`")
    );
    Ok(())
}

fn cmd_mv(cli: &Cli, args: MvArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let ids = resolve_tasks(store.db(), &args.ids)?;
    let targets = [args.project.is_some(), args.parent.is_some(), args.inbox]
        .into_iter()
        .filter(|value| *value)
        .count();
    if targets != 1 {
        bail!("choose exactly one destination: --project, --parent or --inbox");
    }
    let position = match (&args.before, &args.after, args.start) {
        (Some(before), None, false) => Position::Before(store.db().resolve_task(before)?),
        (None, Some(after), false) => Position::After(store.db().resolve_task(after)?),
        (None, None, true) => Position::Start,
        (None, None, false) => Position::End,
        _ => bail!("choose at most one of --before, --after or --start"),
    };
    let placement = if let Some(project) = &args.project {
        let project = store
            .db()
            .find_project_by_path(project)
            .or_else(|| store.db().find_project_by_name(project))
            .ok_or_else(|| anyhow!("project not found: {project}"))?;
        TaskPlacement::Project { project, position }
    } else if let Some(parent) = &args.parent {
        TaskPlacement::Parent {
            parent: store.db().resolve_task(parent)?,
            position,
        }
    } else {
        TaskPlacement::Inbox(position)
    };
    let outcome = store.execute(CoreCommand::MoveTasks { ids, placement })?;
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "moved": outcome.affected.len(),
                "ids": outcome.affected,
                "message": outcome.message,
            }))?
        );
    } else if let Some(message) = outcome.message {
        inform!("{}", paint.green(&message));
    } else {
        inform!("{} {} tasks", paint.green("Moved"), outcome.affected.len());
    }
    Ok(())
}

fn cmd_checklist(cli: &Cli, args: ChecklistArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command {
        ChecklistCommand::List { task, hide_done } => {
            store.refresh()?;
            let db = store.db();
            let task_id = db.resolve_task(&task)?;
            let task = db.tasks.get(&task_id).expect("resolved task");
            if cli.json {
                let items: Vec<serde_json::Value> = task
                    .checklist
                    .iter()
                    .filter(|item| !hide_done || !item.completed)
                    .map(|item| {
                        json!({
                            "id": item.id.to_string(),
                            "short_id": item.id.short(),
                            "title": item.title,
                            "completed": item.completed,
                        })
                    })
                    .collect();
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "task": render::task_value(db, &task_id),
                        "items": items,
                    }))?
                );
            } else {
                let (done, total) = task.checklist_progress();
                inform!(
                    "{}  {}  {}",
                    paint.cyan(task.id.short()),
                    paint.bold(&task.title),
                    paint.dim(&format!("{done}/{total}"))
                );
                for (index, item) in task.checklist.iter().enumerate() {
                    if hide_done && item.completed {
                        continue;
                    }
                    inform!(
                        "  {} {}  {}  {}",
                        paint.dim(&index.to_string()),
                        if item.completed {
                            paint.green("✓")
                        } else {
                            paint.dim("○")
                        },
                        if item.completed {
                            paint.dim(&item.title)
                        } else {
                            item.title.clone()
                        },
                        paint.dim(item.id.short())
                    );
                }
                if task.checklist.is_empty() {
                    inform!("  {}", paint.dim("No checklist items."));
                }
            }
        }
        ChecklistCommand::Add {
            task,
            title,
            before,
        } => {
            let task_id = store.db().resolve_task(&task)?;
            let title = title.join(" ");
            let outcome = store.execute(CoreCommand::AddChecklistItem {
                task: task_id.clone(),
                title: title.trim().to_string(),
                position: before,
            })?;
            let created = outcome.created.first().cloned().unwrap_or_default();
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::task_value(store.db(), &task_id))?
                );
            } else {
                let short = created
                    .get(created.len().saturating_sub(8)..)
                    .unwrap_or(&created);
                inform!(
                    "{} {}",
                    paint.green("Added checklist item"),
                    paint.cyan(short)
                );
            }
        }
        ChecklistCommand::Set {
            task,
            item,
            title,
            done,
            undone,
        } => {
            if done && undone {
                bail!("choose at most one of --done or --undone");
            }
            let (task_id, item_id) = resolve_checklist(store.db(), &task, &item)?;
            let title = title
                .map(|value| value.trim().to_string())
                .or_else(|| {
                    store
                        .db()
                        .tasks
                        .get(&task_id)
                        .and_then(|task| task.checklist_item(&item_id))
                        .map(|item| item.title.clone())
                })
                .unwrap_or_default();
            store.execute(CoreCommand::UpdateChecklistItem {
                task: task_id.clone(),
                item: item_id.clone(),
                title,
                completed: if done {
                    Some(true)
                } else if undone {
                    Some(false)
                } else {
                    None
                },
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::task_value(store.db(), &task_id))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.green("Updated checklist item"),
                    paint.cyan(item_id.short())
                );
            }
        }
        ChecklistCommand::Move { task, item, to } => {
            let (task_id, item_id) = resolve_checklist(store.db(), &task, &item)?;
            store.execute(CoreCommand::MoveChecklistItem {
                task: task_id.clone(),
                item: item_id.clone(),
                to,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::task_value(store.db(), &task_id))?
                );
            } else {
                inform!(
                    "{} {} → {}",
                    paint.green("Moved checklist item"),
                    paint.cyan(item_id.short()),
                    to
                );
            }
        }
        ChecklistCommand::Remove { task, item } => {
            let (task_id, item_id) = resolve_checklist(store.db(), &task, &item)?;
            store.execute(CoreCommand::DeleteChecklistItem {
                task: task_id.clone(),
                item: item_id.clone(),
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::task_value(store.db(), &task_id))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.red("Deleted checklist item"),
                    paint.cyan(item_id.short())
                );
            }
        }
    }
    Ok(())
}

fn resolve_checklist(db: &Db, task_spec: &str, item_spec: &str) -> Result<(TaskId, ChecklistId)> {
    let task_id = db.resolve_task(task_spec)?;
    let task = db
        .tasks
        .get(&task_id)
        .ok_or_else(|| anyhow!("task not found: {task_spec}"))?;
    let matches: Vec<&ChecklistId> = task
        .checklist
        .iter()
        .filter(|item| item.id.matches_spec(item_spec))
        .map(|item| &item.id)
        .collect();
    match matches.as_slice() {
        [] => bail!("checklist item not found: {item_spec}"),
        [item] => Ok((task_id, (*item).clone())),
        _ => bail!("checklist item id is ambiguous: {item_spec}"),
    }
}

fn cmd_completions(args: CompletionsArgs, paint: &Paint) -> Result<()> {
    match (args.install, args.shell) {
        (false, Some(shell)) => {
            clap_complete::generate(
                shell,
                &mut Cli::command(),
                "flowlist",
                &mut std::io::stdout(),
            );
            Ok(())
        }
        (true, Some(shell)) => install_completions(shell, paint),
        (true, None) => install_completions(detected_shell()?, paint),
        (false, None) => {
            bail!("pass a shell, or --install to detect it (bash, elvish, fish, powershell, zsh)")
        }
    }
}

fn home_dir() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME is not set")
}

fn config_home() -> Result<PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME") {
        Some(path) => Ok(PathBuf::from(path)),
        None => Ok(home_dir()?.join(".config")),
    }
}

fn data_home() -> Result<PathBuf> {
    match std::env::var_os("XDG_DATA_HOME") {
        Some(path) => Ok(PathBuf::from(path)),
        None => Ok(home_dir()?.join(".local").join("share")),
    }
}

fn detected_shell() -> Result<clap_complete::Shell> {
    use clap_complete::Shell;
    let shell = std::env::var("SHELL").unwrap_or_default();
    let name = std::path::Path::new(&shell)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    #[cfg(windows)]
    if name.is_empty() && std::env::var_os("PSModulePath").is_some() {
        return Ok(Shell::PowerShell);
    }
    match name {
        "bash" => Ok(Shell::Bash),
        "elvish" => Ok(Shell::Elvish),
        "fish" => Ok(Shell::Fish),
        "pwsh" | "powershell" => Ok(Shell::PowerShell),
        "zsh" => Ok(Shell::Zsh),
        _ => {
            bail!("could not tell your shell from $SHELL; try `flowlist completions zsh --install`")
        }
    }
}

fn install_completions(shell: clap_complete::Shell, paint: &Paint) -> Result<()> {
    use clap_complete::Shell;
    if shell == Shell::PowerShell {
        #[cfg(windows)]
        {
            return install_powershell_completions(paint);
        }
        #[cfg(not(windows))]
        {
            bail!(
                "PowerShell has no per-command completion file; add it to your profile with: flowlist completions powershell >> $PROFILE"
            );
        }
    }
    let path = match shell {
        Shell::Fish => config_home()?
            .join("fish")
            .join("completions")
            .join("flowlist.fish"),
        Shell::Bash => data_home()?
            .join("bash-completion")
            .join("completions")
            .join("flowlist"),
        Shell::Zsh => home_dir()?.join(".zfunc").join("_flowlist"),
        Shell::Elvish => config_home()?
            .join("elvish")
            .join("lib")
            .join("flowlist.elv"),
        _ => unreachable!("handled above"),
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("could not create {}", parent.display()))?;
    }
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut Cli::command(), "flowlist", &mut script);
    std::fs::write(&path, script).with_context(|| format!("could not write {}", path.display()))?;
    inform!("{} {}", paint.green("Wrote"), path.display());
    match shell {
        Shell::Fish => inform!("{}", paint.dim("Open a new shell to use it.")),
        Shell::Bash => inform!(
            "{}",
            paint.dim("Open a new shell; bash-completion reads this folder automatically.")
        ),
        Shell::Zsh => {
            inform!(
                "{}",
                paint.dim("If completions do not appear, add this to ~/.zshrc and restart zsh:")
            );
            inform!("  fpath=(~/.zfunc $fpath)");
        }
        Shell::Elvish => {
            inform!(
                "{}",
                paint.dim("Add this to ~/.config/elvish/rc.elv and restart elvish:")
            );
            inform!("  use flowlist");
        }
        _ => {}
    }
    Ok(())
}

/// PowerShell profiles are dot-sourced files, not a per-command completion
/// folder. Keep the generated script in LocalAppData and add one line to the
/// profile so updates only rewrite the script.
#[cfg(windows)]
fn install_powershell_completions(paint: &Paint) -> Result<()> {
    let local = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
    let script = PathBuf::from(local)
        .join("Flowlist")
        .join("completions")
        .join("flowlist.ps1");
    if let Some(parent) = script.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("could not create {}", parent.display()))?;
    }
    let mut completions = Vec::new();
    clap_complete::generate(
        clap_complete::Shell::PowerShell,
        &mut Cli::command(),
        "flowlist",
        &mut completions,
    );
    std::fs::write(&script, completions)
        .with_context(|| format!("could not write {}", script.display()))?;

    let profile = powershell_profile()?;
    if let Some(parent) = profile.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("could not create {}", parent.display()))?;
    }
    let line = r#". "$env:LOCALAPPDATA\Flowlist\completions\flowlist.ps1""#;
    let existing = std::fs::read_to_string(&profile).unwrap_or_default();
    if !existing.lines().any(|entry| entry.trim() == line) {
        let mut text = existing;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("\n# Flowlist completions\n");
        text.push_str(line);
        text.push('\n');
        std::fs::write(&profile, text)
            .with_context(|| format!("could not write {}", profile.display()))?;
    }
    inform!("{} {}", paint.green("Wrote"), script.display());
    inform!(
        "{}",
        paint.dim(&format!(
            "Added it to {}; open a new PowerShell.",
            profile.display()
        ))
    );
    Ok(())
}

#[cfg(windows)]
fn powershell_profile() -> Result<PathBuf> {
    let home = std::env::var_os("USERPROFILE").context("USERPROFILE is not set")?;
    let documents = PathBuf::from(home).join("Documents");
    let modern = documents.join("PowerShell");
    let legacy = documents.join("WindowsPowerShell");
    let directory = if modern.exists() {
        modern
    } else if legacy.exists() {
        legacy
    } else {
        modern
    };
    Ok(directory.join("Microsoft.PowerShell_profile.ps1"))
}

fn agenda_groups(
    db: &Db,
    at: chrono::DateTime<Utc>,
    available: bool,
    hide_overdue: bool,
) -> Vec<Group> {
    let rows = |condition: Condition, sort: SortBy| {
        let mut conditions = vec![condition];
        if available {
            conditions.push(Condition::Status {
                value: TaskStatus::Available,
            });
        }
        let filter = FilterNode::all_conditions(conditions);
        query::run(db, &filter, sort, GroupBy::None, false, at)
            .into_iter()
            .next()
            .map(|group| group.rows)
            .unwrap_or_default()
    };

    let overdue = rows(
        Condition::Due {
            window: DueWindow::Overdue,
        },
        SortBy::Due,
    );
    let due_today = rows(
        Condition::Due {
            window: DueWindow::Today,
        },
        SortBy::Due,
    );
    let shown: std::collections::HashSet<&TaskId> = due_today
        .iter()
        .chain(if hide_overdue {
            [].iter()
        } else {
            overdue.iter()
        })
        .map(|row| &row.id)
        .collect();
    let planned_today: Vec<_> = rows(
        Condition::Planned {
            window: DueWindow::Today,
        },
        SortBy::Planned,
    )
    .into_iter()
    .filter(|row| !shown.contains(&row.id))
    .collect();

    let mut groups = Vec::new();
    for (key, title, position, rows) in [
        ("agenda:overdue", "Overdue", 0, overdue),
        ("agenda:today", "Due today", 1, due_today),
        ("agenda:planned", "Planned today", 2, planned_today),
    ] {
        if rows.is_empty() {
            continue;
        }
        groups.push(Group {
            projects: Vec::new(),
            key: key.to_string(),
            title: title.to_string(),
            position,
            rows,
        });
    }
    groups
}

fn cmd_agenda(cli: &Cli, args: AgendaArgs, paint: &Paint) -> Result<()> {
    if let Some(spec) = &args.columns
        && matches!(spec.trim().to_lowercase().as_str(), "help" | "columns")
    {
        print_column_help();
        return Ok(());
    }
    let mut store = open_store(cli)?;
    store.refresh()?;
    let db = store.db();
    let at = now();
    let context = active_context_node(store.paths(), db)?;
    let mut groups = agenda_groups(db, at, args.available, args.hide_overdue);
    if let Some((_, node)) = &context {
        groups = filter_groups_by_node(db, groups, node, at);
    }
    if args.hide_overdue {
        groups.retain(|group| group.key != "agenda:overdue");
    }
    if let Some(limit) = args.limit {
        let mut remaining = limit;
        groups = groups
            .into_iter()
            .filter_map(|mut group| {
                if remaining == 0 {
                    return None;
                }
                group.rows.truncate(remaining);
                remaining -= group.rows.len();
                (!group.rows.is_empty()).then_some(group)
            })
            .collect();
    }
    let total: usize = groups.iter().map(|group| group.rows.len()).sum();

    let format = parse_output_format(args.format.as_deref(), args.tidy, args.columns.is_some())?;
    if cli.json || format == ListFormat::Json {
        println!(
            "{}",
            serde_json::to_string_pretty(&render::groups_value(db, &groups))?
        );
        return Ok(());
    }
    if format == ListFormat::Table {
        print_table(
            db,
            &groups,
            at,
            paint,
            &columns_from(args.columns.as_deref())?,
        );
        return Ok(());
    }
    if format == ListFormat::Tsv {
        print_tsv(db, &groups, &columns_from(args.columns.as_deref())?);
        return Ok(());
    }
    if format == ListFormat::Csv {
        print_csv(db, &groups, &columns_from(args.columns.as_deref())?);
        return Ok(());
    }

    if !print_text_groups(db, &groups, at, paint) {
        println!("{}", paint.dim("Nothing on the agenda."));
        return Ok(());
    }
    println!();
    println!(
        "{}",
        paint.dim(&format!(
            "{} {}",
            total,
            if total == 1 { "task" } else { "tasks" }
        ))
    );
    Ok(())
}

enum LogRow<'a> {
    Entry(usize, &'a persist::HistoryEntry),
    Gap,
}

fn cmd_log(cli: &Cli, args: LogArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    store.refresh()?;
    let history = store.history();
    let total = history.entries.len();
    let cursor = history.cursor;
    let take = if args.limit == 0 {
        total
    } else {
        args.limit.min(total)
    };
    let start = total.saturating_sub(take);
    let mut rows: Vec<LogRow> = (start..total)
        .rev()
        .map(|index| LogRow::Entry(index, &history.entries[index]))
        .collect();
    if cursor < start {
        rows.push(LogRow::Gap);
        rows.push(LogRow::Entry(cursor, &history.entries[cursor]));
    }

    let label_of = |entry: &persist::HistoryEntry| store.history_label(&entry.label);
    let revision_of = |entry: &persist::HistoryEntry| {
        if entry.revision == 0 {
            "-".to_string()
        } else {
            format!("#{}", entry.revision)
        }
    };
    let time_of = |entry: &persist::HistoryEntry| {
        entry
            .at
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string()
    };

    if cli.json {
        let entries: Vec<serde_json::Value> = rows
            .iter()
            .filter_map(|row| match row {
                LogRow::Entry(index, entry) => Some(json!({
                    "revision": entry.revision,
                    "at": entry.at,
                    "label": label_of(entry),
                    "current": *index == cursor,
                    "redo": *index > cursor,
                })),
                LogRow::Gap => None,
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "revision": store.revision(),
                "cursor": cursor,
                "undo": store.undo_label(),
                "redo": store.redo_label(),
                "entries": entries,
            }))?
        );
        return Ok(());
    }

    let width = rows
        .iter()
        .filter_map(|row| match row {
            LogRow::Entry(_, entry) => Some(revision_of(entry).len()),
            LogRow::Gap => None,
        })
        .max()
        .unwrap_or(1);
    for row in rows {
        match row {
            LogRow::Gap => println!("  {}  {}", " ".repeat(width), paint.dim("…")),
            LogRow::Entry(index, entry) => {
                let marker = if index == cursor { "→" } else { " " };
                let suffix = if index > cursor { "  (redo)" } else { "" };
                let text = format!(
                    "{marker} {:>width$}  {}  {}{suffix}",
                    revision_of(entry),
                    time_of(entry),
                    label_of(entry),
                    width = width
                );
                if index == cursor {
                    println!("{}", paint.bold(&text));
                } else if index > cursor {
                    println!("{}", paint.dim(&text));
                } else {
                    println!("{text}");
                }
            }
        }
    }
    let mut next = Vec::new();
    if let Some(undo) = store.undo_label() {
        next.push(undo);
    }
    if let Some(redo) = store.redo_label() {
        next.push(redo);
    }
    println!();
    if next.is_empty() {
        println!("{}", paint.dim("Nothing to undo or redo."));
    } else {
        println!("{}", paint.dim(&next.join(" · ")));
    }
    Ok(())
}

fn cmd_undo(cli: &Cli, args: UndoArgs, redo: bool, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let mut labels = Vec::new();
    for _ in 0..args.steps.max(1) {
        let outcome = if redo { store.redo()? } else { store.undo()? };
        labels.push(outcome.label);
    }
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({"steps": labels}))?
        );
    } else {
        for label in labels {
            inform!(
                "{} {}",
                paint.green(if redo { "Redo:" } else { "Undo:" }),
                label
            );
        }
    }
    Ok(())
}

fn cmd_tag(cli: &Cli, args: TagArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command {
        TagCommand::Add(args) => {
            let (parent, name) = split_parent_path(&args.path, args.parent.as_deref());
            let parent_id = match parent {
                Some(path) => Some(ensure_tag_chain(&mut store, &path)?),
                None => None,
            };
            let status = args
                .status
                .as_deref()
                .map(parse_tag_status)
                .transpose()?
                .unwrap_or(TagStatus::Available);
            let location = match (args.lat, args.lon) {
                (Some(lat), Some(lon)) => Some(flowlist_core::model::Geo { lat, lon }),
                (None, None) => None,
                _ => bail!("--lat and --lon must be given together"),
            };
            let outcome = store.execute(CoreCommand::CreateTag {
                name,
                parent: parent_id,
                status,
                location,
                position: Position::End,
            })?;
            let created = outcome.created.first().cloned().unwrap_or_default();
            let id = store.db().resolve_tag(&created)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::tag_value(store.db(), &id))?
                );
            } else {
                inform!(
                    "{} {}  {}",
                    paint.green("Added tag"),
                    paint.cyan(id.short()),
                    store.db().tag_path(&id)
                );
            }
        }
        TagCommand::Remove { id } => {
            let id = resolve_tag(store.db(), &id)?;
            store.execute(CoreCommand::DeleteTag { id: id.clone() })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"deleted": id.to_string()}))?
                );
            } else {
                inform!("{} {}", paint.red("Deleted tag"), paint.cyan(id.short()));
            }
        }
        TagCommand::Set(args) => {
            let id = resolve_tag(store.db(), &args.id)?;
            let mut patch = TagPatch::default();
            if let Some(name) = args.name {
                patch.name = Some(name);
            }
            if let Some(parent) = &args.parent {
                patch.parent = if parent.eq_ignore_ascii_case("none") {
                    Some(None)
                } else {
                    Some(Some(resolve_tag(store.db(), parent)?))
                };
            }
            if let Some(status) = &args.status {
                patch.status = Some(parse_tag_status(status)?);
            }
            if args.clear_location {
                patch.location = Some(None);
            } else if let (Some(lat), Some(lon)) = (args.lat, args.lon) {
                patch.location = Some(Some(flowlist_core::model::Geo { lat, lon }));
            } else if args.lat.is_some() || args.lon.is_some() {
                bail!("--lat and --lon must be given together");
            }
            store.execute(CoreCommand::UpdateTag {
                id: id.clone(),
                patch,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::tag_value(store.db(), &id))?
                );
            } else {
                inform!("{} {}", paint.green("Updated tag"), paint.cyan(id.short()));
            }
        }
    }
    Ok(())
}

fn cmd_tags(cli: &Cli, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    store.refresh()?;
    let db = store.db();
    let rows = db.flatten_tags();
    if cli.json {
        let ids: Vec<TagId> = rows.iter().map(|row| row.tag.clone()).collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&render::tag_values(db, &ids))?
        );
        return Ok(());
    }
    if rows.is_empty() {
        println!("{}", paint.dim("No tags."));
        return Ok(());
    }
    let usage = db.tag_usage_counts(false);
    for row in rows {
        let tag = &db.tags[&row.tag];
        println!(
            "{}{}  {}  {}",
            "  ".repeat(row.depth as usize),
            db.tag_path(&row.tag),
            paint.dim(tag.status.label()),
            paint.dim(&format!(
                "{} task(s)",
                usage.get(&row.tag).copied().unwrap_or(0)
            ))
        );
    }
    Ok(())
}

fn cmd_project(cli: &Cli, args: ProjectArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command {
        ProjectCommand::Add(args) => {
            let reference = now();
            let settings = store.db().settings.clone();
            let (folder_path, name) = match (&args.folder, args.name.rsplit_once('/')) {
                (Some(_), Some(_)) => {
                    bail!("use either a Folder/Project name or --folder, not both")
                }
                (Some(folder), None) => (Some(folder.clone()), args.name.trim().to_string()),
                (None, Some((folder, name))) => {
                    let name = name.trim().to_string();
                    if folder.trim().is_empty() || name.is_empty() {
                        bail!("project name must not be empty");
                    }
                    (Some(folder.trim().to_string()), name)
                }
                (None, None) => (None, args.name.trim().to_string()),
            };
            let folder = match folder_path {
                Some(path) => Some(ensure_folder(&mut store, &path)?),
                None => None,
            };
            let mut new_project = NewProject::new(name);
            new_project.folder = folder;
            new_project.notes = args.note.unwrap_or_default();
            new_project.due = optional_stamp_value(&args.due, reference)?
                .map(|stamp| with_default_time(stamp, settings.default_due_time));
            new_project.defer = optional_stamp_value(&args.defer, reference)?
                .map(|stamp| with_default_time(stamp, settings.default_defer_time));
            new_project.planned = optional_stamp_value(&args.planned, reference)?;
            new_project.review_interval_days = args.review_days;
            new_project.kind = args
                .kind
                .as_deref()
                .map(parse_project_kind)
                .transpose()?
                .unwrap_or(ProjectKind::Parallel);
            new_project.sequential = args.sequential || new_project.kind == ProjectKind::Sequential;
            if let Some(completion) = &args.completion {
                new_project.complete_with_last_action = parse_completion(completion)?;
            }
            if let Some(icon) = &args.icon {
                new_project.icon = parse_project_icon(icon)?;
            }
            new_project.attachments = args
                .attachments
                .iter()
                .map(|path| path.trim().to_string())
                .filter(|path| !path.is_empty())
                .collect();
            new_project.fullscreen_reminder = args.fullscreen;
            let outcome = store.execute(CoreCommand::CreateProject(new_project))?;
            let created = outcome.created.first().cloned().unwrap_or_default();
            let id = store.db().resolve_project(&created)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::project_value(store.db(), &id))?
                );
            } else {
                inform!(
                    "{} {}  {}",
                    paint.green("Added project"),
                    paint.cyan(id.short()),
                    store.db().project_path(&id)
                );
            }
        }
        ProjectCommand::List { closed } => {
            store.refresh()?;
            let db = store.db();
            let ids: Vec<ProjectId> = db
                .flatten_containers()
                .into_iter()
                .filter_map(|row| match row.container {
                    ContainerId::Project(id) => db
                        .projects
                        .get(&id)
                        .filter(|project| {
                            (closed || !project.is_archived())
                                && (closed || project.status.is_open())
                        })
                        .map(|_| id),
                    ContainerId::Folder(_) => None,
                })
                .collect();
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::project_values(db, &ids))?
                );
            } else if ids.is_empty() {
                inform!("{}", paint.dim("No projects."));
            } else {
                for id in &ids {
                    let project = &db.projects[id];
                    let (done, total) = db.project_progress(id);
                    inform!(
                        "{}  {}  {}",
                        paint.cyan(project.id.short()),
                        db.project_path(id),
                        paint.dim(&format!("{}  {done}/{total}", project.status.label()))
                    );
                }
            }
        }
        ProjectCommand::Status { id, status } => {
            let id = resolve_project(store.db(), &id)?;
            let status = parse_project_status(&status)?;
            store.execute(CoreCommand::SetProjectStatus {
                id: id.clone(),
                status,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::project_value(store.db(), &id))?
                );
            } else {
                inform!(
                    "{} {} → {}",
                    paint.green("Project"),
                    paint.cyan(id.short()),
                    status.label()
                );
            }
        }
        ProjectCommand::Archive { ids, undo } => {
            let mut projects = Vec::new();
            for id in ids {
                projects.push(resolve_project(store.db(), &id)?);
            }
            let archived = !undo;
            let outcome = store.execute(CoreCommand::ArchiveProjects {
                ids: projects.clone(),
                archived,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "archived": archived,
                        "projects": projects.iter().map(|id| render::project_value(store.db(), id)).collect::<Vec<_>>(),
                        "message": outcome.message,
                    }))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.green(if archived { "Archived" } else { "Unarchived" }),
                    projects
                        .iter()
                        .map(|id| paint.cyan(id.short()))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
        }
        ProjectCommand::Delete { id } => {
            let id = resolve_project(store.db(), &id)?;
            store.execute(CoreCommand::DeleteProject { id: id.clone() })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"deleted": id.to_string()}))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.green("Deleted project"),
                    paint.cyan(id.short())
                );
            }
        }
        ProjectCommand::Review { id, on } => {
            let id = resolve_project(store.db(), &id)?;
            let reviewed_on = match on {
                Some(value) => flowlist_core::parse::parse_date(&value, now())?,
                None => flowlist_core::time::local_date(now()),
            };
            store.execute(CoreCommand::CompleteReview {
                id: id.clone(),
                reviewed_on,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::project_value(store.db(), &id))?
                );
            } else {
                let project = &store.db().projects[&id];
                inform!(
                    "{} {}  next review {}",
                    paint.green("Reviewed"),
                    paint.cyan(id.short()),
                    project.next_review.format("%b %-d")
                );
            }
        }
        ProjectCommand::Move {
            id,
            folder,
            before,
            after,
            start,
        } => {
            let id = resolve_project(store.db(), &id)?;
            let parent = match &folder {
                Some(path) if path.eq_ignore_ascii_case("none") => None,
                Some(path) => Some(resolve_folder(store.db(), path)?),
                None => store
                    .db()
                    .projects
                    .get(&id)
                    .and_then(|project| project.folder.clone()),
            };
            let position = if let Some(before) = before {
                ContainerPosition::Before(ContainerId::Project(resolve_project(
                    store.db(),
                    &before,
                )?))
            } else if let Some(after) = after {
                ContainerPosition::After(ContainerId::Project(resolve_project(store.db(), &after)?))
            } else if start {
                ContainerPosition::Start
            } else {
                ContainerPosition::End
            };
            store.execute(CoreCommand::MoveProject {
                id: id.clone(),
                placement: ContainerPlacement { parent, position },
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::project_value(store.db(), &id))?
                );
            } else {
                inform!(
                    "{} {}  {}",
                    paint.green("Moved project"),
                    paint.cyan(id.short()),
                    store.db().project_path(&id)
                );
            }
        }
        ProjectCommand::Edit(args) => {
            if args.fullscreen && args.no_fullscreen {
                bail!("--fullscreen and --no-fullscreen cannot be used together");
            }
            let id = resolve_project(store.db(), &args.id)?;
            let reference = now();
            let mut patch = ProjectPatch::default();
            if let Some(name) = args.name {
                patch.name = Some(name);
            }
            if let Some(note) = args.note {
                patch.notes = Some(note);
            }
            if let Some(folder) = &args.folder {
                patch.folder = if folder.eq_ignore_ascii_case("none") {
                    Some(None)
                } else {
                    Some(Some(ensure_folder(&mut store, folder)?))
                };
            }
            patch.due = optional_stamp(&args.due, reference)?.map(|value| {
                value.map(|stamp| with_default_time(stamp, store.db().settings.default_due_time))
            });
            patch.defer = optional_stamp(&args.defer, reference)?.map(|value| {
                value.map(|stamp| with_default_time(stamp, store.db().settings.default_defer_time))
            });
            patch.planned = optional_stamp(&args.planned, reference)?;
            if let Some(days) = args.review_days {
                patch.review_interval_days = Some(days);
            }
            if let Some(next) = &args.next_review {
                patch.next_review = Some(flowlist_core::parse::parse_date(next, reference)?);
            }
            if let Some(completion) = &args.completion {
                patch.complete_with_last_action = Some(parse_completion(completion)?);
            }
            if args.sequential {
                patch.sequential = Some(true);
            }
            if let Some(kind) = &args.kind {
                patch.kind = Some(parse_project_kind(kind)?);
            }
            if let Some(icon) = &args.icon {
                patch.icon = Some(parse_project_icon(icon)?);
            }
            if args.fullscreen {
                patch.fullscreen_reminder = Some(true);
            } else if args.no_fullscreen {
                patch.fullscreen_reminder = Some(false);
            }
            if args.clear_attachments {
                patch.attachments = Some(Vec::new());
            } else if !args.attachments.is_empty() {
                let mut attachments = store
                    .db()
                    .projects
                    .get(&id)
                    .map(|project| project.attachments.clone())
                    .unwrap_or_default();
                for path in &args.attachments {
                    let path = path.trim().to_string();
                    if !path.is_empty() && !attachments.contains(&path) {
                        attachments.push(path);
                    }
                }
                patch.attachments = Some(attachments);
            }
            if let Some(alerts) = &args.alerts {
                patch.alerts = Some(if alerts.eq_ignore_ascii_case("none") {
                    Vec::new()
                } else {
                    TaskAlert::parse_list(alerts).map_err(|error| anyhow!(error))?
                });
            }
            if !args.remove_notifications.is_empty() || !args.restore_notifications.is_empty() {
                let mut removed = store
                    .db()
                    .projects
                    .get(&id)
                    .map(|project| project.removed_notifications.clone())
                    .unwrap_or_default();
                for slug in &args.remove_notifications {
                    let kind = DefaultNotification::from_slug(slug)
                        .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
                    removed.insert(kind);
                }
                for slug in &args.restore_notifications {
                    let kind = DefaultNotification::from_slug(slug)
                        .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
                    removed.remove(&kind);
                }
                patch.removed_notifications = Some(removed);
            }
            if args.clear_custom_notifications || !args.custom_notifications.is_empty() {
                let mut custom = if args.clear_custom_notifications {
                    Vec::new()
                } else {
                    store
                        .db()
                        .projects
                        .get(&id)
                        .map(|project| project.custom_notifications.clone())
                        .unwrap_or_default()
                };
                for value in &args.custom_notifications {
                    let stamp = parse_custom_notification(store.db(), value, reference)?;
                    if !custom
                        .iter()
                        .any(|existing| existing.instant() == stamp.instant())
                    {
                        custom.push(stamp);
                    }
                }
                custom.sort_by_key(|stamp| stamp.instant());
                patch.custom_notifications = Some(custom);
            }
            store.execute(CoreCommand::UpdateProject {
                id: id.clone(),
                patch,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::project_value(store.db(), &id))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.green("Updated project"),
                    paint.cyan(id.short())
                );
            }
        }
    }
    Ok(())
}

fn cmd_folder(cli: &Cli, args: FolderArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command {
        FolderCommand::Add { path, fullscreen } => {
            let id = ensure_folder_with_fullscreen(&mut store, &path, fullscreen)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "id": id.to_string(),
                        "short_id": id.short(),
                        "path": store.db().folder_path(&id),
                    }))?
                );
            } else {
                inform!(
                    "{} {}  {}",
                    paint.green("Added folder"),
                    paint.cyan(id.short()),
                    store.db().folder_path(&id)
                );
            }
        }
        FolderCommand::List => {
            store.refresh()?;
            let db = store.db();
            let rows = db.flatten_containers();
            if cli.json {
                let folders: Vec<serde_json::Value> = rows
                    .iter()
                    .filter_map(|row| match &row.container {
                        ContainerId::Folder(id) => Some(json!({
                            "id": id.to_string(),
                            "short_id": id.short(),
                            "path": db.folder_path(id),
                            "depth": row.depth,
                            "projects": db.project_count(id),
                        })),
                        ContainerId::Project(_) => None,
                    })
                    .collect();
                inform!("{}", serde_json::to_string_pretty(&json!(folders))?);
            } else if rows.is_empty() {
                inform!("{}", paint.dim("No folders."));
            } else {
                for row in rows {
                    match row.container {
                        ContainerId::Folder(id) => inform!(
                            "{}{}  {}",
                            "  ".repeat(row.depth as usize),
                            db.folder_path(&id),
                            paint.dim(&format!("{} project(s)", db.project_count(&id)))
                        ),
                        ContainerId::Project(id) => inform!(
                            "{}• {}",
                            "  ".repeat(row.depth as usize),
                            db.project_path(&id)
                        ),
                    }
                }
            }
        }
        FolderCommand::Rename { id, name } => {
            let id = store.db().resolve_folder(&id)?;
            store.execute(CoreCommand::RenameFolder {
                id: id.clone(),
                name,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "id": id.to_string(),
                        "short_id": id.short(),
                        "path": store.db().folder_path(&id),
                    }))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.green("Renamed folder"),
                    paint.cyan(id.short())
                );
            }
        }
        FolderCommand::Archive { id, undo } => {
            let folder = resolve_folder(store.db(), &id)?;
            let projects: Vec<ProjectId> = store
                .db()
                .projects
                .values()
                .filter(|project| store.db().project_is_in_folder(&project.id, &folder, true))
                .map(|project| project.id.clone())
                .collect();
            let archived = !undo;
            let outcome = store.execute(CoreCommand::ArchiveProjects {
                ids: projects.clone(),
                archived,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "folder": store.db().folder_path(&folder),
                        "archived": archived,
                        "projects": projects.iter().map(|id| render::project_value(store.db(), id)).collect::<Vec<_>>(),
                        "message": outcome.message,
                    }))?
                );
            } else {
                inform!(
                    "{} {}  {}",
                    paint.green(if archived { "Archived" } else { "Unarchived" }),
                    paint.cyan(folder.short()),
                    paint.dim(&format!("{} project(s)", projects.len()))
                );
            }
        }
        FolderCommand::Remove { id } => {
            let id = store.db().resolve_folder(&id)?;
            store.execute(CoreCommand::DeleteFolder { id: id.clone() })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"deleted": id.to_string()}))?
                );
            } else {
                inform!("{} {}", paint.red("Deleted folder"), paint.cyan(id.short()));
            }
        }
    }
    Ok(())
}

fn cmd_uda(cli: &Cli, args: UdaArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command {
        UdaCommand::Define(args) => {
            let kind = UdaType::from_slug(&args.kind).ok_or_else(|| {
                anyhow!(
                    "unknown UDA type “{}” (string, numeric, uuid, date, duration)",
                    args.kind
                )
            })?;
            let mut definition = UdaDef::new(args.name, kind);
            definition.label = args.label;
            definition.values = args
                .values
                .as_deref()
                .map(|values| {
                    values
                        .split(',')
                        .map(|value| value.trim().to_string())
                        .filter(|value| !value.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            definition.default = args.default;
            let outcome = store.execute(CoreCommand::DefineUda { definition })?;
            if cli.json {
                let name = outcome.affected.first().cloned().unwrap_or_default();
                let definition = store
                    .db()
                    .settings
                    .udas
                    .get(&name)
                    .cloned()
                    .unwrap_or_default();
                inform!("{}", serde_json::to_string_pretty(&definition)?);
            } else if let Some(message) = outcome.message {
                inform!("{}", paint.green(&message));
            }
        }
        UdaCommand::List => {
            store.refresh()?;
            let db = store.db();
            let mut usage: std::collections::BTreeMap<String, usize> = Default::default();
            for task in db.tasks.values() {
                for name in task.udas.keys() {
                    *usage.entry(name.clone()).or_default() += 1;
                }
            }
            if cli.json {
                let values: Vec<serde_json::Value> = db
                    .settings
                    .udas
                    .values()
                    .map(|definition| {
                        let mut value = serde_json::to_value(definition).unwrap_or_default();
                        if let Some(object) = value.as_object_mut() {
                            object.insert(
                                "usage".into(),
                                json!(usage.get(&definition.name).copied().unwrap_or(0)),
                            );
                        }
                        value
                    })
                    .collect();
                inform!("{}", serde_json::to_string_pretty(&json!(values))?);
            } else if db.settings.udas.is_empty() {
                inform!("{}", paint.dim("No user-defined attributes."));
            } else {
                for definition in db.settings.udas.values() {
                    let usage = usage.get(&definition.name).copied().unwrap_or(0);
                    let mut line = format!(
                        "{}  {}  {}",
                        paint.cyan(&definition.name),
                        paint.dim(definition.kind.slug()),
                        definition.display_label()
                    );
                    if !definition.values.is_empty() {
                        line.push_str(&format!("  [{}]", definition.values.join(", ")));
                    }
                    if let Some(default) = &definition.default {
                        line.push_str(&format!("  default {default}"));
                    }
                    line.push_str(&format!("  {usage} task(s)"));
                    inform!("{line}");
                }
            }
        }
        UdaCommand::Remove(args) => {
            let name = args.name.trim().to_ascii_lowercase();
            let outcome = store.execute(CoreCommand::DeleteUda {
                name,
                purge: args.purge,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "affected": outcome.affected,
                        "message": outcome.message,
                    }))?
                );
            } else if let Some(message) = outcome.message {
                inform!("{}", paint.green(&message));
            }
        }
    }
    Ok(())
}

fn count_label(count: usize, singular: &str, plural: &str) -> String {
    format!("{count} {}", if count == 1 { singular } else { plural })
}

fn resolve_board(db: &Db, spec: &str) -> Result<BoardId> {
    db.resolve_board(spec).map_err(|error| anyhow!("{error}"))
}

fn resolve_board_column(db: &Db, board: &BoardId, spec: &str) -> Result<ColumnId> {
    db.board(board)?
        .resolve_column(spec)
        .map_err(|error| anyhow!("{error}"))
}

fn parse_swimlane(value: &str) -> Result<Option<BoardSwimlane>> {
    if value.trim().eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    BoardSwimlane::from_slug(value)
        .map(Some)
        .ok_or_else(|| anyhow!("swimlane must be project, folder, tag, priority, flag or none"))
}

fn parse_card_fields(value: &str) -> Result<Vec<BoardCardField>> {
    if value.trim().eq_ignore_ascii_case("none") || value.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut fields = Vec::new();
    for part in value.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let field =
            BoardCardField::from_slug(part).ok_or_else(|| anyhow!("unknown card field: {part}"))?;
        if !fields.contains(&field) {
            fields.push(field);
        }
    }
    Ok(fields)
}

fn parse_wip_policy(value: &str) -> Result<WipPolicy> {
    match value.trim().to_ascii_lowercase().as_str() {
        "block" | "blocking" | "hard" => Ok(WipPolicy::Block),
        "warn" | "warning" | "soft" => Ok(WipPolicy::Warn),
        other => bail!("wip policy must be block or warn, not {other}"),
    }
}

fn parse_board_columns(spec: Option<&str>, done_column: Option<&str>) -> Result<Vec<BoardColumn>> {
    let (names, defaulted) = match spec {
        Some(value) => (
            value
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>(),
            false,
        ),
        None => (
            vec![
                "Backlog".to_string(),
                "Doing".to_string(),
                "Done".to_string(),
            ],
            true,
        ),
    };
    if names.is_empty() {
        bail!("a board needs at least one column");
    }
    let done_index = match done_column {
        Some(value) if value.trim().eq_ignore_ascii_case("none") => None,
        Some(value) => Some(
            names
                .iter()
                .position(|name| name.eq_ignore_ascii_case(value.trim()))
                .ok_or_else(|| anyhow!("done column “{value}” is not one of the board columns"))?,
        ),
        None if defaulted => names
            .iter()
            .position(|name| name.eq_ignore_ascii_case("Done")),
        None => names.iter().position(|name| {
            matches!(
                name.to_ascii_lowercase().as_str(),
                "done" | "complete" | "completed"
            )
        }),
    };
    Ok(names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            if Some(index) == done_index {
                BoardColumn::done(name)
            } else {
                BoardColumn::new(name)
            }
        })
        .collect())
}

fn optional_wip(value: &Option<String>) -> Result<Option<Option<u32>>> {
    match value {
        None => Ok(None),
        Some(text) if text.trim().eq_ignore_ascii_case("none") => Ok(Some(None)),
        Some(text) => Ok(Some(Some(
            text.trim()
                .parse::<u32>()
                .with_context(|| format!("invalid WIP limit: {text}"))?,
        ))),
    }
}

fn card_position(
    db: &Db,
    top: bool,
    _bottom: bool,
    before: &Option<String>,
    after: &Option<String>,
) -> Result<CardPosition> {
    if top {
        return Ok(CardPosition::Top);
    }
    if let Some(before) = before {
        return Ok(CardPosition::Before(db.resolve_task(before)?));
    }
    if let Some(after) = after {
        return Ok(CardPosition::After(db.resolve_task(after)?));
    }
    Ok(CardPosition::Bottom)
}

fn column_position(
    db: &Db,
    board: &BoardId,
    before: &Option<String>,
    after: &Option<String>,
    start: bool,
    _end: bool,
) -> Result<ColumnPosition> {
    if let Some(before) = before {
        return Ok(ColumnPosition::Before(resolve_board_column(
            db, board, before,
        )?));
    }
    if let Some(after) = after {
        return Ok(ColumnPosition::After(resolve_board_column(
            db, board, after,
        )?));
    }
    if start {
        return Ok(ColumnPosition::Start);
    }
    Ok(ColumnPosition::End)
}

fn cmd_board(cli: &Cli, args: BoardArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command {
        BoardCommand::List { all } => {
            store.refresh()?;
            let db = store.db();
            let at = now();
            let mut boards: Vec<&flowlist_core::model::Board> = db
                .boards
                .values()
                .filter(|board| all || !board.archived)
                .collect();
            boards.sort_by_key(|board| (board.position, board.name.to_lowercase()));
            let ids: Vec<BoardId> = boards.iter().map(|board| board.id.clone()).collect();
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::board_values(db, &ids))?
                );
            } else if boards.is_empty() {
                inform!("{}", paint.dim("No boards."));
            } else {
                for board in boards {
                    let summary = render::board_summary_value(db, board, at);
                    let columns = summary["column_count"].as_u64().unwrap_or(0);
                    let cards = summary["card_count"].as_u64().unwrap_or(0);
                    inform!(
                        "{}  {}{}  {}",
                        paint.cyan(board.id.short()),
                        paint.bold(&board.name),
                        if board.archived { "  (archived)" } else { "" },
                        paint.dim(&format!(
                            "{} · {} card{}",
                            count_label(columns as usize, "column", "columns"),
                            cards,
                            if cards == 1 { "" } else { "s" }
                        ))
                    );
                }
            }
        }
        BoardCommand::Show(args) => {
            store.refresh()?;
            let board_id = resolve_board(store.db(), &args.board)?;
            let board = store.db().board(&board_id)?.clone();
            let at = now();
            let view = query::board_view(store.db(), &board, at);
            let only_column = match &args.column {
                Some(spec) => Some(resolve_board_column(store.db(), &board_id, spec)?),
                None => None,
            };
            if cli.json {
                let mut value = render::board_value(store.db(), &board_id, at);
                if let Some(column_id) = &only_column
                    && let Some(columns) = value
                        .get_mut("columns")
                        .and_then(|value| value.as_array_mut())
                {
                    columns.retain(|entry| {
                        entry.get("id").and_then(|value| value.as_str()) == Some(column_id.as_str())
                    });
                }
                inform!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                inform!(
                    "{} {}  {}",
                    paint.bold(&board.name),
                    paint.cyan(board.id.short()),
                    paint.dim(&format!(
                        "{} · {} card{}",
                        count_label(board.columns.len(), "column", "columns"),
                        view.columns
                            .iter()
                            .map(|column| column.count)
                            .sum::<usize>(),
                        if view
                            .columns
                            .iter()
                            .map(|column| column.count)
                            .sum::<usize>()
                            == 1
                        {
                            ""
                        } else {
                            "s"
                        }
                    ))
                );
                if !board.description.is_empty() {
                    inform!("  {}", paint.dim(&board.description));
                }
                if let Some(swimlane) = board.swimlane_by {
                    inform!(
                        "  {}",
                        paint.dim(&format!("Swimlanes: {}", swimlane.slug()))
                    );
                }
                for column in &view.columns {
                    if only_column
                        .as_ref()
                        .is_some_and(|id| &column.column.id != id)
                    {
                        continue;
                    }
                    let over = if column.over_wip { "  (over WIP)" } else { "" };
                    let headline = match column.column.wip_limit {
                        Some(limit) => {
                            format!("{} · {}/{}", column.column.name, column.count, limit)
                        }
                        None => format!("{} · {}", column.column.name, column.count),
                    };
                    inform!("\n{}", paint.bold(&format!("{headline}{over}")));
                    if column.cards.is_empty() {
                        inform!("  {}", paint.dim("No cards."));
                        continue;
                    }
                    for card in &column.cards {
                        let Some(task) = store.db().tasks.get(&card.task) else {
                            continue;
                        };
                        let row = query::row_for(store.db(), &card.task, at);
                        let mut line = format_task_line(store.db(), task, &row, at, paint);
                        if card.placement.is_none() {
                            line.push_str(&format!("  {}", paint.dim("(default)")));
                        }
                        if let Some(color) = card
                            .placement
                            .as_ref()
                            .and_then(|placement| placement.color.as_deref())
                        {
                            line.push_str(&format!("  {}", paint.dim(&format!("color:{color}"))));
                        }
                        inform!("{line}");
                    }
                }
            }
        }
        BoardCommand::Add(args) => {
            let reference = now();
            let mut new_board = NewBoard::new(args.name);
            new_board.description = args.description.unwrap_or_default();
            if let Some(filter) = args.filter {
                new_board.filter =
                    flowlist_core::query::filter::parse_filter(&filter, store.db(), reference)?;
            }
            new_board.columns =
                parse_board_columns(args.columns.as_deref(), args.done_column.as_deref())?;
            if let Some(swimlane) = args.swimlane {
                new_board.swimlane_by = parse_swimlane(&swimlane)?;
            }
            if let Some(fields) = args.card_fields {
                new_board.card_fields = parse_card_fields(&fields)?;
            }
            if let Some(icon) = args.icon {
                new_board.icon = Some(parse_project_icon(&icon)?);
            }
            let outcome = store.execute(CoreCommand::CreateBoard(new_board))?;
            let created = outcome
                .created
                .first()
                .ok_or_else(|| runtime_error(anyhow!("the board was not created")))?;
            let id = store.db().resolve_board(created)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::board_value(store.db(), &id, now()))?
                );
            } else {
                let board = store.db().board(&id)?;
                inform!(
                    "{} {}  {}  {}",
                    paint.green("Added board"),
                    paint.cyan(board.id.short()),
                    paint.bold(&board.name),
                    paint.dim(&format!(
                        "{} column{}",
                        board.columns.len(),
                        if board.columns.len() == 1 { "" } else { "s" }
                    ))
                );
            }
        }
        BoardCommand::Edit(args) => {
            if args.archive && args.unarchive {
                bail!("--archive and --unarchive cannot be used together");
            }
            let board_id = resolve_board(store.db(), &args.board)?;
            let reference = now();
            let mut patch = BoardPatch::default();
            if let Some(name) = args.name {
                patch.name = Some(name);
            }
            if let Some(description) = args.description {
                patch.description = Some(description);
            }
            if let Some(filter) = args.filter {
                patch.filter = Some(flowlist_core::query::filter::parse_filter(
                    &filter,
                    store.db(),
                    reference,
                )?);
            }
            if let Some(swimlane) = args.swimlane {
                patch.swimlane_by = Some(parse_swimlane(&swimlane)?);
            }
            if let Some(fields) = args.card_fields {
                patch.card_fields = Some(parse_card_fields(&fields)?);
            }
            if args.archive {
                patch.archived = Some(true);
            } else if args.unarchive {
                patch.archived = Some(false);
            }
            if let Some(icon) = args.icon {
                patch.icon = Some(if icon.eq_ignore_ascii_case("none") {
                    None
                } else {
                    Some(parse_project_icon(&icon)?)
                });
            }
            let outcome = store.execute(CoreCommand::UpdateBoard {
                id: board_id.clone(),
                patch,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::board_value(
                        store.db(),
                        &board_id,
                        now()
                    ))?
                );
            } else {
                let board = store.db().board(&board_id)?;
                inform!(
                    "{} {}  {}",
                    paint.green("Updated board"),
                    paint.cyan(board.id.short()),
                    paint.bold(&board.name)
                );
                if let Some(message) = outcome.message {
                    let _ = message;
                }
            }
        }
        BoardCommand::Remove { board, yes } => {
            let board_id = resolve_board(store.db(), &board)?;
            if !yes && std::io::stdin().is_terminal() {
                use std::io::Write as _;
                eprint!(
                    "Delete board “{}” and its card placements? [y/N] ",
                    store.db().board(&board_id)?.name
                );
                let _ = std::io::stderr().flush();
                let mut answer = String::new();
                std::io::stdin().read_line(&mut answer)?;
                if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
                    bail!("aborted; pass --yes to skip the prompt");
                }
            }
            let outcome = store.execute(CoreCommand::DeleteBoard {
                id: board_id.clone(),
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "deleted": board_id.to_string(),
                        "message": outcome.message,
                    }))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.red("Deleted board"),
                    paint.cyan(board_id.short())
                );
            }
        }
        BoardCommand::Column(args) => match args.command {
            BoardColumnCommand::Add(args) => {
                let board_id = resolve_board(store.db(), &args.board)?;
                let position = column_position(
                    store.db(),
                    &board_id,
                    &args.before,
                    &args.after,
                    args.start,
                    args.end,
                )?;
                let mut column = if args.done {
                    BoardColumn::done(args.name)
                } else {
                    BoardColumn::new(args.name)
                };
                column.wip_limit = args.wip;
                if let Some(policy) = args.wip_policy {
                    column.wip_policy = parse_wip_policy(&policy)?;
                }
                column.color = args.column_color;
                column.description = args.description.unwrap_or_default();
                let outcome = store.execute(CoreCommand::AddBoardColumn {
                    board: board_id.clone(),
                    column,
                    position,
                })?;
                let created = outcome.created.first().cloned().unwrap_or_default();
                let column_id = store.db().board(&board_id)?.resolve_column(&created)?;
                if cli.json {
                    inform!(
                        "{}",
                        serde_json::to_string_pretty(&render::board_value(
                            store.db(),
                            &board_id,
                            now()
                        ))?
                    );
                } else {
                    let board = store.db().board(&board_id)?;
                    let column = board.column(&column_id)?;
                    inform!(
                        "{} {}  {}  {}",
                        paint.green("Added column"),
                        paint.cyan(column.id.short()),
                        paint.bold(&column.name),
                        paint.dim(&format!("on board “{}”", board.name))
                    );
                }
            }
            BoardColumnCommand::Edit(args) => {
                let board_id = resolve_board(store.db(), &args.board)?;
                let column_id = resolve_board_column(store.db(), &board_id, &args.column)?;
                let mut patch = BoardColumnPatch::default();
                if let Some(name) = args.name {
                    patch.name = Some(name);
                }
                patch.wip_limit = optional_wip(&args.wip)?;
                if let Some(policy) = args.wip_policy {
                    patch.wip_policy = Some(parse_wip_policy(&policy)?);
                }
                if let Some(color) = args.column_color {
                    patch.color = Some(if color.eq_ignore_ascii_case("none") {
                        None
                    } else {
                        Some(color)
                    });
                }
                if let Some(description) = args.description {
                    patch.description = Some(description);
                }
                let outcome = store.execute(CoreCommand::UpdateBoardColumn {
                    board: board_id.clone(),
                    column: column_id.clone(),
                    patch,
                })?;
                if cli.json {
                    inform!(
                        "{}",
                        serde_json::to_string_pretty(&render::board_value(
                            store.db(),
                            &board_id,
                            now()
                        ))?
                    );
                } else {
                    let board = store.db().board(&board_id)?;
                    let column = board.column(&column_id)?;
                    inform!(
                        "{} {}  {}",
                        paint.green("Updated column"),
                        paint.cyan(column.id.short()),
                        paint.bold(&column.name)
                    );
                    if let Some(message) = outcome.message {
                        let _ = message;
                    }
                }
            }
            BoardColumnCommand::Move(args) => {
                let board_id = resolve_board(store.db(), &args.board)?;
                let column_id = resolve_board_column(store.db(), &board_id, &args.column)?;
                let position = column_position(
                    store.db(),
                    &board_id,
                    &args.before,
                    &args.after,
                    args.start,
                    args.end,
                )?;
                store.execute(CoreCommand::MoveBoardColumn {
                    board: board_id.clone(),
                    column: column_id.clone(),
                    position,
                })?;
                if cli.json {
                    inform!(
                        "{}",
                        serde_json::to_string_pretty(&render::board_value(
                            store.db(),
                            &board_id,
                            now()
                        ))?
                    );
                } else {
                    let column = store.db().board(&board_id)?.column(&column_id)?;
                    inform!(
                        "{} {}",
                        paint.green("Moved column"),
                        paint.bold(&column.name)
                    );
                }
            }
            BoardColumnCommand::Remove(args) => {
                let board_id = resolve_board(store.db(), &args.board)?;
                let column_id = resolve_board_column(store.db(), &board_id, &args.column)?;
                let move_to = match &args.move_to {
                    Some(spec) => Some(resolve_board_column(store.db(), &board_id, spec)?),
                    None => None,
                };
                let outcome = store.execute(CoreCommand::RemoveBoardColumn {
                    board: board_id.clone(),
                    column: column_id.clone(),
                    move_to,
                })?;
                if cli.json {
                    inform!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "removed": column_id.to_string(),
                            "message": outcome.message,
                            "board": render::board_value(store.db(), &board_id, now()),
                        }))?
                    );
                } else if let Some(message) = outcome.message {
                    inform!("{}", paint.red(&message));
                }
            }
        },
        BoardCommand::Move(args) => {
            let board_id = resolve_board(store.db(), &args.board)?;
            let task_id = store.db().resolve_task(&args.task)?;
            let column_id = resolve_board_column(store.db(), &board_id, &args.column)?;
            let position =
                card_position(store.db(), args.top, args.bottom, &args.before, &args.after)?;
            let outcome = store.execute(CoreCommand::MoveCard {
                board: board_id.clone(),
                task: task_id,
                column: column_id,
                position,
                force: args.force,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "label": outcome.label,
                        "affected": outcome.affected,
                        "message": outcome.message,
                    }))?
                );
            } else if let Some(message) = outcome.message {
                inform!("{}", paint.green(&message));
            }
        }
        BoardCommand::AddTask(args) => {
            let board_id = resolve_board(store.db(), &args.board)?;
            let column_id = resolve_board_column(store.db(), &board_id, &args.column)?;
            let position =
                card_position(store.db(), args.top, args.bottom, &args.before, &args.after)?;
            let task = task_from_add_args(cli, &store, args.add)?;
            let outcome = store.execute(CoreCommand::CreateBoardTask {
                board: board_id.clone(),
                column: column_id.clone(),
                task,
                position,
                force: args.force,
            })?;
            let created = outcome
                .created
                .first()
                .cloned()
                .ok_or_else(|| runtime_error(anyhow!("the task was not created")))?;
            let task_id = store.db().resolve_task(&created)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::task_value(store.db(), &task_id))?
                );
            } else {
                let task = &store.db().tasks[&task_id];
                let column = store.db().board(&board_id)?.column(&column_id)?;
                inform!(
                    "{} {}  {}  {}",
                    paint.green("Added card"),
                    paint.cyan(task.id.short()),
                    paint.bold(&task.title),
                    paint.dim(&format!("→ {}", column.name))
                );
            }
        }
        BoardCommand::AddTasks(args) => {
            let board_id = resolve_board(store.db(), &args.board)?;
            let column_id = resolve_board_column(store.db(), &board_id, &args.column)?;
            let mut ids = Vec::with_capacity(args.tasks.len());
            for task in &args.tasks {
                ids.push(store.db().resolve_task(task)?);
            }
            let position =
                card_position(store.db(), args.top, args.bottom, &args.before, &args.after)?;
            let outcome = store.execute(CoreCommand::AddTasksToBoard {
                board: board_id.clone(),
                column: column_id,
                ids,
                position,
                force: args.force,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "label": outcome.label,
                        "affected": outcome.affected,
                        "message": outcome.message,
                        "board": render::board_value(store.db(), &board_id, now()),
                    }))?
                );
            } else if let Some(message) = outcome.message {
                inform!("{}", paint.green(&message));
            }
        }
        BoardCommand::RemoveTask { board, task } => {
            let board_id = resolve_board(store.db(), &board)?;
            let task_id = store.db().resolve_task(&task)?;
            let outcome = store.execute(CoreCommand::RemoveCardPlacement {
                board: board_id.clone(),
                task: task_id,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "label": outcome.label,
                        "affected": outcome.affected,
                        "message": outcome.message,
                    }))?
                );
            } else if let Some(message) = outcome.message {
                inform!("{}", paint.green(&message));
            }
        }
        BoardCommand::Color(args) => {
            let board_id = resolve_board(store.db(), &args.board)?;
            let task_id = store.db().resolve_task(&args.task)?;
            let outcome = store.execute(CoreCommand::SetCardColor {
                board: board_id.clone(),
                task: task_id,
                color: Some(args.value),
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "label": outcome.label,
                        "affected": outcome.affected,
                        "message": outcome.message,
                        "board": render::board_value(store.db(), &board_id, now()),
                    }))?
                );
            } else if let Some(message) = outcome.message {
                inform!("{}", paint.green(&message));
            }
        }
    }
    Ok(())
}

fn cmd_perspective(cli: &Cli, args: PerspectiveArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command {
        PerspectiveCommand::Add(args) => {
            let mut perspective = Perspective::new(args.name);
            if let Some(filter) = args.filter {
                perspective.filter =
                    serde_json::from_str(&filter).context("--filter must be a JSON filter tree")?;
            }
            if let Some(group_by) = args.group_by {
                perspective.group_by = parse_group(&group_by)?;
            }
            if let Some(sort) = args.sort {
                perspective.sort = parse_sort(&sort)?;
            }
            if let Some(group_by) = args.project_group {
                perspective.project_group_by = parse_project_group(&group_by)?;
            }
            if let Some(sort) = args.project_sort {
                perspective.project_sort = parse_project_sort(&sort)?;
            }
            perspective.show_completed = args.show_completed;
            perspective.pinned = args.pinned;
            if let Some(description) = args.description {
                perspective.description = description;
            }
            if let Some(icon) = args.icon {
                perspective.icon =
                    Some(IconSpec::parse(&icon).map_err(|message| anyhow!(message))?);
            }
            let outcome = store.execute(CoreCommand::SavePerspective {
                perspective: perspective.clone(),
            })?;
            // Saving reports the id under `affected`; `created` is only used by
            // constructors whose id the caller does not know yet.
            let saved = outcome
                .affected
                .first()
                .cloned()
                .unwrap_or_else(|| perspective.id.to_string());
            let id = store.db().resolve_perspective(&saved)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::perspective_value(
                        &store.db().perspectives[&id]
                    ))?
                );
            } else {
                inform!(
                    "{} {}  {}",
                    paint.green("Saved perspective"),
                    paint.cyan(id.short()),
                    perspective.name
                );
            }
        }
        PerspectiveCommand::Edit(args) => {
            if args.show_completed && args.hide_completed {
                bail!("--show-completed and --hide-completed cannot be used together");
            }
            if args.pinned && args.unpinned {
                bail!("--pinned and --unpinned cannot be used together");
            }
            let id = resolve_perspective(store.db(), &args.id)?;
            let mut perspective = store.db().perspectives[&id].clone();
            if let Some(name) = args.name {
                perspective.name = name;
            }
            if let Some(filter) = args.filter {
                perspective.filter =
                    serde_json::from_str(&filter).context("--filter must be a JSON filter tree")?;
            }
            if let Some(group_by) = args.group_by {
                perspective.group_by = parse_group(&group_by)?;
            }
            if let Some(sort) = args.sort {
                perspective.sort = parse_sort(&sort)?;
            }
            if let Some(group_by) = args.project_group {
                perspective.project_group_by = parse_project_group(&group_by)?;
            }
            if let Some(sort) = args.project_sort {
                perspective.project_sort = parse_project_sort(&sort)?;
            }
            if args.show_completed {
                perspective.show_completed = true;
            } else if args.hide_completed {
                perspective.show_completed = false;
            }
            if args.pinned {
                perspective.pinned = true;
            } else if args.unpinned {
                perspective.pinned = false;
            }
            if let Some(description) = args.description {
                perspective.description = description;
            }
            if let Some(icon) = args.icon {
                perspective.icon = if icon.eq_ignore_ascii_case("none") {
                    None
                } else {
                    Some(IconSpec::parse(&icon).map_err(|message| anyhow!(message))?)
                };
            }
            store.execute(CoreCommand::SavePerspective { perspective })?;
            let updated = &store.db().perspectives[&id];
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::perspective_value(updated))?
                );
            } else {
                inform!(
                    "{} {}  {}",
                    paint.green("Updated perspective"),
                    paint.cyan(id.short()),
                    updated.name
                );
            }
        }
        PerspectiveCommand::List => {
            store.refresh()?;
            let db = store.db();
            let mut perspectives: Vec<&Perspective> = db.perspectives.values().collect();
            perspectives.sort_by_key(|perspective| perspective.position);
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!(
                        perspectives
                            .iter()
                            .map(|perspective| render::perspective_value(perspective))
                            .collect::<Vec<_>>()
                    ))?
                );
            } else if perspectives.is_empty() {
                inform!("{}", paint.dim("No custom perspectives."));
            } else {
                for perspective in perspectives {
                    inform!(
                        "{}  {}{}",
                        paint.cyan(perspective.id.short()),
                        perspective.name,
                        if perspective.pinned { "  (pinned)" } else { "" }
                    );
                }
            }
        }
        PerspectiveCommand::Remove { id } => {
            let id = resolve_perspective(store.db(), &id)?;
            store.execute(CoreCommand::DeletePerspective { id: id.clone() })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"deleted": id.to_string()}))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.red("Deleted perspective"),
                    paint.cyan(id.short())
                );
            }
        }
    }
    Ok(())
}

fn cmd_review(cli: &Cli, args: ReviewArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command {
        Some(ReviewCommand::Done { id, on }) => {
            let id = resolve_project(store.db(), &id)?;
            let reviewed_on = match on {
                Some(value) => flowlist_core::parse::parse_date(&value, now())?,
                None => flowlist_core::time::local_date(now()),
            };
            store.execute(CoreCommand::CompleteReview {
                id: id.clone(),
                reviewed_on,
            })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::project_value(store.db(), &id))?
                );
            } else {
                let project = &store.db().projects[&id];
                inform!(
                    "{} {}  next {}",
                    paint.green("Reviewed"),
                    paint.cyan(id.short()),
                    project.next_review.format("%b %-d")
                );
            }
        }
        None => {
            store.refresh()?;
            let db = store.db();
            let ids = query::review_projects(db, now());
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&render::project_values(db, &ids))?
                );
            } else if ids.is_empty() {
                inform!(
                    "{}",
                    paint.dim("Nothing to review. Inbox zero for projects.")
                );
            } else {
                for id in ids {
                    let project = &db.projects[&id];
                    inform!(
                        "{}  {}  {}",
                        paint.cyan(project.id.short()),
                        project.name,
                        paint.dim(&format!("review {}", project.next_review.format("%b %-d")))
                    );
                }
            }
        }
    }
    Ok(())
}

fn cmd_search(cli: &Cli, args: SearchArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    store.refresh()?;
    let db = store.db();
    let hits = search::search(db, &args.query, args.limit);
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&render::search_value(db, &hits))?
        );
        return Ok(());
    }
    if hits.is_empty() {
        println!("{}", paint.dim("No matches."));
        return Ok(());
    }
    for hit in hits {
        println!(
            "{:<11} {}  {:<44} {}",
            paint.dim(hit.kind.label()),
            paint.cyan(hit.short_id()),
            hit.title,
            paint.dim(&hit.subtitle)
        );
    }
    Ok(())
}

fn parse_month(spec: &str) -> Result<(i32, u32)> {
    let (year, month) = spec
        .split_once('-')
        .ok_or_else(|| anyhow!("month must be YYYY-MM"))?;
    let year: i32 = year.parse().map_err(|_| anyhow!("month must be YYYY-MM"))?;
    let month: u32 = month
        .parse()
        .map_err(|_| anyhow!("month must be YYYY-MM"))?;
    if !(1..=12).contains(&month) {
        bail!("month must be between 01 and 12");
    }
    Ok((year, month))
}

fn cmd_calendar(cli: &Cli, args: CalendarArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    store.refresh()?;
    let db = store.db();
    let today = local_date(now());
    let (year, month) = match args.month.as_deref() {
        Some(spec) => parse_month(spec)?,
        None => (today.year(), today.month()),
    };
    if args.months == Some(0) {
        bail!("--months must be at least 1");
    }
    if args.months.is_some_and(|months| months > 24) {
        bail!("--months must be 24 or fewer");
    }
    let months = calendar::fit_months(
        table_width(),
        args.weeks,
        args.months.unwrap_or(4),
        args.months.is_none(),
    );
    let start =
        NaiveDate::from_ymd_opt(year, month, 1).ok_or_else(|| anyhow!("month must be YYYY-MM"))?;
    let project = match &args.project {
        Some(path) => Some(
            db.find_project_by_path(path)
                .or_else(|| db.find_project_by_name(path))
                .ok_or_else(|| anyhow!("project not found: {path}"))?,
        ),
        None => None,
    };
    let counts = calendar::day_counts(db, today, project.as_ref());

    if cli.json {
        let mut days = Vec::new();
        let end = start + Months::new(months as u32);
        let mut date = start;
        while date < end {
            let day = counts.get(&date).copied().unwrap_or_default();
            let marker = calendar::marker_for(date, today, db.settings.due_soon_days, day);
            days.push(json!({
                "date": date.to_string(),
                "today": date == today,
                "overdue": day.overdue,
                "due": day.due,
                "planned": day.planned,
                "marker": marker.map(|marker| marker.slug()),
            }));
            date += Duration::days(1);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "start": start.to_string(),
                "months": months,
                "today": today.to_string(),
                "days": days,
            }))?
        );
        return Ok(());
    }

    println!(
        "\n{}",
        calendar::render(&calendar::View {
            counts: &counts,
            today,
            soon_days: db.settings.due_soon_days,
            start,
            months,
            weeks: args.weeks,
            week_start: db.settings.week_start(),
            width: table_width(),
            paint,
        })
    );
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatsFormat {
    Text,
    Table,
    Json,
}

fn period_label(
    period: query::report::ReportPeriod,
    start: chrono::NaiveDate,
    end: chrono::NaiveDate,
) -> String {
    match period {
        query::report::ReportPeriod::Day => start.to_string(),
        query::report::ReportPeriod::Week => format!("{start}..{end}"),
        query::report::ReportPeriod::Month => start.format("%Y-%m").to_string(),
        query::report::ReportPeriod::Year => start.format("%Y").to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn print_period_points(
    cli: &Cli,
    paint: &Paint,
    period: query::report::ReportPeriod,
    periods: usize,
    burndown: bool,
    points: &[query::report::HistoryPoint],
    burndown_points: Option<&[query::report::BurndownPoint]>,
    ascii: bool,
    format: &str,
    report_name: Option<&str>,
) -> Result<()> {
    if cli.json || format == "json" {
        let values: Vec<serde_json::Value> = points
            .iter()
            .map(|point| {
                json!({
                    "start": point.start.to_string(),
                    "end": point.end.to_string(),
                    "created": point.created,
                    "completed": point.completed,
                    "reopened": point.reopened,
                    "trashed": point.trashed,
                    "restored": point.restored,
                    "deleted": point.deleted,
                    "open": point.open,
                })
            })
            .collect();
        let mut value = json!({
            "by": period.slug(),
            "periods": periods,
            "points": values,
        });
        if let Some(name) = report_name
            && let Some(object) = value.as_object_mut()
        {
            object.insert(
                "kind".into(),
                json!(if burndown { "burndown" } else { "history" }),
            );
            object.insert("name".into(), json!(name));
        }
        inform!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    match format {
        "csv" => {
            if burndown {
                println!("start,end,open,created,completed,reopened,trashed,restored,deleted");
            } else {
                println!("start,end,created,completed,reopened,trashed,restored,deleted,open");
            }
            for point in points {
                if burndown {
                    println!(
                        "{},{},{},{},{},{},{},{},{}",
                        point.start,
                        point.end,
                        point.open,
                        point.created,
                        point.completed,
                        point.reopened,
                        point.trashed,
                        point.restored,
                        point.deleted
                    );
                } else {
                    println!(
                        "{},{},{},{},{},{},{},{},{}",
                        point.start,
                        point.end,
                        point.created,
                        point.completed,
                        point.reopened,
                        point.trashed,
                        point.restored,
                        point.deleted,
                        point.open
                    );
                }
            }
        }
        "text" => {
            if burndown {
                if let Some(burndown_points) = burndown_points {
                    print!(
                        "{}",
                        chart::burndown(paint, period, burndown_points, ascii, local_date(now()),)
                    );
                    return Ok(());
                }
            } else {
                print!("{}", chart::history(paint, period, points, ascii));
                return Ok(());
            }
            print_period_table(paint, period, points, true);
        }
        "table" => {
            print_period_table(paint, period, points, burndown);
        }
        other => bail!("unknown format: {other} (text, table, csv or json)"),
    }
    Ok(())
}

fn print_period_table(
    paint: &Paint,
    period: query::report::ReportPeriod,
    points: &[query::report::HistoryPoint],
    burndown: bool,
) {
    {
        {
            let labels: Vec<String> = points
                .iter()
                .map(|point| period_label(period, point.start, point.end))
                .collect();
            let label_width = labels
                .iter()
                .map(|label| display_width(label))
                .max()
                .unwrap_or(0)
                .max(display_width("PERIOD"));
            if burndown {
                let max_open = points
                    .iter()
                    .map(|point| point.open)
                    .max()
                    .unwrap_or(0)
                    .max(1);
                let bar_width = 32usize;
                let glyph = if locale_is_utf8() { "█" } else { "#" };
                println!(
                    "{}",
                    paint.bold(&format!(
                        "{:<label_width$}  {:>5}  {}",
                        "PERIOD", "OPEN", "BURNDOWN"
                    ))
                );
                for (point, label) in points.iter().zip(labels.iter()) {
                    let filled = (point.open * bar_width + max_open / 2) / max_open;
                    let bar = glyph.repeat(filled);
                    println!(
                        "{:<label_width$}  {:>5}  {}",
                        label,
                        point.open,
                        paint.cyan(&bar)
                    );
                }
            } else {
                println!(
                    "{}",
                    paint.bold(&format!(
                        "{:<label_width$}  {:>7}  {:>5}  {:>8}  {:>7}  {:>8}  {:>7}  {:>5}",
                        "PERIOD",
                        "CREATED",
                        "DONE",
                        "REOPENED",
                        "TRASHED",
                        "RESTORED",
                        "DELETED",
                        "OPEN"
                    ))
                );
                for (point, label) in points.iter().zip(labels.iter()) {
                    println!(
                        "{:<label_width$}  {:>7}  {:>5}  {:>8}  {:>7}  {:>8}  {:>7}  {:>5}",
                        label,
                        point.created,
                        point.completed,
                        point.reopened,
                        point.trashed,
                        point.restored,
                        point.deleted,
                        point.open
                    );
                }
            }
        }
    }
}

fn cmd_period_report(
    cli: &Cli,
    args: PeriodReportArgs,
    burndown: bool,
    paint: &Paint,
) -> Result<()> {
    let mut store = open_store(cli)?;
    store.refresh()?;
    let at = now();
    let period = query::report::ReportPeriod::from_slug(&args.by)
        .ok_or_else(|| anyhow!("--by must be day, week, month or year"))?;
    let periods = args
        .periods
        .unwrap_or_else(|| period.default_periods())
        .clamp(1, 520);
    let points = query::report::history(store.db(), store.ledger(), at, period, periods);
    let format = args
        .format
        .as_deref()
        .unwrap_or("text")
        .trim()
        .to_ascii_lowercase();
    let burndown_points = (burndown && format == "text")
        .then(|| query::report::burndown(store.db(), store.ledger(), at, period, periods));
    print_period_points(
        cli,
        paint,
        period,
        periods,
        burndown,
        &points,
        burndown_points.as_deref(),
        args.ascii,
        &format,
        None,
    )
}

fn sync_backend(
    args: &SyncRemoteArgs,
) -> Result<Option<Box<dyn flowlist_core::sync::SyncTransport>>> {
    match (&args.store, &args.url) {
        (Some(_), Some(_)) => bail!("choose either --store or --url, not both"),
        (None, None) => {
            if args.token.is_some() || args.ca_cert.is_some() || args.fingerprint.is_some() {
                bail!("--token, --ca-cert and --fingerprint require --url");
            }
            Ok(None)
        }
        (Some(path), None) => {
            if args.token.is_some() || args.ca_cert.is_some() || args.fingerprint.is_some() {
                bail!("--token, --ca-cert and --fingerprint require --url");
            }
            Ok(Some(Box::new(flowlist_core::sync::SyncStore::open(path)?)))
        }
        (None, Some(url)) => Ok(Some(Box::new(
            crate::sync_https::HttpSyncClient::with_fingerprint(
                url,
                args.token.as_deref(),
                args.ca_cert.as_deref(),
                args.fingerprint.as_deref(),
            )?,
        ))),
    }
}

fn require_sync_backend(
    args: &SyncRemoteArgs,
) -> Result<Box<dyn flowlist_core::sync::SyncTransport>> {
    sync_backend(args)?.ok_or_else(|| anyhow!("pass --store DIR or --url https://…"))
}

fn cmd_sync(cli: &Cli, args: SyncArgs, paint: &Paint) -> Result<()> {
    if let Some(SyncCommand::Serve(serve_args)) = args.command.clone() {
        if serve_args.uninstall_agent {
            let removed = crate::sync_agent::remove()?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "removed": removed }))?
                );
            } else if removed {
                inform!("{}", paint.green("Removed the sync server agent"));
            } else {
                inform!("{}", paint.dim("No sync server agent is installed."));
            }
            return Ok(());
        }
        if serve_args.install_agent {
            let plist =
                crate::sync_agent::install(&serve_args.store, serve_args.port, &serve_args.bind)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "installed": true,
                        "plist": plist,
                        "store": serve_args.store,
                        "port": serve_args.port,
                        "bind": serve_args.bind,
                    }))?
                );
            } else {
                inform!(
                    "{} {}",
                    paint.green("Installed sync server agent"),
                    paint.dim(&plist.display().to_string())
                );
                inform!(
                    "  https://{}:{} · store {}",
                    serve_args.bind,
                    serve_args.port,
                    serve_args.store.display()
                );
            }
            return Ok(());
        }
        if serve_args.status {
            let installed = crate::sync_agent::installed();
            let healthy = crate::sync_agent::healthy();
            let loaded = crate::sync_agent::loaded();
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "installed": installed,
                        "healthy": healthy,
                        "loaded": loaded,
                        "store": crate::sync_agent::installed_store(),
                        "description": crate::sync_agent::describe(),
                    }))?
                );
            } else if installed {
                inform!(
                    "Sync server agent: {}{}",
                    if loaded && healthy {
                        paint.green("running")
                    } else if healthy {
                        paint.yellow("installed · starting")
                    } else {
                        paint.red("needs repair")
                    },
                    paint.dim(&format!(" · {}", crate::sync_agent::describe()))
                );
            } else {
                inform!("{}", paint.dim("Sync server agent is not installed."));
            }
            return Ok(());
        }
        return crate::sync_https::run_server(
            &serve_args.store,
            &serve_args.bind,
            serve_args.port,
            serve_args.cert.as_deref(),
            serve_args.key.as_deref(),
            &serve_args.hostname,
            &crate::sync_https::ServerOptionsPublic { quiet: cli.quiet },
        )
        .map_err(Into::into);
    }
    if let Some(SyncCommand::RotateToken(token_args)) = args.command.clone() {
        let token = crate::sync_https::rotate_token(&token_args.store)?;
        if cli.json {
            inform!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "store": token_args.store,
                    "token": token,
                }))?
            );
        } else {
            inform!("{}", paint.green("Rotated primary sync bearer token"));
            inform!("  {}", token);
        }
        return Ok(());
    }
    if let Some(SyncCommand::RotateCert(cert_args)) = args.command.clone() {
        let removed = crate::sync_https::rotate_cert(&cert_args.store)?;
        if cli.json {
            inform!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "store": cert_args.store,
                    "removed": removed,
                }))?
            );
        } else if removed {
            inform!(
                "{} {}",
                paint.green("Removed generated TLS material."),
                paint.dim("Restart `flowlist sync serve` to create a fresh certificate with current addresses and hostnames.")
            );
        } else {
            inform!("{}", paint.dim("No generated TLS files were found."));
        }
        return Ok(());
    }
    if let Some(SyncCommand::Token(token_args)) = args.command.clone() {
        match token_args.command {
            SyncTokensCommand::List(list) => {
                let tokens = crate::sync_https::list_tokens(&list.store)?;
                let entries: Vec<serde_json::Value> = tokens
                    .iter()
                    .map(|entry| {
                        json!({
                            "id": entry.id,
                            "name": entry.name,
                            "created_at": entry.created_at,
                        })
                    })
                    .collect();
                if cli.json {
                    inform!(
                        "{}",
                        serde_json::to_string_pretty(&json!({"tokens": entries}))?
                    );
                } else if tokens.is_empty() {
                    inform!("{}", paint.dim("No device tokens."));
                } else {
                    for entry in &tokens {
                        inform!(
                            "{} {} {}",
                            paint.cyan(&entry.id[..entry.id.len().min(8)]),
                            entry.name,
                            paint.dim(&entry.created_at)
                        );
                    }
                }
            }
            SyncTokensCommand::Add(add) => {
                let entry = crate::sync_https::add_token(&add.store, &add.name)?;
                if cli.json {
                    inform!("{}", serde_json::to_string_pretty(&entry)?);
                } else {
                    inform!(
                        "{} {} {}",
                        paint.green("Added sync token"),
                        paint.cyan(&entry.name),
                        paint.dim(&entry.id[..entry.id.len().min(8)])
                    );
                    inform!("  {}", entry.token);
                    inform!(
                        "{}",
                        paint.dim("Copy the token now; list never shows token values.")
                    );
                }
            }
            SyncTokensCommand::Revoke(revoke) => {
                let removed = crate::sync_https::revoke_token(&revoke.store, &revoke.target)?;
                if cli.json {
                    inform!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "revoked": removed.id,
                            "name": removed.name,
                        }))?
                    );
                } else {
                    inform!(
                        "{} {} {}",
                        paint.green("Revoked sync token"),
                        paint.cyan(&removed.name),
                        paint.dim(&removed.id[..removed.id.len().min(8)])
                    );
                }
            }
        }
        return Ok(());
    }
    let mut store = open_store(cli)?;
    match args
        .command
        .unwrap_or(SyncCommand::Status(SyncStatusArgs::default()))
    {
        SyncCommand::Serve(_)
        | SyncCommand::RotateToken(_)
        | SyncCommand::Token(_)
        | SyncCommand::RotateCert(_) => unreachable!(),
        SyncCommand::Init => {
            store.refresh()?;
            let outcome = store.sync_init()?;
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&outcome)?);
            } else if outcome.already_enabled {
                inform!(
                    "{} {} ({} local operations)",
                    paint.dim("Sync already enabled for replica"),
                    paint.cyan(outcome.replica.short()),
                    outcome.local_ops
                );
            } else {
                inform!(
                    "{} {} {}",
                    paint.green("Enabled sync for replica"),
                    paint.cyan(outcome.replica.short()),
                    paint.dim(&format!(
                        "· baseline logged ({} local {})",
                        outcome.local_ops,
                        if outcome.local_ops == 1 {
                            "operation"
                        } else {
                            "operations"
                        }
                    ))
                );
            }
        }
        SyncCommand::Compact => {
            store.refresh()?;
            let outcome = store.sync_compact()?;
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&outcome)?);
            } else if outcome.removed == 0 {
                inform!(
                    "{}",
                    paint.dim(
                        "Nothing to compact; all local operations are still unpushed or recent."
                    )
                );
            } else {
                inform!(
                    "{} {} {} {}",
                    paint.green("Compacted"),
                    outcome.removed,
                    if outcome.removed == 1 {
                        "operation"
                    } else {
                        "operations"
                    },
                    paint.dim(&format!(
                        "(kept {}, pruned through {})",
                        outcome.kept, outcome.pruned_through
                    ))
                );
            }
        }
        SyncCommand::CompactStore(args) => {
            store.refresh()?;
            let backend = require_sync_backend(&args)?;
            store.sync_pull_backend(&*backend)?;
            store.sync_push_backend(&*backend)?;
            store.sync_pull_backend(&*backend)?;
            let outcome = store.sync_compact_store_backend(&*backend)?;
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&outcome)?);
            } else {
                inform!(
                    "{} {} {} {}",
                    paint.green("Compacted sync store:"),
                    outcome.compacted_ops,
                    if outcome.compacted_ops == 1 {
                        "operation"
                    } else {
                        "operations"
                    },
                    paint.dim(&format!(
                        "→ snapshot at order {} ({} replicas acknowledged)",
                        outcome.snapshot_order, outcome.replicas
                    ))
                );
            }
        }
        SyncCommand::Status(args) => {
            store.refresh()?;
            let mut status = store.sync_status(None)?;
            if let Some(backend) = sync_backend(&args.target)? {
                status.store = Some(backend.status()?);
            }
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&status)?);
            } else if !status.enabled {
                inform!(
                    "{}",
                    paint.dim("Sync is not enabled. Run `flowlist sync init`.")
                );
                if let Some(store_status) = &status.store {
                    inform!(
                        "Store {} · {} operations · latest order {}",
                        paint.cyan(store_status.store_id.short()),
                        store_status.ops,
                        store_status.latest_order
                    );
                }
            } else {
                inform!(
                    "{} {}",
                    paint.bold("Sync replica"),
                    paint.cyan(status.replica.as_ref().unwrap().short())
                );
                inform!("  local operations  {}", status.local_ops);
                if status.pruned_through > 0 {
                    inform!("  pruned through    {}", status.pruned_through);
                }
                inform!("  lamport clock     {}", status.lamport);
                if status.cursors.is_empty() {
                    inform!("  stores            {}", paint.dim("none yet"));
                } else {
                    for (store_id, cursor) in &status.cursors {
                        inform!("  store {store_id}    cursor {cursor}");
                    }
                }
                if let Some(store_status) = &status.store {
                    let cursor = status
                        .cursors
                        .get(&store_status.store_id.to_string())
                        .copied()
                        .unwrap_or(0);
                    inform!(
                        "  target store      {} · {} operations · latest order {} · cursor {}",
                        paint.cyan(store_status.store_id.short()),
                        store_status.ops,
                        store_status.latest_order,
                        cursor
                    );
                }
            }
        }
        SyncCommand::Push(args) => {
            store.refresh()?;
            let backend = require_sync_backend(&args)?;
            let outcome = store.sync_push_backend(&*backend)?;
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&outcome)?);
            } else if outcome.accepted == 0 {
                inform!(
                    "{} {} {}",
                    paint.dim("Store up to date:"),
                    outcome.duplicates,
                    paint.dim(&format!(
                        "duplicate{} ignored, latest order {}",
                        if outcome.duplicates == 1 { "" } else { "s" },
                        outcome.latest_order
                    ))
                );
            } else {
                inform!(
                    "{} {} {} {}",
                    paint.green("Pushed"),
                    outcome.accepted,
                    if outcome.accepted == 1 {
                        "operation"
                    } else {
                        "operations"
                    },
                    paint.dim(&format!(
                        "({} duplicate{}, latest order {})",
                        outcome.duplicates,
                        if outcome.duplicates == 1 { "" } else { "s" },
                        outcome.latest_order
                    ))
                );
            }
        }
        SyncCommand::Pull(args) => {
            let backend = require_sync_backend(&args)?;
            let outcome = store.sync_pull_backend(&*backend)?;
            print_sync_pull(&outcome, cli.json, paint)?;
            if !cli.json {
                for conflict in &outcome.conflicts {
                    inform!("  {}", paint.yellow(conflict));
                }
            }
        }
        SyncCommand::Run(args) => {
            let backend = require_sync_backend(&args)?;
            let outcome = store.sync_run_backend(&*backend)?;
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&outcome)?);
            } else {
                print_sync_pull(&outcome.pull, false, paint)?;
                for conflict in &outcome.pull.conflicts {
                    inform!("  {}", paint.yellow(conflict));
                }
                if outcome.push.accepted == 0 {
                    inform!(
                        "{} {}",
                        paint.dim("Pushed nothing; store already has"),
                        outcome.push.duplicates
                    );
                } else {
                    inform!(
                        "{} {} {}",
                        paint.green("Pushed"),
                        outcome.push.accepted,
                        if outcome.push.accepted == 1 {
                            "operation"
                        } else {
                            "operations"
                        }
                    );
                }
            }
        }
    }
    Ok(())
}

fn print_sync_pull(
    outcome: &flowlist_core::sync::SyncPullOutcome,
    json: bool,
    paint: &Paint,
) -> Result<()> {
    if json {
        inform!("{}", serde_json::to_string_pretty(outcome)?);
    } else {
        inform!(
            "{} {} {} {}",
            paint.green("Pulled"),
            outcome.applied,
            if outcome.applied == 1 {
                "operation"
            } else {
                "operations"
            },
            paint.dim(&format!(
                "(own {}, stale {}, conflicts {}, cursor {})",
                outcome.skipped_own,
                outcome.skipped_stale,
                outcome.conflicts.len(),
                outcome.cursor
            ))
        );
    }
    Ok(())
}

fn cmd_alias(cli: &Cli, args: AliasArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let paths = store.paths().clone();
    let mut config = crate::cli_config::load(&paths);
    match args.command.unwrap_or(AliasCommand::List) {
        AliasCommand::List => {
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"aliases": config.aliases}))?
                );
            } else if config.aliases.is_empty() {
                inform!(
                    "{}",
                    paint.dim("No aliases. Add one with `flowlist alias add <name> <command...>`.")
                );
            } else {
                for (name, command) in &config.aliases {
                    inform!(
                        "{} {} {}",
                        paint.cyan(name),
                        paint.dim("→"),
                        command.join(" ")
                    );
                }
            }
        }
        AliasCommand::Add(args) => {
            let name = crate::cli_config::validate_name(&args.name, "alias")?;
            if crate::cli_config::builtin_command(&name) {
                bail!("“{name}” is already a built-in command");
            }
            let command = crate::cli_config::split_command(&args.command)?;
            config.aliases.insert(name.clone(), command.clone());
            crate::cli_config::save(&paths, &config)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"name": name, "command": command}))?
                );
            } else {
                inform!(
                    "{} {} {} {}",
                    paint.green("Alias"),
                    paint.cyan(&name),
                    paint.dim("→"),
                    command.join(" ")
                );
            }
        }
        AliasCommand::Remove(args) => {
            let name = crate::cli_config::validate_name(&args.name, "alias")?;
            if config.aliases.remove(&name).is_none() {
                bail!("alias not found: {name}");
            }
            crate::cli_config::save(&paths, &config)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"removed": name}))?
                );
            } else {
                inform!("{} {}", paint.green("Removed alias"), paint.cyan(&name));
            }
        }
    }
    let _ = &mut store;
    Ok(())
}

fn context_list_value(config: &crate::cli_config::CliConfig) -> serde_json::Value {
    let contexts: Vec<serde_json::Value> = config
        .contexts
        .iter()
        .map(|(name, expression)| {
            json!({
                "name": name,
                "filter": expression,
                "active": config
                    .active_context
                    .as_deref()
                    .is_some_and(|active| active.eq_ignore_ascii_case(name)),
            })
        })
        .collect();
    json!({
        "active_context": config.active_context,
        "contexts": contexts,
    })
}

fn cmd_context(cli: &Cli, args: ContextArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    let paths = store.paths().clone();
    let mut config = crate::cli_config::load(&paths);
    match args.command.unwrap_or(ContextCommand::List) {
        ContextCommand::List => {
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&context_list_value(&config))?
                );
            } else if config.contexts.is_empty() {
                inform!(
                    "{}",
                    paint
                        .dim("No contexts. Add one with `flowlist context add <name> '<filter>'`.")
                );
            } else {
                for (name, expression) in &config.contexts {
                    let active = config
                        .active_context
                        .as_deref()
                        .is_some_and(|current| current.eq_ignore_ascii_case(name));
                    inform!(
                        "{} {} {}",
                        if active {
                            paint.green("*")
                        } else {
                            paint.dim(" ")
                        },
                        paint.cyan(name),
                        paint.dim(expression)
                    );
                }
            }
        }
        ContextCommand::Show => {
            let active = config.active_entry();
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "active_context": active.as_ref().map(|(name, _)| name),
                        "filter": active.as_ref().map(|(_, expression)| expression),
                    }))?
                );
            } else if let Some((name, expression)) = active {
                inform!(
                    "{} {} {}",
                    paint.green("Context"),
                    paint.cyan(&name),
                    paint.dim(&expression)
                );
            } else {
                inform!("{}", paint.dim("No active context."));
            }
        }
        ContextCommand::Add(args) => {
            let name = crate::cli_config::validate_name(&args.name, "context")?;
            if let Some(existing) = config.context_key(&name) {
                bail!("context already exists: {existing} (use `context edit`)");
            }
            let expression = args.expression.trim().to_string();
            parse_filter_expr(store.db(), &expression)
                .with_context(|| format!("invalid context filter for “{name}”"))?;
            config.contexts.insert(name.clone(), expression.clone());
            crate::cli_config::save(&paths, &config)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"name": name, "filter": expression}))?
                );
            } else {
                inform!(
                    "{} {} {}",
                    paint.green("Saved context"),
                    paint.cyan(&name),
                    paint.dim(&expression)
                );
            }
        }
        ContextCommand::Edit(args) => {
            let name = crate::cli_config::validate_name(&args.name, "context")?;
            let Some(key) = config.context_key(&name) else {
                bail!("context not found: {name}");
            };
            let expression = args.expression.trim().to_string();
            parse_filter_expr(store.db(), &expression)
                .with_context(|| format!("invalid context filter for “{key}”"))?;
            config.contexts.insert(key.clone(), expression.clone());
            crate::cli_config::save(&paths, &config)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"name": key, "filter": expression}))?
                );
            } else {
                inform!(
                    "{} {} {}",
                    paint.green("Updated context"),
                    paint.cyan(&key),
                    paint.dim(&expression)
                );
            }
        }
        ContextCommand::Remove(args) => {
            let name = crate::cli_config::validate_name(&args.name, "context")?;
            let Some(key) = config.context_key(&name) else {
                bail!("context not found: {name}");
            };
            config.contexts.remove(&key);
            if config
                .active_context
                .as_deref()
                .is_some_and(|active| active.eq_ignore_ascii_case(&key))
            {
                config.active_context = None;
            }
            crate::cli_config::save(&paths, &config)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"removed": key}))?
                );
            } else {
                inform!("{} {}", paint.green("Removed context"), paint.cyan(&key));
            }
        }
        ContextCommand::Use(args) => {
            let name = crate::cli_config::validate_name(&args.name, "context")?;
            let Some(key) = config.context_key(&name) else {
                let available = config.contexts.keys().cloned().collect::<Vec<_>>();
                if available.is_empty() {
                    bail!("context not found: {name}");
                }
                bail!(
                    "context not found: {name} (available: {})",
                    available.join(", ")
                );
            };
            config.active_context = Some(key.clone());
            crate::cli_config::save(&paths, &config)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "active_context": key,
                        "filter": config.contexts.get(&key),
                    }))?
                );
            } else {
                inform!(
                    "{} {} {}",
                    paint.green("Active context"),
                    paint.cyan(&key),
                    paint.dim(config.contexts.get(&key).map(String::as_str).unwrap_or(""))
                );
            }
        }
        ContextCommand::Clear => {
            let had = config.active_context.take();
            crate::cli_config::save(&paths, &config)?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "active_context": null,
                        "cleared": had,
                    }))?
                );
            } else if had.is_some() {
                inform!("{}", paint.green("Cleared active context."));
            } else {
                inform!("{}", paint.dim("No active context."));
            }
        }
    }
    let _ = &mut store;
    Ok(())
}

/// Resolve the active context filter from `cli.json`, if one is set.
fn active_context_node(paths: &DataPaths, db: &Db) -> Result<Option<(String, FilterNode)>> {
    let config = crate::cli_config::load(paths);
    let Some(active) = config.active_context.as_deref() else {
        return Ok(None);
    };
    let Some((name, expression)) = config.active_entry() else {
        bail!("active context “{active}” is missing; run `flowlist context clear`");
    };
    let node = parse_filter_expr(db, &expression)
        .with_context(|| format!("active context “{name}” has an invalid filter"))?;
    Ok(Some((name, node)))
}

fn filter_groups_by_node(
    db: &Db,
    groups: Vec<Group>,
    node: &FilterNode,
    at: chrono::DateTime<Utc>,
) -> Vec<Group> {
    groups
        .into_iter()
        .map(|mut group| {
            group.rows.retain(|row| {
                db.tasks
                    .get(&row.id)
                    .is_some_and(|task| query::perspective::matches(db, task, node, at))
            });
            group
        })
        .filter(|group| !group.rows.is_empty())
        .collect()
}

fn ledger_summary_json(summary: &flowlist_core::ledger::LedgerSummary) -> serde_json::Value {
    json!({
        "schema_version": summary.schema_version,
        "events": summary.events,
        "rollups": summary.rollups,
        "compacted_through": summary.compacted_through.map(|date| date.to_string()),
        "oldest_event": summary.oldest_event.map(|at| at.to_rfc3339()),
        "newest_event": summary.newest_event.map(|at| at.to_rfc3339()),
        "task_states": summary.task_states,
        "boards": summary.boards,
        "active_board_cards": summary.active_board_cards,
    })
}

fn cmd_ledger(cli: &Cli, args: LedgerArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    store.refresh()?;
    match args.command.unwrap_or(LedgerCommand::Show) {
        LedgerCommand::Show => {
            let summary = store.ledger().summary();
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&ledger_summary_json(&summary))?
                );
                return Ok(());
            }
            let range = match (summary.oldest_event, summary.newest_event) {
                (Some(oldest), Some(newest)) => {
                    format!("{} → {}", oldest.to_rfc3339(), newest.to_rfc3339())
                }
                _ => "—".to_string(),
            };
            inform!("Ledger schema {}", summary.schema_version);
            inform!("  raw events        {}", summary.events);
            inform!("  daily rollups     {}", summary.rollups);
            inform!(
                "  compacted through {}",
                summary
                    .compacted_through
                    .map(|date| date.to_string())
                    .unwrap_or_else(|| "—".to_string())
            );
            inform!("  raw range         {range}");
            inform!("  carried tasks     {}", summary.task_states);
            inform!(
                "  carried boards    {} ({} active cards)",
                summary.boards,
                summary.active_board_cards
            );
            Ok(())
        }
        LedgerCommand::Compact(args) => {
            let today = local_date(now());
            let cutoff = if let Some(before) = args.before.as_deref() {
                parse_stamp(before, now())
                    .map_err(|error| anyhow!("invalid --before date: {error}"))?
                    .local_date()
            } else {
                let days = args.days.unwrap_or(90);
                if days == 0 {
                    bail!("--days must be at least 1");
                }
                today - Duration::days(days as i64 - 1)
            };
            if cutoff > today {
                bail!("compact cutoff cannot be in the future");
            }
            let outcome = store.compact_ledger(cutoff, args.dry_run)?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "dry_run": args.dry_run,
                        "cutoff": outcome.cutoff.to_string(),
                        "compacted_through": outcome.compacted_through.map(|date| date.to_string()),
                        "changed": outcome.changed,
                        "removed_events": outcome.removed_events,
                        "kept_events": outcome.kept_events,
                        "rollup_days": outcome.rollup_days,
                        "new_rollup_days": outcome.new_rollup_days,
                    }))?
                );
                return Ok(());
            }
            if !outcome.changed {
                inform!(
                    "{}",
                    paint.dim(&format!("No events before {} to compact.", outcome.cutoff))
                );
                return Ok(());
            }
            let through = outcome
                .compacted_through
                .map(|date| date.to_string())
                .unwrap_or_else(|| outcome.cutoff.to_string());
            if args.dry_run {
                inform!(
                    "Would compact {} events into {} daily rollups ({} new), keeping {} raw events; compacted through {through}.",
                    outcome.removed_events,
                    outcome.rollup_days,
                    outcome.new_rollup_days,
                    outcome.kept_events
                );
            } else {
                inform!(
                    "Compacted {} events into {} daily rollups ({} new), keeping {} raw events; compacted through {through}.",
                    outcome.removed_events,
                    outcome.rollup_days,
                    outcome.new_rollup_days,
                    outcome.kept_events
                );
            }
            Ok(())
        }
    }
}

fn flow_report_json(
    name: &str,
    flow: &flowlist_core::query::report::FlowReport,
) -> serde_json::Value {
    json!({
        "kind": "flow",
        "name": name,
        "board": {"id": flow.board.to_string(), "name": flow.name},
        "columns": flow.columns.iter().map(|column| json!({
            "id": column.id.to_string(),
            "name": column.name,
            "kind": column.kind.slug(),
        })).collect::<Vec<_>>(),
        "aging": flow.aging.iter().map(|column| json!({
            "id": column.id.to_string(),
            "name": column.name,
            "wip_limit": column.wip_limit,
            "count": column.count,
            "over_wip": column.over_wip,
            "avg_age_hours": column.avg_age_hours,
            "oldest_age_hours": column.oldest_age_hours,
            "cards": column.cards.iter().map(|card| json!({
                "task": card.task.to_string(),
                "title": card.title,
                "entered_at": card.entered_at.to_rfc3339(),
                "age_hours": card.age_hours,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "cycle": {
            "count": flow.cycle.count,
            "avg_hours": flow.cycle.avg_hours,
            "median_hours": flow.cycle.median_hours,
            "p90_hours": flow.cycle.p90_hours,
            "completed": flow.cycle.completed.iter().map(|item| json!({
                "task": item.task.to_string(),
                "title": item.title,
                "started_at": item.started_at.to_rfc3339(),
                "completed_at": item.completed_at.to_rfc3339(),
                "cycle_hours": item.cycle_hours,
            })).collect::<Vec<_>>(),
        },
        "cumulative": flow.cumulative.iter().map(|point| json!({
            "start": point.start.to_string(),
            "end": point.end.to_string(),
            "counts": point.counts,
            "total": point.total,
        })).collect::<Vec<_>>(),
    })
}

fn format_flow_hours(hours: f64) -> String {
    if hours >= 24.0 {
        format!("{:.1}d", hours / 24.0)
    } else {
        format!("{:.1}h", hours)
    }
}

fn print_flow_report(
    paint: &Paint,
    flow: &flowlist_core::query::report::FlowReport,
    by: flowlist_core::model::ReportPeriod,
    periods: usize,
    format: &str,
) -> Result<()> {
    match format {
        "text" => {}
        "json" => {
            inform!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "kind": "flow",
                    "name": flow.name,
                    "board": {"id": flow.board.to_string(), "name": flow.name},
                    "columns": flow.columns.iter().map(|column| json!({
                        "id": column.id.to_string(),
                        "name": column.name,
                        "kind": column.kind.slug(),
                    })).collect::<Vec<_>>(),
                    "aging": flow.aging.iter().map(|column| json!({
                        "id": column.id.to_string(),
                        "name": column.name,
                        "wip_limit": column.wip_limit,
                        "count": column.count,
                        "over_wip": column.over_wip,
                        "avg_age_hours": column.avg_age_hours,
                        "oldest_age_hours": column.oldest_age_hours,
                    })).collect::<Vec<_>>(),
                    "cycle": {
                        "count": flow.cycle.count,
                        "avg_hours": flow.cycle.avg_hours,
                        "median_hours": flow.cycle.median_hours,
                        "p90_hours": flow.cycle.p90_hours,
                    },
                    "cumulative": flow.cumulative.iter().map(|point| json!({
                        "start": point.start.to_string(),
                        "end": point.end.to_string(),
                        "counts": point.counts,
                        "total": point.total,
                    })).collect::<Vec<_>>(),
                }))?
            );
            return Ok(());
        }
        "csv" | "tsv" | "table" => {
            let mut header: Vec<String> =
                vec!["period".to_string(), "start".to_string(), "end".to_string()];
            header.extend(flow.columns.iter().map(|column| column.name.clone()));
            header.push("total".to_string());
            if format == "csv" {
                let escape = |cells: &[String]| {
                    cells
                        .iter()
                        .map(|cell| csv_cell(cell))
                        .collect::<Vec<_>>()
                        .join(",")
                };
                inform!("{}", escape(&header));
                for point in &flow.cumulative {
                    let label = period_label(by, point.start, point.end);
                    let mut row = vec![label, point.start.to_string(), point.end.to_string()];
                    row.extend(point.counts.iter().map(|count| count.to_string()));
                    row.push(point.total.to_string());
                    inform!("{}", escape(&row));
                }
            } else if format == "tsv" {
                let escape = |cells: &[String]| {
                    cells
                        .iter()
                        .map(|cell| cell.replace(['\t', '\n', '\r'], " "))
                        .collect::<Vec<_>>()
                        .join("\t")
                };
                inform!("{}", escape(&header));
                for point in &flow.cumulative {
                    let label = period_label(by, point.start, point.end);
                    let mut row = vec![label, point.start.to_string(), point.end.to_string()];
                    row.extend(point.counts.iter().map(|count| count.to_string()));
                    row.push(point.total.to_string());
                    inform!("{}", escape(&row));
                }
            } else {
                inform!("{}", header.join("  "));
                for point in &flow.cumulative {
                    let label = period_label(by, point.start, point.end);
                    let mut row = vec![label, point.start.to_string(), point.end.to_string()];
                    row.extend(point.counts.iter().map(|count| count.to_string()));
                    row.push(point.total.to_string());
                    inform!("{}", row.join("  "));
                }
            }
            return Ok(());
        }
        other => bail!("unknown format: {other} (text, table, tsv, csv or json)"),
    }
    inform!(
        "{}  {}  {}",
        paint.bold(&format!("Board: {}", flow.name)),
        paint.dim(&format!("{periods} × {}", by.slug())),
        paint.dim(&format!("{} columns", flow.columns.len())),
    );
    inform!("\n{}", paint.bold("Cycle time"));
    if flow.cycle.count == 0 {
        inform!(
            "  {}",
            paint.dim("No completed cards in a Done column yet.")
        );
    } else {
        inform!(
            "  {} completed · avg {} · median {} · p90 {}",
            flow.cycle.count,
            flow.cycle
                .avg_hours
                .map(format_flow_hours)
                .unwrap_or_else(|| "—".to_string()),
            flow.cycle
                .median_hours
                .map(format_flow_hours)
                .unwrap_or_else(|| "—".to_string()),
            flow.cycle
                .p90_hours
                .map(format_flow_hours)
                .unwrap_or_else(|| "—".to_string()),
        );
        for item in flow.cycle.completed.iter().take(10) {
            inform!(
                "  {}  {}  {}",
                paint.dim(&format_flow_hours(item.cycle_hours)),
                item.title,
                paint.dim(&item.completed_at.format("%Y-%m-%d").to_string()),
            );
        }
    }
    inform!("\n{}", paint.bold("WIP aging"));
    for column in &flow.aging {
        let limit = column
            .wip_limit
            .map(|limit| format!("/{limit}"))
            .unwrap_or_default();
        let ages = match (column.avg_age_hours, column.oldest_age_hours) {
            (Some(avg), Some(oldest)) => format!(
                "  avg {} · oldest {}",
                format_flow_hours(avg),
                format_flow_hours(oldest)
            ),
            _ => String::new(),
        };
        let over = if column.over_wip { "  OVER WIP" } else { "" };
        inform!(
            "  {}{} · {}{}{}",
            column.name,
            limit,
            column.count,
            ages,
            if column.over_wip {
                paint.red(over.trim())
            } else {
                "".to_string()
            },
        );
        for card in column.cards.iter().take(5) {
            inform!(
                "    {}  {}",
                paint.dim(&format_flow_hours(card.age_hours)),
                card.title
            );
        }
    }
    inform!("\n{}", paint.bold("Cumulative flow"));
    let mut header = format!("  {:<20}", "Period");
    for column in &flow.columns {
        header.push_str(&format!("{:>12}", column.name));
    }
    header.push_str(&format!("{:>8}", "Total"));
    inform!("{}", header);
    for point in &flow.cumulative {
        let label = period_label(by, point.start, point.end);
        let mut line = format!("  {:<20}", label);
        for count in &point.counts {
            line.push_str(&format!("{count:>12}"));
        }
        line.push_str(&format!("{:>8}", point.total));
        inform!("{}", line);
    }
    Ok(())
}

fn print_summary_rows(
    cli: &Cli,
    paint: &Paint,
    by: query::report::SummaryBy,
    days: u32,
    rows: &[query::report::SummaryRow],
    format: &str,
    report_name: Option<&str>,
) -> Result<()> {
    if cli.json || format == "json" {
        let values: Vec<serde_json::Value> = rows
            .iter()
            .map(|row| {
                json!({
                    "name": row.name,
                    "open": row.open,
                    "overdue": row.overdue,
                    "due_today": row.due_today,
                    "completed": row.completed,
                    "avg_urgency": row.avg_urgency,
                })
            })
            .collect();
        let mut value = json!({
            "by": by.slug(),
            "days": days,
            "rows": values,
        });
        if let Some(name) = report_name
            && let Some(object) = value.as_object_mut()
        {
            object.insert("kind".into(), json!("summary"));
            object.insert("name".into(), json!(name));
        }
        inform!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    match format {
        "text" | "table" => {
            let headers = ["NAME", "OPEN", "OVERDUE", "TODAY", "DONE", "AVG URG"];
            let name_width = rows
                .iter()
                .map(|row| display_width(&row.name))
                .max()
                .unwrap_or(0)
                .max(display_width(headers[0]));
            let heading = format!(
                "{:<name_width$}  {:>5}  {:>7}  {:>5}  {:>5}  {:>7}",
                headers[0],
                headers[1],
                headers[2],
                headers[3],
                headers[4],
                headers[5],
                name_width = name_width
            );
            println!("{}", paint.bold(&heading));
            if format == "table" {
                println!("{}", paint.dim(&"-".repeat(name_width + 39)));
            }
            if rows.is_empty() {
                println!("{}", paint.dim("No tasks."));
                return Ok(());
            }
            for row in rows {
                let urgency = row
                    .avg_urgency
                    .map(|value| format!("{value:.2}"))
                    .unwrap_or_default();
                let overdue = if row.overdue > 0 {
                    paint.red(&row.overdue.to_string()).to_string()
                } else {
                    "0".to_string()
                };
                let due_today = if row.due_today > 0 {
                    paint.yellow(&row.due_today.to_string()).to_string()
                } else {
                    "0".to_string()
                };
                println!(
                    "{:<name_width$}  {:>5}  {:>7}  {:>5}  {:>5}  {:>7}",
                    fit_cell(&row.name, name_width),
                    row.open,
                    overdue,
                    due_today,
                    row.completed,
                    urgency
                );
            }
        }
        "csv" => {
            println!("name,open,overdue,due_today,completed,avg_urgency");
            for row in rows {
                let urgency = row
                    .avg_urgency
                    .map(|value| format!("{value:.2}"))
                    .unwrap_or_default();
                println!(
                    "{},{},{},{},{},{}",
                    csv_cell(&row.name),
                    row.open,
                    row.overdue,
                    row.due_today,
                    row.completed,
                    urgency
                );
            }
        }
        other => bail!("unknown format: {other} (text, table, csv or json)"),
    }
    Ok(())
}

fn cmd_summary(cli: &Cli, args: SummaryArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    store.refresh()?;
    let db = store.db();
    let at = now();
    let by = query::report::SummaryBy::from_slug(&args.by)
        .ok_or_else(|| anyhow!("--by must be project, folder or tag"))?;
    let mut filter = match &args.filter {
        Some(expression) => parse_filter_expr(db, expression)?,
        None => FilterNode::All(Vec::new()),
    };
    if let Some((_, node)) = active_context_node(store.paths(), db)? {
        filter = FilterNode::All(vec![filter, node]);
    }
    let rows = query::report::summary(db, at, by, &filter, args.days);
    let days = args.days.unwrap_or(db.settings.show_completed_days.max(1));
    let format = args
        .format
        .as_deref()
        .unwrap_or("text")
        .trim()
        .to_ascii_lowercase();
    print_summary_rows(cli, paint, by, days, &rows, &format, None)
}

#[allow(clippy::too_many_arguments)]
fn build_report_kind(
    kind: &str,
    by: Option<&str>,
    periods: Option<usize>,
    board: Option<flowlist_core::ids::BoardId>,
    group: Option<&str>,
    sort: Option<&str>,
    columns: Option<&str>,
    show_completed: bool,
) -> Result<flowlist_core::model::ReportKind> {
    use flowlist_core::model::{ReportKind, ReportPeriod, SummaryBy};
    match kind.trim().to_ascii_lowercase().as_str() {
        "summary" => {
            let by = match by {
                Some(value) => SummaryBy::from_slug(value).ok_or_else(|| {
                    anyhow!("--by for a summary report must be project, folder or tag")
                })?,
                None => SummaryBy::Project,
            };
            Ok(ReportKind::Summary { by })
        }
        "list" => {
            let group_by = match group {
                Some(value) => parse_group(value)?,
                None => GroupBy::Project,
            };
            let sort = match sort {
                Some(value) => parse_sort(value)?,
                None => SortBy::Manual,
            };
            let column_list: Vec<String> = match columns {
                Some(spec) => parse_columns(spec)?.iter().map(TableColumn::slug).collect(),
                None => Vec::new(),
            };
            Ok(ReportKind::List {
                group_by,
                sort,
                show_completed,
                columns: column_list,
            })
        }
        "history" | "burndown" => {
            let period = match by {
                Some(value) => ReportPeriod::from_slug(value).ok_or_else(|| {
                    anyhow!("--by for history/burndown must be day, week, month or year")
                })?,
                None => ReportPeriod::Week,
            };
            let periods = periods
                .unwrap_or_else(|| period.default_periods())
                .clamp(1, 520);
            if kind.trim().eq_ignore_ascii_case("history") {
                Ok(ReportKind::History {
                    by: period,
                    periods,
                })
            } else {
                Ok(ReportKind::Burndown {
                    by: period,
                    periods,
                })
            }
        }
        "flow" => {
            let period = match by {
                Some(value) => ReportPeriod::from_slug(value)
                    .ok_or_else(|| anyhow!("--by for flow must be day, week, month or year"))?,
                None => ReportPeriod::Week,
            };
            let periods = periods
                .unwrap_or_else(|| period.default_periods())
                .clamp(1, 520);
            Ok(ReportKind::Flow {
                board,
                by: period,
                periods,
            })
        }
        other => bail!("unknown report kind: {other} (summary, list, history, burndown or flow)"),
    }
}

fn limit_groups(groups: Vec<Group>, limit: Option<usize>) -> Vec<Group> {
    let Some(limit) = limit else {
        return groups;
    };
    let mut remaining = limit;
    groups
        .into_iter()
        .filter_map(|mut group| {
            if remaining == 0 {
                return None;
            }
            group.rows.truncate(remaining);
            remaining -= group.rows.len();
            (!group.rows.is_empty()).then_some(group)
        })
        .collect()
}

fn cmd_report(cli: &Cli, args: ReportArgs, paint: &Paint) -> Result<()> {
    use flowlist_core::model::{ReportDef, ReportKind};

    let mut store = open_store(cli)?;
    match args.command {
        ReportCommand::Add(args) => {
            let mut report = ReportDef::new(args.name);
            report.description = args.description.unwrap_or_default();
            let board = args
                .board
                .as_deref()
                .map(|value| resolve_board(store.db(), value))
                .transpose()?;
            report.kind = build_report_kind(
                &args.kind,
                args.by.as_deref(),
                args.periods,
                board,
                args.group.as_deref(),
                args.sort.as_deref(),
                args.columns.as_deref(),
                args.show_completed,
            )?;
            if let Some(expression) = &args.filter {
                report.filter = parse_filter_expr(store.db(), expression)?;
            }
            let outcome = store.execute(CoreCommand::SaveReport { report })?;
            let id = store
                .db()
                .resolve_report(outcome.affected.first().map(String::as_str).unwrap_or(""))?;
            let saved = store.db().reports[&id].clone();
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&saved)?);
            } else {
                inform!(
                    "{} {}  {}  {}",
                    paint.green("Saved report"),
                    paint.cyan(id.short()),
                    saved.name,
                    paint.dim(saved.kind.slug())
                );
            }
        }
        ReportCommand::Edit(args) => {
            let id = store.db().resolve_report(&args.report)?;
            let mut report = store.db().reports[&id].clone();
            if let Some(name) = args.name {
                report.name = name;
            }
            if let Some(description) = args.description {
                report.description = description;
            }
            let kind_touched = args.kind.is_some()
                || args.by.is_some()
                || args.periods.is_some()
                || args.board.is_some()
                || args.group.is_some()
                || args.sort.is_some()
                || args.columns.is_some()
                || args.show_completed
                || args.hide_completed;
            if kind_touched {
                let kind_slug = args
                    .kind
                    .clone()
                    .unwrap_or_else(|| report.kind.slug().to_string());
                let (cur_by, cur_periods, cur_board, cur_group, cur_sort, cur_columns, cur_show) =
                    match &report.kind {
                        ReportKind::Summary { by } => (
                            Some(by.slug().to_string()),
                            None,
                            None,
                            None,
                            None,
                            None,
                            false,
                        ),
                        ReportKind::List {
                            group_by,
                            sort,
                            show_completed,
                            columns,
                        } => (
                            None,
                            None,
                            None,
                            Some(group_by.slug().to_string()),
                            Some(sort.slug().to_string()),
                            Some(columns.join(",")),
                            *show_completed,
                        ),
                        ReportKind::History { by, periods }
                        | ReportKind::Burndown { by, periods } => (
                            Some(by.slug().to_string()),
                            Some(*periods),
                            None,
                            None,
                            None,
                            None,
                            false,
                        ),
                        ReportKind::Flow { board, by, periods } => (
                            Some(by.slug().to_string()),
                            Some(*periods),
                            board.clone(),
                            None,
                            None,
                            None,
                            false,
                        ),
                    };
                let summary_same = kind_slug.eq_ignore_ascii_case("summary")
                    && matches!(report.kind, ReportKind::Summary { .. });
                let flow_same = kind_slug.eq_ignore_ascii_case("flow")
                    && matches!(report.kind, ReportKind::Flow { .. });
                let period_same = matches!(
                    kind_slug.to_ascii_lowercase().as_str(),
                    "history" | "burndown"
                ) && matches!(
                    report.kind,
                    ReportKind::History { .. } | ReportKind::Burndown { .. }
                );
                let list_same = kind_slug.eq_ignore_ascii_case("list")
                    && matches!(report.kind, ReportKind::List { .. });
                let by = args.by.clone().or_else(|| {
                    if summary_same || period_same || flow_same {
                        cur_by
                    } else {
                        None
                    }
                });
                let board = if args.board.is_some() {
                    args.board
                        .as_deref()
                        .map(|value| resolve_board(store.db(), value))
                        .transpose()?
                } else if flow_same {
                    cur_board
                } else {
                    None
                };
                let periods = args.periods.or_else(|| {
                    if period_same || flow_same {
                        cur_periods
                    } else {
                        None
                    }
                });
                let group = args
                    .group
                    .clone()
                    .or_else(|| if list_same { cur_group } else { None });
                let sort = args
                    .sort
                    .clone()
                    .or_else(|| if list_same { cur_sort } else { None });
                let columns = args
                    .columns
                    .clone()
                    .or_else(|| if list_same { cur_columns } else { None });
                let show_completed = if args.hide_completed {
                    false
                } else if args.show_completed {
                    true
                } else if list_same {
                    cur_show
                } else {
                    false
                };
                report.kind = build_report_kind(
                    &kind_slug,
                    by.as_deref(),
                    periods,
                    board,
                    group.as_deref(),
                    sort.as_deref(),
                    columns.as_deref(),
                    show_completed,
                )?;
            }
            if let Some(expression) = &args.filter {
                report.filter = parse_filter_expr(store.db(), expression)?;
            }
            store.execute(CoreCommand::SaveReport { report })?;
            let saved = store.db().reports[&id].clone();
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&saved)?);
            } else {
                inform!(
                    "{} {}  {}  {}",
                    paint.green("Updated report"),
                    paint.cyan(id.short()),
                    saved.name,
                    paint.dim(saved.kind.slug())
                );
            }
        }
        ReportCommand::List => {
            store.refresh()?;
            let db = store.db();
            let mut reports: Vec<&ReportDef> = db.reports.values().collect();
            reports.sort_by(|left, right| {
                left.name
                    .to_lowercase()
                    .cmp(&right.name.to_lowercase())
                    .then_with(|| left.name.cmp(&right.name))
            });
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&json!(reports))?);
            } else if reports.is_empty() {
                inform!("{}", paint.dim("No saved reports."));
            } else {
                for report in reports {
                    let detail = if report.description.is_empty() {
                        String::new()
                    } else {
                        format!("  {}", paint.dim(&report.description))
                    };
                    inform!(
                        "{}  {}  {}{}",
                        paint.cyan(report.id.short()),
                        report.name,
                        paint.dim(report.kind.slug()),
                        detail
                    );
                }
            }
        }
        ReportCommand::Remove(args) => {
            let id = store.db().resolve_report(&args.report)?;
            let name = store.db().reports[&id].name.clone();
            store.execute(CoreCommand::DeleteReport { id: id.clone() })?;
            if cli.json {
                inform!(
                    "{}",
                    serde_json::to_string_pretty(
                        &json!({"deleted": id.to_string(), "name": name})
                    )?
                );
            } else {
                inform!("{} {}", paint.red("Deleted report"), name);
            }
        }
        ReportCommand::Run(args) => {
            store.refresh()?;
            let id = store.db().resolve_report(&args.report)?;
            let report = store.db().reports[&id].clone();
            let db = store.db();
            let at = now();
            let context = active_context_node(store.paths(), db)?;
            let format = args
                .format
                .as_deref()
                .unwrap_or("text")
                .trim()
                .to_ascii_lowercase();
            match &report.kind {
                ReportKind::Summary { by } => {
                    let filter = match &context {
                        Some((_, node)) => {
                            FilterNode::All(vec![report.filter.clone(), node.clone()])
                        }
                        None => report.filter.clone(),
                    };
                    let rows = query::report::summary(db, at, *by, &filter, None);
                    let days = db.settings.show_completed_days.max(1);
                    return print_summary_rows(
                        cli,
                        paint,
                        *by,
                        days,
                        &rows,
                        &format,
                        Some(&report.name),
                    );
                }
                ReportKind::History { by, periods } => {
                    let points = query::report::history(db, store.ledger(), at, *by, *periods);
                    return print_period_points(
                        cli,
                        paint,
                        *by,
                        *periods,
                        false,
                        &points,
                        None,
                        args.ascii,
                        &format,
                        Some(&report.name),
                    );
                }
                ReportKind::Burndown { by, periods } => {
                    let points = query::report::history(db, store.ledger(), at, *by, *periods);
                    let burndown_points = (format == "text")
                        .then(|| query::report::burndown(db, store.ledger(), at, *by, *periods));
                    return print_period_points(
                        cli,
                        paint,
                        *by,
                        *periods,
                        true,
                        &points,
                        burndown_points.as_deref(),
                        args.ascii,
                        &format,
                        Some(&report.name),
                    );
                }
                ReportKind::Flow { board, by, periods } => {
                    let Some(flow) = query::report::flow_report(
                        db,
                        store.ledger(),
                        at,
                        board.as_ref(),
                        *by,
                        *periods,
                    ) else {
                        if cli.json || format == "json" {
                            inform!(
                                "{}",
                                serde_json::to_string_pretty(&json!({
                                    "kind": "flow",
                                    "name": report.name,
                                    "board": null,
                                    "message": "No boards yet",
                                }))?
                            );
                        } else {
                            inform!("{}", paint.dim("No boards to report on yet."));
                        }
                        return Ok(());
                    };
                    if cli.json || format == "json" {
                        inform!(
                            "{}",
                            serde_json::to_string_pretty(&flow_report_json(&report.name, &flow))?
                        );
                        return Ok(());
                    }
                    return print_flow_report(paint, &flow, *by, *periods, &format);
                }
                ReportKind::List {
                    group_by,
                    sort,
                    show_completed,
                    columns,
                } => {
                    let filter = match &context {
                        Some((_, node)) => {
                            FilterNode::All(vec![report.filter.clone(), node.clone()])
                        }
                        None => report.filter.clone(),
                    };
                    let groups = query::run(db, &filter, *sort, *group_by, *show_completed, at);
                    let groups = limit_groups(groups, args.limit);
                    let column_spec = if columns.is_empty() {
                        None
                    } else {
                        Some(columns.join(","))
                    };
                    let selected_columns = columns_from(column_spec.as_deref())?;
                    if cli.json || format == "json" {
                        let mut value = render::groups_value(db, &groups);
                        if let Some(object) = value.as_object_mut() {
                            object.insert("kind".into(), json!("list"));
                            object.insert("name".into(), json!(report.name));
                            object.insert("columns".into(), json!(columns));
                        }
                        inform!("{}", serde_json::to_string_pretty(&value)?);
                        return Ok(());
                    }
                    match format.as_str() {
                        "table" => print_table(db, &groups, at, paint, &selected_columns),
                        "tsv" => print_tsv(db, &groups, &selected_columns),
                        "csv" => print_csv(db, &groups, &selected_columns),
                        "text" => {
                            if !print_text_groups(db, &groups, at, paint) {
                                println!("{}", paint.dim("No tasks."));
                            }
                        }
                        other => bail!("unknown format: {other} (text, table, tsv, csv or json)"),
                    }
                }
            }
        }
    }
    Ok(())
}

fn cmd_stats(cli: &Cli, args: StatsArgs, paint: &Paint) -> Result<()> {
    if args.bars && args.no_bars {
        bail!("choose --bars or --no-bars, not both");
    }
    let format = match args.format.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("text") => StatsFormat::Text,
        Some("table") => StatsFormat::Table,
        Some("json") => StatsFormat::Json,
        Some(other) => bail!("unknown format: {other} (text, table or json)"),
    };
    let mut store = open_store(cli)?;
    store.refresh()?;
    let db = store.db();
    let counts = stats::compute(db, now());
    if cli.json || format == StatsFormat::Json {
        println!(
            "{}",
            serde_json::to_string_pretty(&render::stats_value(&counts))?
        );
        return Ok(());
    }

    let is_terminal = std::io::stdout().is_terminal();
    let bars = !args.no_bars && (args.bars || is_terminal);
    let unicode = !args.ascii && locale_is_utf8();
    let projects = stats::project_open_counts(db);

    if format == StatsFormat::Table {
        print_stats_table(&counts, &projects, paint, bars, unicode);
        return Ok(());
    }

    println!("{}", paint.bold("Flowlist"));
    println!("  Open tasks        {}", counts.open_tasks);
    println!("  Available         {}", counts.available);
    println!("  Flagged           {}", counts.flagged);
    println!("  Due today         {}", counts.due_today);
    println!("  Overdue           {}", counts.overdue);
    println!("  Inbox             {}", counts.inbox);
    println!("  Completed today   {}", counts.completed_today);
    println!(
        "  Projects          {} active, {} on hold, {} to review",
        counts.active_projects, counts.on_hold_projects, counts.projects_due_review
    );
    println!("  Tags / folders    {} / {}", counts.tags, counts.folders);

    if bars {
        print_bars(
            paint,
            "Due",
            &[
                ("Overdue".to_string(), counts.overdue),
                ("Today".to_string(), counts.due_today),
            ],
            unicode,
        );
        let shown = projects.len().min(10);
        print_bars(paint, "Projects", &projects[..shown], unicode);
        if projects.len() > shown {
            println!(
                "  {}",
                paint.dim(&format!(
                    "… and {} more project{}",
                    projects.len() - shown,
                    if projects.len() - shown == 1 { "" } else { "s" }
                ))
            );
        }
    }
    Ok(())
}

fn locale_is_utf8() -> bool {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()))
        .is_some_and(|value| {
            let value = value.to_lowercase();
            value.contains("utf-8") || value.contains("utf8")
        })
}

fn print_bars(paint: &Paint, title: &str, rows: &[(String, usize)], unicode: bool) {
    let rows: Vec<&(String, usize)> = rows.iter().filter(|(_, count)| *count > 0).collect();
    if rows.is_empty() {
        return;
    }
    let budget = table_width();
    let max = rows.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let label_width = rows
        .iter()
        .map(|(label, _)| display_width(label))
        .max()
        .unwrap_or(0)
        .min(24);
    let count_width = rows
        .iter()
        .map(|(_, count)| count.to_string().len())
        .max()
        .unwrap_or(1);
    let bar_width = budget
        .saturating_sub(label_width + count_width + 6)
        .clamp(1, 32);
    println!();
    println!("{}", paint.bold(title));
    for (label, count) in rows {
        let label = fit_cell(label, label_width);
        let shown = if max == 0 {
            0
        } else {
            (count * bar_width + max / 2) / max
        };
        let shown = if *count > 0 { shown.max(1) } else { 0 };
        let glyph = if unicode { "█" } else { "#" };
        let bar = format!("{:<bar_width$}", glyph.repeat(shown));
        println!(
            "  {label:<label_width$}  {}  {count:>count_width$}",
            paint.cyan(&bar)
        );
    }
}

fn print_stats_table(
    counts: &stats::Stats,
    projects: &[(String, usize)],
    paint: &Paint,
    bars: bool,
    unicode: bool,
) {
    let mut rows: Vec<(String, usize, bool)> = vec![
        ("Open tasks".to_string(), counts.open_tasks, false),
        ("Available".to_string(), counts.available, false),
        ("Flagged".to_string(), counts.flagged, false),
        ("Due today".to_string(), counts.due_today, bars),
        ("Overdue".to_string(), counts.overdue, bars),
        ("Inbox".to_string(), counts.inbox, false),
        ("Completed today".to_string(), counts.completed_today, false),
        ("Active projects".to_string(), counts.active_projects, false),
        ("On hold".to_string(), counts.on_hold_projects, false),
        (
            "Due for review".to_string(),
            counts.projects_due_review,
            false,
        ),
        ("Tags".to_string(), counts.tags, false),
        ("Folders".to_string(), counts.folders, false),
    ];
    if bars {
        rows.extend(
            projects
                .iter()
                .map(|(path, count)| (path.clone(), *count, true)),
        );
    }

    let max = rows
        .iter()
        .filter(|(_, _, chart)| *chart)
        .map(|(_, count, _)| *count)
        .max()
        .unwrap_or(0);
    let budget = table_width();
    let metric_width = rows
        .iter()
        .map(|(label, _, _)| display_width(label))
        .max()
        .unwrap_or(0)
        .max(display_width("METRIC"))
        .min(40);
    let count_width = rows
        .iter()
        .map(|(_, count, _)| count.to_string().len())
        .max()
        .unwrap_or(1)
        .max(display_width("COUNT"));
    let mut widths = vec![metric_width, count_width];
    if bars {
        let bar_width = budget
            .saturating_sub(metric_width + count_width + 10)
            .clamp(2, 32);
        widths.push(bar_width);
    }
    let right = [false, true, false];
    let bar = |text: &str| {
        if paint.is_enabled() {
            paint.dim(text)
        } else {
            text.to_string()
        }
    };
    let headers = if bars {
        vec!["METRIC", "COUNT", "BAR"]
    } else {
        vec!["METRIC", "COUNT"]
    };
    let header: Vec<String> = headers
        .iter()
        .zip(&widths)
        .enumerate()
        .map(|(index, (label, width))| {
            let text = if right[index] {
                format!("{label:>width$}")
            } else {
                pad_cell(label, *width)
            };
            paint.bold(&text)
        })
        .collect();
    println!("{}", grid_border(&widths, "┌", "┬", "┐", &bar));
    println!("{}", table_row(&header, &widths, &bar));
    println!("{}", grid_border(&widths, "├", "┼", "┤", &bar));
    for (label, count, chart) in &rows {
        let mut cells = vec![
            pad_cell(&fit_cell(label, metric_width), metric_width),
            format!("{count:>count_width$}"),
        ];
        if bars {
            let bar_width = widths[2];
            let shown = if !chart || max == 0 {
                0
            } else {
                (count * bar_width + max / 2) / max
            };
            let shown = if *chart && *count > 0 {
                shown.max(1)
            } else {
                0
            };
            let glyph = if unicode { "█" } else { "#" };
            let cell = format!("{:<bar_width$}", glyph.repeat(shown));
            cells.push(paint.cyan(&cell));
        }
        println!("{}", table_row(&cells, &widths, &bar));
    }
    println!("{}", grid_border(&widths, "└", "┴", "┘", &bar));
}

fn cmd_settings(cli: &Cli, args: SettingsArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store(cli)?;
    match args.command.unwrap_or(SettingsCommand::Get) {
        SettingsCommand::Get => {
            store.refresh()?;
            let value = render::settings_value(store.db());
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                inform!("{}", paint.bold("Settings"));
                if let Some(fields) = value.as_object() {
                    for (key, value) in fields {
                        inform!("  {key:<36} {value}");
                    }
                }
            }
        }
        SettingsCommand::Set(args) => {
            let patch = settings_patch_from_pairs(store.db(), &args.values)?;
            store.execute(CoreCommand::UpdateSettings(patch))?;
            let value = render::settings_value(store.db());
            if cli.json {
                inform!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                inform!("{}", paint.green("Updated settings"));
            }
        }
    }
    Ok(())
}

fn settings_patch_from_pairs(db: &Db, values: &[String]) -> Result<SettingsPatch> {
    let mut patch = SettingsPatch::default();
    let mut urgency: Option<flowlist_core::urgency::UrgencyWeights> = None;
    for pair in values {
        let (key, raw) = pair
            .split_once('=')
            .ok_or_else(|| anyhow!("settings use KEY=VALUE, got {pair}"))?;
        let key = key.trim().to_lowercase();
        let value = raw.trim();
        match key.as_str() {
            "default_review_days" => {
                patch.default_review_days = Some(parse_setting_u32(value, &key)?)
            }
            "show_completed_days" => {
                patch.show_completed_days = Some(parse_setting_u32(value, &key)?)
            }
            "changed_days" => patch.changed_days = Some(parse_setting_u32(value, &key)?),
            "due_soon_days" => patch.due_soon_days = Some(parse_setting_u32(value, &key)?),
            "trash_retention_days" => {
                patch.trash_retention_days = Some(parse_setting_u32(value, &key)?)
            }
            "column_header_align" | "header_align" => {
                patch.column_header_align = Some(
                    flowlist_core::model::ColumnAlign::from_slug(value).ok_or_else(|| {
                        anyhow!("column_header_align must be left, center or right")
                    })?,
                )
            }
            "column_value_align" | "value_align" => {
                patch.column_value_align = Some(
                    flowlist_core::model::ColumnAlign::from_slug(value).ok_or_else(|| {
                        anyhow!("column_value_align must be left, center or right")
                    })?,
                )
            }
            "week_starts_on" => {
                let week = parse_setting_u32(value, &key)?;
                if week > 6 {
                    bail!("week_starts_on must be 0–6");
                }
                patch.week_starts_on = Some(week as u8);
            }
            "nearby_radius_km" => {
                let radius: f64 = value
                    .parse()
                    .map_err(|_| anyhow!("nearby_radius_km must be a number"))?;
                if radius <= 0.0 {
                    bail!("nearby_radius_km must be greater than zero");
                }
                patch.nearby_radius_km = Some(radius);
            }
            "nearby_map_provider" => {
                patch.nearby_map_provider = Some(
                    flowlist_core::model::MapProvider::from_slug(value).ok_or_else(|| {
                        anyhow!("nearby_map_provider must be apple, maptiler or mapbox")
                    })?,
                )
            }
            "default_due_time" => patch.default_due_time = Some(parse_setting_time(value, &key)?),
            "default_defer_time" => {
                patch.default_defer_time = Some(parse_setting_time(value, &key)?)
            }
            "default_custom_notification_time" => {
                patch.default_custom_notification_time = Some(parse_setting_time(value, &key)?)
            }
            "current_location" => {
                patch.current_location = Some(if value.eq_ignore_ascii_case("none") {
                    None
                } else {
                    let (lat, lon) = value
                        .split_once(',')
                        .ok_or_else(|| anyhow!("current_location must be lat,lon or none"))?;
                    Some(flowlist_core::model::Geo {
                        lat: lat.trim().parse()?,
                        lon: lon.trim().parse()?,
                    })
                });
            }
            "home_tag" => {
                patch.home_tag = Some(if value.eq_ignore_ascii_case("none") {
                    None
                } else {
                    Some(resolve_tag(db, value)?)
                });
            }
            "current_location_name" => {
                patch.current_location_name = Some(if value.eq_ignore_ascii_case("none") {
                    None
                } else {
                    Some(value.to_string())
                });
            }
            "forecast_tag" => {
                patch.forecast_tag = Some(if value.eq_ignore_ascii_case("none") {
                    None
                } else {
                    Some(resolve_tag(db, value)?)
                });
            }
            "forecast_due_counts" => {
                patch.forecast_due_counts = Some(parse_setting_bool(value, &key)?)
            }
            "forecast_flagged" => patch.forecast_flagged = Some(parse_setting_bool(value, &key)?),
            "default_defer_notification" => {
                patch.default_defer_notification = Some(parse_setting_bool(value, &key)?)
            }
            "default_planned_notification" => {
                patch.default_planned_notification = Some(parse_setting_bool(value, &key)?)
            }
            "default_latest_start_notification" => {
                patch.default_latest_start_notification = Some(parse_setting_bool(value, &key)?)
            }
            "default_due_notification" => {
                patch.default_due_notification = Some(parse_setting_bool(value, &key)?)
            }
            "auto_archive_closed_projects" => {
                patch.auto_archive_closed_projects = Some(parse_setting_bool(value, &key)?)
            }
            other if other.starts_with("urgency.") => {
                let weights = urgency.get_or_insert_with(|| db.settings.urgency.clone());
                let number: f64 = value
                    .parse()
                    .map_err(|_| anyhow!("{other} must be a number"))?;
                if !weights.set_key(&other["urgency.".len()..], number) {
                    bail!("unknown setting: {other}");
                }
            }
            other => bail!("unknown setting: {other}"),
        }
    }
    if let Some(weights) = urgency {
        patch.urgency = Some(weights);
    }
    Ok(patch)
}

fn parse_setting_u32(value: &str, key: &str) -> Result<u32> {
    value
        .parse()
        .map_err(|_| anyhow!("{key} must be a whole number"))
}

fn parse_setting_bool(value: &str, key: &str) -> Result<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Ok(true),
        "false" | "no" | "off" | "0" => Ok(false),
        _ => bail!("{key} must be true or false"),
    }
}

fn parse_setting_time(value: &str, key: &str) -> Result<Option<chrono::NaiveTime>> {
    if value.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    chrono::NaiveTime::parse_from_str(value, "%H:%M")
        .map(Some)
        .map_err(|_| anyhow!("{key} must be HH:MM or none"))
}

fn cmd_export(cli: &Cli, args: ExportArgs) -> Result<()> {
    let mut store = open_store_locked(cli)?;
    if args.backup {
        store.refresh()?;
        let dir = store.paths().ensure_backups()?;
        let stamp = now().format("%Y%m%d-%H%M%S");
        let destination = dir.join(format!("flowlist-backup-{stamp}.json"));
        let backup = store.export_json()?;
        persist::atomic::atomic_write(&destination, backup.as_bytes())?;
        println!("Backup written to {}", destination.display());
        if args.output.is_none() {
            return Ok(());
        }
    }
    let contents = match args.format.to_lowercase().as_str() {
        "json" => store.export_json()?,
        "taskpaper" | "tp" => taskpaper::export(&store.sealed_data()?.db),
        other => bail!("unknown export format: {other} (use json or taskpaper)"),
    };
    match args.output {
        Some(path) => {
            persist::atomic::atomic_write(&path, contents.as_bytes())
                .with_context(|| format!("writing {}", path.display()))?;
            println!("Wrote {}", path.display());
        }
        None => print!("{contents}"),
    }
    Ok(())
}

fn cmd_import(cli: &Cli, args: ImportArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store_locked(cli)?;
    let normalised = args.format.to_lowercase();
    let eml = normalised == "eml"
        || (normalised == "auto" && args.file.to_ascii_lowercase().ends_with(".eml"));
    if eml {
        let bytes = if args.file == "-" {
            let mut buffer = Vec::new();
            std::io::Read::read_to_end(&mut std::io::stdin(), &mut buffer)?;
            buffer
        } else {
            std::fs::read(&args.file).with_context(|| format!("reading {}", args.file))?
        };
        let parsed = flowlist_core::email::parse(&bytes)?;
        let id = TaskId::new();
        let dir = store.paths().root.join("attachments");
        let task = flowlist_core::email::task_from_email(parsed, &id, &dir)?;
        let count = task.attachments.len();
        let outcome = store.execute(CoreCommand::CreateTask(task))?;
        if cli.json {
            inform!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "label": outcome.label,
                    "created": outcome.created,
                    "attachments": count,
                }))?
            );
        } else {
            inform!(
                "{} {}",
                paint.green("Imported"),
                outcome.message.unwrap_or(outcome.label)
            );
        }
        return Ok(());
    }
    let text = if args.file == "-" {
        let mut buffer = String::new();
        std::io::stdin().read_to_string(&mut buffer)?;
        buffer
    } else {
        std::fs::read_to_string(&args.file).with_context(|| format!("reading {}", args.file))?
    };
    let format = match normalised.as_str() {
        "auto" => {
            if text.trim_start().starts_with('{') {
                "json"
            } else {
                "taskpaper"
            }
        }
        other => other,
    };
    let mode = if args.merge {
        flowlist_core::command::ImportMode::Merge
    } else {
        flowlist_core::command::ImportMode::Replace
    };
    let outcome = if format == "json" {
        let file = export::from_json_file(&text)?;
        let has_archive = file
            .archive
            .as_ref()
            .is_some_and(|archive| !archive.is_empty());
        if file.vault.is_some() || has_archive {
            if mode == flowlist_core::command::ImportMode::Merge {
                bail!(
                    "Importing a vaulted library or compacted archive in merge mode is not supported; use replace."
                );
            }
            store.import_data_file(file)?
        } else {
            store.execute(CoreCommand::Import { db: file.db, mode })?
        }
    } else {
        let db = if format == "taskpaper" || format == "tp" {
            taskpaper::import(&text)?
        } else {
            bail!("unknown import format: {format}")
        };
        store.execute(CoreCommand::Import { db, mode })?
    };
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({"label": outcome.label}))?
        );
    } else {
        inform!(
            "{} {}",
            paint.green("Imported"),
            outcome.message.unwrap_or_else(|| outcome.label)
        );
    }
    Ok(())
}

fn cmd_doctor(cli: &Cli, args: DoctorArgs, paint: &Paint) -> Result<()> {
    let mut store = open_store_locked(cli)?;
    store.refresh()?;
    let mut fixes = Vec::new();
    if args.fix {
        let mut probe = store.db().clone();
        let pending = probe.repair();
        if !pending.is_empty() {
            let outcome = store.execute(CoreCommand::RepairLibrary)?;
            fixes = outcome.affected;
        }
    }
    let db = store.db().clone();
    let counts = stats::compute(&db, now());
    let paths = store.paths();
    if cli.json {
        inform!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "root": paths.root.display().to_string(),
                "data": paths.data().display().to_string(),
                "schema_version": persist::SCHEMA_VERSION,
                "revision": store.revision(),
                "stats": render::stats_value(&counts),
                "validation": db.validate().err().map(|error| error.to_string()),
                "history_entries": store.history().entries.len(),
                "fixes": fixes,
            }))?
        );
        return Ok(());
    }
    inform!("{}", paint.bold("Flowlist doctor"));
    inform!("  Data directory  {}", paths.root.display());
    inform!("  Data file       {}", paths.data().display());
    inform!(
        "  Schema          v{} (revision {})",
        persist::SCHEMA_VERSION,
        store.revision()
    );
    inform!(
        "  Tasks           {} total, {} open, {} completed",
        counts.total_tasks,
        counts.open_tasks,
        counts.completed_tasks
    );
    inform!(
        "  Projects        {} active, {} on hold",
        counts.active_projects,
        counts.on_hold_projects
    );
    inform!(
        "  History         {} state(s), undo {}",
        store.history().entries.len(),
        if store.can_undo() {
            "available"
        } else {
            "empty"
        }
    );
    match db.validate() {
        Ok(()) => inform!("  Validation      {}", paint.green("ok")),
        Err(error) => inform!("  Validation      {} {error}", paint.red("failed:")),
    }
    if args.fix {
        if fixes.is_empty() {
            inform!("  Repairs         {}", paint.dim("nothing to fix"));
        } else {
            inform!("  Repairs         {}", paint.green(&fixes.join(", ")));
        }
    }
    Ok(())
}

fn cmd_where(cli: &Cli, paint: &Paint) -> Result<()> {
    let paths = DataPaths::discover(cli.data_dir.clone())?;
    let entries = [
        ("data directory", paths.root.clone()),
        ("data", paths.data()),
        ("backup", paths.data_backup()),
        ("history", paths.history()),
        ("session", paths.session()),
        ("lock", paths.lock()),
    ];
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "root": paths.root.display().to_string(),
                "data": paths.data().display().to_string(),
                "exists": paths.data().exists(),
                "backup": paths.data_backup().display().to_string(),
                "backup_exists": paths.data_backup().exists(),
                "history": paths.history().display().to_string(),
                "history_exists": paths.history().exists(),
                "session": paths.session().display().to_string(),
                "session_exists": paths.session().exists(),
                "lock": paths.lock().display().to_string(),
                "lock_exists": paths.lock().exists(),
            }))?
        );
        return Ok(());
    }
    for (label, path) in entries {
        let exists = if path.exists() {
            paint.green("exists")
        } else {
            paint.dim("missing")
        };
        println!("{:<16} {}  {}", label, path.display(), exists);
    }
    Ok(())
}

// -------------------------------------------------------------------- helpers

fn resolve_tasks(db: &Db, specs: &[String]) -> Result<Vec<TaskId>> {
    if specs.is_empty() {
        bail!("no task ids given");
    }
    specs
        .iter()
        .map(|spec| db.resolve_task(spec).map_err(|error| anyhow!("{error}")))
        .collect()
}

fn parse_uda_pairs(values: &[String]) -> Result<std::collections::BTreeMap<String, String>> {
    let mut map = std::collections::BTreeMap::new();
    for pair in values {
        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| anyhow!("--uda uses KEY=VALUE, got {pair}"))?;
        let key = key.trim().to_ascii_lowercase();
        if key.is_empty() {
            bail!("--uda needs a name before =");
        }
        map.insert(key, value.trim().to_string());
    }
    Ok(map)
}

fn parse_dependency_ids(db: &Db, value: &str) -> Result<Vec<TaskId>> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    let mut ids = Vec::new();
    for spec in trimmed
        .split([',', ' '])
        .filter(|item| !item.trim().is_empty())
    {
        let id = db.resolve_task(spec.trim())?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

fn parse_filter_expr(db: &Db, expression: &str) -> Result<FilterNode> {
    query::filter::parse_filter(expression, db, now()).map_err(|error| anyhow!("{error}"))
}

/// Resolve explicit ids or a filter expression to task ids for a bulk command.
/// Filtered bulk commands skip trashed and archived tasks, and skip completed
/// tasks unless `include_completed` is set.
fn resolve_targets(
    db: &Db,
    ids: &[String],
    filter: Option<&str>,
    include_completed: bool,
    context: Option<&FilterNode>,
) -> Result<Vec<TaskId>> {
    if !ids.is_empty() && filter.is_some() {
        bail!("choose task ids or --filter, not both");
    }
    if let Some(expression) = filter {
        let mut node = parse_filter_expr(db, expression)?;
        if let Some(context) = context {
            node = FilterNode::All(vec![node, context.clone()]);
        }
        let at = now();
        let mut targets = Vec::new();
        for id in query::manual_order(db) {
            let Some(task) = db.tasks.get(&id) else {
                continue;
            };
            if task.is_trashed() || db.task_project_is_archived(&id) {
                continue;
            }
            if task.completed && !include_completed {
                continue;
            }
            if query::perspective::matches(db, task, &node, at) {
                targets.push(id);
            }
        }
        if targets.is_empty() {
            bail!("no tasks match the filter");
        }
        Ok(targets)
    } else {
        resolve_tasks(db, ids)
    }
}

fn locked_spec_match(db: &Db, spec: &str) -> bool {
    let spec = spec.trim();
    !spec.is_empty()
        && db.locked.iter().any(|container| match container {
            ContainerId::Folder(id) => id.as_str().starts_with(spec) || id.as_str().ends_with(spec),
            ContainerId::Project(id) => {
                id.as_str().starts_with(spec) || id.as_str().ends_with(spec)
            }
        })
}

fn resolve_folder(db: &Db, spec: &str) -> Result<FolderId> {
    if let Ok(id) = db.resolve_folder(spec) {
        return Ok(id);
    }
    if let Some(id) = db.find_folder_path(spec) {
        return Ok(id);
    }
    if locked_spec_match(db, spec) {
        bail!("That folder is locked. Run `flowlist unlock` first.");
    }
    bail!("folder not found: {spec}")
}

fn resolve_project(db: &Db, spec: &str) -> Result<ProjectId> {
    if let Ok(id) = db.resolve_project(spec) {
        return Ok(id);
    }
    if let Some(id) = db
        .find_project_by_path(spec)
        .or_else(|| db.find_project_by_name(spec))
    {
        return Ok(id);
    }
    if locked_spec_match(db, spec) {
        bail!("That project is locked. Run `flowlist unlock` first.");
    }
    bail!("project not found: {spec}")
}

fn resolve_tag(db: &Db, spec: &str) -> Result<TagId> {
    if let Some(id) = db.find_tag_path(spec) {
        return Ok(id);
    }
    db.resolve_tag(spec).map_err(|error| anyhow!("{error}"))
}

fn resolve_perspective(db: &Db, spec: &str) -> Result<PerspectiveId> {
    if let Some(perspective) = db
        .perspectives
        .values()
        .find(|perspective| perspective.name.eq_ignore_ascii_case(spec))
    {
        return Ok(perspective.id.clone());
    }
    db.resolve_perspective(spec)
        .map_err(|error| anyhow!("{error}"))
}

fn parse_sort(value: &str) -> Result<SortBy> {
    match value.to_lowercase().as_str() {
        "manual" | "none" => Ok(SortBy::Manual),
        "due" => Ok(SortBy::Due),
        "defer" => Ok(SortBy::Defer),
        "planned" => Ok(SortBy::Planned),
        "name" | "title" => Ok(SortBy::Name),
        "priority" => Ok(SortBy::Priority),
        "flagged" | "flag" => Ok(SortBy::Flagged),
        "estimate" => Ok(SortBy::Estimate),
        "created" => Ok(SortBy::Created),
        "completed" | "completed-at" => Ok(SortBy::CompletedAt),
        "due_flagged" | "due-flagged" | "due+flagged" => Ok(SortBy::DueFlagged),
        "tag" | "tags" => Ok(SortBy::Tag),
        "added" | "added-date" => Ok(SortBy::AddedDate),
        "changed" | "changed-date" => Ok(SortBy::ChangedDate),
        "dropped" | "dropped-date" => Ok(SortBy::DroppedDate),
        "review" | "next-review" => Ok(SortBy::NextReview),
        "latest_start" | "latest-start" => Ok(SortBy::LatestStart),
        "urgency" | "urg" => Ok(SortBy::Urgency),
        other => bail!("unknown sort: {other}"),
    }
}

fn parse_project_group(value: &str) -> Result<GroupBy> {
    let group = parse_group(value)?;
    if matches!(
        group,
        GroupBy::None
            | GroupBy::Project
            | GroupBy::Folder
            | GroupBy::DueDate
            | GroupBy::DeferDate
            | GroupBy::PlannedDate
            | GroupBy::NextReview
            | GroupBy::AddedDate
            | GroupBy::ChangedDate
    ) {
        Ok(group)
    } else {
        bail!("--project-group does not support {value}")
    }
}

fn parse_project_sort(value: &str) -> Result<SortBy> {
    let sort = parse_sort(value)?;
    if matches!(
        sort,
        SortBy::Manual
            | SortBy::Name
            | SortBy::Due
            | SortBy::Defer
            | SortBy::Planned
            | SortBy::NextReview
            | SortBy::Created
            | SortBy::AddedDate
            | SortBy::ChangedDate
            | SortBy::DroppedDate
    ) {
        Ok(sort)
    } else {
        bail!("--project-sort does not support {value}")
    }
}

fn parse_group(value: &str) -> Result<GroupBy> {
    match value.to_lowercase().as_str() {
        "none" | "manual" => Ok(GroupBy::None),
        "project" => Ok(GroupBy::Project),
        "folder" => Ok(GroupBy::Folder),
        "tag" | "context" => Ok(GroupBy::Tag),
        "tags_combined" | "tags-combined" | "tags" => Ok(GroupBy::TagsCombined),
        "completed" | "completed-date" => Ok(GroupBy::CompletedDate),
        "dropped" | "dropped-date" => Ok(GroupBy::DroppedDate),
        "added" | "added-date" => Ok(GroupBy::AddedDate),
        "changed" | "changed-date" => Ok(GroupBy::ChangedDate),
        "review" | "next-review" => Ok(GroupBy::NextReview),
        "due" | "due-date" => Ok(GroupBy::DueDate),
        "defer" | "defer-date" => Ok(GroupBy::DeferDate),
        "planned" | "planned-date" => Ok(GroupBy::PlannedDate),
        "flagged" | "flag" => Ok(GroupBy::Flagged),
        "estimate" => Ok(GroupBy::Estimate),
        other => bail!("unknown group: {other}"),
    }
}

fn parse_due_window(value: &str, at: chrono::DateTime<Utc>) -> Result<DueWindow> {
    let today = flowlist_core::time::local_date(at);
    if let Some(window) = query::perspective::window_from_keyword(value, today) {
        return Ok(window);
    }
    Ok(DueWindow::On(parse_stamp(value, at)?.local_date()))
}

fn parse_project_icon(value: &str) -> Result<IconSpec> {
    IconSpec::parse(value).map_err(|message| anyhow!(message))
}

fn parse_priority(value: &str) -> Result<Priority> {
    Priority::from_slug(&value.trim().to_lowercase())
        .or_else(|| {
            Priority::ALL
                .into_iter()
                .find(|priority| priority.label().eq_ignore_ascii_case(value.trim()))
        })
        .ok_or_else(|| anyhow!("priority must be low, medium or high"))
}

fn parse_completion(value: &str) -> Result<bool> {
    match value.to_lowercase().as_str() {
        "auto" | "last" | "last-action" => Ok(true),
        "manual" | "off" => Ok(false),
        _ => bail!("completion must be auto or manual"),
    }
}

fn parse_project_kind(value: &str) -> Result<ProjectKind> {
    ProjectKind::from_slug(value.trim())
        .ok_or_else(|| anyhow!("project kind must be parallel, sequential or single_actions"))
}

fn parse_project_status(value: &str) -> Result<ProjectStatus> {
    match value.to_lowercase().as_str() {
        "active" | "open" => Ok(ProjectStatus::Active),
        "on-hold" | "on_hold" | "hold" => Ok(ProjectStatus::OnHold),
        "done" | "complete" | "completed" => Ok(ProjectStatus::Done),
        "dropped" | "drop" => Ok(ProjectStatus::Dropped),
        other => bail!("unknown project status: {other}"),
    }
}

fn parse_tag_status(value: &str) -> Result<TagStatus> {
    match value.to_lowercase().as_str() {
        "available" | "active" => Ok(TagStatus::Available),
        "blocked" => Ok(TagStatus::Blocked),
        "on-hold" | "on_hold" | "hold" => Ok(TagStatus::OnHold),
        "dropped" | "drop" => Ok(TagStatus::Dropped),
        other => bail!("unknown tag status: {other}"),
    }
}

fn optional_stamp(
    value: &Option<String>,
    reference: chrono::DateTime<Utc>,
) -> Result<Option<Option<Stamp>>> {
    match value {
        None => Ok(None),
        Some(value) if value.eq_ignore_ascii_case("none") => Ok(Some(None)),
        Some(value) => Ok(Some(Some(parse_stamp(value, reference)?))),
    }
}

fn optional_stamp_value(
    value: &Option<String>,
    reference: chrono::DateTime<Utc>,
) -> Result<Option<Stamp>> {
    match value {
        None => Ok(None),
        Some(value) => Ok(Some(parse_stamp(value, reference)?)),
    }
}

fn split_parent_path(path: &str, explicit_parent: Option<&str>) -> (Option<String>, String) {
    if let Some(parent) = explicit_parent {
        return (Some(parent.to_string()), path.trim().to_string());
    }
    match path.rsplit_once('/') {
        Some((parent, name)) => (Some(parent.to_string()), name.trim().to_string()),
        None => (None, path.trim().to_string()),
    }
}

fn ensure_folder(store: &mut Store, path: &str) -> Result<FolderId> {
    ensure_folder_with_fullscreen(store, path, false)
}

fn ensure_folder_with_fullscreen(
    store: &mut Store,
    path: &str,
    fullscreen_reminder: bool,
) -> Result<FolderId> {
    let parts: Vec<&str> = path
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let last = parts.len().saturating_sub(1);
    let mut parent: Option<FolderId> = None;
    for (index, part) in parts.iter().enumerate() {
        let siblings = store.db().container_children(parent.clone()).to_vec();
        let existing = siblings.into_iter().find_map(|container| match container {
            ContainerId::Folder(id) => store
                .db()
                .folders
                .get(&id)
                .filter(|folder| folder.name.eq_ignore_ascii_case(part))
                .map(|_| id),
            ContainerId::Project(_) => None,
        });
        parent = Some(match existing {
            Some(id) => id,
            None => {
                let outcome = store.execute(CoreCommand::CreateFolder {
                    name: part.to_string(),
                    parent: parent.clone(),
                    position: ContainerPosition::End,
                    fullscreen_reminder: fullscreen_reminder && index == last,
                })?;
                let created = outcome
                    .created
                    .first()
                    .cloned()
                    .ok_or_else(|| anyhow!("folder was not created"))?;
                store.db().resolve_folder(&created)?
            }
        });
    }
    parent.ok_or_else(|| anyhow!("empty folder path"))
}

fn ensure_tag_chain(store: &mut Store, path: &str) -> Result<TagId> {
    let mut parent: Option<TagId> = None;
    for part in path
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let siblings: Vec<TagId> = match &parent {
            Some(id) => store.db().tag_children(id).to_vec(),
            None => store.db().tag_roots().to_vec(),
        };
        let existing = siblings.into_iter().find(|id| {
            store
                .db()
                .tags
                .get(id)
                .is_some_and(|tag| tag.name.eq_ignore_ascii_case(part))
        });
        parent = Some(match existing {
            Some(id) => id,
            None => {
                let outcome = store.execute(CoreCommand::CreateTag {
                    name: part.to_string(),
                    parent: parent.clone(),
                    status: TagStatus::Available,
                    location: None,
                    position: Position::End,
                })?;
                let created = outcome.created.first().cloned().unwrap_or_default();
                store.db().resolve_tag(&created)?
            }
        });
    }
    parent.ok_or_else(|| anyhow!("empty tag path"))
}

fn _settings_patch_example() -> SettingsPatch {
    SettingsPatch::default()
}

fn _repeat_example() -> Option<RepeatRule> {
    None
}

/// ANSI styling that respects `--json` and non-terminal output.
pub struct Paint {
    enabled: bool,
}

impl Paint {
    pub fn new(json: bool, color: ColorChoice) -> Self {
        use std::io::IsTerminal as _;
        let no_color = std::env::var_os("NO_COLOR").is_some();
        let enabled = !json
            && match color {
                ColorChoice::Always => true,
                ColorChoice::Never => false,
                ColorChoice::Auto => std::io::stdout().is_terminal() && !no_color,
            };
        Self { enabled }
    }

    fn wrap(&self, text: &str, code: &str) -> String {
        if self.enabled {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    pub fn bold(&self, text: &str) -> String {
        self.wrap(text, "1")
    }

    pub fn dim(&self, text: &str) -> String {
        self.wrap(text, "2")
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn red(&self, text: &str) -> String {
        self.wrap(text, "31")
    }

    pub fn yellow(&self, text: &str) -> String {
        self.wrap(text, "33")
    }

    pub fn blue(&self, text: &str) -> String {
        self.wrap(text, "34")
    }

    pub fn reverse(&self, text: &str) -> String {
        self.wrap(text, "7")
    }

    pub fn green(&self, text: &str) -> String {
        self.wrap(text, "32")
    }

    pub fn cyan(&self, text: &str) -> String {
        self.wrap(text, "36")
    }
}

#[cfg(test)]
mod tests {
    use super::is_broken_pipe_message;

    #[test]
    fn a_closed_stdout_is_recognised_as_a_clean_pipe() {
        assert!(is_broken_pipe_message(
            "failed printing to stdout: The pipe is being closed. (os error 232)"
        ));
        assert!(is_broken_pipe_message(
            "failed printing to stdout: Broken pipe (os error 32)"
        ));
        assert!(!is_broken_pipe_message(
            "failed printing to stdout: No space left on device (os error 28)"
        ));
        assert!(!is_broken_pipe_message("something else touched a pipe"));
    }
}
