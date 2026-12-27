# Feature checklist

Flowlist is built feature-first; visual refinement is an ongoing pass on top of a
working domain and GUI. This page tracks what is implemented and verified.

## Core and data

- [x] Rust workspace with a headless `flowlist-core` crate
- [x] ULID ids with prefix and short-suffix lookup
- [x] Normalized task/project/folder/tag/perspective model
- [x] Explicit sibling ordering for tasks, projects and folders
- [x] Nested projects inside folders, nested tags
- [x] UTC storage with local-time date buckets and date-only stamps
- [x] Sequential task children
- [x] Inline subtasks: children sit indented under their parent in every list,
      collapsed by default, with a disclosure that opens one branch.
      `za`/`zo`/`zc` fold the selected branch from the keyboard
- [x] Project types: parallel, sequential and single actions
- [x] Optional High / Medium / Low task priorities
- [x] Task and project attachments stored as referenced file paths
- [x] Fixed 63-icon project set covering work, home, people, health, travel,
      food, study, sport, nature, media, tools and nine currencies (dollar,
      rupee, euro, pound, yen, won, ruble, bitcoin, franc and lira); new
      projects start with the project icon
- [x] Restorable Trash with configurable auto-delete
- [x] Repeat rules: fixed/after-completion, due-again/defer-another, end date,
      end count, completion counter, hourly and minute intervals, and monthly
      patterns for the nth weekday or the last weekend day. Sub-day rules need
      a clock time on the due or defer anchor; a date-only task is rejected
      with **Add a time to the due date first** or **Add a time to the defer
      date first**, naming the date the rule actually uses.
- [x] Auto-incrementing repeat titles: the last number in a title moves on
      with each occurrence (“Week 3” becomes “Week 4”), stopping at the rule's
      end date or count
- [x] Series-aware deletion: deleting a repeating task asks whether this
      occurrence or the whole series goes to Trash, in one undoable step
- [x] Checklist items with add/edit/reorder/delete and progress counts
- [x] Checklist copied unchecked when a repeating task spawns
- [x] JSON persistence with atomic writes, backups and schema migration
- [x] Cross-process lock, revision polling and reload
- [x] Persisted undo/redo snapshots (80 states)
- [x] Validation and `doctor --fix`
- [x] TaskPaper and full-JSON import/export
- [x] Merge import reconciles tags/containers by path
- [x] Search across tasks, notes, checklist steps, projects, folders, tags and
      perspectives
- [x] Fuzzy list search with a **This view** / **Library** scope (`⌘⇧F`),
      ranked by relevance
- [x] Library statistics and review scheduling
- [x] Settings → About checks the latest GitHub release and can download,
      stage and install it beside the running bundle, then relaunch.

## Perspectives and queries

- [x] Inbox (tasks with no project and no schedule; a due or defer date
      files the task into Today or Forecast instead)
- [x] Today (due or planned today plus overdue; deferred-to-today work joins
      the day, a Past plans group carries slipped plans, and one Hide past chip
      drops both carried-over groups. A clear day shows a calm “Nothing planned
      or due today” message)
- [x] Projects
- [x] Project headings (in a project view, add named sections, drag tasks
      under them, indent, collapse or reorder them, rename or delete them,
      and find them with ⌘O; headings do not appear in folder views or the
      CLI/MCP surfaces)
- [x] Forecast (Past / overdue / today / tomorrow / later / next month and
      later; Due, Defer and Planned are independent, so one task can appear on
      several days. The collapsed strip has Past and Future end tiles; the far
      horizon starts folded, and a Planned chip hides planned-only rows)
- [x] Flagged
- [x] Review (a compact month grid beside the queue marks each day with the
      projects coming up for review, as icons and a count; clicking a day
      filters the list, dragging a project onto a day reschedules its review,
      and the panel resizes, collapses to a summary strip, and hides on a
      narrow window)
- [x] Tags
- [x] Completed (Clean up moves completed tasks older than 30 days into
      the compacted archive; Undo restores them)
- [x] Archive (archived projects in folder sections, with Reopen,
      a guarded Delete, and a Clean up action for projects older than
      30 days; Undo restores them)
- [x] Compacted archive (`archive.json`): Clean up and the cleanup rules move
      old archived projects and completed tasks out of the active library into
      a separate database with folder, tag and project-path snapshots. The
      Archive view lists compacted projects and tasks with Restore and Delete;
      `flowlist archive` and the MCP archive tools list, search, compact,
      restore and delete; compact/restore/delete are undoable and exports bundle
      the archive for lossless restore.
- [x] Archive cleanup rules (Settings → Trash: optional auto-move of
      archived projects and completed tasks to the compacted archive after N
      days, run on launch and daily or with Run now; off by default, undo
      restores)
- [x] Changed (recently edited and still open, configurable window)
- [x] Attachments (open tasks with file paths)
- [x] Nearby (location + radius)
- [x] Trash (restore, delete forever, auto-empty)
- [x] Priority rows and a global priority filter
- [x] Custom saved perspectives with JSON filter trees, including a
      full-screen reminder filter that follows project and folder marks
- [x] Descriptions and glyphs for saved views: an editable description under
      the title and a tabbed icon card that searches named icons and emoji
- [x] Pinned saved views: pinned views sort to the top of the SAVED section
      and can keep the pin mark, take a named icon, or use an emoji chosen from
      a tabbed, searchable icon card. Saved views also carry a one-line
      description editable in the editor. A shipped **Running tasks** view
      collects started work that is not due yet; it is editable and deletable
      like any other saved view
- [x] Hide empty custom views option: a saved view leaves the sidebar until
      its filter matches again
- [x] Availability: available, deferred, blocked, completed
- [x] Sorting: manual, due, defer, name, flagged, estimate, created, completed
- [x] Grouping: project, folder, tag, due, defer, flagged, estimate
- [x] One **View** popover with Sort, Group and Layout tabs, each listing
      every option instead of cycling, with **Default** meaning the view's
      natural order/grouping
- [x] Header order Available → View → Priority: Available is a toggle, View
      and Priority are chevron dropdowns, Priority is a checkbox multi-select
      list hidden in a Priority view, and Completed appears only where a view can
      show finished work.
      The Sort and Group tabs use two columns, so no list needs scrolling.
- [x] Default row layout in Settings → Appearance: choose Fluid or Columns
      for views that have never picked their own, or turn on **Use one layout
      for every view** to share mode, density, fields, columns, order, widths
      and pins everywhere. Button titles moved to Appearance as well.
- [x] Always-show column pins with auto-hide: unpinned columns that would be
      squeezed below their readable width drop from the right and return when
      the pane widens; user-hidden columns stay hidden.
- [x] Per-view Layout tab: Fluid or Columns rows, Comfortable or Compact
      density, hideable fluid fields (project, dates, tags, estimate,
      checklist, attachments, repeat, flag) and optional columns (Project,
      Tags, Due, Flag, Defer, Planned, Estimate, Subtasks). The title,
      completion circle, subtask chevron and drag targets always stay, column
      widths fit the window and inspector, and every choice is remembered per
      view. The Columns header drags to reorder with a marked landing edge,
      the cell divider drags to resize, and each row has a draggable divider
      before its first column but none after its last. Widths scale with the
      pane as the inspector opens and closes. Headers and values, including
      dates, are centered, the header stays fixed while the list scrolls, and
      clicking a header highlights its column. The Due, Defer, Planned and
      Flag cells edit in place, and the Subtasks cell opens the inspector's
      Subtasks tab when the inspector is open. The Flag cell centres its glyph
      with or without a chevron, and long lists show a thin overlay scrollbar
      after any scroll. The thumb keeps the pointer offset while dragging, a
      track click jumps, and the bar blocks clicks and drags from reaching the
      rows behind it, while the wheel still scrolls the list.
