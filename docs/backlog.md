# Backlog

This file is the durable source of truth for outstanding work. The user-facing
pending list now lives in `flowlist.md`; this file records the engineering
detail behind it. If a conversation mentions "the pending things", it means the
open items here and in `flowlist.md`.

Status legend: `[ ]` open, `[~]` in progress, `[?]` needs a decision, `[x]`
landed and verified.

> `flowlist.md` supersedes the unreadable Things 3 database. Keep both files in
> sync when work lands; do not treat silence as "done".

## Kanban boards (complete)

- [x] Core board model, per-board placements, filters, WIP policies, Done
      completion/reopen/repeat integration, manual ranks, pinned manual card
      membership for explicitly added/created cards (even when they later leave
      the filter), vault handling, validation, export/import/merge and undo.
- [x] CLI `flowlist board` commands and MCP board tools (see `docs/cli.md` and
      `docs/mcp.md`).
- [x] Mac GPUI board UI: sidebar Boards section, redesigned full-width
      board/column/card sheets, readable filter with live match count, column
      and card colour palettes, drag preview ghost with dimmed source and
      spring move/landing motion, keyboard routes and tooltips, swimlanes,
      card fields, WIP block override, Done completion/reopen, inspector
      integration and session persistence (`scripts/gui/board-probe.sh`).
- [x] List spring motion: task reorder (keyboard/drag), heading reorder and
      moving tasks between headings animate with the shared damped spring;
      scrolling is stable (`scripts/gui/content-motion-probe.sh`).
- [x] Android board UI: Browse boards list, create/edit/delete board with
      All/Project filter, horizontal columns with WIP counts, cards with
      colour/priority stripes and metadata, long-press drag to move across
      columns or reorder with drop indicators and edge auto-scroll, card
      move/colour/remove menu, per-column quick add and Add existing picker,
      task-inspector Boards section, add/remove column, offline outbox commands
      and labelled actions.
- [x] Android board polish: column editor (name, WIP limit/policy, colour,
      description), board-editor swimlanes (Project, Folder, Tag, Priority,
      Flag) and card-field metadata selection, with swimlane lane headings in
      columns and card metadata following the chosen fields.
- [x] Flow metrics: board-move ledger events (`board_moved`) feed a **Flow**
      report with cycle time (average/median/p90 from first column entry to
      Done), WIP aging per column from card `entered_at`, and cumulative-flow
      counts per column. Available via saved/CLI/MCP reports, the Mac Reports
      section and the built-in Flow report.

## Roadmap

The phases are worked in order. Detail for each item lives in the sections
below; this list is the current map. Platform/ecosystem gaps (cloud sync, web,
Watch/Vision, widgets, Siri/Shortcuts/Spotlight, AppleScript/Omni Automation,
multiple windows, localisation, VoiceOver and alternate icon artwork) are
intentionally outside Phase 5.

### Phase 1 — Friction fixes

- [x] Inspector fields save on `Tab` and `Enter`, then move to the next field;
      validation failures keep the editor open, and `Enter` on the last field
      ends the session. A first-time task keeps its draft state (and hides the
      Delete/Complete actions) until the whole field session ends.
- [x] Per-project review interval is editable in the New Project sheet, with
      the library default pre-filled.
- [x] Nested folders verified end to end: `folder add 'Work/Client/BigCo'`,
      `project add --folder`, the sidebar tree, indentation, and folder counts.
- [x] Toast self-dismissal verified live: it retires on its own, on click, and
      when a newer toast replaces it.
- [x] Tooltips now wait three seconds instead of about five.

### Phase 2 — Safety and containment

- [x] **Attachment website links** — http(s) attachments sit beside file paths,
      with the inspector's Add link… sheet, a link-aware row badge, the shared
      Attachments view, and `--attach` / MCP fields accepting links.
- [x] **Folder delete cascade** — deleting a folder takes its nested folders,
      their projects and tasks to Trash, after a sheet that names the folder
      and counts its projects, as one undoable step.
- [x] **Folder dragging** — folder rows drag like project rows: drop on a
      folder to nest, on LIBRARY or the empty rail to return to the root, with
      self/descendant drops rejected and one undoable move.

### Phase 3 — Recurring task series

- [x] **Auto-incrementing repeat titles** — the last number in the title
      increments on completion, with the rule's end date or count stopping the
      series; a title without a number is copied unchanged.
- [x] **Series-aware deletion** — deleting a recurring task asks whether to
      remove this occurrence or every occurrence in the series. The default is
      this occurrence, Tab or the arrow keys switch the choice, and one Undo
      restores the whole chain. `remove --series` and MCP `delete_task` with
      `series: true` expose the same behaviour.

### Phase 4 — Larger product bets

- [x] **Project sections / real headings** — project-view headings, drag
      assignment, indentation, collapse/reorder, rename/delete, undo and
      Quick Open search landed on `feat/archive-headings`. CLI/MCP and
      folder views are explicitly out of scope. Android project pages now
      render unheaded tasks above each heading in project order with collapse
      toggles and visible counts; heading editing stays on the Mac.
- [x] **Things 3-style quick capture popup** — `⌃⌥Space` opens a compact
      620×150 floating panel in the middle of the screen. The main window keeps
      its view, selection and scroll. The panel previews the parsed title and
      destination chips, files through `Store::execute`, reuses itself with the
      old text selected, and supports `Enter`, `⇧⏎`, `⌘⏎` and `Esc`. A plain
      capture always goes to the Inbox; an explicit project or due/defer date
      sends it elsewhere, and scheduled tasks leave the Inbox. The panel floats
      above normal windows when another app is in front, and `Enter`/`Esc` hand
      focus back to the previous app. Covered by
      `scripts/gui/phase4-probe.sh` and `scripts/gui/quick-capture-probe.sh`.
- [x] **Forecast calendar** — the rich month grid lives inside Forecast:
      drag-to-reschedule, keyboard day/month steps, a fold-away header chip
      and a mouse-resizable height. There is no separate Calendar perspective.
      Covered by `scripts/gui/forecast-probe.sh`.
- [x] **Plain theme** — a neutral white/near-black family and the first-run
      default. Both modes meet the same contrast contract as the other
      families. Plain also carries nine accent preset pairs, a custom
      saturation/brightness/hue picker per appearance and a system eyedropper;
      custom tones are luminance-clamped to keep the contrast contract.
- [x] **Visual design pass** — hierarchy, spacing, motion, hover/focus and
      the glass edges, verified live in every theme. Hover-only row actions,
      one illustrated empty state, prose counts, 120 ms overlay fades,
      miniature-window theme swatches and a quieter status bar.

### Phase 5 — Advanced view parity (non-platform)

Gap audit against the reference task manager (November 2026). Platform/ecosystem
integrations are tracked separately and are not part of this phase.

- [x] **Quick Open** — `⌘O` opens one palette for perspectives, folders,
      projects, tags, priorities, saved reports/boards, every Settings section
      and menu commands, plus task commands when tasks are selected. `↑`/`↓`
      move, `Return` opens or runs, `Esc` closes, and typing filters without
      opening a second search UI.
- [x] **Planned dates** — a third date field beside Due and Defer that never
      changes availability. Inspector calendar field, `planned:` / `plan:`
      quick capture, Forecast Planned Today and planned calendar days, Today
      including planned-today tasks, a Planned dates filter in the saved-view
      editor, Planned sorting and grouping, CLI `--planned`, MCP
      `planned` / `planned_at`, Android display, and distinct
      marks for Defer, Planned and Due.
- [x] **Past plans and Running tasks** — a planned date that slips stays in
      Forecast's Past section and in Today's Past plans group; one Hide past
      chip folds both carried-over groups. Forecast treats Due, Defer and
      Planned independently, calendar clicks include planned days, and work
      more than 30 days out folds under **Later**. Saved views
      can be pinned to the top of SAVED and given a custom rail icon. A shipped,
      pinned **Running tasks** view lists started work that is not due yet and can be
      edited or deleted. Saved views carry an editable description, and
      projects and views share a tabbed, searchable icon card for named icons
      and emoji. Sidebar project and folder menus have Edit sheets.
- [x] **Planned inheritance** — projects carry a planned date; actions inherit
      it through parent actions, with task/parent overrides. Today, Forecast,
      filters, grouping, sorting, calendar dots, the project inspector and the
      Edit Project sheet all use the effective date. Availability is unchanged.
- [x] **Forecast count option** — a Workflow switch counts only due items in
      the Forecast badge.
- [x] **Past and Future calendar tiles** — the collapsed Forecast strip is a
      piano-key timeline with fixed Past/Future end tiles and a paged week.
- [x] **Default wording** — Sort and Group say “Default” for the view's
      natural order/grouping instead of “View”.
- [x] **Project date constraints** — Defer, Planned and Due in the project
      sheets; actions inherit defer (start no earlier) and due (finish no
      later), effective dates drive Today/Forecast/overdue/filters/groups/sorts,
      and planned stays constraint-free.
- [x] **Strict date validation** — contradictory task dates are rejected on
      save, moves show an Adjust dates sheet, and legacy libraries are clamped
      once on open.
- [x] **Inherited date labels** — the task inspector says “Defer/Planned/Due
      with project” or “with parent” when the value is inherited.
- [x] **Date warning on every path** — inspector project assignment and
      project date edits use the Adjust dates sheet; direct date edits report
      an inline error under the field or inside the edit sheet.
