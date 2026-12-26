# GUI smoke test

GPUI 0.2.2 has no accessibility tree, so the mouse-only parts of the GUI cannot
be driven through named controls. `scripts/gui-smoke.sh` uses real CoreGraphics
mouse and keyboard events instead, and checks the result through:

- the library on disk, written by the same command engine as the CLI;
- `FLOWLIST_TEST_STATE`, a small JSON file the app writes when that environment
  variable is set.

```sh
cargo build --release
scripts/gui-smoke.sh
scripts/gui/forecast-probe.sh
scripts/gui/quick-capture-probe.sh
scripts/gui/repeat-ends-probe.sh
scripts/gui/settings-probe.sh
scripts/gui/layout-probe.sh
scripts/gui/group-fold-probe.sh
scripts/gui/notes-probe.sh
scripts/gui/board-probe.sh
scripts/gui/menu-probe.sh
```

The script skips on non-macOS hosts and when `swiftc` is missing. It needs
Accessibility permission for the terminal (System Settings → Privacy & Security
→ Accessibility). Without it the clicks land nowhere and the test reports a
failure.

## What it covers

1. **New project button.** Clicks `＋ Project` at the bottom of the sidebar,
   waits for the sheet, types a name through the clipboard and creates the
   project. It then checks `flowlist project list --json` for the new name.
2. **Perspective context menu.** Right-clicks a saved perspective, chooses
   "Edit perspective…" and waits for the rich perspective editor. This is the
   mouse-only path that has no keyboard equivalent for opening the editor's
   conditions.
3. **Capture hotkey.** Activates Finder, posts `⌃⌥Space` and waits for
   `focus` to become `Capture`. Because Finder owns the menu bar first, this
   exercises the same background path a real user takes.

All flows use a temporary library, so the test never touches the real one.

`scripts/gui/forecast-probe.sh` covers the merged Forecast month grid: it
checks the painted day cells and event pills, folds the grid from the header
chip, filters the list by a date and clears it, then drags the bottom grip and
confirms the new height is clamped and persisted.

`scripts/gui/quick-capture-probe.sh` covers the floating capture panel: it
files a plain thought into the Inbox, files a dated thought into Forecast,
checks that the dated task left the Inbox, closes with `Enter`, returns focus
to Finder, confirms the panel keeps layer 3 while Finder is in front, and
checks that `Esc` closes it without moving the main view.

`scripts/gui/menu-probe.sh` reads the native menu bar through Accessibility and
checks the application, File, Edit, View, Perspectives, Organize, Window and
Help menus, their key equivalents, and that clicks on New Board, Show/Hide
Sidebar, Set/Clear Flag, Copy as TaskPaper, Toggle Light/Dark Appearance,
Keyboard & Mouse Help, New Task, Select All/Deselect All, Show/Hide Inspector
and Perspectives update the app through the same actions as the keyboard.

`scripts/gui/board-probe.sh` covers the Mac Kanban surface: it opens a filtered
board from the sidebar, cycles card colours with `Y`/`⇧Y`, sets a colour from
the inspector swatch, moves cards with the keyboard, exercises Block WIP with
its override sheet, adds a quick-entry card with the override switch, verifies
Done completes and Space reopens back to the previous column, drags a card
between columns, adds a column with a palette colour, checks the edit-board
sheet shows `project:Android` instead of raw JSON and toggles a card field in
the grid, edits board swimlanes, reorders a column with `[`, undoes the
reorder, and creates a new board with `⇧⌘B`. Test state exposes
`board_motion_active`/`board_motion_offsets` so spring moves can be observed;
the probe waits for settled boxes before clicking.

`scripts/gui/content-motion-probe.sh` seeds a project with two headings and
checks that `⇧J` task reorder, dragging a heading past another and dragging a
task into the other heading all run the spring, change the expected order, and
settle with `content_motion_active` false. Test state exposes
`content_motion_active`/`content_motion_offsets`, `heading_boxes` and
`task_sections` for this probe.

`scripts/gui/notes-probe.sh` opens the centered Notes editor, switches to Read
mode, checks the live preview starts off and toggles it, changes the font size, pastes a URL to check that it attaches instead of
landing in the note, repeats the paste to check duplicates are skipped, then
checks that Cancel discards an edit and Done saves one. It also pastes an image
path and confirms the image is attached and inserted inline. It also types a
letter and presses Enter to prove project autocomplete cannot leak into the
note.