- [x] First Available filter (only the next actionable row)
- [x] Per-perspective sort, grouping, completed and availability memory
- [x] Separate light and dark main-window backgrounds with a shared opacity

## CLI

- [x] `add`, `list`, `edit`, `done`, `remove`, `mv`, `convert`
- [x] `trash` list / `--restore` / `--delete` / `--empty`
- [x] `--priority` on add/edit/list, `--kind`/`--icon` on projects and
      `--attach`/`--clear-attachments` on tasks and projects
- [x] `--changed` and `--attachments` on `list`
- [x] `--archive` on `list` for archived projects
- [x] `checklist list|add|set|move|remove`
- [x] `tag add|remove|set`, `tags`
- [x] `project add|list|status|review|edit|archive`
- [x] `folder add|list|rename|remove|archive`
- [x] `perspective add|edit|list|remove`
- [x] `settings` read and `settings set KEY=VALUE` for library defaults
- [x] `--fullscreen`/`--no-fullscreen` on tasks and projects, `--step-mode`
      for parallel/sequential/one-off steps
- [x] `--filter EXPR` Taskwarrior-style expressions on `list`, `next`, `ready`,
      `done`, `remove`, `edit`, `start`, `stop`, `annotate`, `denotate`,
      `append` and `prepend`: `and`/`or`/`xor`/`not`, parentheses, regex,
      field modifiers (before/after/by/is/isnt/contains/word/starts/ends,
      none/any), virtual tags (`+TODAY`, `+OVERDUE`, `+READY`, `+BLOCKED`,
      `+WAITING`, `+ACTIVE`, `+ANNOTATED`, `+LATEST`, `+FULLSCREEN`, …),
      date and numeric ranges, urgency comparisons and UDA fields
- [x] Filter-driven bulk `edit`/`done`/`remove` in one undo step, multi-id
      `edit`, tag add/remove, dependency add/remove and UDA set/clear
- [x] `next` short actionable urgency shortlist (available tasks only, terminal
      page cap with `Showing N of M` footer, `--limit 0` for all) and `ready`
      full available-now report (started first); `--sort urgency`,
      `--sort uda.<name>` and `--columns urgency,uda:<name>`
- [x] `summary` report grouped by project, folder or tag (open, overdue, due
      today, completed-in-window, average urgency), with `--filter`, `--days`,
      table/CSV/JSON output; `list --format csv` with RFC 4180 quoting
- [x] Multi-replica sync: opt-in replica log in `<library>/sync/`, baseline
      snapshot seeding, diff-based entity/order/settings and archive
      operations, file-backed sync store with global ordering, Lamport
      last-writer-wins merge plus deterministic order repair, clear-library
      sync for vaulted libraries (locked items stay device-local), local
      operation-log compaction, server-side store compaction after all replicas
      acknowledge their cursors, token rotation and CA fingerprint pinning,
      `flowlist sync init|status|push|pull|run|compact|compact-store|rotate-token|token|rotate-cert|serve`
      and MCP `sync_*` tools, authenticated HTTPS transport with auto-generated
      CA/leaf certs or custom cert/key and CA validation, named device tokens
      with immediate revocation, SAN hostnames and cert regeneration, a macOS
      login-time sync server agent, idempotent replay and convergence tests;
      Mac **Settings → Sync** exposes status, target/token/CA/fingerprint
      fields, enable/sync/compact actions and last-sync conflict details;
      Android Settings → Connection has the same multi-replica sync controls
      backed by the local Rust core
- [x] Append-only task lifecycle ledger (`ledger.json`) written in the same
      transaction as `data.json`, including undo/redo corrective events and
      bootstrap for pre-ledger libraries; old raw events can be compacted into
      daily rollups (`flowlist ledger compact [--days N | --before DATE]`,
      MCP `compact_ledger`) while keeping recent events and carried replay/board
      state so history, burndown and flow reports stay exact
- [x] `history` and `burndown` reports (`--by day|week|month|year`,
      `--periods`, table/CSV/JSON, `--ascii`) with real width-aware terminal
      charts: grouped Created/Completed bars plus open sparkline, and stacked
      Pending/Started/Done burndown with peak, net fix rate and estimated
      completion; started/stopped ledger events
- [x] Local CLI contexts and command aliases (`flowlist context add|edit|remove|list|show|use|clear`,
      `flowlist alias add|remove|list`) stored in `<library>/cli.json`: an
      active context filters task lists (`list`/`next`/`ready`), agenda,
      summary, saved summary/list reports and `--filter` bulk edits, while
      aliases expand command prefixes before clap (and can point at saved
      reports); `--json` covers both
- [x] Named saved reports (`flowlist report add|edit|list|remove|run`) stored
      with the library, GUI **REPORTS** sidebar section (off by default, enabled
      with **Settings → Sidebar → Enable reports**) with built-in and saved
      reports plus switching chips and tooltips, flat report pages with lead
      summaries, key-figures rules, numbered chart figures (status donut,
      stacked workload bars, area charts, throughput bars), hover tooltips,
      click-to-select period detail with ledger events and task links, focused
      donut status selection, clickable series legends, group drill-down, a
      centered max-width column, full-pane scrolling with the scrollbar beside
      the inspector, and data tables below; MCP `list_reports` / `run_report`;
      definitions travel through JSON export/import
- [x] Timestamped annotations (`annotate`, `denotate`, search, JSON, `show`)
- [x] `duplicate`/`dup`, `append`, `prepend`, `add --completed`/`--log`
- [x] Active work: `start`, `stop`, `list --active`, `timesheet`
- [x] Task dependencies (`--depends`, `--remove-depends`, cycle checks,
      blocked-by-dependency availability, `blocked_by`/`blocking` JSON)
- [x] Taskwarrior-matched urgency polynomial (bounded 21-day due ramp, planned
      term, direct-task tags/next, tunable `urgency.*` weights, deterministic
      tie-breakers, per-term breakdown in `show`)
- [x] User-defined attributes: `uda define|list|remove`, types string, numeric,
      uuid, date and duration, allowed values, defaults, filters, columns, sort
      and `--purge` (stored in `Task.udas`, definitions in settings)
- [x] Executable hooks in `<library>/hooks/`: `on-launch`, `on-exit`,
      `on-add` and `on-modify` with Taskwarrior-style JSON stdin/stdout and
      abort-on-non-zero errors
- [x] `review`, `review done`
- [x] `show` (alias `info`) for one task’s full detail, with `--all`,
      `--no-notes` and `--json`
- [x] `search`, `stats`, `where`
- [x] `export`, `import`, `doctor`
- [x] `undo`, `redo`
- [x] `--json` for every command
- [x] `FLOWLIST_HOME` / `--data-dir`
- [x] Headless build with `--no-default-features`

## MCP server

- [x] Stdio JSON-RPC transport
- [x] Modern `2026-07-28` lifecycle and legacy `initialize`
- [x] Task tools: capture/add/get/update/complete/delete/move/convert/tags/list
- [x] Trash tools: list/restore/purge/empty
- [x] Priority, attachment, full-screen reminder and step-mode fields on task
      tools; `kind`, `icon` and full-screen reminders on project tools
- [x] Checklist tools: list/add/update/delete/move
- [x] Project tools: list/create/update/status/archive
- [x] Tag tools: list/create/update/delete
- [x] Folder tools: list/create/rename/move/delete
- [x] Perspective tools: list/create/update/delete
- [x] Settings → Appearance → Layout: column header and value alignment (left,
      centre, right) for the Columns layout, stored in the library and shared by
      every client.
- [x] Settings tools: get/update library defaults
- [x] `planned` and full JSON `filter` on `list_tasks`
- [x] Review list and complete
- [x] Search, stats, library info
- [x] Undo/redo
- [x] JSON/TaskPaper import/export
- [x] `structuredContent` and read-only library resource

## GUI

