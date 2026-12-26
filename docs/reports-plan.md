# Reports — design proposal (for discussion)

Status: **R1–R3 delivered; R4 proposed.** `flowlist summary` (project, folder,
tag; open/overdue/due-today/completed-in-window/average urgency), CSV output
for `list`/`summary`, the transactional lifecycle ledger (`ledger.json`,
including undo/redo corrective events and pre-ledger bootstrap),
`flowlist history` and `flowlist burndown` are implemented. Named `ReportDef`
definitions (`summary`, `list`, `history`, `burndown`) persist in the library
with `flowlist report add|edit|list|remove|run`, the GUI **REPORTS** sidebar
section with flat report pages (lead summary, key-figures rule, numbered
figures: status donut, stacked workload bars, interactive area charts and
throughput bars) and MCP `list_reports`/`run_report`. Ledger rollup
compaction folds old events into daily rollups with carried replay/board state
while keeping recent raw events; the R4 extras (per-task journal history,
timesheet sessions, forecast/review charts) remain.

## What we already have

- `query::run` / `query::custom`: one `FilterNode` engine with sorting,
  grouping, availability and urgency, shared by the GUI, CLI and MCP.
- Read-only commands: `list`, `agenda`, `calendar`, `stats`, `next`, `ready`,
  `timesheet`, `show`, `log`, `search`.
- Task timestamps: `created_at`, `modified_at`, `completed_at`, `started_at`,
  `trashed_at`; project `completed_at`/`dropped_at`/`next_review`.
- Undo snapshots (80 revisions) and the journal; no permanent per-event
  ledger and no end time for work sessions.

## Taskwarrior reports map

| Taskwarrior report | Flowlist today | Plan |
| --- | --- | --- |
| `list`, `ls`, `minimal`, `long`, `all`, `completed`, `overdue` | `list` + `--format`/`--columns`/`--include-completed`; close in spirit | keep `list` variants; add report table columns from UDAs and urgency |
| `next`, `ready`, `active`, `blocked`, `blocking`, `waiting`, `recurring`, `unblocked` | `next`/`ready` + filter virtual tags (`+BLOCKED`, `+WAITING`, …) | add short alias reports only if useful |
| `summary`, `projects`, `tags`, `stats` | `stats`, `project list`, `tags` | **R1:** `summary` grouped by project/folder/tag with open, overdue, due today, completed-in-window and urgency sums; `projects` alias |
| `calendar` | `calendar` | parity; optional due-count colouring later |
| `history.daily/weekly/monthly/annual`, `ghistory.*` | none | **R2:** `history` series of added/completed per bucket (derived first, ledger for accuracy) |
| `burndown.daily/weekly/monthly/annual` | none | **R2:** `burndown` remaining-open series with ASCII/Unicode bar/sparkline and JSON |
| `timesheet` | basic `timesheet` (completed + active started this week) | later: sessions/estimates, grouping by project |
| custom report definitions (columns/labels/sort/filter) | persisted perspectives + per-command `--columns`/`--sort`/`--group` | **R3:** named report definitions + `flowlist report` and a Reports section in the GUI |
| `information` with journal | `show` (+ global `log`) | optional per-task history view from the journal |

## Proposed design

### 1. One read-only report engine

Add `flowlist-core::query::report` with a serialisable definition and a result:

```rust
pub struct ReportDef {
    pub name: String,
    pub kind: ReportKind,          // Summary, Table, History, Burndown, Timesheet, Calendar
    pub filter: FilterNode,
    pub date_field: DateField,     // due / defer / planned / completed / created / ...
    pub window: ReportWindow,      // all | last N | this week/month/quarter/year | custom range
    pub group_by: GroupBy,
    pub sort: SortBy,
    pub columns: Vec<String>,      // built-ins + uda:<name>
    pub show_completed: bool,
    pub chart: Option<ChartKind>,  // table | bars | sparkline
}

pub enum ReportData {
    Table(Vec<ReportGroup>),
    Series(Vec<SeriesPoint>),      // date, added, completed, remaining, ...
    Summary(Vec<SummaryRow>),
}
```