`scripts/gui/group-fold-probe.sh` groups Forecast by folder, opens the folder
in the sidebar and folds the matching Forecast group. It checks that the
sidebar folder stays open, so content groups and sidebar rows no longer share
fold state.

`scripts/gui/layout-probe.sh` opens the View popover, switches to its Layout
tab, changes density and checks the painted row actually shrinks, hides one
fluid field, switches to Columns, turns on the Defer and Subtasks columns,
pins Tags and Due, drags a column divider to resize it, resizes the first
column from its leading divider and the last from the boundary on its left,
toggles the inspector to check pinned columns stay and unpinned Flag auto-hides
then returns, opens the Due cell's calendar, stages a day, types an hour and minute
and presses Done, drags a header to reorder the
columns while capturing the drop marker, checks the saved session and confirms
a relaunch restores the same view's layout, widths, order and pins. It
also checks that a layout change leaves the View dot off, then selects High
and All from the Priority dropdown. With the inspector open it also clicks
the Subtasks cell and checks the inspector switches to its Subtasks tab.
Set `SHOT_DIR` to copy the Fluid, Columns, inline-calendar and column-drag
screenshots out of the temporary directory.

## The test-state hook

Setting `FLOWLIST_TEST_STATE=/path/to/state.json` makes the window write:

```json
{
  "view": "custom:01M79...",
  "modal": "Perspective",
  "focus": "Content",
  "field": null,
  "selected": 0,
  "draft": false,
  "suggestions": 0,
  "window": [1254.0, 1404.0],
  "toast": null,
  "modal_fields": [],
  "theme": "catppuccin",
  "appearance": "light",
  "blur": "light",
  "traffic_lights": "visible",
  "modal_theme": null,
  "modal_close": true,
  "header_view_menu": false,
  "header_view_tab": "sort",
  "header_view_label": "View",
  "header_view_summary": "Default · Default · Fluid · Comfortable",
  "header_view_dot": false,
  "header_priority_menu": false,
  "header_priority_visible": true,
  "priority_filters": [],
  "layout": "fluid",
  "default_layout": "fluid",
  "density": "comfortable",
  "hidden_fields": [],
  "columns": ["project", "tags", "due", "flag"],
  "effective_columns": ["project", "tags", "due", "flag"],
  "pinned_columns": [],
  "shared_layout": false,
  "column_widths": {},
  "column_width_basis": 0.0,
  "column_rendered_widths": {},
  "highlighted_column": null,
  "inspector": false,
  "column_boxes": {},
  "sidebar_menu": "project:01M79...",
  "header_view_anchor": true,
  "header_priority_anchor": true,
  "title_space": 80.0,
  "title_visible": true,
  "tip": "Show only the next available task (First Available)",
  "tip_muted": null
}
```

