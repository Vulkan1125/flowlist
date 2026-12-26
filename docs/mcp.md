# Flowlist MCP server

`flowlist mcp` is a hand-rolled Model Context Protocol server over stdio. It
uses the same store, validation and undo history as the GUI and CLI.

```sh
flowlist mcp
```

- stdout carries one JSON-RPC line per message; diagnostics go to stderr.
- Modern lifecycle `2026-07-28` is supported (`server/discover`, `_meta`,
  `resultType: "complete"`).
- Legacy clients that send `initialize` and `tools/list` also work.
- Tool results include both human-readable `content` and `structuredContent`.

## Client configuration

Use an absolute path to the binary so the client does not depend on your shell
`PATH`.

```json
{
  "mcpServers": {
    "flowlist": {
      "command": "/Users/you/bin/flowlist",
      "args": ["mcp"],
      "env": {
        "FLOWLIST_HOME": "/Users/you/Library/Application Support/Flowlist"
      }
    }
  }
}
```

If `FLOWLIST_HOME` is omitted, the server uses the platform default library. The
GUI, CLI and MCP server can run at the same time; writes are serialized with a
file lock and readers reload when the revision changes.

## Tools

### Tasks

Attachment fields are local file paths or http(s) links on the task;
`convert_task_to_project` turns a
task and its top-level subtasks into a project in one undoable step, moving the
task's attachments to the project and turning leftover checklist items into
tasks. `create_project` and `update_project` accept the same `attachments` and
`clear_attachments` fields.

| Tool | Purpose |
| --- | --- |
| `capture` | add a task using quick-entry text or explicit fields |
| `add_task` | alias of `capture` |
| `get_task` | fetch one task by id or unique prefix |
| `update_task` | change fields; omit to keep, send `null`/`"none"` to clear; `step_mode` switches parallel, sequential or one-off steps |
| `complete_task` | complete or reopen; repeating tasks spawn the next occurrence |
| `delete_task` | delete a task and its subtasks; `series: true` takes the whole repeating chain |
| `move_task` | move to the inbox, a project or another task |
| `convert_task_to_project` | turn a task and its top-level subtasks into a project |
| `set_task_tags` | add or remove tag paths |
| `list_tasks` | list by built-in view or filter |

`capture`, `add_task` and `update_task` accept `alerts`, a compact string such
as `due:-15m, defer, planned:+1h`. They also accept `removed_notifications`
(default types to remove) and `custom_notifications` (absolute date/time
strings). `update_project` accepts the same three fields; date-only custom
notifications use `default_custom_notification_time` (09:00 when unset), and
date-only `due`/`defer` values use the library's default times. Project fields
such as `project` and `project_path` accept a project name, a `Folder/Project`
path, or a full or unique short project id; `null` or `"inbox"` moves a task to
the inbox. Passing both `project` and `parent` in one `update_task` is rejected;
send `null`/`"none"` to clear either, and `custom_notifications: null` clears the
list. Invalid `step_mode` values fail before any other field changes.

`capture` and `add_task` parse quick-entry syntax in `title` (`#tag`,
`::Folder/Project`, `due:`, `defer:`, `planned:`, `est:`, `repeat:`, `!`,
`@1`/`@2`/`@3`, `fsr`, and `// notes`) before explicit fields override it.

`capture`, `add_task`, `update_task`, `create_project`, `update_project` and
`create_folder` accept `fullscreen_reminder` to opt into full-screen reminders.
`update_task` additionally accepts `step_mode` (`parallel`, `sequential` or
`one_off`); one-off converts child tasks into checklist steps. `create_project`
accepts a `Folder/Project` name when `folder` is omitted (passing both is
rejected) and `archived` to create directly in Archive. `update_project` applies
both `kind` and `sequential` when both are supplied.