- [x] Full-height glass window with a blended header, persistent sidebar
      and optional inspector. The macOS traffic lights show over the header by
      default and Settings → Appearance can hide them (`W` toggles them while
      that section is open); the header reserves room for them when they are
      visible. It shows the app name, a search field and an **Add task** button
      with a plus icon, which focuses capture from any view.
- [x] Native macOS menu bar: **Flowlist**, **File**, **Edit**, **View**,
      **Perspectives**, **Organize**, **Window** and **Help** menus with
      working actions and key equivalents. File covers new task/project/folder/
      tag/board, Quick Open, import, Show Library in Finder and Close Window;
      Edit covers undo/redo, cut/copy/paste/delete, select/deselect all,
      TaskPaper copy, duplicate, title/note editing, flag, status and find;
      View covers history, sidebar/inspector visibility, appearance/theme
      switching, toolbar labels, subtask expansion and full screen;
      Perspectives lists every built-in view with its shortcut; Organize
      covers subtasks, sibling creation, indent/outdent and vertical moves;
      Window covers minimize, zoom, Quick Capture, main window and bring all
      to front; Help opens the shortcut sheet and project links. The sidebar
      show/hide state is saved with the session.
- [x] Back and forward arrows sit beside the app name in the title bar and
      walk the views the window came through (`⌘[` / `⌘]`). Going from the
      Archive to a project and pressing back returns to the Archive; a new
      view drops the forward trail, and a vanished project is skipped instead
      of leaving a dead arrow. The arrows dim at the ends of the history.
- [x] Content header layout: the view title and the View/Available chips share
      one row, while a saved view's description sits on its own row; built-in
      views carry no subtitle and skip the row. A view name that cannot
      fit beside the controls is omitted instead of clipped. Search lives in
      the title bar at every window width, centered on the content pane with
      the inspector's column always reserved (so it stays put when the
      inspector toggles), and a × that clears the query. The title-bar theme (palette) icon is gone
      while its keyboard shortcuts remain.
- [x] Sidebar rows give their full width to the name. Rename, delete, project
      status and tag location live in the right-click menu, so no pencil or ×
      ever competes with the name. Long sidebar and review-card names end with
      an ellipsis, and the inspector wraps the full project name instead of
      truncating it. Library project rows carry the same boxed count as
      perspectives, aligned with the folder icon and the name. Once a project
      has work but nothing open, that count disappears; opening the project
      says “All caught up — no active tasks.” A new project keeps its 0 until
      it has a task.
- [x] Sidebar tags sort by live work, busiest first, then name ignoring case
      with the id as a stable tie-break. Nested tags follow the same rule inside
      their parent, and completed tasks do not lift a tag up the list.
- [x] Sidebar folders indent what they contain: subfolders and projects step
      right once per nesting level, and an empty folder shows “Empty” aligned
      with the names. Root-level projects keep their usual position. Folders
      launch folded, so a fresh window is quiet; clicking a folder name opens
      its view, while its chevron alone unfolds or folds the tree.
- [x] A folder's badge counts the projects under it that still want work: an
      open project whose tasks are all ticked, or a closed project, no longer
      inflates the number. Nested folders roll their live projects into their
      parent's badge, so the count reflects active work at any depth. Rows show
      their own name, with indentation carrying the path.
- [x] Rail sections fold from their headings. Perspectives stay as the fixed
      backbone, while Priorities, Library, Saved and Tags collapse without
      touching the view. The heading's chevron sits at the right edge and
      only appears while the pointer is on that heading, so a resting rail
      reads as calm labels. Keyboard focus and Settings both respect a folded
      or hidden section.
- [x] Projects in Forecast: project rows on their own due, defer and planned
      dates above the day's tasks, with status, progress and click-through.