`sidebar_rows` maps each painted sidebar row (`project:<id>`, `folder:<id>`,
`tag:<id>`, `custom:<id>`, `library`, …) to its window-space box, so a probe
can drag a project onto a folder, open a saved perspective's editor, or assert
the order tags sort into, without hard-coding sidebar offsets. `sidebar_names`
maps the same rows
to the box where the row's icon starts, plus `empty:<folder>` for an empty
folder's note, which makes indentation assertable. `sidebar_drag_target` is
the row a dragged project is currently over (`folder:<id>`, `library`, or
null), so a split drag can check the highlight before releasing the mouse.
`modal_fields` lists every field in the open sheet with its label and current
text, which lets a probe check the New Project review default and the result of
`Tab` between fields. `toast` carries the live toast message, or null once the
timer or a click clears it.
`collapsed` lists the tree keys (`folder:<id>`, `tag:<id>`) the user has
folded, so a probe can assert a folder chevron's open/close click without
relying on pixels. `sidebar_toggles` maps the folder chevrons to their boxes,
which keeps a probe from guessing at a row offset now that a folder name only
opens its view.
`sidebar_sections` maps each collapsible heading (`priorities`, `library`,
`saved`, `tags`) to its box, so a probe can fold a section by name.
`sidebar_visible` lists the row keys the rail targets on this frame, after
Settings visibility and section folds are applied, while `expanded` lists the
tree keys explicitly opened and `sidebar_settings` mirrors the persisted
`show_*`/`counts_*` choices. `settings_toggle_rows` maps every Settings control
to a box: `settings-section-<slug>` for the rail (`appearance`, `sidebar`,
`workflow`, `nearby`, `trash`), then the `sidebar-show-*` and
`sidebar-counts-*` controls once the Sidebar section is selected. Probes must
click the section first; the toggles do not paint in another section.
`settings_section` names the section on screen, and `modal_sidebar` reports the
sheet's unsaved copy, so a probe can click a toggle and check it before Save.
`settings-window-controls` is the Appearance section's window-buttons toggle.
`sidebar_counts` maps each count badge actually painted (`builtin:<slug>`,
`priority:<slug>`, `folder:<id>`, `tag:<id>`, `custom:<id>`) to its box, and
`sidebar_count_values` reports the number inside each badge. Today's badge is
always present, which makes the quiet count defaults assertable, while the
folder value proves a badge counts live projects rather than every project
under the folder.
`history` is the view trail and `history_index` the current entry;
`history_rows` maps the header arrows (`history-back`, `history-forward`) to
boxes, and `can_go_back` / `can_go_forward` report whether a valid view lies
that way.
`notifications` reports `enabled`, `permission` (`Allowed`, `Denied in System
Settings`, `Not asked yet`, …), `scheduled` (how many reminders the last pass
added), `requested` and `error`. `FLOWLIST_TEST_NOTIFY=1` makes the scheduler
treat permission as granted so a probe can exercise the due-date selection
without clicking a system prompt; delivery still needs a signed build and real
permission. `preview` is the attachment card on screen, or null: `path`, `name`,
`kind` (`image` or `pdf`) and, for PDFs, the one-based `page` visible. `update` is
the Settings → About check state (`idle`, `checking`, `up-to-date`,
`available`, `installing`, `ready` or `failed`); the check only runs when its
button is clicked, so a probe can assert the idle sheet without a network. `content_rows`
lists the task rows
actually painted on the last frame, in order, with `id`, `title`, `depth` and
`has_children`; hidden descendants are absent, so a probe can assert what a
disclosure reveals. `task_disclosures` maps each parent id to its chevron box
for clicking it. `archive_projects` lists the archived projects in
library order with `id`, `name` and `status` (`done` or `dropped`);
`archive_groups` is the Archive's painted sections in order, each with its
`key` (`archive:root` or `archive:folder:<id>`), `title` (`Library` or the
folder path) and the project ids it holds. `archive_rows` maps each Archive row
and its Reopen and Delete buttons to a box (`project:<id>`, `reopen:<id>`,
`delete:<id>`), so a probe can open, revive or remove a project without
guessing at pixels. `date_picker` names the
open date field (`due` or `defer`, or
null) with `date_picker_step` (`calendar` or `clock`), `date_picker_unit`
(`hour` or `minute`), `date_picker_time` as `HH:MM`, `date_picker_cursor` and
`date_picker_month`. `date_picker_boxes` maps the picker's controls to their
boxes: `day:<YYYY-MM-DD>` for each calendar cell, `clock-hour-input` and
`clock-minute-input` for the editable time boxes, `clock-am` and `clock-pm` for
the half of day, and `all-day`, `at-time`, `clock-all-day`, `today`, `clear`,
`back` and `done` for the buttons. `view_menu` names the open menu in the View sheet (`project`, `tag`, `status`,
`due`, `defer`, `group` or `sort`, or null). `view_boxes` maps every View sheet
control to its box: the seven select rows by name, `option:<field>:<slug>` for
each open menu choice, and `clear` for Clear filters, so a probe can pick a
value directly. `view_form` reports the sheet's current state
(`name`, `inbox_only`, `flagged_only`, `show_completed`, `tag_children`,
`status`, `due`, `defer`, `project`, `tag`, `group`, `sort`, `extra`,
`matches`), where `extra` counts the conditions the GUI cannot show and
`matches` is the live task count. A fresh sheet has no Clear filters control,
so poll for `clear` only after a condition is set. `theme_boxes` maps a
Settings sheet's controls to their boxes: `theme:<slug>` for each family
swatch (`plain`, `paper`, `mist`, `catppuccin`, `nord`, `gruvbox`, `dracula`,
`tokyo-night`, `vesper`, `graphite`, `midnight`), `settings-default-layout`
and `settings-layout:fluid|columns` for the default row layout,
`shared-layout-toggle` for the all-view layout, `toolbar-labels-toggle` for
button titles, `settings-layout:<slug>` for the floating default-layout menu
and `appearance:<slug>` for the
`light` and `dark` chips, and — while Plain is selected — `accent:<name>` for
each preset, `accent-sv` and `accent-hue` for the picker, and `accent-pick` /
`accent-reset` for the eyedropper and reset buttons. The `accent` state key
reports the colour the window painted, so a probe can check the live preview
without guessing at the grid. If the sheet does not paint another frame on its own, a
harmless Tab press forces one. Prepaint boxes land in the
state file one frame after they are measured, so a probe that opens the picker
should poll for the key (nudging the pointer forces the repaint). `due_anchor`
and `defer_anchor` give the calendar icon boxes. `hide_past` is Today's header
toggle and `hide_past_anchor` its chip box. `empty_note` is the title the
content pane painted for an empty list (for example `Nothing planned or due
today`), so a probe can check the calm Today copy. `content_groups` maps every painted group header to its box, so a probe can
open a folded section such as Forecast's `forecast:next-month`. `notes_boxes`
maps the notes toolbar, the expand button and the expanded editor's controls,
and `notes_expanded` reports whether the centered editor is open.
`content_row_boxes` maps task rows by id, for drag probes. `content_projects`
maps Forecast project rows by project id. `modal_message` carries a form's
inline refusal, and `date_error` names the inspector date field plus its
message. `focus_targets` lists the focused `project:` / `folder:` keys,
`sidebar_selection` lists Cmd-clicked rows, `focus_banner` gives the banner box,
and `focus_eye` gives the header eye. `last_focus_targets` is the restorable
focus, and `focus_banner_enabled` / `focus_banner_transient` cover the Settings
choice and the self-dismissing notice. `focus_sidebar` reports the focus rail
mode, `grey_out` or `hide`. `toolbar_labels` reports the header-title
setting and `header_height` is 66 with titles, 46 without. `batch` reports the
multi-task inspector draft and `batch_boxes` gives its controls. `view_subtitle`
reports the line under the view title. `view_form.description` carries the
saved-view description. `icon_picker` reports whether an icon card is open and
its first Return match. The saved-view and project icon cards
record `perspective-icon-row`, `new-project-icon-toggle`,
`project-icon-toggle`, `picker-tab-icons`, `picker-tab-emoji`,
`picker-icon:<slug>` and `picker-emoji:<glyph>` in `theme_boxes`.
`sidebar_menu_boxes` maps the open context menu's item ids (for example
`menu-edit-project`) to their boxes. `forecast_planned` is the Forecast header's Planned chip; `forecast_past` and
`forecast_future` report the strip's end tiles; `forecast_count` reports the
badge value. The collapsed strip maps `past`, `future` and `YYYY-MM-DD` in
`forecast_strip`. `forecast-due-counts-toggle` is its Settings switch. `forecast_calendar_open`,
`forecast_calendar`, `forecast_calendar_height`, `forecast_days`,
`forecast_chips`, `forecast_toggle_anchor` and `forecast_grip_anchor` describe
the Forecast month grid: whether it is folded, the block and grip boxes, the
height the user dragged it to (null for the natural size), and the painted day
and chip boxes. A probe can drag the grip or click the header chip and then
check the same keys. `modal` is `null` when no sheet is
open, otherwise the sheet title (`New
project`, `Perspective`, `Settings`, …). `focus` names the active pane or field
(`Content`, `Capture`, `Sidebar`, `Field`, `Modal`, …). `field` names the
inspector field being edited (`Title`, `Notes`, `Project`, …) and is null
otherwise. `draft` is true while a
task created with `o`/`O` is still being titled, and `suggestions` counts the
rows in the open project picker. `traffic_lights` reports what was last pushed to AppKit for the macOS window
buttons — `visible`, `hidden`, or `unknown` before the titlebar exists — so a
probe can assert the Settings toggle took effect. `layout`, `density`,
`hidden_fields`, `columns`, `column_widths` and `column_width_basis` report
the active view's row layout, column order, dragged widths and the pane width
those widths were measured against. `effective_columns` is what actually
paints after auto-hide, `pinned_columns` is the always-show set and
`shared_layout` says whether every view follows one layout; `column_rendered_widths` is what the rows paint after pane
scaling. `highlighted_column` names the header clicked last, `inspector` says whether
the right pane is open and `inspector_tab` names its page. `column_boxes` maps `header:<id>`,
`resize:<id>`, `lead:<id>`, `value:<task>:<id>` and `cell:<task>:<id>` to the
painted header, divider, leading resize handle, cell content and
inline-calendar target. `header_view_boxes` maps `chip`, `tab:layout`, `mode:fluid`,
`density:compact`, `field:project`, `column:due` and `pin:due` to painted
boxes.
`header_priority_boxes` maps `chip`, `priority:all`, `priority:high`,
`priority:medium` and `priority:low` the same way. `header_view_menu` and
`header_priority_menu` say whether the View and Priority dropdowns are open;
`header_priority_visible` is false while a Priority view is showing, since the
view itself already is that filter. `priority_filters` is the array of
selected priority slugs.
`header_view_tab` names the active View tab, and `header_view_summary` is the
summary used by the View chip tooltip. `header_view_label` stays fixed at `View`, and
`header_view_dot` is true only for a changed sort or grouping, not a layout
change. `sidebar_menu` names
the row a right-click menu belongs to (`builtin:inbox`, `project:<id>`,
`tag:<id>`, …) or is null. `header_view_anchor` and `header_priority_anchor`
confirm the chip bounds needed to position those menus were measured. `title_space` is the width the view
title painted into on the last frame and `title_visible` says whether it was
drawn at all: a name that cannot fit in full is omitted.
Deleting a project from the sidebar sets `modal` to
`Delete project` while the project still exists; a probe confirms it,
presses Return and checks that the project's tasks moved to Trash. `modal_close` is
false for sheets that deliberately omit the corner close control, such as
project creation. `tip` names the tooltip under the pointer and `tip_muted` the
one a click silenced until the pointer leaves. The file is rewritten only when
one of those values changes, and the hook is inert unless the variable is set.
It does not contain task text, notes or the library itself.

