# Using the CLI

The `flowlist` command is the same app without the window. It reads and writes
the same library as the GUI, the phone and the MCP server, and shares the same
undo history. It is a thin, scriptable front end over the shared command
engine: every mutation is undoable and every command accepts `--json`.

This page is the complete command reference. Run `flowlist <command> --help`
for the exact flags of your build.

## Install the command

A macOS app bundle does not put its binary on `PATH` by itself.

1. Open **Settings → About → Command line**.
2. Choose **Install command-line tool**.
3. Confirm with:

```sh
flowlist --version
```

Flowlist links the executable into the first writable folder already on
`PATH` (it prefers `~/.local/bin`). If it had to use a folder outside `PATH`,
the same card offers a `~/.zshrc` line to copy.

From a terminal:

```sh
"/Applications/Flowlist.app/Contents/MacOS/flowlist" install-cli
```

After moving the app, run the installer again. To remove only the command:

```sh
flowlist uninstall-cli
```

## Global conventions

```sh
flowlist [GLOBAL OPTIONS] <COMMAND> [OPTIONS]
```

| Option | Meaning |
| --- | --- |
| `--data-dir <DIR>` | Library directory. Defaults to the platform data directory. |
| `FLOWLIST_HOME` | Environment alternative to `--data-dir`. |
| `--json` | Machine-readable output where the command supports it. |
| `-q, --quiet` | Suppress success output; errors still reach stderr. |
| `--color <auto\|always\|never>` | Colour control; `NO_COLOR` is honoured by `auto`. |
| `-h, --help` | Print help for the command or subcommand. |
| `-V, --version` | Print the version. |

Task ids may be full ULIDs, any unambiguous prefix, or the short
eight-character suffix shown in list output.

## Quick-entry syntax

`flowlist add` and the GUI capture bar share one parser.

```sh
flowlist add 'Draft launch email #Work/Website ::Work/Launch due:tomorrow est:45m ! // ask Sam'
```

| Token | Meaning |
| --- | --- |
| `#Tag`, `#Parent/Child` | Attach a tag; missing tags are created. |
| `::Project`, `::Folder/Project` | File into a project; missing containers are created (an existing full or short project id is accepted too). |
| `due:`, `defer:` | Natural-language dates (`due:(next friday 5pm)`) or compact offsets (`due:3d`). Dates float by default; append an IANA zone inside the expression (`due:(2026-12-20 09:00 America/New_York)`) to fix the exact moment. |
| `planned:` | Planning date; never changes availability. Floats by default; append an IANA zone to fix it. |
| `fsr:` | Full-screen reminder time (`fsr:1h30m`, `fsr:2d`); bare `fsr` follows due. |
| `est:` / `estimate:` | Duration (`15m`, `1h30m`). |
| `repeat:` | Repeat rule (`every 2 weeks`, `every week after completion`, `hourly`, `every 30 minutes`, `every month on the third Thursday`, `every 2 months on the last weekend day`). |
| `@1`, `@2`, `@3` | Priority: high, medium, low. |
| `!` | Flag. |
| `//` | The rest of the line is a note. |

Wrap date and project phrases containing spaces in parentheses, for example
`due:(next monday 9am)` and `::(Work/Website Redesign)`.

## Tasks

### `add`

```sh
flowlist add [OPTIONS] [TEXT]...
```

| Option | Meaning |
| --- | --- |
| `-p, --project <PROJECT>` | File into a project or folder/project path. |
| `-t, --tag <TAGS>` | Attach a tag. Repeat the flag for several. |
| `--due <DUE>` | Due date or phrase. |
| `--defer <DEFER>` | Defer date. |
| `--planned <PLANNED>` | Planned date. Never changes availability. |
| `--estimate <ESTIMATE>` | `30m`, `1h30m`, and similar. |
| `--repeat <REPEAT>` | Repeat rule, or `none`. |
| `--note <NOTE>` | Notes. |
| `--flag` | Flag the task. |
| `--priority <PRIORITY>` | `low`, `medium`, `high`. |
| `--parent <PARENT>` | Make this a subtask. |
| `--fullscreen` | Opt into full-screen reminders. |
| `--attach <ATTACHMENTS>` | File path or `http(s)` link. Repeatable. |
| `--alerts <ALERTS>` | Relative alerts such as `due:-15m, defer`. |
| `--remove-notification <KIND>` | Remove a default: `defer`, `planned`, `latest_start`, `due`. |
| `--custom-notification <WHEN>` | Absolute custom notification date/time. |
| `--depends <IDS>` | Depend on these comma-separated task ids. |
| `--uda <KEY=VALUE>` | Set a user-defined attribute. Repeatable. |
| `--completed` / `--log` | Record an already-completed task. Repeatable. |
| `--stdin` | Read one task from a pipe. |

Alerts use `due` / `defer` / `planned` with signed offsets, for example
`--alerts 'due:-15m, defer, planned:+1h'`. Alerts are extra to the default
notifications; `--remove-notification due` removes a default. Absolute custom
notifications accept a date or date/time.

`--stdin` reads the task from a pipe; multi-line text is refused with a pointer
to `paste`, so a piped outline never becomes one oddly shaped task.

### `paste`

```sh
flowlist paste [--file PATH] [--project PATH] [--tag TAG]... [--parent ID] [--dry-run]
```

Reads an indented outline and creates it as a parent/child tree in one undo
step, using the same rules as the GUI's `⌘⇧V`: spaces and tabs indent, a deeper
line is a child, a leading bullet or number is decoration, and a blank line
starts a new root. A tab after the title is treated as another column and
ignored.

```sh
cat outline.txt | flowlist paste --project Website
flowlist paste --file outline.txt --dry-run
```

`--project` files every root (children inherit it), `--tag` applies to the
roots, and `--parent` nests the roots under an existing task. `--dry-run`
prints the tree with two spaces per level and writes nothing.

### `log`

```sh
flowlist log [--limit N] [--json]
```

The stored change history, newest first: the revision each change produced, its
local time and its label. `→` marks the entry the library is currently at;
entries above it were undone and carry `(redo)`. The footer repeats what `undo`
and `redo` would do. `--limit` defaults to 20 and `--limit 0` shows everything.

`--json` carries the same order, with `revision`, `at`, `label`, `current` and
`redo` on each entry, plus the library `revision`, `cursor`, `undo` and `redo`.

### `agenda`

```sh
flowlist agenda [--hide-overdue] [--available] [--limit N] [--format ...]
```

Answers "what should I do now" in three groups: **Overdue**, **Due today**, then
**Planned today**, each with a count and a total footer. A task both due and
planned today is listed once, under Due today. `--hide-overdue` drops the first
group, `--available` keeps only tasks available now, and `--limit` caps rows
across the groups in that order.

It composes the same filters as `list`, so `--format table`, `--format tsv`,
`--format csv`, `--format json`, `--tidy` and `--columns` behave exactly as
they do there. With `--hide-overdue`, a task that is overdue but also planned
today still appears under **Planned today** instead of disappearing.