- [x] Forecast month calendar above the list: Monday-first grid, previous /
      Today / next controls, an accent circle for today, tinted event pills,
      and `+N more` when a day overflows. One full-width month is shown, so
      the cells never stretch into empty slabs. Clicking a date filters the
      list to that day; click again or press `\` to clear, with `[`/`]` day
      steps and `{`/`}` month steps. A chip in the content header hides and
      restores the calendar, remembering whether it was the week strip or the
      full month; hiding clears any picked day so the list returns to the full
      agenda. While a day is picked, the header count names it — “1 task for
      23 Nov” — and returns to the plain “3 tasks” when cleared. A chevron
      beside the month name folds the full month to a
      Monday-first current-week strip (forward-only paging, day counts, a
      selected day that clears on a second click), and the strip's chevron
      opens the full month again.
      Dragging the full grid's bottom grip (or `-` / `=`) changes its height;
      the visibility, mode, week and height are saved with the session. Chips
      drag onto a day to reschedule through the ordinary command, so the move
      is undoable. The Forecast list keeps the normal task routes.
- [x] Sidebar perspectives, Trash, priority rows, custom perspectives and
      project/folder/tag trees. Badges count shown tasks only, so Trash never
      inflates another perspective.
- [x] Task rows describe themselves with the drawn icon set instead of emoji:
      a clock for a future defer date, a tick for checklist progress and the
      repeat glyph for a recurrence, so the metadata matches the rest of the
      chrome.
- [x] Content list with grouped rows, progress indicators and inline status
- [x] Quick Open (`⌘O`): one command palette for perspectives, saved
      reports, boards, folders, projects, headings, tags and priorities, plus
      menu commands and every Settings section; selected tasks expose task
      commands. Live filtering, `↑`/`↓`, `Return`/`Esc` and a scrolling result
      list keep it keyboard-first without replacing task search.
- [x] Header titles under the icon buttons, with a Workflow
      setting to hide them. Search keeps only its placeholder.
- [x] Focus-aware sidebar counts for task perspectives, Inbox, folders,
      projects and saved views
- [x] Incremental undo history: per-entry snapshots in `history.d/` plus a
      small `history.json` manifest; editing writes only the new snapshot so
      large libraries stay responsive, and legacy history files migrate on open.
      The Mac GUI and Android local core apply mutations in memory immediately
      and persist on a background worker.
- [x] Latest Start date filter: rule-tree **Has date** / **Date in range**
      conditions and filter expressions (`latest_start:today`,
      `latest_start.between(...)`) use the derived due-minus-estimate date on
      Mac and Android.
- [x] Focus mode: scope every perspective, search, Forecast calendar,
      project dashboard and boards to one or more projects/folders. Boards
      with no tasks in the focus hide in Hide mode (grey out with an
      explanatory toast in Grey-out mode), and a focused board shows only the
      relevant cards with recalculated counts and WIP state; starting on an
      out-of-focus board switches to the focused project view. Cmd-click
      selects sidebar rows; right-click a selected row to focus, change project
      status or delete the selection. A banner below the title bar clears
      focus, the header eye ends or restores it, Settings can hide the banner,
      and the sidebar dims outside the branch
- [x] Task capture with quick-entry syntax
- [x] Multi-select, range select, keyboard navigation
- [x] Batch task editing: project, tags, defer/planned/due, priority, flag and
      estimate apply to every selected task as one undo step
- [x] Full notification model: per-type defaults for Defer, Planned, Latest
      Start and Due; per-item remove/restore; relative alerts; absolute custom
      notifications; project and action-group schedules; CLI/MCP access.
      Each date carries a floating or fixed IANA-zone stamp; the Mac and Android
      date pickers switch between Floating and Fixed, quick entry/CLI/MCP accept
      an explicit zone suffix, and notifications, repeats, Forecast and sorting
      honor the mode. Legacy dates migrate to fixed instants in the current zone.
- [x] Collapsible Properties sections: Title, Action, Notes & Attachments,
      Dates, Repeat, Tags and Notifications, plus the project sections.
- [x] Repeat controls with one editable interval box, a
      minutes/hours/day/week/month/year dropdown, a Sunday-to-Saturday weekday
      strip, dropdowns for **Repeat on**, **Schedule the next**, **Repeat
      from** and **Ends**, a typed **After** count, and a plain-language
      summary, plus a Review section with Next Review, cadence and Last
      Reviewed. The **Repeat on** choices spell out **Same date**, **1st
      Monday** through **5th Monday**, or **Last weekend day**.
- [x] Single-task inspector tabs: **Properties** and **Subtasks**.
- [x] Sheets show Save only; Escape still cancels.
- [x] Calendar events in Forecast, read-only from macOS Calendar, in their own
      Settings section with permission handling, per-calendar show/hide
      switches, agenda interleaving, month-grid chips and week-strip counts.
- [x] Forecast due-only mode, hiding defer-only and planned-only entries.
- [x] Settings reopens at the size it was last dragged to, and the Review
      calendar remembers its open state and dragged width.
- [x] Columns mode supports inline cell editing for Project (searchable
      picker + Inbox), Tags (searchable toggler/create) and Estimate fields,
      alongside the existing inline Due/Defer/Planned/Flag cells.
- [x] One Notifications section with an Add Notification menu and a per-row
      full-screen reminder checkbox; the separate Alerts text field is retired.
- [x] Tag chips in their own section, with a `+` add control.
- [x] Empty inspector sections start folded and populated ones start open.
- [x] Forecast tag and flagged undated actions: a designated tag (chosen
      with the Settings tag picker or typed path) and an optional Flagged
      section above the usual Forecast buckets
- [x] Complete/reopen, flag/unflag, delete, undo/redo and post-delete focus
- [x] Trash restore / delete forever, with retention set in Settings, plus a
      **Select all** button and `⌘A` for one-step restore or purge
- [x] Priority dropdown in the inspector and a priority filter in every view
- [x] Inline title/notes/tag/project/date/estimate/repeat editing. `Tab` and
      `Enter` save the current field and move to the next; a failed validation
      keeps the editor open, and `Enter` on the last field ends the session.
      A first-time task stays a draft (with its Delete/Complete actions hidden)
      until that whole field session ends.
- [x] Rich notes: the inspector renders a Markdown subset — headings, bold,
      italics, strikethrough, underline, inline code, lists, quotes and inline
      images —
      while notes without markup keep the plain-text view. The inspector is a
      capped read-only preview with **Open full view**; all writing happens in
      a centered, opaque, borderless editor with **Edit** and **Read** modes,
      a **Preview** chip left of them that remembers its last choice,
      adjustable persisted text size, word/character counts, reading time,
      Cancel and Done, and local
      note Undo/Redo (`⌘Z` / `⌘⇧Z`). Toolbar icons carry their titles underneath;
      nested lists, strikethrough and underline render in the preview. Lists
      indent one step at the top level, and nested numbered levels restart at
      letters then roman markers. Settings → Workflow has separate switches for colored
      notes, colored inspector Markdown and **Add files from notes to
      Attachments**; with the last one off, note files stay out of Attachments
      while inline images still render. Long notes and images are capped in
      the inspector, and the inline editor keeps a fixed height with scrolling;
      only the expanded editor shows the whole note and its images. Enter continues lists and quotes, Up/Down move between lines
      without losing the column, Tab indents, and the usual Markdown
      shortcuts format. Notes stay a plain Markdown string in the
      shared model. Images and links stay in Attachments; a single pasted link,
      existing file path or copied image attaches to the open item, and images
      also insert an inline reference.
- [x] Rename sheets select the whole name when they open, so typing replaces
      it and one Backspace clears it. Clicks and drags inside sheet fields
      place the caret or select a range with the mouse.
- [x] Planned dates: a third date beside Due and Defer that never changes
      availability. The inspector has a Planned calendar field, quick capture
      accepts `planned:` / `plan:`, Forecast shows Planned Today and planned
      days, Today includes planned-today tasks, slipped plans persist in Past,
      saved views can filter by Planned window, and sorting, grouping, CLI and
      MCP understand it. Projects carry a planned date and actions inherit it
      through parent actions; a task or parent action overrides it.
- [x] Date marks: Defer, Planned and Due carry distinct
      icons (turning arrow, signpost, clock-on-calendar) on task rows and
      inspector labels, with hover tooltips.
- [x] Calendar icons on the inspector's Defer, Planned and Due fields open a two-step
      picker. The first step is a month calendar: a clicked day is applied
      through the normal command layer (so it is undoable), an existing time
      of day survives a date change, and Today, Clear, month arrows, arrow
      keys, Enter and Esc all work. An All day / At time switch decides whether
      the chosen day carries a time; an all-day pick commits at once, while a
      timed one opens the second step. That step is an Android-style clock
      face: the hour comes first and picking one advances to minutes, the
      digital hour/minute readout and the AM/PM chips switch what is being set,
      and Back returns to the calendar. Done (or Enter) writes the timed stamp.
- [x] Inspector with checklist add/toggle/rename/reorder/delete and progress
- [x] Task subtitle type chips (parallel/sequential action groups)
- [x] Attachments in the task and project inspectors: add file paths and
      website links, open either, remove, plus a paperclip (or link) count
      badge on rows and the shared Attachments perspective
- [x] Convert a task and its subtasks into a project in one undo step, from
      the inspector **To project** button, Organize → Convert to Project
      (`⇧⌘M`), CLI `convert`, MCP and Android; notes, folder, tags, due/defer/
      planned dates, flag, reminder settings and attachments carry across
- [x] Project icon picker collapsed behind the current icon button in the
      inspector and New Project sheet, with the chosen icon in the sidebar
      and dashboard
- [x] Project and tag autocomplete: prefix-first `Folder / Project` and
      `Parent / Child` paths, `↑`/`↓` to highlight, `Tab` or click to accept.
      The project list opens only after typing; an unknown path asks before
      creating the project
- [x] Things 3-style quick capture (`⌃⌥Space`): a compact square-cornered
      floating panel opens in the middle of the screen over whatever is in
      front, without moving the main window's view, selection or scroll. It
      previews the parsed title and destination, files plain text into the
      Inbox, files an explicit `::Project` into that project, schedules a
      `due:` / `defer:` capture into Today or Forecast, and records a
      `planned:` date without changing availability. The panel stays above
      normal windows when another app comes forward, closes on `Enter`, stays
      open on `⇧⏎`, reveals the new task on `⌘⏎`, and every capture is undoable
      from the main window
- [x] Task progress badge for checklists
- [x] Drag/drop tasks into projects, tags, parents and sibling positions
- [x] Drag/drop projects into folders; drop one on the LIBRARY heading or on
      empty space under the tree to move it back to the root. The row or
      heading under the pointer highlights during the drag, and the list
      repaints as soon as the drop lands. The move is undoable like any other
      command; dropping a project where it already sits does nothing
- [x] Project dashboard with progress, status, review info and project type
- [x] New project/folder/tag/perspective modals (`⇧⌘N`, `⌥⌘N`,
      `⌃⌘N`, `⇧⌘P`). The New Project sheet carries a Review every (days)
      field pre-filled from the library default, so each project can keep its
      own cadence; the review line in the project banner and inspector opens
      the same value for later edits.
- [x] Removing an attachment asks first and leaves the file on disk; Undo
      restores the row.
- [x] Image and PDF attachments preview inside the window, with PDF page
      stepping, and `o` still opens the file externally.
- [x] Due reminders through macOS UserNotifications, with date-only tasks at
      09:00 and a 30-day horizon. The permission is requested on enable; an
      ad-hoc build shows the signing requirement, while an Apple Development or
      Developer ID signature enables delivery.
- [x] Full-screen reminders are opt-in per task, project or folder. Marking a
      task (or a parent, project or folder above it) opens a borderless
      screen-sized reminder when it comes due while Flowlist is running, with
      Complete, Snooze, Open task and Dismiss. An optional setting pauses system
      media while the reminder is on screen and resumes it on close; macOS
      requires Device control and data access for it. Quick capture accepts
      `fsr:1h30m` or `fsr:2d` (and bare `fsr` to follow due), and the
      project/folder sheets carry the mark at creation. Multiple reminders
      due together offer **View all**, which opens a temporary Full-screen
      list. It is not a sidebar perspective. A
      mark without a due or explicit reminder time is ignored.
- [x] Mac backgrounds: a background sits behind the main window with one
      opacity choice; a Settings toggle reveals separate light and dark
      pickers. The reminder background has the same optional split. The
      full-screen reminder has its own backdrop: six
      theme-synced abstract styles (Aurora, Dunes, Halo, Mesh, Tide, Ember)
      with visual previews, a Match-theme default, or a separate background with
      its own opacity.
- [x] Full-screen reminders can follow the due date and time or carry their
      own reminder date and time. The inspector (Mac) and task editor
      (Android) expose both choices, the picker is disabled while matching
      due, and “Send full-screen test” opens the reminder screen directly.
      Snooze length is 15, 30 or 60 minutes. On the Mac reminder, **S**
      cycles the length, **Enter** snoozes and **⌘Enter** completes.
      Reminder timestamps earlier than now are refused.
- [x] Releases ship a drag-to-Applications DMG beside the updater's zip.
- [x] The plus opens the capture panel over the window (the global shortcut
      stays screen-centered), the toast follows the visible middle pane, and
      inspector boxes sit on a solid surface with visible rounded borders.
- [x] Rich custom-perspective editor laid out like settings: labelled filter
      and layout rows that each open a menu of every value, a live match count,
      an explicit Clear filters, and unknown CLI conditions kept and counted
- [x] Per-project completion mode: an inspector switch decides whether the
      last completed action marks the project Done or leaves it active with the
      tick badge. Single-action lists stay manual.
- [x] Focus-aware rail counts for Inbox, priorities, tags, folders, projects
      and saved views. Settings → Workflow → Focus chooses whether rows outside
      the active focus are greyed out (clicking one explains the focus with a
      toast) or hidden until focus clears; reports stay library-wide.
- [x] Stalled projects have no rail badge; the project pane says “All caught
      up — no active tasks,” offers Mark done, and shows a Completed (n)
      shortcut with completed roots under their own heading. Projects with no
      dates show an Update project prompt in the Dates section.
- [x] On Hold projects show a pause marker, dim every task and subtask, and
      reject completion until the project is active again.
- [x] Projects carry an archive flag with an inspector icon and context-menu
      action; folders can archive all their projects. Settings → Workflow
      controls whether Done/Dropped archive automatically, otherwise they stay
      visible with a tick or ×. Archived projects and their actions leave the
      active perspectives, counts and reminders, while the Archive keeps them.
- [x] Empty saved perspectives leave the rail slot blank instead of showing a
      tick, and the first-use focus eye explains how to start a focus while
      restoring the last one afterwards.
- [x] Perspective editor polish: Simple-only text and estimate fields sit
      below the Simple/Comprehensive tabs; the None-conflict warning appears
      only on Comprehensive and only for a real sibling overlap; the review
      interval stepper glyphs are centred shapes.
- [x] Project-organized saved views: matching projects group by folder,
      project, due, defer, planned or review date, added or changed date, with
      their matching actions nested under each project. Project sorting covers
      name, dates and library order.
- [x] Rename project/folder/tag/perspective (`⌘R`, or Rename in the row's
      right-click menu); the menu also carries delete, status and location
- [x] Right-click any sidebar row for open/rename/delete, project status,
      tag location, new child items and Empty Trash
- [x] Tag locations from the sidebar (`⌖`) or `⇧L`: search for a city, address
      or place, or enter coordinates under Advanced, with validation and clear.
      A new tag has General and Geotag tabs; Geotag keeps the name and a live
      place search in one card, and any located tag can be set as home (⌂ in
      the rail) so Nearby measures from it
- [x] Nearby ranks tasks by the distance between the library and tag locations
      and shows them on a MapKit snapshot beside the list. One pin per located
      tag carries its nearby-task count; clicking a pin selects the tag and
      centres the map, clicking a row does the same, and Recenter returns to
      the library location. The map auto-fits the pins within the radius, has
      zoom controls, drag-to-pan over an overscanned snapshot, follows the
      app's light and dark appearance even when macOS uses the other one, and
      falls back to distance rings when offline. The
      map carries a floating place search bar and a status panel with the
      counts and All places; Full map lives in the view header and the map's
      right edge keeps only zoom. All places drops the radius, orders places by
      distance, lists every located task and fits one map
      across continents; a zoom burst waits for one snapshot, painted views are
      cached, and fast snapshots earn a wider preload margin. No location
      permission is requested; the location stays manual.
- [x] Android Settings support: a Support tile beside Privacy and About opens
      a Support Flowlist page with GitHub Sponsors plus a Get help card for
      reporting issues and opening the wiki.
- [x] Android selection-first task interaction: touch-and-hold selects a task
      and enters selection mode; dragging rows to move tasks is gone. The
      selection bar has a **Move** action with a searchable project picker and
      heading picker, and project pickers in the task editor and batch editor
      also search by project or folder name. Back exits selection mode.
- [x] Android task inspector tabs: **Info** lists only fields that are set
      (project, heading, priority, flag, dates, repeat, estimate, reminder,
      tags, notifications, subtasks, notes preview, attachments) and is
      read-only with no Save button; **Edit** exposes the full editable form,
      title field and Save.
- [x] Android attachments overhaul: task Info/Edit, project editor and the
      Attachments perspective use grouped card rows with icon tiles, link
      domains/file types, offline status, a single overflow menu for
      rename/save/remove, explicit Choose file and Add link buttons and a clear
      empty state.
- [x] Android project Add heading sits in the project card beside Review now
      as an outlined plus action instead of a filter chip.
- [x] Android notes: full-screen notes has a dedicated top bar, word-count
      subtitle, focused writing/preview canvas and a formatting dock visible
      above the keyboard; the normal notes toolbar uses two explicit rows so
      all formatting icons are visible without horizontal scrolling.
- [x] Android cards stay distinct across theme families with theme-aware
      borders and a minimum-contrast hairline; task rows, kanban cards and the
      board drag preview have no shadow, and the Agenda timeline uses a thinner
      1.5 dp tinted line. Bottom-bar/drawer navigation closes an open board
      before switching views.
- [x] Android saved-view project grouping: Perspective editors expose Group
      projects by (none, project, folder, due/defer/planned date, next review,
      added, changed) and Sort projects by; matching projects render in those
      buckets with nested actions, full folder paths and Mac/CLI ordering.
- [x] Android multi-replica sync: Settings → Connection has a Multi-replica
      sync card with target (store folder or `https://` URL), bearer token, CA
      certificate PEM/path, optional SHA-256 fingerprint, local replica status
      and Enable / Sync now / Compact log / Compact store actions; the local
      Rust core exposes sync requests using the shared log and HTTPS client.