The floating capture panel writes `capture.json` beside the main state file
when the same environment variable is set. Its keys are `open`, `text`,
`title`, `error`, `destination`, `last_captured`, `flash`, `window_active`,
`active_window` and `app_active`, so a probe can wait for the panel to take
focus, check the parsed destination, and confirm that a capture was filed.

## Why coordinates

The app exposes only its window title and bounds through the macOS
accessibility API. The script therefore reads the live window origin and clicks
at offsets that match the current sidebar layout. A handful of nearby offsets
are tried before failing, so a titlebar or spacing change does not produce a
false pass.

The offsets are:

| Target | Offset from the window's top-left |
| --- | --- |
| `＋ Project` | `(35, height − 77)` |

If the sidebar footer layout changes, update that row. The saved-perspective
row is not a fixed offset: the smoke test reads its live box from
`sidebar_rows`, opens the context menu inside it and clicks the editor item. The script fails loudly
rather than pretending the flow worked. When GPUI gains an accessibility API,
these clicks can be replaced by named actions without changing the assertions.

## Helpers

- `scripts/gui/flowctl.swift` posts mouse moves, left, right and Cmd-clicks, scroll
  wheel lines and key events. Its modifiers include `ctrlalt`, used for the
  capture hotkey.
  `drag` does a complete drag in one call; `down`, `dragto` and `up` split it
  so a probe can read the test state mid-drag and assert the drop highlight.