- [x] **Projects in Forecast** — project rows on their due/defer/planned dates,
      above the day's task rows, with status, progress, calendar pills and
      Past/Future support.
- [x] **Full notification model** — per-type Defer/Planned/Latest Start/Due
      defaults, per-item remove/restore, relative alerts, absolute custom
      notifications, project/action-group schedules and CLI/MCP access. Per-date
      every date also carries a floating or fixed IANA-zone mode across core,
      Mac, Android, CLI and MCP.
- [x] **Batch editing** — select several tasks and edit tags, project,
      defer/planned/due, priority, flag and estimate in the inspector as one
      undo step. Strict dates make the batch atomic.
- [x] **Focus mode** — scope every perspective to one or more projects/folders.
      Cmd-click selects rows for general multi-actions and focus; a banner names
      the focus, the eye clears/restores it, and Inbox/Trash stay in the rail.
- [x] **Forecast tag and flagged contents** — a designated tag pulls undated
      actions into Forecast, flagged undated actions can be shown, and on-hold
      project deadlines already appear. Absolute custom notifications remain
      part of the alert editor rather than Forecast dates.
- [x] **Calendar events in Forecast** — read upcoming events from macOS
      Calendar and interleave them with due, planned and deferred tasks.
      Settings → Calendar enables it, lists every calendar with a show/hide
      switch, and keeps access read-only and per-device.
- [x] **Nested perspective rules** — the shared contents tree: nested
      All / Any / None groups, the full rule catalogue, date ranges, tag and
      project status, comments, turning rules off, drag reordering, and the
      same evaluator on the Mac and the phone.
- [x] **Project-level custom perspectives** — matching projects can group by
      folder, project, review date or a project-level date (due, defer,
      planned, added, changed), with project sorting by name, dates or library
      order. Each project keeps its header and its matching actions nest
      underneath. The shared Presentation section and `perspective add`
      expose the two controls.
- [x] **Default and shared row layout** — Settings → Appearance picks Fluid
      or Columns for a new view, or shares one layout (mode, density, fields,
      columns, order, widths, pins) across every view. Button titles moved
      beside it. Column pins keep chosen columns when the pane narrows; other
      columns auto-hide from the right and return when there is room.
- [x] **Configurable row layout** — two per-perspective modes in the Mac
      **Layout** menu. **Fluid** keeps rows and lets each view choose
      Comfortable or Compact density and hide project, dates, tags, estimate,
      checklist, attachments, repeat or the flag; the title, completion
      circle, subtask chevron and drag targets stay. **Columns** puts each
      task on one line with Project, Tags, Due and Flag by default, optional
      Defer, Planned, Estimate and Subtasks columns, and widths fitted to the
      window and inspector. Both modes and every checkbox persist in the Mac
      session per view.
- [x] **Columns layout polish** — the Columns header drags to reorder with a
      highlighted target and edge marker, the divider between cells drags to
      resize (per view), and Due, Defer, Planned and Flag edit straight in the
      cell. Headers and values are centered (dates included), each row
      has a draggable leading divider and none trailing, the header pins above
      a long scroll, and clicking a header highlights its column. Widths
      survive a relaunch and scale with the pane when the inspector opens or
      closes; narrow windows scale the set instead of clipping a column.
- [x] **Rich notes** — headings, bold, italics, strikethrough, underline,
      inline code, lists, quotes and inline images. The inspector preview edits
      in place with no toolbar, and **Full view** continues the same buffer in
      a centered, opaque, borderless editor with **Edit/Read** modes, a
      **Preview** chip left of them (off by default), adjustable persisted text
      size, word/character counts, reading time and note Undo/Redo. Toolbar
      icons carry titles underneath. Long notes and images are capped in the
      inspector. Lists indent compactly at the top level; nested numbered
      levels restart at letters, then roman markers. Settings → Workflow has separate switches for
      colored notes and colored inspector Markdown. Enter continues lists and quotes, Tab indents, and Markdown
      shortcuts format. Images and links stay in Attachments; a pasted link,
      existing file path or copied image attaches, and images also insert an
      inline reference. Android renders the same Markdown subset in project
      pages and due-now details, with live previews under rich notes in task
      and project editors while notes stay editable as Markdown source.
- [x] **Advanced repeat schedules** — minute/hour intervals, nth weekday of a
      month and the last weekend day are in the shared model, the CLI/MCP parser
      and both repeat editors. A sub-day rule needs a clock time on its due or
      defer date: picking one on a date-only task is rejected with a message
      that names that date, never promoted to a guessed time. Both editors still
      cover the day/week/month/year model and the due/defer and
      assigned/completion choices.
- [x] **Nearby map** — landed for Mac (`nearby_map.rs`: MapKit snapshot,
      pins per located tag with nearby-task counts, selection sync, pan/zoom,
      light/dark appearance and schematic rings + keyed provider fallback) and
      Android (MapLibre street map plus offline Compose Radar map, selection
      sync, search and saved provider choice).
- [x] **Review calendar** — a compact month grid beside the queue marks each
      project's next review; clicking a day filters the list, dragging a
      project onto a day reschedules its review, archived projects stay out,
      and its open state and dragged width persist in the session.
- [x] **Archive and resolved-item cleanup** — delete warnings, the 30-day
      Clean up actions and the separate compacted archive database are in
      place. Old archived projects and completed tasks move into `archive.json`
      (with folder, tag and project-path snapshots) instead of Trash; the
      Archive view lists compacted projects and tasks with Restore/Delete, and
      `flowlist archive` / MCP archive tools list, search, compact, restore and
      delete. Compact/restore/delete are undoable; exports bundle the archive.
      The 30-day cleanup rules now compact into that database.

### CLI polish (filed 2026-12-02, completed 2026-12-03)

Tracked as eleven tasks in Flowlist/CLI & MCP (closed after the last one). The
command layer already shares every operation with the GUI and MCP, so this was
about how results read and compose.

- [x] `--format text|table|tsv|json` with `--tidy`, `--columns` and presets:
      TTY/`COLUMNS`-aware, content-sized boxed grid, ellipsized cells.
- [x] Scriptable output: `--ids-only`, `-q/--quiet`, `--count`, `NO_COLOR`,
      `--color=auto|always|never`.
- [x] `flowlist paste` / `add --stdin`: the `⌘⇧V` outline tree from a pipe.
- [x] `flowlist log`: the change history with the current undo position and
      revisions.
- [x] `flowlist agenda`: overdue, due today and planned today in one view.
- [x] `flowlist calendar`: multi-month grid with `@ ! ~ * .` markers and JSON.
- [x] Shell completions generated from clap, plus `completions --install`.
- [x] Exit codes: 2 for usage/validation, 1 for runtime.
- [x] `stats`: compact bars per project and due bucket.
- [x] Group headings render as headings in text, table and TSV.
- [x] A closed pipe (`| head`) ends with SIGPIPE instead of a panic.

### Cross-platform port (filed 2026-12-03)

Shared work lives in **Flowlist/Cross-platform**: the CI matrix, platform
capability traits, ICS calendar source, map provider and cache policy, and the
cross-platform PDF renderer.

**Flowlist/Windows** owns the CLI/PowerShell work, the first GUI build,
notifications and full-screen reminders, quick capture, DWM vibrancy,
installer/update/uninstall/startup, and optional Outlook calendars.

**Flowlist/Linux** owns the CLI/packaging checks, the first GUI build,
D-Bus notifications and full-screen reminders, quick capture and the X11 or
portal hotkey, desktop integration and AppImage packaging, translucency,
Evolution calendars and the schematic Nearby map.

Guiding rules: everything stays local-first — map and calendar are optional
enrichment; MapKit imagery is never persisted to disk; GUI probes stay local
while CI owns build and test.

### Phase 6 — Android parity and reminder polish

- [x] **Local-first Android with optional Mac sync** — the phone always keeps
      its own library; pairing a Mac from welcome or Settings → Connection is
      optional. Phone edits apply through the local core at once and queue for
      the Mac while offline; Mac edits pull in when its revision moves; first
      pairing with data on both sides asks merge / use Mac / use phone; old
      companion sessions migrate to local mirrors; disconnecting keeps the
      phone library and works standalone.
- [x] **Reminder staleness on an idle phone** — the alarm and the reminder
      activity now check the shared dismissal list and the cached task before
      taking the screen, so a Mac complete or snooze can no longer leave an
      already-handled alarm to fire.
- [x] **Overlay permission onboarding** — turning on Full-screen reminders now
      opens **Display over other apps** when the permission is missing.
- [x] **Reminder notification actions** — the alarm card now carries Dismiss
      and Snooze buttons. Snooze uses the saved length, reschedules the alarm,
      dismisses the other device and closes the reminder.
- [x] **Simultaneous reminders** — tasks due together merge into one card
      that says how many are due, with a read-only **View all** list, **Open
      Flowlist** for a Due now page inside the app, and one **Dismiss all**
      button. Later alarms stay silent and there is no per-task marking on the
      batch card.
- [x] **Media pause stays FSR-only** — the Pause media switch applies to
      full-screen reminders only; regular due summaries never take audio focus.
      There is no per-reminder override.
- [x] **Android docs refresh** — `android/README.md` now names Tomato as the
      default theme, explains independent light and dark families, and
      describes the overlay reminder, media pause, snooze and cross-device
      dismissal.