`list_tasks` accepts `view` (`all`, `inbox`, `today`, `projects`, `forecast`,
`flagged`, `tags`, `completed`, `archive`, `changed`, `attachments`, `nearby`,
`fullscreen`, `review`, `trash` or `custom`), plus `perspective`, `project`,
`folder`, `tags` (an array; all must match), `search`, `available`, `flagged`,
`inbox`, `completed`, `priority`, `due`, `planned`, `active`, `ready`, `sort`
(including `uda.<name>`), `group`, `show_completed` and `limit`. Unknown view
names return an error instead of falling back to all tasks. Passing `perspective`
implies `view=custom` when `view` is omitted. Built-in views combine with the
shorthand filters, sorting and grouping; built-in `inbox` still means
unscheduled roots. Pass `filter` with a JSON `FilterNode` tree to use the full
saved-view filter language instead of the shorthand fields. `view=review`
returns the review queue as projects and honours `project`, `folder`, `search`
and `limit`. A built-in view without `limit` returns every matching task,
grouped the way the GUI shows it.

### Trash

| Tool | Purpose |
| --- | --- |
| `list_trash` | list tasks currently in Trash |
| `restore_tasks` | restore tasks and their subtrees |
| `purge_tasks` | permanently delete tasks from Trash |
| `empty_trash` | permanently delete every trashed task |

### Compacted archive

| Tool | Purpose |
| --- | --- |
| `list_archive` / `search_archive` | list compacted projects and tasks; pass `query` to filter |
| `compact_archive` | move old archived projects and/or completed tasks into `archive.json` using `projects_days` and/or `tasks_days` |
| `restore_archive` | return compacted projects or tasks to the active library |
| `delete_archive` | permanently remove compacted items |

Compaction, restore and delete are undoable commands. JSON exports and the
`export_library` tool include the compacted archive so a replace import keeps
it.

Completing a repeating task increments the last number in its title and
spawns the next occurrence with the same series id. Passing `series: true` to
`delete_task` moves every occurrence in that chain to Trash in one undoable
step. Repeat rules accept `hourly`, `every 30 minutes`, `every month on the
third Thursday` and `every 2 months on the last weekend day`; a sub-day rule
needs a timed due or defer anchor, and a date-only task is rejected with a
message naming that date, such as **Add a time to the due date first**.

`delete_task` is a soft delete. Trash follows the library's
`trash_retention_days` setting; restoring or purging is recorded in undo history
just like the GUI buttons and `flowlist trash`.

### Multi-replica sync

Pass either `store` or `url`. `token`, `ca_cert` and `fingerprint` are only
valid with `url`; combining them with `store` is rejected.

| Tool | Purpose |
| --- | --- |
| `sync_init` | enable opt-in sync on this library and record a baseline snapshot |
| `sync_status` | local replica status, optional `store` directory or `url`/`token`/`ca_cert` status |
| `sync_push` / `sync_pull` | exchange operations with a file `store` or HTTPS `url` (bearer `token`, `ca_cert`) |
| `sync_compact` | prune local operations already delivered to every known store |
| `sync_compact_store` | replace a store's old operations with a baseline snapshot once all replicas catch up (`store` or `url`/`token`/`ca_cert`/`fingerprint`) |

Sync covers clear library data, settings and the compacted archive; vaulted
libraries keep locked items device-local. HTTPS requires CA validation (system
roots or `ca_cert`) and refuses plain HTTP.

### Checklist items

| Tool | Purpose |
| --- | --- |
| `list_checklist` | list steps with ids and completion state |
| `add_checklist_item` | append a step, or insert at `position` |
| `update_checklist_item` | rename and/or complete a step |
| `delete_checklist_item` | remove a step |
| `move_checklist_item` | move a step to a zero-based index |

Checklist items are not tasks. They never appear in `list_tasks` or
perspectives, and a repeating task copies its checklist with every step
unchecked.

### Projects, tags, folders

| Tool | Purpose |
| --- | --- |
| `list_projects` | projects in library order; `include_closed` adds Done, Dropped and archived |
| `create_project` | create a project, optionally under a folder path |
| `update_project` | rename, move, date, review interval, notes or `archived` |
| `set_project_status` | `active`, `on-hold`, `done`, `dropped` |
| `archive_projects` | archive or unarchive several projects in one undo step |
| `archive_folder` | archive or unarchive every project inside a folder |
| `delete_project` | delete a project and move its tasks to Trash |
| `list_tags` | tags with usage counts |
| `create_tag` | create a nested tag path |
| `update_tag` | rename, reparent (`parent: null` moves to the root), change status or set/clear a location |
| `delete_tag` | delete a tag and remove it from tasks |
| `list_folders` | folders with project counts |
| `create_folder` | create a nested folder path |
| `rename_folder` | rename a folder |
| `move_folder` | move or reorder a folder under another folder or the root (`parent: null` moves to the root) |
| `delete_folder` | delete a folder, its nested folders and their projects |