- [x] Android swipe and Trash undo polish: task, Trash and Archive swipe rows use elastic rubber-band drag with a haptic tick when the threshold breaks (respecting Settings → Haptics), springy snap-back and clean slide-out; Trash Restore, Delete forever and bulk Delete forever show **Undo** toasts that reverse the change.
- [x] Android Trash revamp: rounded card rows with a delete-glyph tile or selection circle, project + **Deleted today/yesterday/date** metadata, a labelled **Trash actions** menu (Restore / Delete forever), a swipe hint, and opaque swipe backgrounds with label icons; swipes-off mode keeps Restore/Delete buttons inside the cards. The overline is shortened to **Recently deleted** and the empty state uses a centred waste-bin editorial illustration instead of bare text.
- [x] Android launch update prompt: opening the app checks GitHub for the latest release in the background; when a newer version exists, an **Update available** dialog shows the new and current versions with **Update** (opens the APK/release download) and **Cancel** (dismisses for that launch). Offline/check failures stay quiet and never block startup.
- [x] Android parity QA: active views, project pages, search, Today, Forecast, saved views, tag counts, availability and reminder previews share the core's archived-project, inherited-date/tag and effective-project rules; matching orphan subtasks stay visible in saved views while counts match; archive/project totals include inherited subtasks; manual/child ordering and task dependencies match the library; Trash/series delete, purge and restore cascade over subtasks optimistically; notifications schedule every selected full-screen time and preserve snoozes across syncs/restarts with consistent positive notification ids.
- [x] Android search and sync QA: search covers completed tasks, scoped Trash/archived/saved views, checklists, annotations, project notes/folder paths, inherited tags and parent titles; Nearby pin counts assign each task once to its nearest located effective tag; widgets share the repository and outbox; quick capture files into a project in one undoable op; client task ids and duplicate operation ids run once; offline/Mac outbox chunks to server limits; attachment uploads fail loudly on Mac errors, saved copies check references and preview caches hash paths with atomic writes.
- [x] Android query performance: tag usage counts and sorting are computed in one pass/cached, manual library ordering and child maps avoid per-node whole-library scans, and single-task board/tag helpers avoid rebuilding every task view.
- [x] Android email sharing: sharing an email from a mail app that exposes
      Android's share sheet (Thunderbird/K-9 Mail and apps sending EXTRA_SUBJECT
      or a Subject/Date/From/To header block) opens Quick capture with the
      subject as the title and the body in an **Email body** field saved as
      notes; sharing an `.eml` message parses it in the shared Rust email
      parser into a task with subject, body notes and extracted attachments,
      then opens the new task. Opening an `.eml` with Flowlist also imports
      it, and multi-select file shares attach all selected files to a new or
      existing task (useful for sharing attachments saved from Thunderbird).
      Quick-entry captures carry notes through the local core and Mac sync.