- [x] **Project completion mode** — the Android project editor now toggles
      **Complete with last action**. The shared command layer applies it, so
      the phone and Mac agree.
- [x] **Project archive controls** — the Android project editor has an
      **Archived** switch, the row action now archives instead of marking the
      project Done, and Settings → Library has the Mac's **Archive closed
      projects** choice.
- [x] **Stalled and On Hold projects** — dim and reject completion for On Hold
      projects, mark stalled projects in the drawer, and reveal a project's
      completed roots behind a Completed (n) row.
- [x] **Sequential blocking in the Android task list** — the task editor dims
      children after the first incomplete one and the command layer refuses the
      tick, but the main list still looks normal and only reports the refusal in
      a snackbar. Dim and lock blocked rows there too, with the blocker on the
      row.
- [x] **Single-action list behaviour on Android** — tasks in a Single action
      project still show the Parallel / Sequential / One-off chips and subtask
      controls; hide them to match the Mac inspector, where single-action lists
      have no steps.
- [x] **Focus mode** — the drawer has a Focus row opening a project/folder
      picker. Focus scopes every perspective, count, project/folder list and
      search through a focused library view; a full-width banner below the
      header names the focused projects/folders with a clear button, and the
      choice is remembered per device.
- [x] **Calendar events in Forecast** — Settings → Calendar asks for
      read-only calendar access, lists each calendar with a show switch, and
      Forecast shows the phone's events under the month grid and in Agenda,
      included in the day and month counts. All-day events keep their UTC
      date; timed events show their local time range.
- [x] **Project rows in saved views** — saved views evaluate project rules
      with the Mac semantics and render matching projects as tappable rows
      above the tasks. Project grouping by project, folder, due/defer/planned
      date, next review, added or changed nests matching actions under each
      project, the editor exposes project group/sort controls, remaining tasks
      keep their normal groups, hide-empty views count matching projects, and
      the drawer scrolls on short screens.
- [x] **Saved-view Simple and Comprehensive tabs** — the editor now has
      Simple and Comprehensive tabs. Simple keeps the checkbox and pop-up
      form; Comprehensive edits a nested All / Any / None rule tree with
      add/edit/remove for conditions, comments and groups, and preserves
      turned-off or unknown rules. New views open on Simple, views with
      advanced rules open on Comprehensive, switching tabs translates the
      filter (with a warning when Simple would simplify advanced rules), and
      the last tab used is remembered per saved view in device preferences.
- [x] **Planned dates** — the task editor now edits the Mac's third date
      alongside due and defer, the row shows it as **Plan …**, and the value
      round-trips through `update_task`.
- [x] **Full repeat editor** — both editors now share the interval, fixed
      versus after-completion, due-again versus defer-another, the weekday
      strip for day-based rules, and the end as never, a date or a count.
      The completed count and weekdays are preserved while editing, and one
      summary line folds in the done count and the projected last date for
      fixed schedules.
- [x] **Per-item notifications** — task and project editors now have a
      Notifications section: applicable default reminders (Defer, Planned,
      Latest Start, Due) can be turned off per item and restored, relative
      alerts can be added against due, defer or planned dates, and absolute
      custom times use the date/time sheet. Settings → Notifications adds an
      Item notifications toggle plus the global default switches. Alarms are
      rebuilt from the shared rules (effective dates, tags, location, removed
      defaults, alerts, custom times, open items only) on every library change
      and boot, post on the Item reminders channel, and stand down for
      completed, deleted or cross-device dismissed items.
- [x] **Project dates, tags and dashboard** — the Android project editor now
      edits due/defer/planned dates and project tags, and the project page
      shows status, type, review, progress, dates and notes.
- [x] **Project attachments** — the Android project editor lists project
      files and links, adds files through the upload path used by the task
      editor, adds named links, and removes either before saving.
- [x] **Project pages** — projects open as full pages with a back arrow, a
      status/review/progress banner, in-project search, sort and grouping,
      **Completed** and **Available** filters, and project-aware capture.
- [x] **Folder cells** — tapping anywhere on a folder row folds or opens it,
      not only its chevron.
- [x] **Convert task to project** — the task editor's **Convert to project**
      and the Mac Organize menu/shortcut (`⇧⌘M`) turn the task and its
      subtasks into a project in one undoable step, keeping the folder, notes,
      tags, due/defer/planned dates, flag, reminder settings, attachments and
      checklist as project tasks. The new project opens immediately.
- [x] **Batch edit fields** — select mode's pencil opens **Batch edit** for
      project, add/remove tags, due/defer/planned, priority, flag and estimate.
      Only filled fields apply, tag paths keep their parents, and the whole
      edit is one undoable step.
- [x] **Drag into projects, tags and sibling positions** — dropping on the
      top or bottom edge of a task places it before or after that sibling,
      including subtasks in manual order; the middle still nests. A drop shelf
      appears while dragging with Inbox, project and tag targets plus
      choosers, so projects and tags are reachable without the Mac sidebar.
- [x] **Built-in view filters** — the header filter menu adds **Available
      only** and All/High/Medium/Low priority filters to Inbox, Today,
      Forecast, the task-based More lists, saved views and project pages.
- [x] **Grouping for built-in views** — Inbox, Today and the task-based More
      lists group by project, folder, tag, due, defer, priority, flag,
      estimate, added or completed. Project, group, priority and availability
      choices are remembered per view.
- [x] **Forecast depth** — Forecast shows due, defer and planned dates with a
      **Due only** toggle and a **Planned** toggle; project deadlines appear as
      project rows above each day; Settings → Library → **Forecast** picks the
      undated tag and flagged option; and a task dragged onto a month or week
      cell moves its due date there, keeping its clock time.
- [x] **Saved-view options** — the Android editor edits a view's pin, glyph
      (named icon or emoji) and description. Pinned views sit above **Saved**,
      use the pin glyph by default, and appear in the tablet rail. Settings →
      Library → **Hide empty views** hides unpinned views with no matches.
- [x] **Drawer visibility** — Settings → **Drawer** hides built-in rows and
      saved views, switches the Perspectives and Saved sections off, and
      toggles each row's count. Inbox, Today and Trash stay visible; the
      bottom bar and tablet rail follow the same hidden set.
- [x] **Task row icons** — the row metadata draws the Mac's defer mark before
      an upcoming defer date and the repeat arrow before the rule summary, so
      both stay on the single metadata line and ellipsize with the rest.
- [x] **Row metadata toggle** — Settings → Tasks → **Rows** hides the project,
      date, tag and count line under task titles. This is Android's own
      metadata switch; the Mac has the per-view **Layout** menu instead.
- [x] **Separate light and dark backgrounds** — Appearance → Background can
      keep a light and a dark wallpaper. Shared stays the default; turning the
      switch on carries the current photo into both slots, and the app and
      full-screen reminder follow the active appearance.
- [x] **Import and export parity** — Settings → Library → Backup exports
      Flowlist JSON and TaskPaper, imports JSON backups/Mac exports with a
      merge-or-replace choice, TaskPaper, and `.eml` messages as tasks.
- [x] **Android interaction and layout polish** — long-press selects tasks and
      opens the selection bar instead of dragging; selection Move uses a
      searchable project picker plus heading picker; task inspector has Info
      (set fields only) and Edit tabs; full-screen notes is rebuilt and the
      normal notes toolbar wraps instead of hiding icons; Forecast month
      switching animates and shows adjacent-month dates; single-line task rows
      no longer reserve a second line.
- [x] **Android build readiness** — Android builds against API 36
      (`compileSdk`/`targetSdk` 36, AGP 8.10.1), packages 64-bit-only native
      libraries, and both native libraries are 16 KB page aligned.
      `scripts/release.sh` signs the sideloaded release APK. Privacy policy
      text is drafted in `docs/android-privacy.md`.
