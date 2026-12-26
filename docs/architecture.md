# Flowlist architecture

Flowlist is split into a headless domain crate and one binary that exposes the
domain through three front ends.

```
flowlist-core                       flowlist
┌─────────────────────────┐         ┌─────────────────────────────┐
│ model    ids/time       │         │ GPUI app (gui feature)      │
│ db       command        │◄────────│ CLI (clap)                  │
│ store    persistence    │         │ MCP server (JSON-RPC stdio) │
│ query    search         │         │ shared JSON renderer        │
│ import   export         │         └─────────────────────────────┘
└─────────────────────────┘
```

`flowlist-core` has no GPUI dependency. The `gui` Cargo feature is on by
default; `--no-default-features` builds a headless CLI and MCP server.

## Domain model

All entities use ULIDs (`crates/flowlist-core/src/ids.rs`). ULIDs sort by
creation time and are exposed in a compact eight-character suffix by the CLI,
GUI and MCP output. Every id lookup accepts a full id, an unambiguous prefix or
the short suffix.

Entities:

| Entity | Notes |
| --- | --- |
| `Task` | title, notes, annotations, project, parent, tags, dates, estimate, priority, flag, full-screen reminder, repeat rule, explicit dependencies, UDAs, active start time, explicit child order |
| `ChecklistItem` | per-task step: id, title, completed; never a task |
| `Project` | name, folder, notes, tags, dates, status, review interval, task order |
| `Folder` | nested container for projects |
| `Tag` | nested context with availability status and optional location |
| `Perspective` | saved filter tree, grouping and sort |
| `Board` | name, filter tree, ordered columns with WIP limits, optional Done column, per-board card placements with rank/entered-at/previous placement, swimlane and card-field metadata |
| `Settings` | review/completed windows, location, radius, urgency weights, UDA definitions |

Kanban boards are first-class entities in `model/board.rs`. A board's filter
selects matching tasks; open matches without an explicit placement appear in the
first column virtually. Moving a card writes a `CardPlacement` (column, rank,
`entered_at`, remembered previous placement for Done, an optional per-board
card colour token/hex, and `manual` for cards explicitly added outside the
filter so they stay on the board until removed). Filter-matched placements stay
dormant when the task leaves the filter; manual placements stay visible. The single Done column
completes tasks on entry and reopens them on exit through the normal
`CompleteTasks` semantics, so repeats still spawn. `query/board.rs` renders
columns in rank order and computes WIP counts/over-limit markers. Placements for
tasks inside locked containers move into the encrypted vault payload when the
library is locked. On the Mac, `gui/board.rs` renders the board surface over
the same query/command layer: sidebar rows, horizontal column canvas, drag
targets, keyboard moves, swimlanes and the board/column/card sheets.
`gui/motion.rs` wraps moving cards, task rows and project headings in a
`SpringOffset` element that preserves their old painted position on local
layout changes (subtracting ancestor scroll offsets) and integrates a damped
spring with `request_animation_frame`, so moves glide rather than jump;
symmetric `filter::format_filter` renders saved filter trees back into
readable expressions for the board editor. The
sidebar and inspector panels are GPUI views over `Db`; every mutation still
goes through `Store::execute`. `gui/menu.rs` installs the macOS menu bar and
connects each menu item and key equivalent to the same view actions.

The database (`db.rs`) stores maps plus explicit ordering arrays
(`Project::task_order`, `Task::child_order`, `Folder::child_order`, `Db::root`).
Reparenting is therefore an array splice rather than an implicit sort key.

Dates use `Stamp { at: DateTime<Utc>, has_time: bool }`. Everything is stored in
UTC and bucketed in local time, so `due:today` means the user's local day.
Date-only stamps render without a time.

`Task::sequential` turns a task's children into an ordered list: only the first
incomplete child is available.

## Command engine

Every mutation is a serializable `Command` variant in
`crates/flowlist-core/src/command.rs`:

```rust
Command::CreateTask(NewTask)
Command::UpdateTask { id, patch }
Command::CompleteTasks { ids, completed }
Command::AddChecklistItem { task, title, position }
Command::MoveChecklistItem { task, item, to }
Command::SetProjectStatus { id, status }
Command::Import { db, mode }
// ...
```

`Store::execute` wraps a command in a full-state snapshot:

1. acquire the cross-process lock;
2. reload the latest data if another process wrote it;
3. apply the command;
4. validate the resulting database;
5. write the new undo snapshot to `history.d/` and update the small `history.json` manifest;
6. write `data.json` atomically.

Undo and redo restore snapshots; `HISTORY_LIMIT` keeps 80 states (40 undo plus
redo capacity). Because history is persisted, undo works across GUI and CLI
sessions and survives a restart.

Repeat rules are applied inside `CompleteTasks`. The next occurrence is computed
from due/defer dates and the repeat mode/schedule, then a new task is inserted
after the completed one. Its checklist is copied with every item unchecked, its
repeat counter advanced, and the last number in its title incremented. Every
occurrence carries the first task's id in `repeat_series`, so `DeleteTaskSeries`
can find the whole chain and trash it in one snapshot; a task without a
recorded series is treated as its own series.

Checklist commands are deliberately separate from task commands: they edit
`Task::checklist` in place, participate in undo, and never create rows in
perspectives.

## Persistence and concurrency

`persist/mod.rs`, `persist/atomic.rs` and `persist/lock.rs` implement:

- `data.json` as `{schema_version, revision, updated_at, db}`;
- `sync/state.json` and `sync/ops.jsonl` hold an optional replica id, Lamport
  versions, store cursors, pushed/pruned markers and the append-only local
  operation log for multi-replica sync; a shared sync store directory
  (`store.json` + ordered `ops.jsonl`) exchanges changes between libraries,
  and remote ops apply through the store transaction path with deterministic
  order repair. Archive changes ride as whole archive snapshots and vaulted
  libraries sync their clear view while preserving local locked payloads; the
  optional HTTPS server wraps a store with bearer-token auth and auto-generated
  private CA + leaf certificates (or custom cert/key) under `tls/`. Replicas
  acknowledge processed cursors in the store metadata so store compaction can
  replace all old ops with one baseline snapshot once every known replica has
  caught up; `sync/client.json` holds GUI/device-local target, token, CA and
  fingerprint settings (0600); named device tokens live in the store's
  `http-tokens.json`, and `sync serve` can run under a macOS launchd login
  agent;
- `ledger.json` as the append-only task lifecycle ledger (`created`, `completed`,
  `reopened`, `trashed`, `restored`, `deleted`) used by `history`, `burndown`
  and `flow`; it is written in the same transaction as `data.json`, and
  undo/redo append corrective events. Old events can be compacted into daily
  `rollups` plus carried task-replay and board-flow state while recent raw
  events stay exact;
- `archive.json` as the separate compacted archive database: archived projects
  with their task trees plus completed task entries, folder paths and tag
  snapshots. Compaction/restore/delete commands go through the store so history
  snapshots stay consistent; exports bundle the archive optionally, while live
  saves keep it out of `data.json`;
- atomic write → fsync → rename, with the previous file kept as `data.json.bak`;
- `data.lock` via `fs2` for cross-process serialization;
- schema migration on open (`persist/migrate.rs`);
- revision polling so long-running processes reload after external writes;
- `doctor` validation and repair for dangling ids/order entries.

The GUI polls `Store::reload_if_changed` once per second. The CLI refreshes at the
start of a command. The MCP server does the same, so all three stay coherent
without a daemon.

## Query engine

`query/` evaluates built-in perspectives and saved filters:

- `query::view(db, BuiltinPerspective, at)` returns grouped rows.
- `query::custom(db, perspective, at)` applies a `FilterNode` tree.
- `query/availability.rs` combines task, project and tag status plus defer
  dates to classify rows as available, deferred, blocked or completed.
- `query/forecast.rs` buckets due tasks into overdue, today, tomorrow, later.
- `query/sort.rs` supports manual order, due, defer, name, flag, estimate,
  created and completed.
- `query/regroup` powers ad-hoc grouping in the GUI (`--group` in the CLI).
- `query/report.rs` evaluates read-only summary reports (project/folder/tag open,
  overdue, due-today, completed-in-window and average urgency counts) and
  replays the task lifecycle ledger into history/burndown buckets. Saved
  `ReportDef` definitions live in `Db::reports` and are shared by CLI, GUI and
  MCP; `Command::SaveReport` / `DeleteReport` are ordinary undoable commands.

Filters are hand-written serde types so the JSON shape stays stable across
versions and can be authored from the CLI or MCP.