### `calendar`

```sh
flowlist calendar [MONTH] [--months N] [--weeks] [--project PATH]
```

A multi-month terminal calendar for due and planned work. It starts at this
month and shows four, reduced to what fits the terminal; `MONTH` (`2027-01`)
moves the start, and an explicit `--months` wraps onto further rows instead of
dropping months (up to 24).

Each day is a two-digit number plus one marker, so the information survives a
pipe:

| Marker | Meaning |
| --- | --- |
| `@` | today |
| `!` | overdue |
| `~` | due within `due_soon_days` |
| `*` | due later |
| `.` | planned |

One marker per day, in that order of precedence. On a terminal the marker also
carries colour — today reversed, overdue red, due soon yellow, due bold,
planned blue and weekend numbers dim — while `--color never` keeps the glyphs.
Days from the neighbouring months are left blank, so the grid only shows the
month named above it. `--weeks` adds ISO week numbers following the week-start
setting. `--json` lists every day with `overdue`, `due` and `planned` counts
plus the marker.

### `list`

```sh
flowlist list [OPTIONS]
```

Choose a view or filter:

| Flag | Meaning |
| --- | --- |
| `--inbox` | Inbox tasks. |
| `--today` | Due today, deferred to today, and overdue. |
| `--flagged` | Flagged tasks. |
| `--forecast` | Forecast buckets. |
| `--review` | Projects due for review. |
| `--completed` | Completed tasks. |
| `--trash` | Tasks currently in Trash. |
| `--changed` | Tasks edited within the Changed window. |
| `--attachments` | Open tasks that have attachments (files or links). |
| `--fullscreen` | Tasks with an effective full-screen reminder. |
| `--archive` | Tasks in archived projects. |
| `--available` | Only available tasks. |
| `--active` | Tasks started with `start` and not completed. |
| `--ready` | Available tasks, active first, then urgency. |
| `--filter <EXPR>` | Taskwarrior-style filter expression. |
| `--priority high\|medium\|low` | Only tasks with that priority. |
| `-t, --tag <PATH>` | Tasks with a tag. |
| `-p, --project <PATH>` | Tasks in a project. |
| `--folder <PATH>` | Tasks in a folder tree. |
| `-P, --perspective <NAME\|ID>` | A saved perspective. |
| `-s, --search <TEXT>` | Text filter. |
| `--due <WINDOW>` | `today`, `overdue`, `next7`, or a date. |
| `--planned <WINDOW>` | `today`, `overdue`, `next7`, or a date. |
| `--sort <ORDER>` | `manual`, `due`, `defer`, `planned`, `latest_start`, `name`, `priority`, `flagged`, `estimate`, `created`, `completed`, `due_flagged`, `tag`, `added`, `changed`, `dropped`, `review`, `urgency`, `uda.<name>`. |
| `--group <GROUP>` | `none`, `project`, `folder`, `tag`, `tags_combined`, `due`, `defer`, `planned`, `completed`, `dropped`, `added`, `changed`, `review`, `flagged`, `estimate`. |
| `--limit <N>` | Maximum rows. |
| `--include-completed` | Include completed tasks. |
| `--format text\|table\|tsv\|csv\|json` | Output shape; the default is the text list. |
| `--tidy` | Alias for `--format table`. |
| `--columns <LIST>` | Table/tsv columns: `id`, `task`, `project`, `tags`, `due`, `defer`, `planned`, `est`, `priority`, `flag`, `urgency`, `uda:<name>`, or the presets `default`, `minimal`, `all`; `--columns help` lists them. |
| `--ids-only` | One short task id per line, nothing else. |
| `--count` | The number of matching tasks, and nothing else. |

Built-in view flags combine with the other filters and with `--sort`/`--group`
(for example `list --inbox --flagged` or `list --today --project Work`).
`--review` honours `--project`, `--folder`, `--search`, `--limit`, `--count` and
`--ids-only`, and its JSON output is the matching projects array. `next` and
`ready` accept `--include-completed` to include completed tasks in the report.

The table is a boxed grid, one row per task, with group headings merged across
the width. It uses `COLUMNS`, or the terminal's own width, and 100 when neither
is available. Column widths come from the content in the current listing, so a
view with no dates does not reserve a date column, and the table stays packed
instead of stretching to the window. Long cells end in `…`; at narrow widths a
wide Tags column is squeezed first, then the task column, and only then are
columns dropped. The default text list prints each group as a bold
`Name · count` heading with a blank line between groups, so it still reads as a
heading without colour. `--format tsv` prints a headed, tab-separated table for
`column -t`, with group rows marked `## Name · count`; `--json` is unchanged.

Filters combine:

```sh
flowlist list --today -t writing --priority high --sort due
flowlist list --filter 'project:Home +TODAY -WAITING'
flowlist list --filter 'priority.above:medium or +TAGGED'
flowlist list --filter 'title.contains:launch and not +BLOCKED'
```

Filter expressions support implicit/`and`/`or`/`xor`/`not`, parentheses,
`/regex/` and `/regex/i`, field modifiers (`before`/`after`/`by`/`is`/`isnt`/
`contains`/`word`/`startswith`/`endswith`/`none`/`any`), urgency ranges and
UDA fields. `+TAG`/`-TAG` accept tags and uppercase virtual tags: `TODAY`,
`TOMORROW`, `YESTERDAY`, `OVERDUE`, `DUE`, `WEEK`, `MONTH`, `QUARTER`, `YEAR`,
`ACTIVE`, `ANNOTATED`, `TAGGED`, `READY`, `BLOCKED`, `BLOCKING`, `WAITING`,
`PENDING`, `COMPLETED`, `DELETED`, `RECURRING`, `FLAGGED`, `PRIORITY`,
`PROJECT`, `LATEST`, `PARENT`, `CHILD`, `HAS_DEPENDS`, `FULLSCREEN`.
Quote filter values containing spaces (`title.contains:'launch copy'`).

### Filter expressions

`--filter` accepts a Taskwarrior-style expression and combines it with the
listing. It is also accepted by `done`, `remove`, `edit`, `start`, `stop`,
`annotate`, `denotate`, `append`, `prepend`, `next` and `ready`.

```sh
flowlist list --filter 'project:Home +TODAY -WAITING'
flowlist list --filter 'priority.above:medium or +TAGGED'
flowlist list --filter 'title.contains:launch and not +BLOCKED'
flowlist list --filter 'due.before:tomorrow and (estimate.above:30m or urgency.above:10)'
flowlist list --filter 'latest_start:today'
flowlist list --filter 'latest_start.between:2026-12-20..2026-12-26'

flowlist done --filter 'project:Work and title.contains:brief'
flowlist edit --filter 'tag:writing' --priority high --tag urgent --remove-tag writing
```

- Terms combine with implicit `and`; `and`, `or`, `xor`, `not`, `!` and
  parentheses are supported.