- [x] **Android layout and design overhaul** — replaced the old list-style
      shell with a layout pass built around a calm layered canvas, Manrope
      typography and Material 3 Expressive surfaces. The main header is an
      editorial title stack (accent overline, responsive large title, menu
      circle and separate circular Search and View buttons). View opens a View
      options sheet with Sort, Group, Available only, Priority, Select and
      Reset; the main screen stays free of a persistent icon row and only shows
      one slim summary pill when a non-default sort/group/filter is active,
      with a one-tap clear button.
      Task rows are compact rounded tonal cards (54dp minimum, 24dp check rings,
      tighter 12dp side padding) with plain letter-spaced section headers (no
      accent dashes); the bottom navigation is a floating custom dock with icon
      pills and animated selection; capture is an extended New task FAB.
      Settings home is a two-column bento grid of tonal tiles, section pages
      move their titles outside cards, and the drawer uses icon tiles, a tonal
      Focus card and clean section labels. Library projects are compact rows
      (38dp icon tile, one metadata line; progress bars stay on the project
      page) with folders collapsed by default. Forecast is kept quiet: the
      top row is just the Month/Agenda switch; Planned dates, Due dates only
      and (only when calendar access is granted) Calendar events live in the
      top-right View options sheet under a Forecast section (Planned stays
      visible but disabled with an explanation while Due only is on, and Reset
      view options applies all changes atomically). The tonal calendar card has previous/next arrows
      flanking the month title (weeks when collapsed, months when expanded),
      plain-text Show week/Show month around the drag handle, dots instead of
      day counts, a simple filled selected day with no count, and one spring
      progress for height and crossfade; the week strip pages into past weeks.
      Today stays hidden while the selected day is today and appears after
      another date is selected. The day heading is a quiet sentence-case date
      with no count badge, and single-section days skip the extra Tasks label;
      Agenda day headers use the same quiet headings and group-label rule.
      Bottom dock press feedback uses the same tonal icon pill as the selected
      state instead of a mismatched ripple, and saved perspective overflow
      menus include direct Pin to top / Unpin from top actions alongside the
      editor switch. View options use compact Sort / Group / Priority dropdown
      rows instead of pill grids, and the shared dropdown field/menu is slim
      (38dp rows and 36dp content-width menu items anchored at the chevron). The Inbox zero and Today
      empty states use soft editorial illustrations directly on the canvas
      (a larger, detailed quiet morning desk by a curtained window with
      notebook, mug on a coaster, plant and pencil, switching its sun for a
      crescent moon and stars in dark mode; an open paper tray with a coral
      paper plane). Forecast (desk calendar), Browse (folder stack), Flagged
      (pennant on a hill), Review (hourglass), Completed (stamped check
      sheet), Archive (storage box), Tags (paper tags with coral string),
      Nearby (folded map with pin) and Attachments (envelope with photo and
      coral paperclip) share the same editorial ink-and-fill art and are
      vertically centred like Inbox/Today; Changed and Priorities stay quiet
      text. Trash uses the same editorial family with a waste-bin illustration
      and rounded card rows with a labelled actions menu, a swipe hint and
      Restore/Delete buttons when swipes are off. Archive rows use opaque cards
      with actions shown while swiping. Settings home shows only the
      Settings title (no Preferences overline, menu or search button) and the
      sidebar cannot be swiped or opened from inside Settings. Mist dark mode
      uses a seafoam teal accent matching light mode rather than blue. The New task FAB shrinks to a round `+` only when
      the list actually consumes downward scroll (non-scrollable views keep it
      extended) and returns to extended on consumed upward scroll or view
      changes. Estimate values display as `45m`, `1h 30m`,
      `5h` in tasks, details, rule summaries and the editor (`300` shows `= 5h`).
      Task and project editors use single-row dropdown selectors (Repeat,
      Priority, Subtask mode, Folder, Type, Status), one Add attachment menu
      (file/link) and one Add reminder menu (relative alert/custom time, with
      relative-to and timing dropdowns), and a primary Save plus a More
      overflow holding Convert to project, Move to Trash, Delete whole series
      or Delete project. Sheets sit below the status bar and dialogs use
      all-round corners; notification checkboxes have extra breathing room;
      field-toned date rows, tonal chips, pill buttons and outside labels.
      **Project icons are now
      generated from the exact Lucide paths the Mac draws** (`ProjectIcons.kt`),
      so every named project icon (including Apple vs leaf) matches across
      platforms. Notes use one shared `NoteEditor`: an empty note shows an
      **Add note** button instead of an empty text box, existing notes open as
      a rendered card with a Write/Preview toggle, and Write mode has a compact
      formatting toolbar so raw Markdown and rendered copy are never shown
      together. Tags are chosen from a searchable `TagPickerSheet` (multi or
      single select) instead of walls of chips in task, project, batch and
      perspective editors and Settings' Forecast-tag field. Added the bundled
      Manrope variable font (SIL OFL, `android/third_party/Manrope-OFL.txt`) and
      derived each family's tinted canvas/raised card/field/sheet hierarchy.
      Verified in light and dark Tomato, Plain in light mode, on the 320dp
      emulator across Today (task swipe), Forecast (week + expanded month),
      Library, project pages/editors, Settings home/sections, drawer, task
      editor, note preview/write modes, tag picker search/selection, icon
      picker and welcome screens.

## Android ↔ Mac parity gaps (queued 17 Dec 2026)

Follow-up from the Android ↔ Mac gap audit. Priorities for the next pass:

- [x] **Locked folders and projects (vault)** — Android now has vault setup,
      lock/unlock, recovery key, quick unlock with a saved key and locked
      placeholder handling through the shared local core.
- [x] **Project headings editing** — Android adds, renames, deletes and moves
      project headings up/down, and the task editor assigns a heading.
- [x] **Import/export parity** — Android exports/imports JSON and TaskPaper,
      chooses merge vs replace, and imports `.eml` messages as tasks.
- [x] **Archive / Completed cleanup automation** — Android has per-device
      cleanup day rules with scheduled daily runs and Run now.
- [x] **Review calendar panel** — Android Review pairs the queue with a compact
      month grid, day selection and reschedule controls.
- [x] **Android note editor extras** — note text-size setting, word/character
      counts and reading time, in-note Undo/Redo, expanded full-screen note
      view, wrapped formatting toolbar and note colour settings.
- [x] **Freeform custom accent picker** — Android has the saturation/brightness
      square and hue strip per appearance (phone skips the screen-sampling
      eyedropper).
- [x] **Layout customisation (phone-appropriate subset)** — Android offers
      compact row density and per-field metadata toggles; Mac-only Columns
      layout stays desktop-only.
- [x] **Latest Start as a rule-tree filter key** — `DateField::LatestStart`
      works in Has date and Date in range rules on Mac and Android, and in
      filter expressions (`latest_start:today`, `latest_start.between(...)`),
      using the derived due-minus-estimate date; projects have no latest start.
- [x] **Per-date time zones** — every stamp now carries either a floating
      wall-clock time or a fixed IANA-zone instant. Legacy dates migrate to
      fixed instants in the current zone; Mac and Android date pickers switch
      between **Floating** and **Fixed**, quick entry/CLI/MCP accept an IANA zone
      suffix (for example `2026-12-20 09:00 America/New_York`), and reminders,
      repeats, Forecast and sorts honor each date's mode.

## Interaction polish

- [x] **Toast self-dismissal** — verified in a running window: a toast retires
      on its own after about 2.6 seconds, on click, and when a newer toast
      replaces it. The replacement restarts the timer.
- [x] **Inspector Tab / Enter** — `Tab` and `Enter` save the current field and
      move to the next one. Validation keeps the field open on error, and
      `Enter` on the last field finishes the session. Fields no longer save the
      whole task and kick the focus back to Content.
- [x] **Per-project review interval** — the New Project sheet carries a Review
      every (days) field, pre-filled from `Settings.default_review_days`, and
      `CreateProject` stores it per project. The inspector already shows each
      project's cadence.
- [x] **Nested folders** — `folder add 'Work/Client/BigCo'` and
      `project add --folder 'Work/Client/BigCo'` round-trip through the CLI,
      and the GUI indents folders and projects one step per level. Verified in
      a live window at three levels.
- [x] **Project completion tick** — a sidebar project with tasks but no open
      ones shows a tick instead of 0, and any open task restores the count.
      A new project keeps its 0 until it has a task.
- [x] **Rename text selection** — rename sheets select the whole name on
      open, so typing replaces it and one key clears it. Sheet fields accept a
      click for the caret and a drag for a selection, with the layout mapped
      from a transparent copy of the field text.
- [x] **Focus after delete** — deleting selected task(s) selects the row that
      took their place, or the previous row at the end of the list. Works in
      Trash too, where delete is permanent.

## Data model and features

- [x] **Trash** — tasks are soft-deleted into a ninth built-in perspective,
      restored with `r`/Restore, purged with Delete forever, and auto-emptied
      after `trash_retention_days` (0 keeps forever). See Settings.
- [x] **Priorities** — optional High / Medium / Low on tasks, with a coloured
      row mark, inspector chips, a global priority filter in every view,
      sidebar rows, and CLI/MCP support.
- [x] **Project types** — parallel, sequential and single-action
      projects, chosen in the New Project sheet and cycled from the project
      banner. Legacy `sequential` files still map to the sequential kind.
- [x] **Container-type polish** — task subtrees now carry a
      parallel/sequential type, exposed as chips in the inspector.
- [x] **Inbox means unscheduled** — a root task with no project and no due or
      defer date is in the Inbox. Adding a date moves it to Today or Forecast,
      clearing the dates files it back, and the sidebar badge and `stats`
      counter both treat a scheduled root as out of the Inbox. Quick captures
      no longer inherit the last view's project, tag, priority or forecast
      date.