- `scripts/gui/window.swift` prints the live window title, origin and size.
  `window <pid> move <x> <y>` also activates the app and asks the window
  server to move it, which keeps absolute clicks reliable when macOS restores
  a window partly off screen. `window <pid> resize <w> <h>` asks for a size.
  `window <pid> layers` lists every on-screen window for the process with its
  layer and rectangle, which is how the capture probe proves the panel sits
  above normal windows. `window <pid> id [layer]` prints the CGWindowID of the
  largest window (or the largest at that layer) for `screencapture -l`.
  `window front` prints the frontmost app's process id.

  For screenshots under a tiling window manager, launch with
  `FLOWLIST_TEST_FLOAT=1`. The main window then opens at the session size as a
  floating window the window manager leaves alone; normal launches keep their
  native kind and layout.
- Both are compiled into the temporary directory when the smoke test runs.

## Screenshots

Set `FLOWLIST_TEST_FLOAT=1` so a tiling window manager leaves the window alone.
Set `FLOWLIST_TEST_SHOT_DIR` to a directory, then press `F12` in the main window
or the quick-capture panel. Set `FLOWLIST_TEST_CAPTURE_TEXT` to prefill the
quick-capture panel with a parsed sample task. The app writes `shot-00.png`, `shot-01.png`, and so
on into that directory from its own window, so no Screen Recording permission
is needed. This works under OmniWM and other tiling managers because the capture
is the app's own surface, not the display.