- Bare words search the task text; `/pattern/` and `/pattern/i` are regular
  expressions; quote values containing spaces (`title.contains:'launch copy'`).
- `+TAG` / `-TAG` match tags (or virtual tags, uppercase below). A virtual tag
  cannot be attached to a task.
- Fields: `project`, `tag`/`tags`, `priority`, `status`, `title`/`description`,
  `notes`, `annotation`, `due`, `defer`/`wait`, `planned`, `created`/`entry`,
  `modified`/`changed`, `completed`, `dropped`, `estimate`, `flag`/`flagged`,
  `repeat`/`recurring`, `fullscreen`, `started`/`active`, `annotated`,
  `urgency`, `depends`, `blocked`, `blocking`, `ready`, and any defined UDA by
  name or `uda.<name>`.
- Modifiers: `.before`/`.under`/`.below`/`<`, `.after`/`.over`/`.above`/`>`,
  `.by`/`.lte`/`<=`, `.gte`, `.lt`, `.gt`, `.is`/`.equals` (exact for text),
  `.isnt`, `.contains`/`.has`, `.hasnt`, `.startswith`/`.left`,
  `.endswith`/`.right`, `.word`, `.noword`, `.regex`, `.none`, `.any`.
  Bare `field:value` is exact for most fields and substring for text fields.
- `status` accepts `pending`/`open`, `completed`/`done`, `deleted`/`trashed`,
  `available`, `blocked`, `deferred`/`waiting`, `active`/`started` and `any`.
- Virtual tags mirror Taskwarrior: `TODAY`, `TOMORROW`, `YESTERDAY`,
  `OVERDUE`, `DUE` (next seven days), `WEEK`, `MONTH`, `QUARTER`, `YEAR`,
  `ACTIVE`, `ANNOTATED`, `TAGGED`, `READY`, `BLOCKED` (waiting on a
  dependency), `BLOCKING`, `WAITING`, `PENDING`, `COMPLETED`, `DELETED`,
  `RECURRING`, `FLAGGED`, `PRIORITY`, `PROJECT`, `LATEST`, `PARENT`, `CHILD`,
  `HAS_DEPENDS`, `FULLSCREEN`.
- `one-off`/`one_off` and `follow-theme`-style names are not special here;
  unknown identifiers are usage errors. `--filter` with `--due`/`--tag` etc.
  intersects the two conditions; `--search` still applies after the filter.
- With `--filter`, completed rows appear only with `--include-completed` (or a
  completed view such as `--completed`); bulk commands skip trashed, archived
  and — unless `--include-completed` / `--undo` applies — completed tasks.

### `summary`

```sh
flowlist summary [--by project|folder|tag] [--filter EXPR] [--days N] [--format text|table|csv|json]
```

Counts open tasks by project (default), folder or tag with **OPEN**,
**OVERDUE**, **TODAY**, **DONE** (completed within the last
`show_completed_days` days, or `--days N`) and **AVG URG** columns. Tags include
inherited paths and parents plus an `(untagged)` row; `--filter` narrows the
tasks, `--json` returns `{"by", "days", "rows"}` and `--format csv` writes the
same columns. `list --format csv` emits the requested columns as RFC 4180 CSV.

### `history` and `burndown`

```sh
flowlist history [--by day|week|month|year] [--periods N] [--format text|table|csv|json] [--ascii]
flowlist burndown [--by day|week|month|year] [--periods N] [--format text|table|csv|json] [--ascii]
```

`ledger.json` records task lifecycles (`created`, `started`, `stopped`,
`completed`, `reopened`, `trashed`, `restored`, `deleted`) and board column
moves (`board_moved`) in the same
transaction as `data.json` (undo/redo add corrective events; older libraries
bootstrap from task timestamps). Defaults: 14 days, 8 weeks, 6 months or 3
years. With the default `text` format both reports draw real terminal charts
sized to `COLUMNS` with a rounded y-axis, period labels and a legend:

- `history` — grouped **Created / Completed** bars per period plus an open-task
  sparkline and totals; `--format table` gives the full numeric table.
- `burndown` — stacked **Pending / Started / Done** bars per period, current
  counts, peak, net fix rate and estimated completion when progress is
  converging; `--format table` gives the numeric table.
- `--ascii` switches to ASCII bars and glyphs, and piped output omits colour
  unless `--color always` is passed.

`--json` returns `points` with `start`, `end`, and the event counts plus
`open`; `--format csv` writes the same.

### `report`

```sh
flowlist report add <NAME> [--kind summary|list|history|burndown|flow]
                    [--by project|folder|tag|day|week|month|year]
                    [--periods N] [--board BOARD]
                    [--filter EXPR] [--group GROUP] [--sort SORT]
                    [--columns LIST] [--show-completed] [--description TEXT]
flowlist report edit <REPORT> [same fields] [--hide-completed]
flowlist report list
flowlist report remove <REPORT>
flowlist report run <REPORT> [--format text|table|tsv|csv|json] [--limit N] [--ascii]
```

Saved reports are read-only definitions stored with the library in `data.json`
(so they travel with JSON export/import and backups), just like saved
perspectives. The default kind is `summary` grouped by project. `--by` chooses
the grouping for a summary (`project`, `folder`, `tag`) or the bucket period
for history/burndown/flow (`day`, `week`, `month`, `year`); `--periods`
defaults by period (14 days, 8 weeks, 6 months, 3 years). A `flow` report
defaults to the first board or takes `--board <id-or-name>` and shows WIP
aging (`aging`), cycle time (`cycle`: count, average/median/p90 hours and
completed items) and cumulative flow (`cumulative` points with per-column
counts) in text, table, CSV and JSON formats. `--group`, `--sort`, `--columns`
and `--show-completed` configure list reports; `--filter` accepts the same
filter expression as `list` and applies to summary and list reports. `edit` keeps fields it does not receive and
changes kind while preserving compatible settings. Names are unique ignoring
case and reports resolve by name, short id or id prefix. `add`/`edit`/`list`/
`remove --json` emit the definition(s); `run --format json` emits the same
stable shapes as `summary`/`history`/`burndown`, and for list reports adds
`kind`, `name` and `columns` to `groups`/`count`. Running a saved report is
also available in the GUI **REPORTS** section and over MCP with
`list_reports` and `run_report`.

### `ledger`

```sh
flowlist ledger [show] [--json]
flowlist ledger compact [--days N | --before DATE] [--dry-run] [--json]
```

`ledger show` reports the ledger schema, raw event count and range, daily
rollups, compaction boundary and carried task/board state. `ledger compact`
folds events before the cutoff into daily rollups: `--days N` keeps the last N
days including today (default 90), `--before DATE` takes a local date or date
phrase, and `--dry-run` previews without writing. Rollups preserve daily
history totals, end-of-day burndown counts and cumulative-flow counts plus
carried replay state, so `history`, `burndown` and `flow` stay exact across the
boundary; newer events continue from the carried state. Future cutoffs are
rejected.