- [x] **Forecast date selection** — clicking a calendar date shows that day's
      due/deferred tasks; click again or press `\` to clear. `[`/`]` step a day,
      `{`/`}` step a month.
- [x] **Due/Defer date pickers** — the inspector's date fields carry a
      calendar icon that opens a month grid. A picked day is applied through
      `UpdateTask`; Today, Clear and keyboard navigation are included.
- [x] **Time picker** — the date popover has a Time row: All day toggles a
      time on or off at the library default, −/+ step 15 minutes, and `A`,
      `[`/`]`, `{`/`}` do the same from the keyboard. A picked day writes the
      staged time, or a date-only stamp when the row is all-day.
- [x] **Forecast calendar display** — one full-width month, no month-count or
      width choices. The content header carries a Calendar chip that folds the
      grid away, and the bottom grip (or `-` / `=`) resizes it; the fold and
      height live in the session, so the layout survives a relaunch.
- [x] **Project drag into folders** — project rows drag onto folder rows, or
      onto the LIBRARY heading or empty space under the tree to return to the
      root. The hovered folder or heading highlights during the drag, and a
      post-drop background tick forces the repaint that mouse-up misses. A
      drop onto the current folder or root is a no-op. Drops use
      `Command::MoveProject`, so they are undoable and shared with the CLI.
      The GUI test state exposes every sidebar row's painted box, its name
      start, the empty-folder note and the live drag target for the probe.
- [x] **Nested sidebar indentation** — folder contents step right once per
      level, including projects and subfolders, and an empty folder's note
      says “Empty” aligned with the names instead of reading like a heading.
- [x] **Changed hides completed tasks** — the query and the sidebar badge both
      filter out completed tasks; undo brings the row and the count back.
- [x] **Android client** — a Compose remote for the Mac library with an offline
      outbox, full task editing, themes, a home-screen widget and due reminders.
      See `android/README.md`.
- [x] **QR pairing** — Settings → Mobile draws a QR carrying every Mac address
      and the live pairing code; the phone scans it and tries each address in
      order, so a LAN address can fall through to Tailscale.
- [x] **Android share-sheet capture** — text opens the capture sheet
      prefilled; a shared URL or file asks whether to start a new task or join
      an existing one, then attaches the link or upload. Link rows show the
      site's favicon.
- [x] **Android row touch target** — the whole task cell shows the press
      ripple; the circle, chevron and selection controls keep their actions.
- [x] **Android project editing** — type, notes and review interval join name,
      folder and status, matching the Mac inspector and New Project sheet.
- [x] **Android attachment previews** — images and PDFs open in a card; PDFs
      page with previous/next, and Open externally remains.
- [x] **Mac link favicons** — link rows use the host's own favicon, cached per
      session, with the chain icon as fallback.
- [x] **Android undo/redo** — the drawer shows the next action for Undo and
      Redo, backed by the Mac's shared history through `/api/v1/undo` and
      `/redo`.
- [x] **Android project icons** — the Mac's ten-icon set is selectable in the
      project editor and painted on Browse rows.
- [x] **Android tag status** — Available, Blocked and On Hold are editable in
      the tag sheet, inherit to child tags, and mark affected tasks as blocked.
- [x] **Perspective estimate filter and header sort** — Mac and Android
      perspective editors accept minimum and maximum estimate minutes. Every
      Android task perspective also has a header sort menu covering Manual,
      Due, Defer, Name, Priority, Flagged, Estimate, Created and Completed.
      Date sorts show Today/Yesterday/date section headings.
- [x] **Android attachment and favicon parity** — Attachments only lists open
      tasks. Date sorts show section headings. Link favicons try the common
      paths with a browser user agent and decode PNG entries inside ICO files,
      which Android's BitmapFactory cannot read directly.
- [x] **Android multi-select perspectives** — Projects, tags, priorities and
      due windows can each be OR-ed as multi-select sets.
- [x] **Priority section headings** — sorting by priority groups Android task
      lists under High/Medium/Low/No priority headings.
- [x] **Project completion mode** — a project can complete with its last open
      task or stay active for a manual Done; single-action lists stay manual.
      The inspector, CLI, MCP and project JSON carry the setting.
- [x] **Focus-aware rail counts** — Inbox, priority, tag, folder, project and
      saved-view counts respect the active focus. Settings → Workflow → Focus
      chooses grey out (dim unrelated perspectives, saved views, priorities,
      folders, projects and tags; clicking one toasts why it is unavailable) or
      hide them until focus clears.
- [x] **Stalled projects and completed work** — an active project with no open
      tasks shows no rail badge; the project pane says “All caught up — no
      active tasks.” Completed roots can be revealed with a Completed (n) row
      under their own heading.
- [x] **On Hold lockout** — an On Hold project shows a pause marker, dims its
      tasks and subtasks, disables their checkboxes and rejects completion
      until the project becomes active.
- [x] **Project archive** — a separate archive flag with an inspector icon and
      right-click actions. Folder menus archive every project inside them.
      Settings → Workflow controls automatic archiving of Done and Dropped
      projects; when off they stay visible with a tick or ×. CLI
      `project archive` / `folder archive` and MCP `archive_projects` /
      `archive_folder` / `update_project.archived` share the same flag.
- [x] **Currency project icons** — dollar, rupee, euro, pound, yen, won, ruble,
      bitcoin, franc and lira, shared with the phone picker.
- [x] **Mac completion clears the inspector** — completing a task clears the
      selection and closes the field editor.
- [x] **Mac multi-select perspective filters** — projects, tags, due and defer
      values toggle with checkboxes, and estimate min/max sit side by side.
- [x] **Checkbox multi-select on Android** — perspective multi-select menus use
      checkboxes rather than single check marks.
- [x] **Independent light and dark themes on Android** — Appearance shows a
      light-theme row and a dark-theme row, each with its own family. Tomato is
      the new name for the former Todoist palette, and old saves that still say
      `todoist` load as Tomato.
- [x] **Counts on every Android drawer row** — built-in perspectives and saved
      views show their task count when it is non-zero; zero counts stay hidden.
      Tags and Nearby count tasks, not the tags themselves, and an empty saved
      view leaves the slot blank.
- [x] **Mac saved perspective badges** — the rail shows a saved view's open
      count only when it is non-zero; empty views leave the slot blank.
- [x] **Mac sidebar matrix** — Settings → Sidebar is a collapsible table of
      every perspective, priority, folder, project, saved view and tag, with
      side-by-side Hide and Hide count boxes and item names indented under each
      heading. Every heading starts collapsed; opening one closes the rest. A
      tick means hidden, hiding a row greys out its count box, and the hidden
      name is struck through. Inbox, Today and Trash have no Hide box at all.
      Count choices materialise the old quiet defaults on the first visit, so
      upgrading does not flood the rail with numbers.
- [x] **Resizable Settings sheet** — the sheet opens at a fixed size, can be
      resized from a bottom-right grip, and shows a Zed-style thin scrollbar
      when the body no longer fits. The thumb tracks the pointer exactly, the
      track jumps to a click, and the corner grip uses the correct diagonal
      resize cursor.
- [x] **Non-Tomato warning yellow** — Plain, Paper, Mist, Catppuccin, Nord,
      Gruvbox, Dracula, Tokyo Night, Vesper, Graphite and Midnight use a clear
      gold (#C69214) in light mode and bright yellow (#FACC15) in dark mode for
      warnings and medium priority. Tomato keeps its orange.
- [x] **Non-Tomato danger red** — the same families use a vivid red (#DC4C3E
      light, #FF7066 dark) for high priority and destructive actions instead of
      their muted per-family reds.
- [x] **Mac priority signals** — high and medium task circles use the same
      vivid red/yellow pair across every Mac theme, and priority rings are 2 px
      instead of 1 px so the colour reads more clearly.
- [x] **Mac Forecast week strip** — the Calendar chip hides and restores the
      calendar, remembering whether it was the week strip or the full month.
      Hiding clears any picked day, so the list always returns to the full
      agenda. In the strip, clicking the selected day again also clears the
      filter. The current-week strip remembers its week, moves one Monday-first
      week at a time (forward only), and switches to the unchanged full month
      from the month chevron; the full month's chevron folds back to the strip.
      Taller day cells keep the number and count clear of the edges, and the
      full month keeps its resize grip.
- [x] **Todoist-style Forecast calendar** — the month view opens on a
      forward-only week strip starting with the current week, with breathing
      room below the month name and its chevron. The bottom pill drags to
      expand/collapse the full month grid with a smooth height/fade animation.
      The full grid scrolls with the task list, keeps Today and the month
      arrows, and allows moving backwards.
- [x] **Trash swipe actions** — trash rows use right-swipe to restore and
      left-swipe to delete instead of two buttons. Settings → Tasks → Trash
      swipes can swap the sides or turn swipes off, which restores the
      buttons. Permanent delete still asks first.
- [x] **Android sort per view** — Inbox, Today, Forecast and every sortable
      destination keep their own sort instead of sharing one global order.
- [x] **Widget quick add stays floating** — the widget’s + button opens its
      capture card in its own task, so a background app is not dragged to the
      foreground underneath it.
- [x] **Expanded project icons** — the Mac and Android pickers share 54
      project icons: the original ten plus the Reddit/Todoist-style set
      (travel, sport, food, study, health, home life, media, people, tools and
      nature).
- [x] **Chevron hit target** — the one-circle gap between a task's subtask
      chevron and its flag is part of the expand/collapse target, so the small
      chevron is easier to hit.
- [x] **No-project heading** — grouping a saved perspective by project calls
      projectless tasks "No project" instead of pretending they belong to an
      Inbox group.
- [x] **Android widget theme refresh** — changing the app theme now updates
      every placed widget immediately; it no longer waits for the widget
      options sheet to be opened and saved.
- [x] **Mac and Android step modes** — Parallel and Sequential list only
      child tasks; One-off lists only checklist steps. Sequential dims every
      child after the first incomplete one and refuses to tick it. Switching
      to one-off warns before converting children into steps and dropping their
      task-only details; switching back restores the steps as subtasks. Every
      Mac child row keeps Separate and a Close (×) delete control.
- [x] **Mac task-row icon cluster** — the order is circle, title, subtask
      chevron, flag. The title starts just after the circle, the chevron sits
      immediately beside the title, and the flag sits one circle width after
      the chevron (or after the title when there is no chevron).
- [x] **Inspector subtask spacing** — the Parallel/Sequential/One-off chips,
      the subtask or one-off rows, and the add field now have extra breathing
      room between them.
- [x] **Inspector text editing** — Title, Notes, the add-subtask field and the
      sheet fields accept mouse placement, double-click word selection,
      triple-click select-all and drag selection. The caret is a thin overlay
      instead of an inserted block glyph, so it no longer leaves a wide blank
      cell to its right or shifts the text after it.
- [x] **Mac window lifecycle** — ⌘Q is bound to Quit (and appears in a small
      Flowlist app menu), double-clicking the drag handle zooms the window, and
      closing the red button then clicking the Dock icon rebuilds the window
      instead of leaving a windowless app behind.
- [x] **Attachment row selection** — the whole Attachments row selects,
      including its padding and empty space, and Attachments supports the same
      bulk select mode as the other task lists.
- [x] **Attachment headings** — only Attachments uses the coloured headings:
      date headings in the theme accent and priorities in red/amber/blue. No
      priority or a missing date is a filled badge, which inverts to white with
      grey text in dark mode. Other views keep quiet grey headings, and groups
      leave a clear gap between sections.
- [x] **Forecast month controls** — the month heading and its Today/arrow
      controls appear only in Month mode, underneath the heading. Today aligns
      with the month name, and the arrows have larger, separated touch targets.
      Agenda hides them.
- [x] **Select-mode toggle** — the checklist button enters select mode and
      becomes a close button; pressing it again leaves select mode.
- [x] **Forecast pill spacing** — the Month/Agenda pills have roomier padding
      and a wider selected pill, with more space between the selector and the
      month name. Selected day cells are slightly taller so the date pill has
      breathing room.
- [x] **Scrollable Forecast month** — the month grid, weekday header and the
      selected day's tasks share one scroll, so the calendar can move up and
      leave the task list the rest of the screen.
- [x] **Perspective sheet inset** — the New perspective card itself starts
      below the Android status bar, not just its contents.
- [x] **Perspective editor parity** — Mac and Android now offer the same
      filters (text, Inbox only, Flagged only, status, projects, tags with
      child tags, priorities, due/defer windows and estimate), the same
      grouping options, and the same sort list including priority.
- [x] **Android history disclosure** — Undo and Redo fold under a History
      heading and stay collapsed by default.
- [x] **Mac wrapping title editor** — the inspector title edits in a wrapping
      field so a long title keeps its caret visible. Covered by
      `scripts/gui/title-editor-probe.sh`.
- [x] **Empty widget illustration** — a light/dark 2D checklist drawing replaces
      the plain empty-state text.
- [x] **Translucent phone bottom bar** — a translucent surface and hairline
      divider replace the solid bar.
- [x] **Joined Mac task rows** — the per-row drag spacer is gone, so consecutive
      top-level rows touch; metadata keeps normal gaps and still wraps.
- [x] **Widget theme, icon and picker preview** — “Follow app” tracks the app’s
      light/dark choice, the header icon follows the chosen launcher icon, and
      the widget picker shows a real preview.
- [x] **Widget day/night colours** — RemoteViews carries both palettes, so
      device theme changes apply without waking the app.
- [x] **Geotag notification channel** — geotag arrival reminders have a
      separate Android notification channel, with a link from the app’s
      Notifications section to Android notification settings.
- [x] **Full-screen task reminders** — tasks, projects and folders opt in at
      creation (and tasks from the inspector). A marked task opens a
      screen-sized reminder on Mac or an alarm-style full-screen-intent
      reminder on Android, with Complete, Snooze ten minutes, Open and Dismiss.
      Marks inherit down through parent tasks, projects and folders.
- [x] **Full-screen reminder polish** — quick capture accepts `fsr:1h30m`,
      `fsr:2d` and bare `fsr`; simultaneous reminders offer **View all** into a
      built-in Full-screen view; marks with no due or explicit time are
      ignored; and Settings can keep one wallpaper or separate light/dark
      wallpapers for both the main window and the reminder.
- [x] **Android reminders over other apps** — with **Display over other apps**
      granted, the phone draws the full-screen reminder above whatever app is
      in front, keeps the alarm notification as the fallback, pauses media
      while it is open (with a Settings switch), and now clears the Mac
      reminder on snooze and complete as well as dismiss.
- [x] **Settings and saved-view polish** — the Settings rail stays fixed while
      a section scrolls, full-screen reminder times earlier than now are
      refused, saved views can filter on full-screen reminder marks (including
      inherited ones), empty saved views can hide from the rail until they
      match again, and Appearance stores separate light and dark wallpapers.
- [x] **Mac tag groups** — the sidebar TAGS section splits into General and
      Geotags, with the group labels indented under the section heading. The
      review-reminder dot is gone from project rows, the Review count stays
      visible like Today, and the General/Geotags headings appear only when
      both kinds of tags exist.
- [x] **Android search and Nearby** — search covers projects, folders, tags and
      perspectives with a view/library scope; Nearby lists tags within the
      library radius, sorted by distance. Search results also support bulk
      complete/trash.
- [x] **Android geotags and arrival reminders** — tags carry a place from a
      search (with a selected-place card), the current location or Maps; Nearby
      measures from the phone, and geofenced notifications fire when arriving
      near a geotagged tag with open tasks.
- [x] **Android Nearby map** — default MapLibre street map with keyless
      OpenFreeMap tiles (light or dark style matching the app; © OpenStreetMap
      · OpenFreeMap) plus a Radar toggle to the offline schematic map; single
      place-search bar above the map (header search hidden), pan/pinch zoom,
      ±/Recenter, distance rings and radius boundary on Radar, origin marker,
      plain-name place pins with task-count badges, home-icon markers, name
      pills that move around blocking pins and stay above them, selected-pin
      highlighting on both maps, pin centring on selection, remembered
      Street/Radar choice, All places, Full map/Show list with selected-tag
      card, list scroll/selection sync and Back-to-list. Drawer edge-swipes
      pause only while a finger is in the map box, so panning never opens the
      sidebar while edge swipes elsewhere and scrim-tap dismissal still work.
      Opening Nearby asks for foreground location; the header names phone, home
      tag, searched place or library location with Home / Use my location /
      Update actions. Tags can be set as home from More → Tags
      (menu or Edit tag) and Nearby opens on the home tag by default. Search
      uses Android's place lookup or saved geotags as a temporary origin. No
      Google Maps API key or billing.
- [x] **Android multi-select** — a header checklist opens select mode; bulk
      complete/reopen, bulk trash with one Undo, and Trash select-all plus a
      confirmed delete-forever.
- [x] **Android tablet layout** — a navigation rail carries the chosen
      perspectives and Settings on large screens, with the phone bottom bar
      hidden and content sized for the extra width.
- [x] **Todoist-inspired Android widgets** — Today, Inbox and Upcoming
      home-screen widgets with an app-icon header, count, Overdue/date
      sections, and configuration for theme, list length, text size,
      independent header size, background opacity, frosted tint, project
      labels, completed rows and quick add. The widget can be added from
      Settings → Tasks.
- [x] **Widget actions** — complete in place. The **+** opens a floating
      capture card over the home screen. The inline chevron switcher was
      removed after it proved unreliable; the view is chosen in widget
      settings. The row-level Tmrw reschedule action was removed after
      feedback. Android widgets cannot blur the wallpaper itself, so the
      frosted option is a translucent tint.
- [-] **Custom geotag notification sounds** — dropped. Geotag arrival
      reminders now live in their own Android Settings category instead.
- [x] **Inline subtasks** — outlines are expanded by default, so children sit
      under their parent without a first click. The disclosure previously
      disagreed with the render default, which made its first click a no-op;
      both now share one default. `za`/`zo`/`zc` fold the selected task, and
      the GUI test state lists the painted rows and disclosure boxes.
- [x] **Calendar view** — the rich month calendar lives inside Forecast now:
      a full month grid with event pills, drag-to-reschedule, keyboard day and
      month navigation, a collapsible header chip and a mouse-adjustable
      height. The duplicate Calendar perspective was removed, so there is one
      calendar surface rather than two.
- [x] **Background capture** — `⌃⌥Space` is registered with Carbon's
      `RegisterEventHotKey`, so it fires while another app is in front. It
      opens the floating quick-capture panel and hands off to the same
      quick-entry parser and command layer. The panel sits at the floating
      window level, so it stays above normal windows after focus moves away,
      and `Enter`/`Esc` hand focus back to the previous app. See Phase 4.

## Research and design

- [x] **Task-manager feature research** — first pass completed against a
      reference manual. Findings and adopt/later decisions are below.
- [x] **"Absolutely stunning UI design"** — the deliberate visual pass:
      checkboxes stay visible on a white surface, row actions wait for hover,
      empty views share one illustrated halo, counts read as prose, menus and
      sheets fade in over 120 ms, theme swatches are miniature windows, and
      the status bar keeps the revision and library path in a tooltip. The
      contrast contract in `theme.rs` is unchanged: the automated palette
      audit covers all eleven families in both modes, and the live window was
      checked over a busy desktop.

## Landed in the current UI round

- [x] macOS traffic lights kept in the header by default, with a Settings →
      Appearance toggle to hide them (`W` while the section is open).
- [x] Title bar reduced to the app name only — no app badge, no
      `Flowlist / view`.
- [x] Inspector toggle uses an info (`i`) icon instead of the sidebar icon.
- [x] Forecast opens with a Monday-first month calendar; dates with a task get
      an accent bar, and prev/next/Today navigation is available.
- [x] Header and status chrome use the flat glass tint instead of a
      left-to-right gradient ramp; the sidebar and inspector keep their
      vertical wash.
- [x] Sort and Group menus open under their chip, paint above the list, close
      on an outside click and accept clicks on their items. The scrim closes
      on mouse-up so the item under the pointer is not removed before its
      click is delivered.
- [x] Every sidebar row has a right-click menu (Open, Rename, Delete, New
      child, status, tag location, Empty Trash).
- [x] Sidebar rows reveal edit/delete on hover, including the selected row,
      which no longer pins the icons visible.
- [x] Undoable project deletion in the GUI, CLI and MCP; tasks move to Trash.
- [x] Typing an unknown project path asks before creating the project, and the
      project picker stays closed until the user types.
- [x] New projects use the project icon by default; Folder remains one of the
      ten choices. Tasks converted to projects take the same default.
- [x] The header order is Available, View, Priority. Available is a plain
      toggle; View and Priority open anchored dropdowns, and the same chip,
      an outside click or Escape closes them. View holds Sort, Group and
      Layout tabs; Sort and Group use two columns instead of scrolling.
      Priority is a multi-select list of All / High / Medium / Low, hidden in
      a Priority view. Completed
      appears only where a view can show finished work.
- [x] Project creation sheets omit the corner close control because the footer
      already offers Cancel.
- [x] Tooltips stay hidden for three seconds, and a click mutes the button's
      tooltip until the pointer leaves. Hovering again later restores the
      normal behaviour.
- [x] Trash has a **Select all** button and `⌘A`, so the whole bin can be
      restored or purged in one action.
- [x] The **Add task** action moved to the title bar as a labelled plus button
      that works from any view, so the content header keeps its full width for
      the view controls.
- [x] The content header keeps the view title and View/Available chips on one
      row, with the subtitle on its own row so it is never squeezed. A view
      name that cannot fit beside the controls is omitted rather than clipped
      to a few letters. Search moved to the title bar as a full field at every
      window width, centered on the content pane with the inspector's column
      always reserved so the field never moves or collides with the actions,
      and a × to clear the query; the title-bar theme icon was removed.
- [x] Sidebar rows give their full width to the name. Rename, delete, status
      and tag location live in the right-click menu, which keeps every row
      uncluttered; long project, folder, tag, perspective and review-card names
      end with an ellipsis instead of stopping mid-word. The inspector wraps
      the full project name so it is never cut off. Library project rows use
      the perspective-style boxed count and align the name with the icon; a
      finished project's tick paints no chip behind it.
- [x] Deleting a project from the sidebar asks for confirmation in a sheet
      that names the project; Enter confirms and Esc cancels.
- [x] Added a title-bar moon/sun button for light/dark, left of the inspector
      toggle. A manual switch turns off follow-system appearance so it sticks.
- [x] Forecast and Calendar merged into one perspective: a single full-width
      month grid with macOS-style separators, event pills, a fold-away chip in
      the content header and a drag grip for its height. The separate Calendar
      perspective is gone.
- [x] Dropdown menus and sheet backdrops occlude the window underneath, so
      choosing an option no longer selects a row behind it.
- [x] The Priority filter is stored per view; sidebar priority rows no longer
      leave their filter on the next perspective.
- [x] Sidebar badges and the status bar exclude tasks in Trash.
- [x] Sidebar tags sort by live usage, then case-insensitive name, with the id
      as a stable tie-break; children follow the same order in their parent.
- [x] Folder badges count only open projects that still have work left, so a
      project showing a tick or a closed project no longer inflates the count.
      Nested folders roll their live projects into the parent's badge.
- [x] Rail sections fold from their headings, folders launch folded, the title
      bar walks view history with back/forward arrows, and Archive rows can be
      deleted with confirmation and Undo.
- [x] Settings is a sectioned sheet (Appearance, Sidebar, Workflow, Nearby,
      Trash, About) with `⌘1`–`⌘6` navigation. It carries section visibility and
      count badges; counts default quiet outside the Library, while Today
      always shows its day count.

## Taskwarrior CLI parity (December 2026)

- [x] Filter expressions and virtual tags (`--filter`), modifier/regex/date
      queries, filter-driven bulk edits and multi-id `edit`.
- [x] Timestamped annotations, `duplicate`, `append`, `prepend`, completed-task
      logging (`add --completed`), `start`/`stop`, `--active`, `timesheet`.
- [x] Task dependencies with cycle checks and blocked-by-dependency
      availability; computed urgency with configurable weights and
      `next`/`ready` reports.
- [x] User-defined attributes with validation, filters, columns and sorting;
      executable `on-launch`/`on-exit`/`on-add`/`on-modify` hooks.
- [x] **Summary report and CSV (R1).** `flowlist summary --by
      project|folder|tag` with open/overdue/due-today/completed-in-window/
      average-urgency columns, `--filter`, `--days`, text/table/CSV/JSON;
      `list --format csv` with RFC 4180 quoting.
- [x] **Event ledger (R2).** `ledger.json` records created/completed/reopened/
      trashed/restored/deleted events inside the same locked transaction as
      `data.json`; undo/redo append corrective events, transaction replay
      restores it, and pre-ledger libraries bootstrap from task timestamps.
- [x] **History and burndown reports (R2).** `flowlist history` and
      `flowlist burndown` with day/week/month/year buckets (`--periods`,
      text/table/CSV/JSON, text bars) replaying the ledger.
- [x] **Ledger rollup compaction.** `LedgerFile::compact` folds raw events
      older than a cutoff into daily `rollups` (event counts, end-of-day task
      statuses and per-board column counts) and carries compact task replay and
      board-flow state (`task_states`, `boards`) so `history`, `burndown` and
      `flow` reports stay exact across the boundary and newer events replay
      correctly. `flowlist ledger show|compact [--days N | --before DATE]
      [--dry-run]` and MCP `ledger_info`/`compact_ledger` expose it; reopening
      does not re-bootstrap over rollups, and compactions extend safely.
- [x] **Named custom reports, GUI Reports section and MCP report tools (R3).**
      `ReportDef` persistence in the library (`summary`, `list`, `history`,
      `burndown`), `flowlist report add|edit|list|remove|run`, sidebar REPORTS
      section with built-in and saved views, switching chips/tooltips,
      `list_reports`/`run_report`, export/import and Android pass-through.
- [x] **CLI contexts, aliases and custom report config.** `flowlist context
      add|edit|remove|list|show|use|clear` stores named filter expressions in
      `<library>/cli.json`, and an active context intersects `list`, `next`,
      `ready`, `agenda`, `summary`, saved summary/list reports and
      `--filter`-driven bulk commands (explicit `--filter` combines with it).
      `flowlist alias add|remove|list` stores quoted command-template aliases
      expanded before clap with global options preserved and caller arguments
      appended;
      aliases can wrap saved reports for custom command shortcuts. Saved
      `ReportDef` definitions already provide custom report config
      (`summary`/`list`/`history`/`burndown`/`flow`, filter, grouping, sort,
      columns, periods, board). Both commands support `--json`.
- [x] **Multi-replica sync backend and HTTPS transport.** Added a core sync
      log and file-backed sync store (`crates/flowlist-core/src/sync.rs`):
      `sync init` creates a replica id and baseline snapshot, every local
      mutation records entity, ordering-list, settings and archive changes in
      `sync/ops.jsonl`, and the store assigns one global operation order.
      `sync push|pull|run|status|compact` exchange operations through a shared
      directory or an authenticated HTTPS server; remote changes apply with
      Lamport-versioned last-writer-wins per entity/collection plus
      deterministic order repair, and replayed/duplicate operations are
      idempotent. Vaulted libraries sync their clear library only (locked
      items stay device-local and never enter the log); `sync compact` prunes
      local operations already delivered to every known store. HTTPS transport
      (`sync serve`, `--url https://…`, bearer token, CA certificate or
      auto-generated CA/leaf certs) refuses plain HTTP. Covered by two/three
      replica convergence, archive, vault, compaction, HTTPS auth/TLS and
      CLI/MCP tests.