- [x] Android Agenda calendar pin state is remembered in app preferences across
      tab switches and restarts.
- [x] Android Forecast Week and Agenda views: **Week** is a swipeable seven-day
      strip (no prev/next arrows) with today/selected states and the selected
      day's tasks below. **Agenda** (default for new installs) pins a compact
      month overview card with task dots above a scrollable vertical timeline
      of date badges, Today/Next week/Overdue labels and task cards. Tapping a
      compact month date scrolls only the agenda to that day when it has tasks
      and does nothing otherwise, keeping the calendar visible during the
      jump. Scrolling down manually collapses the calendar into a slim sticky
      month bar with the selected date; scrolling all the way to the top or
      tapping the bar expands it. The compact month calendar swipes left/right
      between months with smooth title/grid transitions, and a pin button keeps
      it locked open while scrolling. Month changes slide/fade, adjacent-month dates stay visible in muted
      text, the subtitle reads “Your week and agenda”, and the New task button
      is hidden on Forecast so it never covers rows.
- [x] Android task rows hug single-line content instead of reserving an empty
      metadata line, and content is vertically centred in its card. Normal
      task titles use medium weight; tasks with subtasks use semibold and show
      their completed/total count in a small pill beside the chevron at the
      right (no progress bar, and it stays beside the chevron when metadata is
      hidden).
      Expanding opens subtasks in a grouped indented panel with dividers and
      compact rows. The inspector subtask editor uses a grouped card,
      drag-handle icons and an outlined Add subtask button.
- [x] Android Forecast weekstrip redesign: seven rounded date tiles show the
      weekday, date, task dot and a Today pill on the selected current day.
      Swipe tiles to change weeks; the Show month/Show week pill or drag handle
      toggles the month grid, which swipes between months without header
      arrows. The section sits directly on the page, keeps a contextual Today
      shortcut off-today, and exposes Previous/Next week/month TalkBack actions.
- [x] Android Mac sync resilience: an empty vault no longer blocks sync and is
      preserved across Mac pulls; a vault with locked items pauses sync with a
      status in Settings and the drawer instead of showing the Mac offline.
      Pairing stores LAN and Tailscale addresses, sync fails over between them
      and remembers the working one, and the Mac advertises its addresses via
      `/api/v1/info` so existing pairings discover the fallback too.
- [x] Android Nearby map: the default street map uses MapLibre with keyless
      OpenFreeMap tiles (© OpenStreetMap · OpenFreeMap; light style or the
      OpenFreeMap dark style matching the app appearance) and no Google Maps
      SDK, API key or billing. The **Radar** chip switches to the offline
      Compose schematic map: names are plain place names (no `#`), the home
      tag uses a home icon, name pills move above or beside pins when crowded
      (and draw above pins so names stay visible), and crowded ring labels are
      thinned when zoomed in. Tapping a street pin or its info-window name
      selects it, highlights the pin with a white/accent marker and shows the
      selected card; tapping a Radar name does the same. Both views share
      pan/pinch zoom, ± and Recenter, origin marker, tappable pins with
      task-count badges, All places, Full map/Show list with a selected-tag
      card, list selection sync and Back-to-list. Selecting any place centres
      its pin in the map in both Street and Radar views, and Nearby remembers
      the last Street/Radar choice across relaunches. Drawer edge-swipe
      gestures pause only while a finger is in the map box, so panning the map
      never opens the sidebar while an edge swipe elsewhere still opens it and
      tapping the scrim dismisses it. Nearby has one place-search bar above
      the map (the header search icon is hidden there);
      the sheet uses Android's place lookup plus saved geotagged tags for a
      temporary origin; the map stays centred on the searched place even when
      nothing is nearby, and All places is limited to the origin's country
      (with a country-sized fallback radius) instead of fitting the world.
      Opening Nearby asks for foreground location; the
      header names the active source — phone, home tag, searched place or
      library location — with Home / **Use my location** / **Update**
      actions. Any located tag can be set as home from More → Tags (⋮ menu or
      Edit tag; home icon replaces `#`, **Clear home** removes it); Nearby
      opens on the home tag by default and falls back to phone or library
      location.
- [x] Nearby map provider: Settings → Nearby chooses Apple Maps (built in,
      no key) or a keyed provider (MapTiler, Mapbox). A keyed provider's API
      key is masked while typing, validated with the provider before saving,
      stored only in the device credential store, and can be removed; keys
      never enter the library, session, exports or logs. Keyed maps carry
      provider attribution, respect the app's light/dark appearance where the
      provider offers it, and fall back to the schematic rings when the key is
      missing, invalid, rate-limited or offline.
- [x] Locked folders and projects: lock a folder/project subtree with one
      library passphrase (Argon2id + XChaCha20-Poly1305, optional platform
      credential-store quick unlock). Clear JSON keeps only opaque placeholders;
      locked items are omitted from views, search, counts, reminders and
      exports, with a one-time recovery key (copy or save as a plain text
      file; Cancel leaves the library unchanged), optional clear titles, optional
      locked-task notifications, auto-lock (default 15 min, configurable, plus
      automatic locking when the screen/display sleeps or locks on macOS and
      Windows), biometric confirmation before quick unlock (Touch ID/Apple
      Watch, Windows Hello), change passphrase, new recovery key, Lock now,
      Remove lock and Reset lock.
      Locking clears old undo history and automatic backups containing
      plaintext. CLI `unlock` (passphrase/recovery, TTL) and `lock` work in the
      terminal; MCP stays locked even while the CLI is unlocked.
- [x] Delete folder/tag/perspective/project from the sidebar (`⌘⌫` or `dd`);
      projects and tags ask first, deleting a project moves its tasks to Trash,
      and every delete is undoable
- [x] Forecast badge can count only due items, ignoring planned and deferred
      work (Workflow settings)
- [x] Edit project from the sidebar context menu (name, notes, defer, planned
      and due dates, review cadence, type, icon) and edit a folder's name
      without leaving the rail