### `context`

```sh
flowlist context [list] [--json]
flowlist context show
flowlist context add <NAME> <FILTER>
flowlist context edit <NAME> <FILTER>
flowlist context remove <NAME>
flowlist context use <NAME>
flowlist context clear
```

Contexts are named filter expressions stored in the library's local
`cli.json`. Activate one with `context use` and `list`, `next`, `ready`,
`agenda`, `summary`, saved summary/list reports and `--filter` bulk commands
intersect with it; an explicit `--filter` combines rather than replaces.
`context clear` (or `context off`) clears the active context, and names are
case-insensitive.

### `alias`

```sh
flowlist alias [list] [--json]
flowlist alias add <NAME> <COMMAND> [--json]
flowlist alias remove <NAME> [--json]
```

Aliases are command-prefix templates stored in `cli.json`, expanded before
the command parser sees the arguments. Global flags stay in place and extra
arguments are appended. Built-in command names cannot be shadowed. Use them
for shortcuts such as `flowlist alias add sprint 'report run "Sprint flow"'`.

### `sync`

```sh
flowlist sync init
flowlist sync status [--store DIR | --url URL [--token TOKEN] [--ca-cert PEM] [--fingerprint HEX]]
flowlist sync push (--store DIR | --url URL [--token TOKEN] [--ca-cert PEM] [--fingerprint HEX])
flowlist sync pull (--store DIR | --url URL [--token TOKEN] [--ca-cert PEM] [--fingerprint HEX])
flowlist sync run  (--store DIR | --url URL [--token TOKEN] [--ca-cert PEM] [--fingerprint HEX])
flowlist sync compact
flowlist sync compact-store (--store DIR | --url URL [--token TOKEN] [--ca-cert PEM] [--fingerprint HEX])
flowlist sync rotate-token --store DIR
flowlist sync token list --store DIR
flowlist sync token add --store DIR --name NAME
flowlist sync token revoke --store DIR TOKEN
flowlist sync rotate-cert --store DIR
flowlist sync serve --store DIR [--port 7788] [--bind 127.0.0.1]
                  [--cert PEM --key PEM] [--hostname NAME]...
                  [--install-agent | --uninstall-agent | --status]
```

Opt a library into multi-replica sync with `sync init`; this creates a replica
id and baseline snapshot in `<library>/sync/`. `--token`, `--ca-cert` and `--fingerprint` are HTTPS options and are rejected
together with `--store`. Use a shared `--store`
directory or an HTTPS server as the mailbox: `push` sends local changes, `pull`
applies remote changes and `run` pulls then pushes. The store assigns one
global order and merged edits converge with last-writer-wins per
entity/collection plus deterministic order repair; repeated pushes/pulls are
safe. A fresh empty replica seeds from the baseline snapshot; a baseline will
not overwrite a library that already has clear data (it reports a conflict).
Vaulted libraries sync only their clear library, keeping locked items
device-local, and `sync compact` prunes local operations already delivered to
every known store. Replicas acknowledge their cursors to the store, so once all
known replicas catch up `sync compact-store` replaces old store operations with
one baseline snapshot. `sync rotate-token --store DIR` rotates a running
server's bearer token, and `--fingerprint HEX` pins the CA certificate's
SHA-256 (with `--ca-cert`).

`sync serve` runs an authenticated HTTPS server over a store. It prints the
URL, CA certificate path, fingerprint and primary bearer token; clients pass
`--url https://… --token … --ca-cert <store>/tls/ca.pem` (or set
`FLOWLIST_SYNC_TOKEN`). Plain HTTP URLs are refused; custom `--cert`/`--key`
servers work with normal system CA roots. Add SANs with `--hostname NAME`,
regenerate generated certs with `sync rotate-cert`, manage named device tokens
with `sync token list|add|revoke` (revocation applies to a running server
immediately), and use `sync serve --install-agent|--uninstall-agent|--status`
for a macOS login-time server agent.

### `next`, `ready` and `timesheet`

```sh
flowlist next [--filter EXPR] [--limit N] [--format ...] [--columns ...]
flowlist ready [--filter EXPR] [--limit N] [--format ...]
flowlist timesheet [--weeks N] [--json]
```

`next` is a short actionable shortlist, not the whole backlog: it keeps only
tasks available now (excluding deferred, waiting, blocked, sequential-blocked
and closed/on-hold work), orders them by computed urgency, and shows up to 10
rows scaled to terminal height (minimum 5). When more tasks match, the human
report ends with `Showing N of M available tasks · use --limit 0 to see all`;
`--limit N` overrides the page and `--limit 0` shows every match. JSON adds a
top-level `total` count for `next`. `ready` keeps the full available-now list
(started/active tasks first, then urgency; default limit 25). Both accept
`--filter`, the table/report flags and `--json`. `timesheet` shows the current
week by default, or `--weeks N`: completed tasks by completion time and open
tasks by their `start` time, with week boundaries following `week_starts_on`.

### `show`

```sh
flowlist show <ID> [--all] [--no-notes]
flowlist info <ID>        # alias
```

Prints everything about one task in one calm labelled sheet:

- status and availability, including the blocker, dependency or defer reason
- project path and heading, parent task, tags
- priority and flag, urgency score, estimate
- due, defer and planned dates with exact values
- repeat rule, notification overrides and started time
- dependencies and timestamped annotations, UDA values
- notes, checklist progress, subtasks and attachments
- created, modified, completed and trashed timestamps

```text
Task · 8K2M4Q7D
Draft the launch email

Status       Open · Available
Project      Work / Website › Launch
Tags         #work  #writing
Priority     High
Estimate     45m
Due          Sunday (2026-12-20)
Planned      Friday (2026-12-18)

Notes
  Ask Sam for the final copy.

Checklist (1/2)
  [x] Outline
  [ ] Schedule send

Subtasks (1)
  ○ Review the draft  4P7N2W9C

Attachments (1)
  https://example.com/brief

Created      2026-12-15 10:20
Modified     2026-12-16 18:02
```

| Option | Meaning |
| --- | --- |
| `--all` | Include empty optional lines as `—`. |
| `--no-notes` | Leave out the notes body in the text view. |

Optional lines are left out when empty; `--all` includes them as `—` and
`--no-notes` drops the notes body. `show` and its `info` alias accept a full
ULID, an unambiguous prefix or the short eight-character suffix. Completed and
trashed tasks stay inspectable, and locked items stay hidden until
`flowlist unlock`.

With `--json`, `show` returns the full task object plus `heading`,
`heading_title`, `parent_title`, `availability_key`, `blocked_by` (the tag,
sequence task, parent task or project blocking it) and `subtasks` (each with
`id`, `short_id`, `title`, `completed`, `trashed` and availability).

### Scripting the list

```sh
flowlist list --today --ids-only | xargs flowlist done
flowlist list --due overdue --count
flowlist list --format tsv --columns id,task,due | column -t -s $'\t'
```