## Focus demo

`scripts/focus-demo.sh` opens a throwaway library with a folder, two projects
and a few tasks. Use it to try Focus and the header eye without touching the
real library. Pass a path to keep the same demo library across launches:

```sh
scripts/focus-demo.sh
scripts/focus-demo.sh /tmp/flowlist-focus-demo
```

## Probes

Focused probes use the test-state boxes above and run against a temporary
library:

- `scripts/gui/phase4-probe.sh` covers quick capture from several views,
  Undo, Escape, `⇧⏎`, `⌘⏎`, and the rule that a plain capture always goes to
  the Inbox.
- `scripts/gui/quick-capture-probe.sh` covers Inbox versus scheduled capture,
  focus restoration, and the panel's floating layer.
- `scripts/gui/repeat-ends-probe.sh` opens the inspector's Ends dropdown and
  chooses Never, On date and After N times, confirms the calendar applies the picked
  day, types the After count into its input box, and checks every rule through
  the CLI.
- `scripts/gui/forecast-probe.sh` covers the merged Forecast calendar.
- `scripts/gui/archive-probe.sh` checks Archive grouping, Reopen, Delete with
  its confirmation sheet, Undo, row opening and the empty state.
- `scripts/gui/sidebar-probe.sh` checks folded-on-launch folders, section
  headings, tag ordering by usage, the live-project folder badge, title-bar
  history, Settings visibility and count choices, focus grey-out and hide modes
  (including greyed-row toasts, hidden-row filtering and relaunch persistence),
  and that those choices survive a relaunch.
- `scripts/gui/calendar-events-probe.sh` runs Forecast with the
  `FLOWLIST_TEST_CALENDAR` fixture and checks agenda event rows, month-grid
  chips, event-only Today/Tomorrow groups and hiding a whole calendar from the
  Calendar settings section.
- `scripts/gui/convert-probe.sh` converts a selected Inbox task with `⇧⌘M`,
  checks planned date, notes, flag and subtask carry across, and Undo restores
  the task.
- `scripts/gui/quick-open-probe.sh` checks Quick Open commands, Settings
  section navigation, entity navigation and capture focus.
- `scripts/gui/review-probe.sh` checks Review calendar dates/chips, archived
  exclusion, day filtering, project-chip opening and hide/show plus width
  persistence across relaunch.
- `scripts/gui/column-edit-probe.sh` edits Project, Tags and Estimate cells in
  place in Columns mode and verifies each shared-store mutation.
- `scripts/gui/views-consistency-probe.sh` checks Today/Forecast/Completed/Tags
  sidebar counts against archived exclusion, deferred-today and due-only
  Forecast modes, including relaunch invalidation.
- `scripts/gui/settings-probe.sh` checks the sectioned sheet, the `⌘1`–`⌘0`
  section shortcuts, Plain's keyboard accent presets, the default layout
  dropdown in Appearance, the shared layout switch (including live propagation
  from Today to Inbox and restoring per-view layouts when switched off),
  Escape's undo pair, the saved accent pair and default layout, the full-screen
  test staying open twice in a row, relaunch persistence, Reset to ink and the
  remembered Settings size.
- `scripts/gui/notification-parity-probe.sh` removes and restores a default
  notification, adds relative and custom notifications through the Add
  Notification menu, checks the full-screen reminder and collapses the section.
- `scripts/gui/layout-probe.sh` covers the per-view View popover: Fluid
  default, Compact density, a hidden field, Columns mode, an optional column,
  column resize (including the first and last columns), inspector-driven
  rescaling with pinned columns staying and unpinned ones auto-hiding, header
  reorder with its drop marker, inline calendar, the quiet layout dot, the
  Priority multi-select and the patch in `session.json` that survives a
  relaunch.
- `scripts/gui/inspector-sections-probe.sh` builds a repeat rule from the
  editable interval, unit dropdown, **Repeat on** dropdown, weekday strip and
  segmented controls, checks that a date-only task rejects **Hours** with the
  due-date message and that a timed task accepts the hourly rule, checks
  the centred tag plus and chip box, then edits a project's review cadence and
  next review date and folds the Review section.

Both build the release binary first (`cargo build --release`) and compile the
Swift helpers themselves.

Dropdown menus close on mouse-up, not mouse-down: closing on mouse-down
removes the menu before GPUI delivers the click to the item under the pointer.
Keep that ordering in mind when adding new overlays.