- [x] Project date inheritance: project defer gates availability, project due
      caps action deadlines, and action/parent dates can only be later or
      earlier respectively. Effective dates drive Today, Forecast, overdue,
      filters, grouping, sorting, badges and the task inspector
- [x] Strict date validation: contradictory task dates cannot be saved.
      Moves and project assignments ask first and adjust the stored dates in
      one undoable step; direct date edits stay open with an inline message;
      project date changes ask before clamping existing tasks. Same-day times
      are allowed, and Forecast orders a project’s own tasks first under a
      separate Tasks label
- [x] Inherited date labels in the task inspector: “Defer with project”,
      “Planned with project”, “Due with project” and the parent equivalents
- [x] Deleting a folder asks first: nested folders, their projects and every
      task inside move to Trash with it, the sheet names the folder and counts
      its projects, and one Undo restores the whole tree. The × button, the
      right-click menu and the sidebar's `⌘⌫` / `dd` share the confirmation.
- [x] Folder rows drag like projects: drop one on another folder to nest it,
      or on the LIBRARY heading or empty rail space to move it back to the
      root. A folder cannot be dropped into itself or its own subtree, and a
      drop is one undoable move.
- [x] Project status management (active/on hold/done/dropped)
- [x] Import modal (JSON or TaskPaper, merge or replace)
- [x] TaskPaper clipboard export (`⇧⌘E`)
- [x] Settings → Sync: local replica status, enable sync, target (store folder or
      `https://` URL), bearer token, CA certificate and optional fingerprint saved
      locally with owner-only permissions, plus Save target, Sync now, Compact log
      and Compact store actions and a last-sync conflicts list
- [x] Settings is a sectioned sheet: Appearance, Sidebar, Workflow, Reminders,
      Calendar, Nearby, Trash, Privacy, Mobile, Sync, Support and About sit in a
      fixed rail beside one scrolling pane, with `⌘1`–`⌘9` and `⌘0` as the
      keyboard route for all but Sync and Support. The Sidebar section chooses which rail sections
      appear and which ones carry count badges; the quiet default shows every
      section but only numbers the Library (and Today, which always carries its
      day count), so a one-task library does not look busy. The choice is
      library-wide and survives a relaunch.
- [x] Plain accent colours, kept to the Plain family. Nine curated preset
      pairs carry a light and a dark tone, so one choice keeps its character
      in both modes. A saturation/brightness square and hue strip edit the
      appearance on screen separately, keys `1`–`9` pick a preset, and a
      system eyedropper samples any pixel on screen (the background included).
      Every custom tone is luminance-clamped to preserve the 4.5:1 contract
      for accent text and primary-button labels. Escape restores the accent
      pair the sheet opened with; Save persists both tones in the library
      session.
- [x] Session persistence: view, selection, inspector, sort, grouping,
      per-view options, per-view priority filter, First Available, theme,
      Plain's accent pair, follow-system, vim mode and window size
- [x] Eleven theme families — Plain, Paper, Mist, Catppuccin, Nord, Gruvbox,
      Dracula, Tokyo Night, Vesper, Graphite and Midnight — each with a light
      and a dark palette, chosen in Settings or with the title-bar moon/sun
      button, `⌘T` / `⇧⌘T` / `⌥⌘T` (`⇧T` in vim mode). Plain opens on a pure
      white reading surface in light mode and a near-black one in dark mode,
      and is the first-run default. Clicking a swatch or appearance chip
      previews it on the live window; Esc puts back the theme the
      sheet opened with, and Save keeps the new one. Plain also carries the
      accent presets, custom picker and eyedropper; the other families keep
      their own accent as part of their identity.
- [x] Android backgrounds: the main window can show a custom background with
      its own opacity. Twelve ambient gradients, one tuned for each theme
      family, live on the full-screen reminder instead, with **Match theme**
      and free choice regardless of theme. The reminder can also use the
      background with a separate opacity.
- [x] Follow-system appearance: keep the theme family, take light/dark from
      the macOS window appearance. A manual light/dark switch turns this off so
      the chosen mode is not reverted on the next frame.
- [x] Blurred sidebar, inspector, header and status bar over an opaque reading
      surface. The window's `NSVisualEffectView` uses the
      `.underWindowBackground` material and is pinned to the palette's
      light/dark appearance, so a dark theme never inherits a light material
      from macOS. The sidebar and inspector run a vertical wash between two
      tint stops; the header and status bar use the flat glass tint so the
      chrome does not ramp from left to right.
- [x] Embedded SVG icon set with a shared grid, stroke and alignment
- [x] Keyboard help (`?`)
- [x] Toasts retire after a few seconds and dismiss on click

## Kanban boards

- [x] First-class boards stored in the library with ordered columns, filter
      expressions, optional swimlane/card-field metadata, archive state and
      per-board card placements (a task can sit in different columns on
      different boards).
- [x] Default first-column placement for filter-matching tasks with dormant
      memory when a task leaves and returns to a filter, plus manual fractional
      ranks, top/bottom/before/after placement and one undoable command per move.
      Existing tasks from Inbox, projects or another board can be added directly
      to a column (`board add-tasks`, MCP `add_tasks_to_board`, Mac **Add
      existing** picker). Explicitly added tasks and cards created directly on
      the board become manual cards with `manual` on the placement and stay
      until removed, even if they later stop matching the board filter;
      automatically matched cards without an explicit placement remain governed
      by the filter.
- [x] Column WIP limits with **Block** (default; rejects over-limit moves with
      an explicit `--force` override) and **Warn** policies, counts and
      over-limit markers.
- [x] One **Done** column per board completes tasks on entry, reopens on exit,
      moves matching placements on list completion/reopen, remembers the
      previous column/rank, and spawns the next occurrence of repeating tasks.
- [x] Vault integration: placements for locked tasks are encrypted inside the
      vault payload and hidden from clear snapshots; export/import/backup/merge
      and validation cover boards.
- [x] Per-board card colours from a ten-tone palette (red, orange, amber,
      green, teal, blue, indigo, purple, pink, gray) or a custom `#RRGGBB`,
      stored on the card's placement so the same task can have a different
      colour on each board; priority colours drive the default accent stripe
      when no custom colour is set.
- [x] CLI `flowlist board` command tree (list/show/add/edit/remove, column
      add/edit/move/remove, move, add-task, add-tasks, remove-task, card-color)
      and matching MCP tools with JSON board/card output including card colour
      and manual membership.
- [x] Mac GPUI board UI: sidebar **Boards** section with New board and
      context menu, scrollable column canvas, visible column surfaces (theme
      field fill and border, brighter in dark themes) with coloured headers and
      card accent stripes/tints, keyboard card moves (H/L, Shift+J/K, N, Space),
      board/column/card sheets rebuilt as full-width forms with a readable
      filter expression and live match count, swatch palettes for columns and
      cards, a two-column card-field grid, switches for Done/WIP override, WIP
      block override sheet, swimlanes, Done completion/reopen, undoing/removing
      cards, and an inspector board summary that switches to the selected task
      with a **Board card** colour section.
- [x] Smooth spring card motion: keyboard/drop moves glide from the previous
      place with a damped spring; drag lifts a full card preview while the
      source slot dims and highlights the insertion line; the dropped card
      lands from the pointer position. Priority stripes are slim inset
      rounded bars. Motion respects the system Reduce Motion setting.
- [x] Spring list motion: reordering tasks with `⇧J`/`⇧K` or drag, reordering
      project headings, indenting/outdenting and moving tasks between headings
      glide rows, headings and displaced neighbours from their old places.
      Scrolling is excluded from layout motion, and Reduce Motion snaps.