### Perspectives and settings

| Tool | Purpose |
| --- | --- |
| `list_perspectives` | saved views with filter, grouping, sort and presentation |
| `create_perspective` | create a saved view from a JSON filter tree |
| `update_perspective` | rename, filter, regroup, sort, pin or change its icon |
| `delete_perspective` | delete a saved view |
| `list_reports` | saved report definitions (summary, list, history, burndown or flow) |
| `run_report` | run a saved report by name or id; returns summary rows, history/burndown points, flow aging/cycle/cumulative data or grouped list tasks (`limit` truncates rows) |
| `ledger_info` | raw event/rollup counts, compaction boundary, raw range and carried task/board state |
| `compact_ledger` | fold events older than `before` or the last `days` (default 90) into daily rollups; `dry_run` previews without writing |
| `get_settings` | read library-wide settings |
| `update_settings` | change review, default times, home tag/location, Nearby map provider/radius, urgency weights, trash, Forecast, notification, archive and column-alignment defaults; unknown keys error |

### Kanban boards

| Tool | Purpose |
| --- | --- |
| `list_boards` | boards with column/card counts; `include_archived` adds archived boards |
| `show_board` | ordered columns, WIP state and cards with per-board placements, including optional card `color` and `manual` |
| `create_board` | create a board with a filter, columns (names or `{name, kind, wip_limit, wip_policy, color, description}` objects), optional Done column, swimlane metadata and card fields |
| `update_board` | rename, description, filter, swimlanes, card fields, archive state, position or icon |
| `delete_board` | delete a board and its placements |
| `add_board_column` / `update_board_column` | add (with `done`, WIP limit/policy, color, position) or edit columns |
| `move_board_column` / `remove_board_column` | reorder columns; removing a non-empty column requires `move_to` |
| `move_card` | move a task to a column/position; Done completes and moving out reopens; `force` overrides Block WIP |
| `add_tasks_to_board` / `add_cards_to_board` | add existing tasks to a column as explicit manual cards that stay until removed (`ids` or `tasks`) |
| `remove_card` | clear a task's explicit placement on a board |
| `set_card_color` | set or clear a card's per-board colour (`red`…`gray`, `#RRGGBB`, or `none`) |

Locked folders and projects stay hidden from every MCP tool, even when a CLI
terminal session is unlocked. Full JSON exports preserve the encrypted vault;
importing a locked library is only supported in replace mode.

### Review, library and history

| Tool | Purpose |
| --- | --- |
| `review_list` | projects due for review |
| `complete_review` | mark reviewed and schedule the next review |
| `search` | tasks, projects, folders, tags and perspectives |
| `stats` | library counters |
| `undo` | undo the most recent change(s) |
| `redo` | redo undone change(s) |
| `export_library` | export JSON or TaskPaper |
| `import_library` | replace or merge a library |
| `library_info` | paths, revision, undo state, counters, built-ins |

## Examples

Add a task and read it back:

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{
  "name":"capture",
  "arguments":{"title":"Draft launch email","project":"Work/Launch","tags":["Work/Website"],"due":"tomorrow","estimate":"45m","flagged":true}
}}
```

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
  "name":"list_tasks",
  "arguments":{"view":"forecast","limit":20}
}}
```

Add and complete a checklist step:

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{
  "name":"add_checklist_item",
  "arguments":{"id":"01M...","title":"Proofread the copy"}
}}
```

```json
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{
  "name":"update_checklist_item",
  "arguments":{"id":"01M...","item":"7F3P2K9Q","completed":true}
}}
```

Ids may be full ULIDs, unambiguous prefixes or the short eight-character suffix
shown in human output.

## Resources

`resources/list` advertises `flowlist://library/summary`, a read-only JSON
summary of counts, review queue and library location. `resources/read` returns
it as text.

## Error handling

Tool failures return a JSON-RPC error or an `isError: true` result with a
message. Ambiguous ids, empty titles, unknown projects and invalid dates fail
before anything is written. Successful mutations are added to the same undo
history visible in the GUI (`⌘Z`) and CLI (`flowlist undo`).