- [x] **Sync server operations and client polish.** Store compaction with
      replica cursor acks (`sync compact-store` and MCP `sync_compact_store`),
      primary token rotation, CA fingerprint pinning, named device tokens
      (`sync token list|add|revoke` in `http-tokens.json`, effective immediately
      on a running server, legacy `http-token` mirrored), SAN hostnames
      (`sync serve --hostname`), generated-cert regeneration
      (`sync rotate-cert`), a macOS login-time sync server LaunchAgent
      (`sync serve --install-agent|--uninstall-agent|--status`), Mac Settings →
      Sync target/token/CA/fingerprint fields and last-sync conflict details,
      and Android Settings → Connection multi-replica sync backed by the local
      Rust core's HTTPS client.

## Task-manager gap research (first pass, November 2026)

Source: a widely used task manager's reference manual and glossary. This is a
product comparison, not a claim of feature parity.

### Adopt next

- [x] **Changed perspective** — tenth built-in, `0` shortcut, configurable
  `changed_days` window, newest edits first.
- [x] **Action-group types** — parallel/sequential applies to task subtrees,
  shown as chips in the inspector.
- [x] **First Available view option** — header toggle that keeps only
  currently available rows.
- [x] **Per-perspective view options** — `Session.view_options` stores sort,
  grouping, completed and availability per view.