`--ids-only` and `--count` print no colour, headings or blank lines; with
`--json` they yield an array of ids and `{"count": n}`. `-q` silences the
success line of a mutation (`Added`, `Updated`, `Completed`, …) and leaves
errors on stderr; it cannot be combined with `--json`. In the list, `--quiet`
does not hide the requested rows.

`--color always` forces colour even into a pipe, `never` strips it, and `auto`
(the default) colours only a terminal and only when `NO_COLOR` is unset.

### `done`, `remove`, `edit`

```sh
flowlist done <ID>... [--undo] [--filter EXPR] [--include-completed]
flowlist remove <ID>... [--series] [--filter EXPR]   # to Trash
flowlist edit <ID>... [--filter EXPR] [--title ...] [--notes ...] [--due ...] \
  [--defer ...] [--estimate ...] [--flag|--unflag] [--repeat ...] [--project ...] \
  [--parent ...] [--sequential] [--step-mode parallel|sequential|one_off] \
  [--fullscreen|--no-fullscreen] [--priority ...] [--alerts ...] \
  [--tag TAG]... [--remove-tag TAG]... [--depends IDS] [--remove-depends IDS] \
  [--uda KEY=VALUE]... [--remove-uda NAME]... \
  [--remove-notification TYPE]... [--restore-notification TYPE]... \
  [--custom-notification DATE]... [--clear-custom-notifications] \
  [--attach <PATH>]... [--clear-attachments]
```

Without `--filter`, `done`, `remove` and `edit` accept several ids. With
`--filter`, all matching open tasks change in one undo step (for `done`,
`--undo` matches completed tasks; `--include-completed` includes them for
`edit`). Notification and attachment options still apply to one task at a time.
`edit --tag` creates missing tags, `--remove-tag`/`--untag` removes by path or
name, and `--depends`/`--remove-depends` add or remove dependencies
(comma-separated ids; `--depends none` clears them).

`--step-mode one_off` converts child tasks into checklist steps in the same
undo step; `parallel` and `sequential` switch back. `add` and both project
commands accept `--fullscreen` to opt into full-screen reminders.

Use `none` to clear dates, estimates, repeat rules, projects or parents.
`--alerts none` clears extra relative alerts. Notification types are `defer`,
`planned`, `latest_start` and `due`. Custom notifications accept a date or
date/time; date-only values use the custom-notification default time. The same
notification flags work on `edit` and `project edit`.
Completing a repeating task increments the last number in its title, so
`Week 3 review` spawns `Week 4 review`; `--series` on `remove` moves every
occurrence of that chain to Trash instead of only the named one. Hourly and
minute rules need a time on the due or defer date: a date-only task is rejected
with a message naming that date, such as **Add a time to the due date first**,
instead of being given a guessed clock time.

### Annotations, titles, duplicate and active work

```sh
flowlist annotate <ID> <TEXT>...              # or --filter EXPR <TEXT>...
flowlist denotate <ID> [TEXT] [--all]         # or --filter EXPR [TEXT] [--all]
flowlist duplicate <ID>
flowlist append <ID> <TEXT>...                # or --filter EXPR <TEXT>...
flowlist prepend <ID> <TEXT>...               # or --filter EXPR <TEXT>...
flowlist start <ID>... [--filter EXPR]
flowlist stop <ID>... [--filter EXPR]
```

Annotations are timestamped notes appended to a task (`show` and JSON expose
them as `annotations`; text search and `annotation.contains:` include them).
`denotate` removes the exact match first, else the first substring match; `--all`
clears every annotation. `duplicate` (alias `dup`) clones title, notes, dates,
tags, project, checklist, attachments, dependencies, UDAs and annotations with
fresh ids, resetting completion, Trash and active state. `append`/`prepend`
join words to the title with a space; quote text starting with `-` or put `--`
before it. `start` marks tasks active and stamps `started_at`; `stop` clears it.

### Dependencies, urgency and UDAs

```sh
flowlist add 'Send brief' --depends <ID>,<ID>
flowlist edit <ID> --depends <ID> --remove-depends <ID>
flowlist settings set urgency.due=12 urgency.priority_high=6 urgency.blocked=-5
flowlist uda define size --type string --values S,M,L --default M
flowlist uda define points --type numeric --label StoryPoints
flowlist uda list
flowlist uda remove size [--purge]
flowlist add 'Small task' --uda size=S --uda points=3
flowlist edit <ID> --uda points=5 --remove-uda points
```

A task is blocked while any task in `depends` is open (not completed or
trashed); `show --json` exposes `depends`, `blocking`, `blocked_by` (now
including `kind: "dependency"`) and `urgency`. Cycles, self-dependencies,
unknown ids and trashed dependencies are rejected in one undoable step.

`next`/`ready`, `--sort urgency` and reports use Taskwarrior's urgency
polynomial: priority (6 / 3.9 / 1.8), flagged (2), active (4), due (12),
planned (5 when the planned date has arrived), blocking (8), blocked (-5),
waiting (-3), age (2 × days/365 capped), direct task tags (1 × 0.8/0.9/1 by
count), project (1), annotations (1 × count factor) and a direct `next` tag
(15). The due term follows Taskwarrior's 21-day ramp: 0.2 at 14 days before
due, rising linearly to 1.0 at 7 days overdue and capped there, so the
maximum due contribution is 12 (not unbounded). Inherited project/parent
tags still drive filters but do not raise urgency. Equal scores sort by
earlier due date, priority, flag, older creation time and id. Weights are
tunable under `urgency.*` (`due`, `planned`, `priority_high`,
`priority_medium`, `priority_low`, `flagged`, `blocking`, `blocked`,
`waiting`, `active`, `age`, `age_max_days`, `tags`, `project`,
`annotations`, `next`); `show` prints the non-zero terms and `show --json`
includes the full `urgency_breakdown` object.

UDAs support `string`, `numeric`, `uuid`, `date` and `duration` (stored as
minutes). String UDAs may restrict values (`--values A,B,C`), and `--default`
fills new tasks. Values are validated on write, shown by `show`/`--json` under
`udas`, filterable by name or `uda.<name>` (`size:L`, `points.above:2`,
`effort.by:1h`, `target.before:tomorrow`), sortable with `--sort uda.points`,
and shown with `--columns task,uda:size`. Removing a definition leaves values
as orphans unless `--purge` clears them.

### Trash

Deleting a task moves it and its subtasks to Trash, where it stays until it is
restored, purged, or removed by the retention policy in Settings.

```sh
flowlist list --trash
flowlist trash --restore <ID>...
flowlist trash --delete <ID>...   # delete forever
flowlist trash --empty            # empty the whole bin
```

`trash_retention_days` in the library settings controls automatic emptying; `0`
keeps trashed tasks forever. Both restoring and purging are undoable until the
library is compacted. With `--json`, restore/delete/empty return `ok`, the
`restored`/`deleted` id arrays, `emptied` and `messages`.

### Archive