- [x] Android board UI: Browse lists boards and opens a board page with
      horizontally scrollable column cards tinted with the column colour
      (background, border and header), WIP counts/Done markers, cards with
      completion and metadata (the project name is hidden when the board is
      filtered to that project), long-press drag to move across
      columns or reorder with drop indicators and edge auto-scroll, card
      move/colour/remove menus, per-column quick add and **Add existing**
      search, column editing (name, WIP limit, Block/Warn policy, colour,
      description), add/remove column, and create/edit/delete board with All
      tasks or Project filter, swimlane grouping and card-field metadata
      selection. Column options open by long-pressing the column header (no
      three-dot button or vertical colour bar). Tasks from Inbox, projects or
      other boards can be added from the board picker or the task inspector
      **Boards** section; all commands use the shared core/outbox.

- [x] Flow metrics and report: board moves record ledger events; the **Flow**
      report shows cycle time (first entry → Done, avg/median/p90 and recent
      cards), WIP aging per column from `entered_at`, and cumulative flow per
      column over day/week/month/year buckets. Built in on Mac, saved via CLI
      (`report add --kind flow --board …`) and exposed through MCP
      `run_report`.

## Packaging and quality

- [x] `scripts/package.sh` builds `dist/Flowlist.app` with an icon,
      validated `Info.plist` and an ad-hoc signature
- [x] `scripts/make-icon.sh` draws the 9 × 8 icon system (shapes Original
      [default, classic checklist], Origami F, Paper Plane, Paper Stack, Paper
      Fan, Paper Folio, Cascade, Folded Check, Checklist; palettes Slate
      [default, classic blue], Paper, Ink, Terracotta, Sage, Amber, Plum,
      Graphite), the default Original + Slate `.icns`, macOS Dock parts and
      Android adaptive foregrounds; users pick shape and colour separately
      (plain gradient colour swatches, Follow theme optional); Original +
      Slate restores the classic blue checklist icon and Origami F + Ink keeps
      the previous dark icon; `scripts/make-windows-icon.sh` packs the Windows
      `.ico`
- [x] `scripts/perf-check.sh` generates large libraries and times the CLI
      query paths
- [x] Cross-process tests spawn the real binary and verify reload in both
      directions
- [x] `scripts/gui-smoke.sh` drives the mouse-only New project and perspective
      context-menu flow with CoreGraphics events, and `scripts/gui/forecast-probe.sh`
      covers the Forecast calendar's fold, day filter and drag-to-resize
- [x] Accessibility pass: tooltips on every icon-only control, keyboard routes
      for hover-only actions, documented GPUI limitation
- [x] Packaging, performance, accessibility and GUI automation docs

## Deliberate design decisions

- Checklist items are not tasks. They have no project, dates or tags and do not
  appear in perspectives.
- Project deletion is expressed as the `Dropped` status, matching the CLI and
  MCP model; folder and tag deletion are explicit and undoable.
- Ids are ULIDs, not sequential integers, so they remain stable across sync and
  merge imports.
- The GUI, CLI and MCP server never maintain separate copies of the library.

## Interaction model

### Vim keybindings across the whole app

Vim mode is a first-class input layer for the entire GUI, not a per-screen
shortcut set.

- Normal mode is the default outside text fields. Text fields keep native
  editing; `Esc` returns to normal mode.
- Motions work in the content list, sidebar, inspector, forecast, review,
  nearby, completed and custom perspectives: `h`/`j`/`k`/`l`, `gg`/`G`,
  `Ctrl-d`/`Ctrl-u`, and numeric counts such as `3j`.
- Actions share one grammar everywhere: `x` complete, `o`/`O` new task below or
  above, `dd` delete, `yy` yank, `p` paste, `u`/`Ctrl-r` undo/redo, `r` rename,
  `i` inspector, `/` search with `n`/`N` match cycling, `Enter` open or edit.
- Sidebar: `j`/`k` move between perspectives and entities, `l` expand, `h`
  collapse, `Enter` open, `r` rename or edit, `⇧L` set a location. Inspector
  and checklist panes use the same motions.
- Existing macOS shortcuts stay available, and the help card plus README list
  both maps. A settings toggle disables vim mode for users who prefer arrows.

### Delayed tooltips for icon-only controls

- One reusable tooltip component that stays hidden for three seconds
  after hover begins. Clicking the button mutes its tooltip until the pointer
  leaves; hovering again later shows it normally.
- Applied to all icon-only controls: completion circles,
  flag toggles, checklist add/toggle/reorder/delete, project status chips,
  disclosure arrows, toolbar and modal close buttons.
- Tooltips name the action and show its shortcut where one exists, for example
  "Rename (⌘R)" and "Delete (⌘⌫)".
- Tooltips never cover the row they describe. Mouse-only controls also have
  keyboard routes (`r` and `⇧L` in the sidebar).
- [x] Visual design pass: row actions stay hidden until hover, every empty
      view shares one illustrated halo, counts read as prose (`1 task`,
      `6 tasks`), menus, the toast and sheets fade in over 120 ms, and theme
      swatches preview each family as a miniature window. Plain uses a lighter
      Dia-style translucent wash on the sidebar, inspector and header, so the
      desktop shows through without tinting the glass.

## Next refinements

Outstanding work lives in [backlog.md](backlog.md) and the durable
`flowlist.md` list in the project root. The short version:

- Additional automation coverage for mouse-only entity management flows.

## Flowlist Workspace (opt-in)

- [x] Optional task collaboration fields: single assignee, created_by, updated_by and idempotent external_ref with duplicate validation; atomic ClaimTask; assignee/external-ref query helpers. Ordinary personal tasks and existing clients keep their exact JSON/behaviour; no Workspace UI or server is required unless explicitly enabled.
- [x] Opt-in `flowlist workspace serve` integration server with scoped bearer token and project allowlist: create/list/get/update/claim/comment task API, idempotent external_ref, `assignee=me`, actor headers and 401/403 isolation from personal libraries. No personal-sync snapshot or file routes. Integration contract: [workspace-integration.md](workspace-integration.md).
- [x] Managed Workspace configuration via `flowlist workspace init|show|member|token|webhook|deliveries`: private `workspace.json` (created only explicitly), mapped active members, hashed per-token scopes (`tasks.read`, `tasks.create`, `tasks.update`, `comments.create`, `webhooks.manage`) and project allowlists with immediate revocation, signed HMAC-SHA256 outgoing webhooks with delivery IDs, exponential retry, ping and persistent delivery diagnostics; single-token `--token --project` mode still works.
- [x] Workspace task links: single-task responses include `flowlist://task/<id>` and `/tasks/<id>`, macOS packaging registers the URL scheme, the GUI opens incoming task links, and Android's manifest/activity opens `flowlist://task/<id>` in the task detail sheet.
- [x] Workspace local actor and CLI/MCP surface: `flowlist workspace me` sets/clears the device actor; global `--actor`/`FLOWLIST_ACTOR` overrides it; `add`/`edit` support `--assignee` and `--external-ref` (plus URL/summary); `claim` runs atomic ClaimTask; `list --assignee me|unassigned|<actor>` filters; MCP `capture`/`add_task`/`update_task`/`list_tasks` accept the same fields and `claim_task` claims. Managed configs enforce active membership; personal tasks without actor/config omit all collaboration fields.
- [x] Desktop Workspace views/inspector (opt-in): with `workspace.json` plus an active `workspace me`, the sidebar shows compact **Assigned to me** and **Unassigned** views over shared projects; the inspector shows assignee/creator/updater, Claim for unassigned tasks and Open link for external URLs. Hidden for personal libraries and unchanged without Workspace metadata.
- [x] Android Workspace DTO pass-through: `assignee`, `created_by`, `updated_by` and `external_ref` survive snapshot parsing/saving and task edits without changing personal task payloads.
- [x] Signed identity handoff: private workspace HMAC key (`workspace handoff-key [--rotate]`), `flwh_...` signed short-lived payload tokens (`workspace handoff-token`), `workspace link <TOKEN|URL>` verification/expiry/active-member checks, expiring linked `me` with `linked_until`, and desktop `flowlist://link?token=...` handling. Manual `workspace me` stays non-expiring.