### Later / evaluate

All six follow-up candidates from this list are now implemented and verified:

- [x] **Forecast Tag** — designated tag and flagged undated actions pull
      tasks into Forecast; the Mac Settings picker selects an existing tag and
      the CLI/MCP/Android paths share the core rule.
- [x] **Phone project grouping** — Android saved views group matched projects
      by folder, date, review, added or changed buckets with nested actions and
      expose project group/sort controls in the perspective editor.
- [x] **Quick Open command palette** — entities, settings sections and menu
      commands are reachable from `⌘O`, with task commands for selected rows.
- [x] **Review sidebar calendar** — beside the queue, with day filtering,
      drag-to-reschedule, archived exclusion, and persisted open/width state.
- [x] **Latest Start in Forecast and sorting** — already supported through the
      derived latest-start date, filters and sort key.
- [x] **Column resize, headers and inline editing** — edges, reorderable
      headers and inline Due/Defer/Planned/Flag cells already existed; Project,
      Tags and Estimate now edit in place from Columns mode too.
- [x] **Tag status affecting availability** — covered by the shared tag
      availability/blocking rules across Mac, CLI, MCP and Android.
- [x] **Convert inbox item to project** — one-command promotion from Mac
      inspector, Organize menu/shortcut, CLI, MCP and Android with dates,
      reminders, flag and notes carried across.