### Locked vault

`vault.rs` defines the encrypted vault: a random 256-bit key encrypts a JSON
payload of locked folders, projects, tasks and exclusive tags with
XChaCha20-Poly1305. The key is wrapped by an Argon2id passphrase derivation and
an optional one-time recovery key; both wraps live in the `vault` object of
`data.json` and of each history entry. The GUI's optional quick-unlock copy
lives in the platform credential store and is read only after the platform
biometric confirmation (`presence.rs`: Touch ID/Apple Watch or Windows Hello);
the macOS and Windows GUI locks the vault when the screen locks or sleeps. The clear `Db` contains only opaque
container placeholders in `Db::locked` plus their positions in `root` and folder
child order. While unlocked, the store merges the decrypted payload in memory
and re-seals every save; history snapshots always store ciphertext and only
labels without locked titles. Locking an existing item resets history and
scrubs local automatic backups/journal copies containing plaintext. See
`crates/flowlist-core/src/lock.rs`.

## Import and export

`taskpaper.rs` implements a TaskPaper-compatible outline with fields for dates,
estimates, flags, tags and repeat rules. `export.rs` reads and writes the full
JSON library. Both are exposed through the CLI and MCP server.

Merge imports reconcile tags by path rather than id, so importing a library
that was exported elsewhere does not duplicate `Work/Website` under a new id.
Folder and project paths are matched the same way.

Search (`search.rs`) scores title, notes, tag paths and checklist item titles,
then returns typed hits for tasks, projects, folders, tags and perspectives.

## GUI

The GUI lives in `crates/flowlist/src/gui/`:

| File | Responsibility |
| --- | --- |
| `mod.rs` | app state, layout, keyboard routing, capture, commands, session |
| `sidebar.rs` | perspectives and project/folder/tag trees |
| `content.rs` | task list, project dashboards, forecast, review, nearby |
| `inspector.rs` | task/project editing and checklist management |
| `modals.rs` | new project/folder/tag/perspective, rename, import, settings, help |
| `drag.rs` | task drag payload and drop targets |
| `text.rs` | small cursor/selection-aware text buffer |
| `theme.rs` | light/dark palettes |
| `widgets.rs` | native GPUI controls (buttons, fields, chips, checkboxes, progress) |

There is one root focus handle. `FocusArea` decides whether keystrokes go to the
content list, capture field, search field, inspector field, checklist input,
tag input or a modal. Text editing is handled directly from `on_key_down`, which
keeps the same behaviour for hardware keyboards without relying on OS IME.

The window uses GPUI's transparent titlebar and blurred background appearance.
The native traffic lights sit over the header by default (Settings → Appearance
can hide them), and the header shows only the app name; session state,
including the window-buttons choice, is written to `session.json` and restored
on launch.

## Binary front ends

`crates/flowlist/src/main.rs` dispatches to:

- `gui::run` when the `gui` feature is enabled and no subcommand is given;
- `cli::run` for clap commands;
- `mcp::run` for the stdio JSON-RPC server.

All three call the same `Store` and `Command` APIs. `render.rs` defines the JSON
shape used by `--json` and MCP `structuredContent`, so scripts and agents see
identical field names.

## Filters, urgency and hooks

`query/filter.rs` parses Taskwarrior-style `--filter` expressions into the same
`FilterNode` tree saved perspectives use. `query/perspective.rs` evaluates the
virtual tags, annotation/UDA/urgency conditions and text modifiers, and
`urgency.rs` computes the configurable urgency score shared by `next`, `ready`,
sorting, filters and JSON. `command.rs` owns annotations, active markers,
dependencies and UDA validation. `hooks.rs` runs executable
`<library>/hooks/on-add*`/`on-modify*` scripts inside `Store::mutate_inner`
before validation and persistence (and `on-launch` on open, best-effort
`on-exit` on drop), so hook changes join the same undo snapshot and failed
hooks abort the mutation.

## Tests

- Unit tests cover time math, repeat rules, parsing, TaskPaper round-trips,
  migrations and query behaviour.
- `crates/flowlist-core/tests/core_flow.rs` exercises create/edit/complete,
  undo/redo, persistence across stores, merge import, repeat spawning and
  checklist CRUD/reordering.
- `cargo test --workspace` runs the full suite.