- Evaluated against a `Db` snapshot and a single `at` time, like all other
  queries, so CLI, GUI and MCP agree.
- Buckets use local dates from `week_starts_on`/calendar settings and honour
  floating vs fixed stamps (bucket in the viewer's zone, not UTC).
- `--json` returns the same stable shape for every report; text and table
  renderers are just views. CSV can reuse the TSV column logic.
- `ReportWindow` resolves relative ranges against `at`, not the wall clock at
  render time, so tests and saved reports stay deterministic.
- Urgency sums/averages come from `urgency::score`, not a second calculation.

### 2. Where definitions live

- Per-command reports stay ephemeral (`flowlist summary --group project`).
- Named custom reports belong with saved perspectives. Preferred: a
  `reports` map in the database/settings (serialised list of `ReportDef`),
  included in JSON export/import and mirrored in Android models. Alternative:
  a local `reports.toml` next to `data.json` (simpler, but does not sync or
  travel with backups). Recommendation: library DB, like perspectives.
- CLI surface: `flowlist report add|edit|remove|list`, `flowlist report run
  <name>` plus top-level shortcuts `summary`, `history`, `burndown` and the
  existing `timesheet`, all emitting `--json`.
- GUI: a `Reports` section in the sidebar (built-in reports first, saved
  definitions after) using GPUI primitives already present in `stats`/`chart`
  helpers; no web view.

### 3. History and burndown accuracy

Current task fields give a **derived** series:

- For day D: `open(D) = created_at <= end(D) - completed_by <= D - trashed ...`
  This works for basic added/completed/overdue counts, but loses reopened,
  restored, re-trash, edits to due dates, and archive compaction; `trashed_at`
  is only the latest trash time.

To make `history`/`burndown` trustworthy, record a small append-only **event
ledger** in `history.json` or a separate `ledger.jsonl`:

```text
{"at":"2026-12-19T10:31:00Z","revision":123,"event":"created|completed|reopened|trashed|restored|due_changed|project_completed|...","task":"ULID","project":"ULID","due":"2026-12-20"}
```

- Written once per mutation inside the same lock/transaction as `data.json`;
  undo/redo append a corrective event or truncate by revision cursor.
- Daily/weekly/monthly/annual rollups can be computed on demand from the
  ledger; old events can be compacted into per-day counters when the ledger is
  pruned (retention setting), matching how the archive compacts tasks.
- Start with derived charts behind a capability flag for instant feedback,
  then switch to ledger-backed numbers so the UI never silently changes
  meaning. If no ledger exists, label the result “estimated from task dates”.

## Suggested delivery order

1. **R1 — summary and table reports (small, high value).** `summary` by
   project/folder/tag, `projects` report (open/done/overdue/next review),
   `completed` report by window, CSV output, `--json`.
2. **R2 — event ledger + history/burndown.** Add the ledger write path,
   retention/compaction, `history` and `burndown` commands with daily/weekly/
   monthly/annual buckets and block-bar/sparkline text charts plus JSON.
3. **R3 — named report definitions and GUI Reports.** Persist `ReportDef`,
   CLI CRUD/run, sidebar Reports section, saved-report chips, alt text/tooltip,
   export/import, MCP `list_reports` / `run_report`.
4. **R4 — extras.** Per-task history view from the journal, timesheet session
   totals, due-date forecast charts, review burndown.

## Open questions for discussion

1. Start with **R1 (`summary` + CSV)** then **R2 (ledger + history/burndown)**,
   or add the event ledger first so the first history release is exact?
2. Should named report definitions live in the library database (sync/export
   with the library) or in a local config file?
3. Which Taskwarrior report names are required verbatim (`summary`, `history`,
   `burndown`, `projects`, `tags`) vs Flowlist-native names (`stats` already
   exists)?
4. Text charts: block bars like `stats` (good for terminals/pipes) plus
   sparkline/ASCII fallback, or JSON-only for MCP/GUI charts?
5. Should `timesheet` gain real work sessions (needing start/stop timestamps
   per session) or stay a weekly completed/active summary?