## Mac QA and performance pass (December 2026)

- [x] **False inclusion/exclusion audit** — archived projects and their actions
      leave active perspectives/search/stats; Forecast Future respects
      inherited project state; Today keeps deferred-today work with a future
      due date; inherited tags drive the Forecast tag rule, Tags view, tag
      counts and availability; project date conflicts/clamping include
      inherited subtasks; Completed and sidebar counts match their views.
- [x] **Query and render performance** — cached sort keys, linear project
      grouping, single-pass group context, reverse dependency index for JSON
      task rendering, GUI view/sidebar count caches and one-pass effective tag
      usage sorting; `scripts/perf-check.sh` covers relative dates, today,
      changed, search and 1k/10k/30k scaling.
- [x] **Regression probes and fixes** — added convert, Quick Open, Review,
      Columns edit and view-consistency probes; all existing GUI probes rerun;
      fixed plain `⌘V` list paste, Notes menu paste/image attachment, file
      paths with spaces and Columns date-label overflow; layout probe row
      selection targets the title instead of a newly editable cell.

### Explicitly skipped for now

- Hosted sync, web accounts, web access and automation plug-ins: they conflict
  with the single local library and the shared Rust command layer.
- Android parity for the Mac's fluid/columns row layout: the phone keeps its
  row-metadata switch and does not mirror the per-view Layout menu yet.

## CLI and MCP QA pass (December 2026)

- [x] **Core parity bugs** — MCP quick capture parses quick-entry text; `update_task` resolves and clears project/parent correctly, rejects conflicting destinations and validates `step_mode` atomically; `create_project` supports `Folder/Project` paths and `archived`; `update_project` applies kind and sequential together; tag/folder null clearing and tag location validation; `list_tasks` validates views, filters built-in views, supports uda sorts, active/ready and review search/limit; settings validate keys and round-trip home tag, location name, urgency and map provider; sync HTTPS credentials are rejected with file stores.
- [x] **CLI JSON, filters and times** — built-in `list` views honour extra filters and review options; `agenda` CSV and `--hide-overdue` planned dedupe; `next`/`ready` include-completed; archive no-op and structured trash results; every mutation emits JSON; `where --json` path completeness; perspective/report/mv shapes; paste/project conflicts; undoable `doctor --fix`; default due/defer/custom notification times; all date-only custom notifications use the custom-notification default.
- [x] **Regression coverage and performance** — added `cli_qa` and MCP stdio integration tests covering protocol lifecycle, modern hints, resources, errors, tools and >1000-match search; unit parity test for every advertised tool and aliases; shared blocking maps for urgency reports/sorts/tables/boards, single-pass tag usage, timesheet week bucketing and UDA usage counts.

## Android QA and performance pass (December 2026)

- [x] **Parity and archive correctness** — Android query helpers now share the core's archive/inherited-project rules across active views, project pages, search, Today, Forecast, saved perspectives, tag counts, availability and reminder rules; effective dates/tags drive filters and notification previews; orphan matching subtasks stay visible in saved views; project/archive totals include inherited subtasks; manual and child ordering match the library; task dependencies and sequential trash semantics match availability; `create_project` can create archived; date-range parsing handles hours/bad dates; sidebar `show_reports` syncs; Trash/series delete, purge and restore cascade over subtasks optimistically.
- [x] **Search, sync, attachments and widgets** — search covers completed tasks, scoped Trash/archived/saved views and the full shared haystack (checklist, annotations, project notes/folder path, inherited tags, parent titles); widgets use the shared repository and keep the pre-onboarding outbox; quick capture files into a project in one undoable op; client task ids and duplicate operation ids are handled once; offline/Mac queues chunk to the server limits (200 ops and payload size); shared uploads fail loudly instead of falling back locally; saved-copy removal checks references; preview cache uses path hashes and atomic writes; pairing requires exactly six digits.
- [x] **Reminder scheduling** — every selected full-screen reminder time schedules; snoozes survive syncs/restarts and cancel stale alarms; notification ids are positive and consistent across all reminder components; due-worker dedupe no longer depends on revision.
- [x] **Trash UI revamp** — card rows with icon/selection circle, deletion date and project metadata, labelled **Trash actions** menu, swipe hint and restore/delete swipe backgrounds; actions return inside cards when swipes are off; shorter **Recently deleted** header overline and centred waste-bin illustration for the empty state.
- [x] **Subtask badge, elastic swipes and Trash undo** — subtask progress (done/total) sits in a pill beside the right chevron, outside the metadata line; task, Trash and Archive swipes use elastic resistance with a haptic when the threshold breaks and a spring snap-back; Trash restore, Delete forever and bulk Delete forever show Undo toasts (confirmation copy updated). Covered by an elastic-offset JVM test and emulator swipe/undo smoke.
- [x] **Launch update prompt** — opening the app checks the latest GitHub release in the background and shows an **Update available** dialog naming the new/current versions, with **Update** to open the APK or release download and **Cancel** to dismiss it for that launch; check failures stay silent. Version comparison covered by JVM tests.
- [x] **Nearby and query performance** — Nearby place counts match the shared nearest-located-tag rule; tag lists compute all usage counts in one pass and cache sorting; manual library order no longer scans every task per node; board task lookups build one view. Backed by JVM `AndroidQaTest` (22 new tests) and Rust JNI/serve tests; emulator smoke passed.
- [ ] **Android local-core startup recovery** — if the native local library cannot open at launch, show a recoverable error and backup/restore path instead of failing repository construction (deferred; needs lazy `LocalApi` initialisation across the repository).

## Flowlist Workspace and external integrations (in progress)

Tracked as 23 open tasks in the Flowlist app project **Flowlist / Workspace**. The
collaboration shape and Phase 0 contract live in
[`workspace-integration.md`](workspace-integration.md).

- [x] **Phase 0 integration contract** — boundary between Flowlist tasks and external business systems, external-ref schema, actor identity, REST endpoints, events/webhooks, permission rules, opt-in isolation and the rule that completing a task never performs an external approval.
- [x] **Core collaboration metadata** — optional `assignee`, `created_by`, `updated_by`, `external_ref` on tasks with validation/uniqueness, `ClaimTask`, assignee/external-ref query helpers, export/import and JSON rendering; personal libraries are unchanged and omit the fields.
- [x] **Opt-in Workspace server and integration API** — `flowlist workspace serve` with bearer token, project allowlist, create/list/get/update/claim/comment endpoints, idempotent external_ref creates, `assignee=me` actor queries, actor attribution and scoped-project isolation. Separate from personal `serve`; no personal library/snapshot exposure.
- [x] **Workspace config, scoped tokens, members and webhooks** — private `workspace.json`, mapped active members, hashed scoped tokens with per-token project allowlists and immediate revocation, signed outgoing webhooks with retry/delivery diagnostics, `flowlist workspace init|show|member|token|webhook|deliveries`, and `links` + `flowlist://task/<id>` handling on desktop/Android.
- [x] **Workspace local actor, CLI/MCP and desktop views** — `workspace me` plus `--actor`/`FLOWLIST_ACTOR`; assignee/external-ref write flags on CLI/MCP; `claim` and `list --assignee me|unassigned|<actor>`; desktop Workspace section with Assigned-to-me/Unassigned views, assignee/attribution, Claim action and external-link button, hidden on personal libraries; Android DTO pass-through keeps collaboration fields through edits.
- [x] **Signed identity handoff** — private workspace HMAC handoff key with rotation, `flwh_` short-lived signed actor tokens (`workspace handoff-token`), `workspace link <TOKEN|URL>` with workspace/expiry/active-member checks, expiring linked `me`, and desktop `flowlist://link?token=...` support; manual `workspace me` remains non-expiring.
- [ ] **Actor-aware team sync and OIDC** — shared-project team sync with user device sessions/actor-aware ops, then full OIDC sign-in from the external identity provider.
- [ ] **External connector and approval slice** — client settings/connection health, outbox, bill-submitted task, approve/reject close, minimal linked-task UI and compact Assigned-to-me surface.
- [ ] **Later phases** — two-way timelines/follow-up actions, full Teams foundation, SSO/OIDC + Android workspace join, automation/SLA/compliance.
