# Using the phone

Flowlist for Android is a client of the library on your Mac. There is no
account and no cloud: the app talks to `flowlist serve`, which runs inside the
Mac app.

## Pair

1. On the Mac, open **Settings → Mobile** (`⌘6`).
2. Turn on **Serve to my phone**. This installs a login agent, so closing the
   window does not stop syncing. macOS lists it in **Login Items** as
   **Flowlist** with the app icon.
3. The card shows one or more addresses and a six-digit code. Both devices must
   be on the same Wi-Fi, or both on Tailscale.
4. On the phone, type one of the addresses and the code, then **Pair**.

Revoke a phone from the same card. **Unpair this phone** in the app's Settings
also removes its token from the Mac.

## What syncs

The phone reads a cached snapshot and sends operations back through the same
`flowlist-core` commands as the GUI and CLI, so validation, repeats, dates,
projects and tags behave identically.

- **Online:** captures, completions and deletes appear on the Mac immediately,
  and the Mac's revision watcher refreshes the open window.
- **Offline:** reading works from the cache. Captures and completions queue with
  a **Waiting** mark and replay when the Mac is reachable. A capture keeps the
  id it was given offline, and retries are deduplicated, so nothing is added
  twice.
- **Reliable reconnects:** pairing remembers every address the Mac advertises
  (LAN and Tailscale). When one address stops answering — for example after
  leaving Wi-Fi — sync immediately tries the next one and remembers whichever
  worked, instead of waiting for the next scheduled sync or showing the Mac as
  offline. Existing pairings pick up the Mac's current address list on their
  next successful sync.
- **Vault:** the vault is device-local. Setting one up does not stop Mac sync
  while it holds no locked items, and the empty vault survives Mac pulls. Once
  folders or projects are actually locked on the phone, Mac sync pauses and
  Settings → Connection says so until the lock is removed; locked items and
  their placeholders are never sent to the Mac.
- **Undo:** the snackbar reverses the action you just took. It is scoped to the
  phone and never moves the Mac's global undo cursor.

## Make it yours

Settings has four ways to change the look:

- **Appearance** — System, Light or Dark.
- **Theme** — twelve families: Tomato (red on white), Plain, Paper, Mist, Catppuccin, Nord, Gruvbox, Dracula, Tokyo Night, Vesper, Graphite and Midnight. Pick a light theme and a dark theme separately; Tomato is the default for both. The light choice is used whenever the app is light and the dark choice whenever it is dark, so the two palettes stay independent of each other. Outside Tomato, medium-priority yellow uses one clear gold/yellow pair so it never reads as brown or as red, and high-priority red uses one vivid red pair so it never looks muted.
- **Accent** — the theme's own accent, a **Wallpaper** colour from Android's Material You palette (Android 12 and later), or a custom tone chosen from eleven presets. Each preset has a light and a dark version, so there is no colour picker to fiddle with.
- **App icon** — two separate choices: nine shapes (**Original** default, Origami F, Paper Plane, Paper Stack, Paper Fan, Paper Folio, Cascade, Folded Check, Checklist) and eight colour swatches (**Slate** default — classic blue; Theme, Ink, Terracotta, Sage, Amber, Plum, Graphite). **Original + Slate** is the classic blue checklist icon and the default; **Origami F + Ink** keeps the previous dark icon. **Theme** is still available to follow your light/dark appearance, theme family and accent (light warm themes use the paper tile, dark use ink; Mist/cool families use Slate). Changing either replaces the home-screen icon in place.

## Edit a task

Tap a task to open the editor. Change the title and notes, then set:

- due, defer and planned dates with Android's date and time pickers (or clear any). The date sheet's **Time zone** row switches each date between **Floating** (same clock time wherever you travel) and **Fixed** (keeps the exact moment; clock time follows the device zone).
- repeat rules: hourly and minute intervals, daily through yearly, a weekday strip for day-based rules, a **Repeat on** dropdown with **Same date**, full choices such as **1st Monday** through **5th Monday**, or **Last weekend day**, fixed or after-completion, due-again or defer-another, and an end that never stops, stops on a date, or stops after N times. Sub-day rules need a time on the due or defer date; a date-only task stops with a message naming that date, such as **Add a time to the due date first**. The editor shows how many occurrences are already done and, for fixed schedules, the projected last date,
- project, priority (H, M or L), the flag and an estimate. The selected pill and the task circle share the priority colour: red for H, yellow for M and blue for L,
- any existing tag,
- files through **Add attachment**, and web links through **Add link**,
- a phone number through **Pick contact** (Android's system phone picker) or **Enter number**, with an optional name. Flowlist never requests contacts permission or imports the address book; only the chosen name and number are saved with the task.

**Save** sends one `update_task` command through the same engine as the Mac, plus a `set_task_tags` command when tags changed. On a repeating task, changing the priority asks whether to apply it to **This task** or **All repeats**; the series choice uses `set_task_priority` with `series: true`.

A defer date after the due date is rejected before saving, with the message under the date rows. Clearing a date, project, estimate or repeat sends an explicit `null`, which now clears that field instead of leaving the old value in place. It works offline: the change waits with the other queued operations and syncs later. Complete, **Convert to project** and Move to Trash are in the same sheet; the
snackbar undoes any of them. Converting keeps the task's folder, notes, tags,
dates and attachments, turns its subtasks and checklist items into project
tasks, opens the new project, and undoes as one step.

## Screens

- **Inbox** is unscheduled work, exactly as on the Mac. Adding a due or defer
  date moves a task to Today or Forecast.
- **Today** lists overdue and today, overdue first.
- **Forecast** groups the next fortnight by day.
- **Browse** lists boards and projects with their open counts.
- **Capture** parses the same syntax: `#tag`, `#parent/child`, `::Project`,
  `due:friday`, `defer:tomorrow`, `est:45m`, `repeat:every week` and `!`.
- **Task detail** shows notes, dates, tags, subtasks and any saved contact,
  with complete, reopen and move to Trash. Tapping the Contact card opens the
  dialer prefilled with the saved number — Flowlist never places a call on its
  own and does not need call permission.
- Lists that support bulk actions have a checklist button at the top right.
  Tap it to enter select mode; it becomes a close button, and tapping it again
  leaves select mode. The pencil in the selection bar opens **Batch edit**:
  only the fields you fill are applied, covering project (including Inbox),
  add or remove tags with their parent paths, due/defer/planned dates,
  priority, flag and estimate. The list updates immediately and the snackbar
  undoes the whole batch as one step.

## Security

The server listens on your local network and requires a bearer token created by
pairing. Pairing codes are single-use and expire after ten minutes. On a LAN the
traffic is plain HTTP, protected by the token; Tailscale encrypts it end to end
when you are away. There is no port forwarding and no public endpoint.

## Requirements

Android 8 or later. The APK is signed with a Flowlist release key; install a
newer one over the old app to update.

## Empty states

Inbox, Today, Forecast and Browse show a small hand-drawn illustration when they have nothing in them. The check, sun, calendar and folder doodles animate gently, so an empty view feels intentional rather than unfinished.

## Home screen and reminders

- **Widget**: add Flowlist from the Android widget picker to see today's and Inbox counts. Tap it to open the app. The **+** button opens the floating capture card in its own task, so it does not pull the app forward when Flowlist is in the background. A widget set to **Follow app** updates its colours immediately when the app theme changes.
- **Due reminders**: Settings → Due reminders schedules a quiet summary when tasks are due today or overdue. Android 13 and later asks for notification permission the first time; nothing is sent off the device.
- **Full-screen reminders**: mark a task, project or folder when creating or editing it, then turn on Settings → Full-screen reminders. A marked task wakes the screen and opens a full-bleed reminder using the selected theme or reminder preset, following the app's light or dark mode: light mode paints the pale preset with dark type, dark mode the deep preset with white type. The task title, time and project sit above a slide-to-complete track, with the app icon chosen in Appearance above the title; the status-bar notification silhouette follows that icon's shape. Drag the check to finish, use the top-right **Dismiss**, or use the minus and plus buttons to set the snooze length before tapping the snooze pill. Dismissing, snoozing or finishing here also clears the matching Mac reminder while the server is connected. **Open Flowlist** jumps to Today. Each marked task can follow its due time or set its own reminder date and time in the task editor; when a task, parent, project or folder inherits dates, the editor's notification rules preview those effective dates. Every selected full-screen notification time is scheduled, and snoozing a reminder keeps that snooze across app syncs and restarts. The alarm notification also carries **Dismiss** and **Snooze** buttons, so the shade can handle it without opening the reminder. Tasks that come due together share one card: it says how many are due, offers a read-only **View all** list and **Open Flowlist**, which opens a Due now page in the app with all of them. Tap a task there for its details; **Back** returns to the list without losing the others, and **Close** leaves the page, and **Dismiss** clears the whole batch. Only the first alarm rings; later ones in the same minute stay silent, and the batch card has no per-task complete or snooze controls. Android may ask separately for notification, full-screen-intent and exact-alarm permission on recent versions; permission buttons in Settings disappear as soon as you return from Android settings with access granted. Turning the setting on asks for **Display over other apps**, so the reminder can cover another app, such as a video, while the phone is unlocked; without it the alarm notification still appears. An alarm the Mac already dismissed, snoozed or completed stands down before it takes the screen, while **Preview a full-screen reminder** is a local test that stays open and never writes a dismissal. Android's notification header, App info and notification-settings header keep the manifest base app icon because runtime launcher aliases cannot replace it. Settings → Notifications → **Pause media** stops audio and video while the reminder is up, then lets them resume.
- **Backgrounds**: Settings → Appearance lets you choose a background for the app and set its opacity. The photo is copied into app storage, so it stays available without the picker; replace or remove it from the same card. Settings → Notifications → Reminder background gives the full-screen reminder its own setting: the twelve theme ambient gradients (with **Match theme**), or the same background with a separate opacity.

## Settings

Settings is grouped into cards:

- **Appearance** — system/light/dark, theme, accent and launcher icon.
- **Tasks** — first day of the week, the default time used by the date sheet,
  haptics, swipe actions and the row metadata line.
- **Notifications** — due reminders, permission state and a test notification.
- **Connection** — the Mac address, live status (including a paused notice
  when locked items stay on the phone), last sync, a manual sync and unpairing.
- **About** — version and links.

The sync badge is intentionally absent from the top bar. If the Mac has been
unreachable for more than a minute while the app is open, a slim line appears
below the heading; tapping it retries.

## Search

The magnifier in the header searches the cached library by task title, notes,
checklist items, annotations, project notes, folder paths, nearest parent
titles, inherited tags and tag names. Completed tasks are searchable, and the
scope chip searches the current view, including a project's archived tasks,
Trash roots and saved-view matches. Results can be completed in place or
opened.

## Subtasks

Child tasks appear indented under their parent. In the task editor, the
**Subtasks** section lists them and offers **Add subtask**; the new task is
created under the current one and stays in the same project. Completing a
subtask uses the same optimistic offline queue.

Each subtask row has a **move** button that opens a searchable picker of
top-level tasks; choosing one re-parents the subtask there and inherits that
task's project.

Every subtask row also has a drag grip. Long-press it to reorder the children;
the other rows move aside and the list settles into the new order on release.

**Parallel**, **Sequential** and **One-off** are the three step modes; only one
is active. The drag grip for both subtasks and one-off steps is at the far right
of the row. Parallel and Sequential show child tasks; in Sequential only the
first incomplete child can be ticked and later rows are dimmed. One-off shows
checklist-style steps that tick, drag and delete in place and never appear as
tasks. Switching to One-off with child tasks asks first: each child becomes a
step, and notes, dates, tags and priority are removed. Switching back restores
the steps as subtasks.

The project picker is as wide as its row. Its last item is **Create new
project**, and the tag row ends with a **+** chip for a new tag; both select the
new entity on the task. Tag chips wrap onto further lines when they run out of
room.

## Attachments

In the task editor, **Add attachment** opens the system file picker. The file
is uploaded to `attachments/` inside the library and referenced on the task, so
the Mac sees the same path. Tapping an attachment downloads it to the phone's
cache and opens it with any installed viewer; the close button removes it from
the task. The download button saves a durable copy inside the app's private
files, after which the attachment opens without the Mac. Tapping that button
again removes the offline copy.

**Add link** attaches an `http(s)` URL; it opens in the browser and appears in
the same attachment list as files. The dialog also takes an optional **Name**;
leave it empty to show the address as before. Existing links have a rename
action. Links do not show the offline download button; only file attachments
can be saved on the phone. Attachments alone uses the coloured headings: High is
red, Medium amber and Low blue; No priority is a filled badge. Date headings use
the theme accent, and a missing date is a filled badge such as **No due date**.
In dark mode those badges invert to a white fill with grey text. Other views keep
their quiet grey headings. Groups leave clear space between each other.

Uploads go over `POST /api/v1/files` and downloads over `GET /api/v1/files`.
Both require the paired token. Files are capped at 40 MB, and the Mac only
serves paths inside its attachments folder or paths already listed on a task or
project.

### Save everything

**Settings → Library → Offline files** has a **Save all attachments** toggle.
Turning it on downloads every attachment in the library, including project
attachments, and new attachments are saved as the library syncs.

**Remove all offline copies** deletes every saved file from the phone after a
confirmation warning and switches the toggle off. Files on the Mac are never
touched.

## Task rows

Priority is shown by the task circle and the selected pill: red for high,
yellow for medium and blue for low. A flagged task shows a single flag at the
far right of its row; priorities never add their own flag.

The line under the title carries the project, due and planned dates, checklist
and estimate counts, tags and any blocking tag. An upcoming defer date gets a
clock mark and a repeating task a repeat arrow, matching the Mac; the repeat
rule reads in full, such as **every 2 weeks (defer another)**. The line stays
on one row and ellipsizes when it runs out of space.

A parent row shows its completed/total subtask count in a small pill right
beside the chevron at the far right. Subtasks start collapsed. Tap the chevron at the right of a parent row to open
or close its children. Long-press a task to drag it: the middle of another row
nests it, the top edge places it before that sibling and the bottom edge places
it after, so root tasks and subtasks reorder in manual order. While dragging, a
shelf at the bottom offers **Inbox**, project and tag targets plus **Choose
project…** and **Choose tag…** lists for the rest, since the phone has no
visible sidebar during a drag. A project move, Inbox move or tag add shows a
snackbar Undo. The whole row tints while it is the target.


Opening the app checks the latest GitHub release in the background. When a
newer version exists, an **Update available** dialog names the new and current
versions: **Update** opens the APK or release page, and **Cancel** dismisses it
for that launch. Settings → About → **Check for updates** can also check on
demand and offer the APK when a newer version exists.

## Boards

**Browse → Boards** lists boards and opens a horizontally scrollable board page
with column cards tinted by the column colour (background, border and header).
Long-press a column header to add a card, add an existing task, edit the
column or remove it. The column editor sets the name, WIP limit, Block/Warn
policy, colour and description. The board editor sets the name, description,
All tasks or Project filter, swimlane grouping (Project, Folder, Tag, Priority,
Flag) and which card fields appear on card metadata.

Each column card shows its WIP count and card count; cards show completion,
priority/custom colour stripes and metadata (a project name is hidden when the
board is filtered to that project). Cards can be long-pressed and dragged
between columns or reordered within a column, auto-scrolling near screen edges;
the lifted card follows your finger with drop indicators. The card menu moves
the card, opens Card colour, or removes it from the board. **Add card** in a
column opens quick capture straight into that column, and **Add existing** adds
tasks from anywhere in the library as pinned manual cards that stay until
removed, even if they later stop matching the board filter. In Focus mode boards
outside the focus are hidden/dimmed and a focused board shows only relevant
cards. You can also add a task to boards from the task editor's **Boards**
section.

## Saved-view project grouping

Saved perspective editors offer **Group projects by** (folder, project, due/
defer/planned date, next review, added or changed) and **Sort projects by**
(manual, name, date/review/created/added/changed/dropped). Matching projects
render under folder/date headings with their matching actions nested beneath
each project, following the shared Mac/CLI grouping rules.

## Multi-replica sync

**Settings → Connection → Multi-replica sync** on the phone enables the shared
sync log directly from the local Rust core. Enter a shared folder path or an
`https://` Flowlist sync server URL, bearer token, CA certificate PEM (or path)
and optional SHA-256 fingerprint, then use **Enable**, **Sync now**, **Compact
log** or **Compact store**. The card shows the local replica, operation count
and store status; target settings stay on the phone. Locked items remain
device-local, and the existing optional Mac sync card still works alongside it.

## Share to Flowlist

Share text, links and files to Flowlist from Android's share sheet. Plain text
opens Quick capture prefilled; links and files let you create a new task or add
the attachment to an existing one. Sharing several files attaches all of them
at once. Mail apps that share email text (such as Thunderbird/K-9 Mail, which
send a Subject/Date/From/To header block plus body) open Quick capture with
the subject as the title and an **Email body** field saved as notes. Sharing
an `.eml` message imports its subject, body notes and attachments through the
shared Rust email parser and opens the new task; opening an `.eml` with Flowlist
does the same.

## Projects, folders and tags

**Browse** groups open projects under their folders; tapping anywhere on a
folder row folds or opens its projects. **New project** and **New folder** sit
at the top of the list. A folder is a section header with its own menu: edit it,
create a project or child folder inside, or delete the whole tree. A project's menu edits its name, folder, status, dates and tags, archives it,
or deletes it and moves its tasks to Trash. A project opens as a full page
with a back arrow and a banner for status, type, review, progress, dates and
notes. The header search is limited to that project; sort and grouping sit
beside it, the header filter menu narrows by priority, and **Completed** and
**Available** filter the rows. The plus button
adds a task straight into the open project. The editor also manages project
files and links: add an attachment, add a named link, or remove either before
saving.

The project editor also opens from the pencil beside a project's name. The
icon row shows the current icon and opens the full picker only when tapped;
tags wrap onto as many rows as they need. Status
choices are Active, On Hold, Done and Dropped; Done and Dropped leave Browse
and appear in Archive. **Complete with last action** marks the project done
when its last task is ticked. **Archived** hides the project from Browse and
shows it in Archive without changing its status. Each Archive row shows the
project icon, how many of its tasks are done, and its status with the Mac's
check, cross or pause. Swipe right to reopen a Done or Dropped project (or to
clear an explicit archive) and swipe left to delete it after the same
confirmation as Browse; swipes resist elastically at first and give a haptic
tick when the threshold breaks. Settings → Library →
**Archive closed projects** does the same automatically for Done and Dropped
projects.

**Tags** has a New tag row. Each tag's menu renames or re-parents it, or
deletes it from every task and project. Tag names and sibling uniqueness follow
the same rules as the Mac. From the task editor you can move a task to any
open project or toggle its tags.

## Forecast

Forecast opens on a row of seven rounded **date tiles** under the month
eyebrow. Each tile shows the weekday, date and a dot when tasks are due; the
selected current day is filled with the accent colour and a **Today** pill.
Swipe the tiles left or right to move a week forward or back (the strip does
not scroll before the current week). Tap **Show month** beside the month
eyebrow, or drag the handle below the tiles, to open the full month grid; drag
up on the handle or tap **Show week** to fold it back. In full mode swipe left
or right across the month grid to change months. The change animates smoothly,
and the full grid scrolls with the task list so a long day does not squash it.
Tapping a day lists its tasks below the calendar; an off-today selection shows a
**Today** shortcut beside the drag handle. **Agenda** switches back to the
rolling list and hides the month heading and its controls; the choice is
remembered across app restarts.

Forecast covers due dates plus defer dates; **Planned** adds planned dates and
**Due only** drops both defer and planned. A project with a due, defer or
planned date appears as a project row above that day's tasks, with its status.
Settings → Library → **Forecast** picks one undated tag and whether undated
flagged tasks join the list; those appear under **Tagged** and **Flagged** in
Agenda. Long-press a task and drop it on a month or week day to move its due
date there; a timed task keeps its clock time, and the snackbar undoes it.

## Saved perspectives

**Flagged** is a built-in perspective next to Forecast. It lists every task
with the flag turned on, and can be pinned to the bottom bar like any other
perspective. Long-press a perspective in the drawer and drag it up or down to
change the order; the new order is remembered. **Priorities** uses a level
icon, so it is not confused with **Flagged**.

The drawer has a **Saved** section. **New perspective** opens as a card below
the status bar with the simpler flat controls:
text, Inbox only, Flagged only, Status, Projects, Tags with child tags,
Priorities, Due and Defer windows, an estimate range, grouping, sorting and
whether completed tasks appear. The phone evaluates the Mac's full nested
contents tree, including All / Any / None groups, comments, turned-off rules,
tag/project-status rules and date ranges, so a view built on the Mac lists the
same tasks here. Building or rearranging that tree is a Mac editor feature.
Grouping covers project, folder, tag, due, defer, flagged and estimate;
sorting covers manual, due, defer, name, priority, flagged, estimate, created
and completed. Saved perspectives use the Mac's `save_perspective` command, so
they appear there too; the row menu edits or deletes them. The editor also sets
a one-line description, a glyph (a named icon or one emoji), and **Pin to top**.
Pinned views sit in a **Pinned** block above **Saved**, default to a pin glyph,
and stay visible when empty. The description shows under the view title. On a
tablet the rail lists saved views after the built-ins. Each list’s sort is
remembered for that view, so changing Inbox does not reorder Today, Forecast or
the other destinations. The header also carries a filter menu with **Available
only** and All/High/Medium/Low priority, plus a grouping menu on Inbox, Today
and the task-based More lists. Grouping covers project, folder, tag, due,
defer, priority, flag, estimate, added and completed. Filter, grouping and
sort choices are remembered per view; saved views keep the grouping set in
their editor. Settings → Library → **Hide empty views** hides saved
views that match nothing right now; pinned views are never hidden.

## Perspectives and the drawer

The bottom bar holds four perspectives and **Settings** on the far right.
Settings → Appearance → **Bottom bar** assigns each of the four slots; picking
a perspective that already lives in another slot swaps the two. The **Show
labels** switch in that card keeps or removes the names under the dock icons;
with labels off, the icons centre in a shorter dock and keep their
accessibility names. Every row in the drawer shows its task count when the
count is non-zero. Tags and Nearby count tasks rather than tags, and zero
counts stay hidden; an empty saved perspective leaves the slot blank.

Review, Completed, Archive, Trash, Tags, Priorities, Changed and Attachments
open as full pages, not modal sheets. Back returns to the previous perspective.
Inside Tags, Back first returns to the tag list, then leaves Tags.

**Nearby** opens with a single place-search bar above a street map and the
distance-ranked tag list. The street map uses MapLibre with keyless OpenFreeMap
tiles (© OpenStreetMap · OpenFreeMap, shown in the corner); it follows the
app's light or dark appearance and needs a network connection but no Google
Maps SDK, API key or billing. Tap **Radar** on the map to switch to the offline
schematic view: distance rings and the dashed nearby radius around an origin
dot, and one pin per located place with its plain place name (no `#`), a
task-count badge, and a home icon for the home tag. Name pills move above or
beside a pin if another pin or label would cover them, and always draw above
the pins. Tap **Map** to return to the street map. Both views share pinch/drag
pan and zoom, the −, + and Recenter buttons, **All places** to drop the
radius while staying inside the origin's country, and **Full map** with
**Show list** to return (Back in full map returns to the list first). When the
origin and tags can be reverse-geocoded, **All places** keeps only tags in the
same country and the header names it (for example **ALL PLACES · INDIA**);
if country lookup is unavailable it falls back to a country-sized 1,500 km
radius around the origin, so a far search such as Beijing never fits every
place across the world. Tapping a pin or its name selects the
tag, highlights the selected pin (a white pin with an accent rim in the street
map, an accent pin in Radar), centres that pin in the map and scrolls its list
row into view. Nearby remembers whether you last used Street or Radar, even
after restarting the app. Sidebar edge-swipes pause only while a finger is in
the map box, so panning the map never opens the drawer; swipe from outside the
map or use the hamburger to change perspective, and tap outside the drawer to
dismiss it.

Opening Nearby asks for foreground location and uses your phone's position when
allowed. The list header names the active source: **Using your phone's
location**, **Using home · name**, **Using searched place**, or **Using library
location**, with **Home**, **Use my location** and **Update** actions as
appropriate. To set or change the home tag, open More → **Tags** and tap a
geotagged tag's ⋮ menu → **Set as home** (or edit the tag and tap **Use as home
tag**). Setting another tag replaces the old home automatically; **Clear home**
removes it. The home tag shows a home icon instead of `#` in Tags and Nearby,
and Nearby opens on it until you choose your phone location or search for
another place.