Old archived projects and completed tasks can be moved out of the active
library into the compacted archive database (`archive.json`) and restored later.
The GUI's Clean up actions and automatic cleanup rules use the same commands.

```sh
flowlist archive                                  # list compacted projects and tasks
flowlist archive --search report                  # filter by title, notes, path or tag
flowlist archive --projects-days 30 --tasks-days 30  # compact eligible items now
flowlist archive --restore <ID>...                # move back into the active library
flowlist archive --delete <ID>...                 # remove permanently (still undoable)
```

Compacted items keep their project tasks, folder path, tag snapshots and
project-path metadata. Undo reverses a compact, restore or delete. JSON exports
and `flowlist export --backup` bundle the archive so replacing an import
restores it too; `flowlist doctor` continues to report active library counts.

### `mv`

```sh
flowlist mv <ID>... --project <PATH>
flowlist mv <ID>... --parent <TASK>
flowlist mv <ID>... --inbox
flowlist mv <ID>... --before <TASK> | --after <TASK> | --start
```

### `convert`

```sh
flowlist convert <TASK> [--folder <PATH>]
```

Turns a task and its top-level subtasks into a project as one undoable step.
The new project keeps the task's notes, tags, due/defer dates, attachments and
sequential setting; leftover checklist items become tasks so nothing is lost.
The command prints the created project.

### `undo` / `redo`

```sh
flowlist undo [--steps N]
flowlist redo [--steps N]
```

Both default to one step. The history is shared by every surface.

## Checklists

Checklist items are lightweight steps inside one task. They never appear as
tasks, have no project/dates/tags, and are copied to the next occurrence when a
repeating task is completed.

```sh
flowlist checklist list <TASK> [--hide-done]
flowlist checklist add <TASK> <TITLE>... [--before <INDEX>]
flowlist checklist set <TASK> <ITEM> [--title <TEXT>] [--done|--undone]
flowlist checklist move <TASK> <ITEM> --to <INDEX>
flowlist checklist remove <TASK> <ITEM>
```

Aliases: `check`, `ls`, `edit`, `mv`, `rm`.

`<TASK>` and `<ITEM>` accept a full ULID, an unambiguous prefix or the short
eight-character suffix. Human-readable `list` output shows progress as `☑ n/m`.

## Projects and folders

```sh
flowlist project add <NAME> [--folder <PATH>] [--note ...] [--due ...] \
  [--planned ...] [--defer ...] [--review-days N] [--sequential] \
  [--fullscreen] [--icon <ICON>]
flowlist project list [--closed]  # open, or done/dropped/archived
flowlist project edit <ID> [--name ...] [--note ...] [--folder <PATH>|none] \
  [--planned ...] \
  [--due ...] [--defer ...] [--review-days N] [--next-review DATE] \
  [--sequential] [--fullscreen|--no-fullscreen] [--icon <ICON>] \
  [--alerts ...] [--remove-notification TYPE]... \
  [--restore-notification TYPE]... [--custom-notification DATE]... \
  [--clear-custom-notifications]
flowlist project status <ID> active|on-hold|done|dropped
flowlist project move <ID> [--folder <PATH>|none] [--before <ID>|--after <ID>|--start]
flowlist project archive <ID>... [--undo]
flowlist project delete <ID>      # tasks move to Trash; undo restores both
flowlist project review <ID> [--on DATE]

flowlist folder add <PATH> [--fullscreen]
flowlist folder list
flowlist folder rename <ID> <NAME>
flowlist folder archive <ID> [--undo]  # every project inside the folder
flowlist folder remove <ID>      # nested folders and projects go too; tasks move to Trash
```

`project add` accepts either a `Folder/Project` name or `--folder`, not both,
and creates missing folders. `project move` reorders a project among its siblings or files it into another
folder. With no `--folder`, it stays where it is; `none` moves it to the library
root; `--before`, `--after` and `--start` choose the position, and the last wins
in a fresh folder.

`--review-days` moves the next review to the last reviewed date plus the new
interval; `--next-review` sets an explicit date and wins. `--completion auto`
marks the project done with its last open task; `manual` keeps it active.
`project status` accepts `active`, `on-hold`, `done` and `dropped`; done and
dropped projects archive automatically when Settings → Workflow → Archive is
on, otherwise they stay in the library with a tick or ×.

Project icons: `project`, `folder`, `star`, `briefcase`, `home`, `heart`,
`book`, `code`, `rocket`, `coffee`, and more, or one emoji such as `🏃`. Like
task attachments, project attachments store a local file path or an http(s)
link; files are never copied into the library.

## Tags

Tags are contexts and can be nested.

```sh
flowlist tag add <PATH> [--parent <PATH>] [--status available|blocked|on-hold] \
  [--lat L] [--lon L]
flowlist tags
flowlist tag set <ID> [--name ...] [--parent <PATH>|none] \
  [--status available|blocked|on-hold] [--lat L] [--lon L] [--clear-location]
flowlist tag remove <ID>
```

## Perspectives

```sh
flowlist perspective add <NAME> [--filter '<JSON FILTER>'] \
  [--group-by <GROUP>] [--sort <ORDER>] [--show-completed] [--pinned] \
  [--icon <SLUG|EMOJI>] [--description <TEXT>]   # --note still works
flowlist perspective edit <ID> [--name ...] [--filter ...] \
  [--group-by ...] [--sort ...] [--show-completed|--hide-completed] \
  [--pinned|--unpinned] [--icon ...] [--description ...]
flowlist perspective list
flowlist perspective remove <ID>
```

Moves and edits that would put a task's due date after its project/parent due,
or its defer date before the container defer, are rejected. Adjust the task or
the project first; the GUI offers the same change as a confirmation sheet.

The filter is a JSON `FilterNode` tree. A simple flagged filter:

```sh
flowlist perspective add 'Flagged work' \
  --filter '{"type":"condition","condition":{"type":"flagged","value":true}}'
```

## Kanban boards

Boards live in the shared library: a filter selects tasks, columns may have WIP
limits (the default policy is `block`; `warn` allows over-limit moves), and each
task has its own column placement and manual rank on each board. Mark one column
`--done` (or name it Done on creation) so moving a card into it completes the
task and moving it out reopens it.