Tap **Search for a place or address** to search with Android's place lookup or
pick a saved geotagged tag. Choosing a result temporarily centres Nearby on
that place (shown in the search bar and as **Using searched place**); clear it
with the × or jump to home or your phone with **Home** / **Use my location**.
The map stays visible and centred on the searched place even when no tagged
place is within the radius — the street map draws an accent dot there and
Radar keeps the origin marker — with the empty message and **Show all places
in …** below it. If location access is denied, Nearby says it is
using the home or library location and offers **Allow location**. Clear the
search with × to return to the home or phone origin.

In **Trash**, each deleted task sits in a rounded card with a delete glyph, its
project and **Deleted today/yesterday/date** line, and a **Trash actions** menu
(Restore or Delete forever). The hint line names the swipe directions: swipe
right to restore and left to delete permanently; deleting still asks first.
Swipes feel elastic at the start and tick with a haptic when the threshold
breaks, then spring back or slide away cleanly. Restoring or deleting forever
shows an **Undo** toast that puts the task back where it was (Select all →
Delete forever also offers Undo). Settings → Tasks → **Trash swipes** can swap
those sides or turn swipes off, which brings Restore and Delete buttons back
inside each card. Moving a parent to Trash, restoring it or purging it applies
to its whole subtask tree, and deleting a repeating series does the same. The
empty Trash shows a waste-bin illustration and the **Trash is empty** message.

The hamburger lists only the perspectives that are **not** on the bottom bar,
under a **Perspectives** heading, with the connection status pinned at the
bottom. Settings is never repeated there.

Tag counts match the tag view: active tasks only, including child tags, never
completed or trashed tasks. Nearby pin and list badges follow the shared Nearby
rule instead: each open task counts once at its nearest located tag.

Settings lives in the fifth tab. Its home lists Appearance, Tasks, Library,
Drawer, Notifications, Calendar, Connection, Privacy, Support and About, and
each opens a short page with a back arrow. **Support** opens a Sponsor on
GitHub button plus links to report an issue and read the wiki. **Drawer** has an eye and count control for every built-in row and
saved view, plus switches for the Perspectives and Saved sections. Inbox,
Today and Trash always stay visible; hidden rows and counts also leave the
bottom bar and tablet rail. On a child page the child's name becomes the main heading and the bottom
bar steps away, leaving the back arrow and the page content. The header no
longer carries a gear. **Settings → Tasks → Open on** chooses Inbox, Today,
Forecast or Library for a normal launch, and **Rows → Row metadata** can hide
the project, date and tag line under every task title; the subtask count stays
beside the chevron.

Library defaults — review interval, changed window, completed visibility and
trash retention — write through `update_settings`, so the Mac sees the same
values. Repeating tasks can be set to None, Hourly, Minutes, Daily, Weekly,
Monthly or Yearly, with monthly calendar patterns, and a series can be deleted
in one action.