```sh
flowlist board list [--all]
flowlist board show <BOARD> [--column <COLUMN>] [--json]
flowlist board add <NAME> --filter 'project:Android' \
  --columns 'Backlog,Doing,Done' --done-column Done --swimlane priority \
  [--card-fields project,tags,due,priority] [--icon star]
flowlist board edit <BOARD> [--name ...] [--description ...] [--filter ...] \
  [--swimlane ...] [--card-fields ...] [--icon ...] [--archive|--unarchive]
flowlist board remove <BOARD>

flowlist board column add <BOARD> <NAME> [--wip 3] [--wip-policy block|warn] \
  [--done] [--before COL|--after COL|--start|--end] [--column-color teal] \
  [--description ...]
flowlist board column edit <BOARD> <COLUMN> [--name ...] [--wip N|none] \
  [--wip-policy block|warn] [--column-color TOKEN|none] [--description ...]
flowlist board column move <BOARD> <COLUMN> [--start|--end|--before COL|--after COL]
flowlist board column remove <BOARD> <COLUMN> [--move-to COL]

flowlist board move <BOARD> <TASK> <COLUMN> [--top|--bottom|--before TASK|--after TASK] [--force]
flowlist board add-task <BOARD> <COLUMN> 'Draft release notes ::Android due:friday'
flowlist board add-tasks <BOARD> <COLUMN> <TASK>... [--top|--bottom|--before TASK|--after TASK] [--force]
flowlist board remove-task <BOARD> <TASK>
flowlist board card-color <BOARD> <TASK> <TOKEN|#RRGGBB|none>
```

Matching tasks without an explicit placement appear virtually in the first
column; moving them places them. Built-in filters work the same as elsewhere
(`project:`, `+tag`, `status:pending`, dates, urgency, UDAs). `--force` is the
only way past a Block WIP limit. `--json` returns the board, columns, WIP
counts, card colours and full cards. `add-tasks` adds existing tasks from
anywhere in the library as pinned manual cards that stay on the board until
removed, even if they later leave the board filter. `card-color` sets a red, orange, amber,
green, teal, blue, indigo, purple, pink, gray or `#RRGGBB` card tint; column
edits take `--column-color`. Board moves and column edits are undoable like
every other command. Each column change writes a `board_moved` entry to the
ledger for the Flow report.

## Review

```sh
flowlist review                 # list projects due for review
flowlist review done <ID> [--on YYYY-MM-DD]
```

Reviewing a project advances its next review date by its review interval.

## Hooks

Executable scripts in `<library>/hooks/` extend the shared Store (CLI, GUI and
MCP): `on-launch*`, `on-exit*`, `on-add*`, `on-modify*`. Files run in filename
order, receiving `api:2 command:<event> data:<library> version:<...>` and
Taskwarrior-style JSON on stdin: one task line for `on-add`, old then modified
task lines for `on-modify`, nothing for `on-launch`/`on-exit`. A hook prints an
optional modified task JSON on the first stdout line and optional feedback;
a non-zero exit aborts the command with its feedback or stderr as the error.
Hooks may not change task ids; `on-exit` is best-effort when a store closes.
Do not call Flowlist commands from a hook while a library is open: the store
lock is held.

Put executable `on-add.01`, `on-modify.01`, … scripts in the library's
`hooks/` folder (the same directory as `data.json`; under `FLOWLIST_HOME` when
set).

## Settings

```sh
flowlist settings
flowlist settings set KEY=VALUE...
```

`settings` prints the library-wide settings, or the same object with `--json`.
`settings set` changes one or more values in one undoable step:

```sh
flowlist settings set trash_retention_days=30 forecast_flagged=true \
  default_due_time=17:00 forecast_tag=errand
```

Supported keys are `default_review_days`, `show_completed_days`, `changed_days`,
`week_starts_on`, `due_soon_days`, `default_due_time`, `default_defer_time`,
`current_location`, `current_location_name`, `home_tag`,
`nearby_radius_km`, `nearby_map_provider` (`apple`, `maptiler` or `mapbox`),
`trash_retention_days`,
`forecast_due_counts`, `forecast_tag`, `forecast_flagged`,
`default_defer_notification`, `default_planned_notification`,
`default_latest_start_notification`, `default_due_notification`,
`default_custom_notification_time`, `auto_archive_closed_projects`,
`column_header_align`, `column_value_align` and `urgency.<term>` keys
(`due`, `planned`, `priority_high`, `priority_medium`, `priority_low`,
`flagged`, `blocking`, `blocked`, `waiting`, `active`, `age`, `age_max_days`,
`tags`, `project`, `annotations`, `next`). `settings get --json` also includes `udas`.
Times use `HH:MM`; `none`
clears an optional time, tag, home tag or location. `home_tag` takes a tag path
or id and makes that tag's location the centre Nearby measures from. Alignment keys take `left`, `center`
(or `centre`) or `right`.

## Locked folders and projects

```sh
flowlist unlock                 # prompt for the passphrase (hidden input)
flowlist unlock --for 30m       # keep this terminal unlocked for 30 minutes
flowlist unlock --recovery      # use the one-time recovery key
flowlist lock                   # lock the terminal session now
flowlist lock --reset --yes     # forgotten passphrase: delete locked items
```

Locked items are hidden from `list`, `search`, `stats` and exports, and direct
commands targeting them explain how to unlock. The CLI session token lives in
the platform credential store with a TTL and is separate from the GUI session;
MCP never reads it and stays locked even while the CLI is unlocked. Full JSON
exports keep the encrypted vault; TaskPaper exports omit locked items.

## Search, stats and location

```sh
flowlist search <QUERY> [--limit N]
flowlist stats [--format text|table|json] [--bars|--no-bars] [--ascii]
flowlist where
```

`search` covers tasks (including checklist titles), projects, folders, tags and
perspectives, and takes `--limit` (default 25). `stats` prints
open/available/flagged/due counts plus project, tag and folder totals. `where`
prints the library location.

On a terminal `stats` adds compact bars for the due buckets and for the busiest
projects, scaled to the largest bucket and capped to the width budget. Bars use
block characters when the locale is UTF-8 and `#` otherwise; `--ascii` forces
`#`. A pipe gets the plain numbers, and `--bars` asks for the charts anyway;
`--no-bars` hides them on a terminal. `--format table` draws the same counters
and bars in the boxed grid the list uses. `--json` is unchanged.

## Output and automation

Every command accepts `--json` (before or after the subcommand) and prints one
JSON value. Ids are full ULIDs, and every object also carries the short
eight-character `short_id` shown in human output; both forms work wherever a
command takes an `<ID>`.

- `add` returns the created task.
- `list` returns `{ "groups": [...], "count": N }`, preserving the view's
  sections and task order.
- `show` returns the full task object plus heading, blocker and subtask detail.
- `stats` returns flat counters such as `open_tasks`, `available`,
  `projects_due_review` and `trashed_tasks`.
- Mutations return the affected entity or a small result object and are always
  recorded in the same undo history the GUI uses.

Piping into something that quits early (`flowlist list | head`) ends the command
with `SIGPIPE` (status 141), the usual Unix behaviour, instead of a panic and a
stack trace. The library is saved before any output is written.

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | The command did what was asked. |
| `1` | The library or the machine failed: I/O, a lock timeout, a corrupt or too-new file, an install failure. |
| `2` | The request was wrong: unknown command or flag, empty title, bad date, unknown id, incompatible flags. |

An error is one `error: …` line on stderr; `RUST_BACKTRACE` does not add a
backtrace, and `--quiet` silences only success output. Clap's own argument
errors also exit 2.

A script can therefore read a task, edit it, and undo the change without
touching the data file:

```sh
id=$(flowlist add 'Ship the release' --json | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
flowlist show "$id"
flowlist edit "$id" --due tomorrow --priority high --json
flowlist done "$id" --json
flowlist undo --json
```

## Shell completions

```sh
flowlist completions --install          # detect $SHELL and write it
flowlist completions zsh --install      # or name the shell
```

The script comes from the same clap definition as the parser, so new commands
and flags appear without a second list to maintain. `--install` writes it to the
shell's standard user location and says how to activate it:

| Shell | Written to | Activates |
| --- | --- | --- |
| fish | `~/.config/fish/completions/flowlist.fish` | a new shell (automatic) |
| bash | `~/.local/share/bash-completion/completions/flowlist` | a new shell with bash-completion 2.x |
| zsh | `~/.zfunc/_flowlist` | `fpath=(~/.zfunc $fpath)` in `~/.zshrc`, then restart |
| elvish | `~/.config/elvish/lib/flowlist.elv` | `use flowlist` in `rc.elv`, then restart |
| powershell | — | refused with the `$PROFILE` line to run |

`XDG_CONFIG_HOME` and `XDG_DATA_HOME` are honoured, and `HOME` is respected for
zsh. Re-run `--install` after upgrading Flowlist so the script picks up new
flags; it overwrites the previous generated file.

To print instead of install — packaging, or a system-wide directory — use the
plain form and redirect it yourself:

```sh
flowlist completions fish > /opt/homebrew/share/fish/vendor_completions.d/flowlist.fish
```

## Import, export and repair

```sh
flowlist export [--format taskpaper|json] [-o FILE] [--backup]
flowlist import <FILE> [--format auto|json|taskpaper|eml] [--merge]
flowlist doctor [--fix]
```

- `export` defaults to TaskPaper on stdout.
- `--backup` writes a timestamped copy of `data.json` into `backups/`.
- `import` replaces the library unless `--merge` is passed.
- `import message.eml` adds one task: the subject becomes the title, the
  plain-text body the note (an HTML-only body is reduced to text), and every
  MIME attachment is copied into `attachments/` and attached. `.eml` is
  detected by extension under `--format auto`; `-` reads the message from
  stdin (`flowlist import - --format eml < message.eml`).
- `doctor` reports dangling ids and order arrays; `--fix` repairs them as one
  undoable step and reports the refreshed revision, validation and history
  counts. With nothing to repair it writes nothing. `where --json` includes the
  data, backup, history, session and lock paths with existence flags.

JSON output from `export --format json` is a complete, portable library and can
be re-imported into any Flowlist installation.

## Windows and PowerShell

The CLI is a normal Windows executable and needs no separate installer.

### Install the command

```powershell
flowlist install-cli
```

This copies `flowlist.exe` to `%LOCALAPPDATA%\Flowlist\bin` and adds that
folder to your user PATH. Open a new Windows Terminal afterwards.
`flowlist uninstall-cli` removes the copy and its PATH entry. The Settings →
Updates card does the same.

### Completions

```powershell
flowlist completions powershell --install
```

This writes `%LOCALAPPDATA%\Flowlist\completions\flowlist.ps1` and
dot-sources it from
`Documents\PowerShell\Microsoft.PowerShell_profile.ps1` (or the Windows
PowerShell profile when that is the one in use). Open a new PowerShell.

### Pipes and colour

`flowlist list | Select-Object -First 5` ends cleanly. Windows has no SIGPIPE;
Flowlist treats a closed pipe as a normal stop and exits 0, with no panic or
stack trace. Windows Terminal understands ANSI, and Flowlist switches on
virtual-terminal processing for older consoles; `--color auto|always|never` and
`NO_COLOR` behave as they do on macOS.

```powershell
$id = (flowlist add 'Ship it' --json | ConvertFrom-Json).id
flowlist list --today --ids-only | ForEach-Object { flowlist done $_ }
flowlist list --format table --columns task,due,flag
$env:FLOWLIST_HOME = 'D:\Flowlist'
```

### Not yet on Windows

The login-time mobile server (`serve --install-agent`) and the GUI uninstaller
are still macOS-only. Start the server manually with `flowlist serve`; remove
the app through Settings → Apps; `flowlist uninstall-cli` removes only the
command. The Windows installer will own startup and uninstall.

## `serve`

```sh
flowlist serve [OPTIONS]
```

| Option | Meaning |
| --- | --- |
| `--port <PORT>` | Port. Default `7777`. |
| `--bind <BIND>` | Interface. Default `0.0.0.0`, so phones on the LAN can reach it. |
| `--install-agent` | Install and start the login-time server. |
| `--uninstall-agent` | Stop and remove the login-time server. |
| `--status` | Print whether the server is running and the pairing code. |

The login agent prefers the copy of Flowlist in `/Applications` (or
`~/Applications`) over a build in the repository, and refuses a mounted disk
image or a relocated app. Move Flowlist to Applications before turning Mobile
access on. `--status` says "installed, but its app is missing" when the agent
points at an app that is gone; running `--install-agent` again repairs it.

## `mcp`

```sh
flowlist mcp
```

Starts the Model Context Protocol server on stdin/stdout. See
[Using the MCP server](Using-the-MCP).

## `gui`

```sh
flowlist gui
```

Opens the desktop window with the same library.

## `install-cli` and `uninstall-cli`

```sh
flowlist install-cli
flowlist uninstall-cli
```

Link or unlink the command in a folder on `PATH`.

## `uninstall`

```sh
flowlist uninstall [OPTIONS]
```

| Option | Meaning |
| --- | --- |
| `--keep-data` | Remove the app and command, keep the library. |
| `--purge-data` | Remove the library, backups and history too. |
| `-y, --yes` | Do not ask for confirmation. |
| `--dry-run` | Print what would be removed. |

Without `--yes`, the command asks you to type `uninstall` and refuses to run in
a non-interactive shell.

## Scripting

Every command that returns data accepts `--json`:

```sh
flowlist list --today --json | jq '.groups[].tasks[].title'
flowlist show 8K2M4Q7D --json | jq '{title, due, checklist_total}'
flowlist stats --json
flowlist search "launch" --limit 5 --json
```

A failing command exits non-zero and prints a message on stderr. Unknown
projects, ambiguous ids and invalid dates fail before anything is written.

## Examples

```sh
# Capture into a project with dates and an estimate
flowlist add "Draft the homepage copy" -p "Website relaunch" --due tomorrow --estimate 45m

# Inspect one task in detail, or the same fields as JSON
flowlist show 8K2M4Q7D
flowlist info 8K2M4Q7D --json

# Today, grouped by project
flowlist list --today --group project --sort due

# Complete a task, then undo it
flowlist done 01J8Z3K4
flowlist undo

# Move a task under another task
flowlist mv 01J8Z3K4 --parent 01J8Z3K5

# Review the weekly queue
flowlist review
flowlist review done <PROJECT-ID>
```
