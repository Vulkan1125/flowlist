# Flowlist for Android

Flowlist for Android is a standalone app with its own on-phone library. It
runs the shared Rust `flowlist-core` through a small JNI bridge, so commands,
validation, ordering, undo history, quick-entry parsing and future domain
features match the desktop, CLI and MCP server. No Mac, account or cloud is
required.

The phone library can optionally sync with a Mac running `flowlist serve`
over Wi-Fi or Tailscale. The phone stays local-first: every edit lands in its
own library first and syncs with the Mac when reachable.

## Build

Requirements:

- Android SDK with platform 36 and build-tools 36
- Android NDK (the build script finds the newest installed NDK)
- Rust Android targets:
  ```sh
  rustup target add aarch64-linux-android x86_64-linux-android
  ```
- JDK 17+ (the local setup uses JDK 21)

```sh
export JAVA_HOME=/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home
./gradlew assembleSideloadDebug
adb install -r app/build/outputs/apk/sideload/debug/app-sideload-debug.apk
```

Gradle runs `scripts/build-core.sh` before building; it compiles
`crates/flowlist-android` for `arm64-v8a` and `x86_64` and writes the JNI
libraries into `app/src/main/jniLibs/`.

`scripts/release.sh` signs a sideloadable release APK with the key in
`~/.config/flowlist/`. The privacy policy source is
[`docs/android-privacy.md`](../docs/android-privacy.md), published at
<https://vulkan1125.github.io/flowlist/privacy/>.

The `sideload` flavor keeps `ACCESS_BACKGROUND_LOCATION` and geofence arrival
reminders. The app's About sheet links to the hosted privacy policy.

The SDK location lives in `local.properties` (gitignored):

```properties
sdk.dir=/opt/homebrew/share/android-commandlinetools
```

The core builder also reads `ANDROID_NDK_HOME`, `ANDROID_HOME` or
`ANDROID_SDK_ROOT`.

## Tests

```sh
./gradlew :app:testSideloadDebugUnitTest
cargo test -p flowlist-android
```

Use a debug build on an emulator and a signed release APK for a personal
phone. The unit suites cover the shared query/parity rules in `AndroidQaTest`
and `DataTest`, and the Rust JNI bridge, quick-capture ids/projects and sync
operations in `crates/flowlist-android`.

## Standalone library

1. On first launch choose **Use Flowlist on this phone**.
2. The library is created under the app's private `files/flowlist-local/`
   directory: `data.json`, `history.json`, `journal.jsonl` and `attachments/`.
3. Captures, edits, completions, deletes and undo run through the native core
   immediately; nothing waits for a network.
4. Attachments uploaded on the phone are copied into the local library's
   `attachments/` directory.
5. **Settings → Library → Backup** exports the library as full Flowlist JSON
   and imports a backup or a Mac JSON export. Importing asks first and replaces
   the phone's current library; locked vaults still need their original
   passphrase after import.

## Optional Mac sync

1. On the Mac: **Settings → Mobile**, turn on **Serve to my phone**. The login
   agent keeps the server running after the window closes.
2. Note one of the addresses (LAN or Tailscale) and the six-digit code.
3. On the phone: use **Or sync with a Mac** on the welcome screen, or later
   open **Settings → Connection → Sync with a Mac**, then enter both.
4. The first sync adopts an empty side automatically. When both sides already
   have data it asks whether to **merge both libraries** or replace one side
   with the other; the Mac's library snapshot can then be pulled back.
5. From then on phone edits apply locally immediately and queue for the Mac
   while offline; Mac edits pull in when the Mac is reachable. **Disconnect
   Mac** in Settings → Connection revokes the pairing and keeps the phone
   library unchanged. Existing paired companion installs convert to local
   mirrors with the same Mac on their first online launch.

## Saved-view project grouping

Perspective editors include **Group projects by** and **Sort projects by**.
Matching projects can be grouped by project, folder, due/defer/planned date,
next review, added or changed date, and matching actions nest under each
project row.

## Multi-replica sync

Settings → Connection also has a **Multi-replica sync** card for the shared
HTTPS sync store or a folder target, with bearer token, CA PEM/path, optional
fingerprint and Enable / Sync now / Compact log / Compact store actions.

## Layout

- `crates/flowlist-android/` — Rust JNI bridge over `flowlist-core`
- `data/` — DTOs, the local native API, the optional HTTP client, the snapshot
  cache and the outbox
- `ui/` — Plain design system and the Compose screens
- `scripts/` — device builds, core cross-build and screenshots

## Notes

- Themes: Tomato (default), Plain, Paper, Mist, Catppuccin, Nord, Gruvbox,
  Dracula, Tokyo Night, Vesper, Graphite and Midnight. Light and dark families
  are chosen separately, with theme, wallpaper or custom accent tones and
  eight selectable launcher icon designs (Origami F by default).
- Material 3 Expressive layout and typography: bundled Manrope variable font
  (SIL OFL, see `third_party/Manrope-OFL.txt`), accent overline headers with a
  menu circle and separate circular Search/View buttons (View opens a
  sort/group/filter/select sheet; active options collapse to one slim clearable
  pill), compact rounded task cards, a custom floating bottom dock (Settings →
  Appearance → Bottom bar can show or hide the labels under its icons),
  extended New task FAB (which collapses to a round `+` while scrolling down and
  expands on scroll up), bento Settings grid, compact Library project rows with
  folders collapsed by default, and a quiet single-animation Forecast calendar
  card: arrows flank the month title, plain-text Show week/month actions sit
  around the drag handle, Today appears only after picking a date other than
  today, day markers are dots instead of counts, and past-week paging works;
  Agenda day headers drop count badges and single-group labels. Forecast
  filters (Planned dates, Due dates only and, when calendar access is granted,
  Calendar events) live in the top-right View options sheet under a Forecast
  section; Planned stays visible but disabled while Due only is on and Reset
  view options applies atomically. Inbox zero and Nothing due today use soft
  editorial illustrations directly on the canvas — a larger, detailed quiet
  morning desk by a curtained window with notebook, mug on a coaster, plant
  and pencil (the sun turns into a crescent moon with stars in dark mode), and
  an open paper tray with a coral paper plane — with ink linework and scattered
  dots. Forecast, Browse, Flagged, Review, Completed, Archive, Tags, Nearby and
  Attachments empty states use the same editorial family and are centred in
  the view (desk calendar, folder stack, pennant on a hill, hourglass, stamped
  check sheet, storage box, paper tags, folded map with pin, envelope with
  photo and coral paperclip) and Trash (waste bin with tucked paper); Changed
  and Priorities stay quiet text. Archive and Trash rows are rounded opaque
  cards; Trash shows a labelled actions menu plus clear swipe backgrounds and
  brings Restore/Delete buttons into each card when swipes are off. Settings home has a plain title-only header (no Preferences
  overline, menu or search) and the drawer is not triggerable inside Settings.
  Mist dark mode uses a seafoam teal accent matching light mode. Bottom dock press
  tint matches the selected icon pill exactly. Saved perspective menus include
  Pin to top / Unpin from top. View options use compact Sort / Group / Priority
  dropdown rows, and the shared dropdown selector/menu is slim (38dp rows,
  36dp content-width menu items anchored at the chevron). The New task FAB only collapses when scroll
  is actually consumed, so non-scrollable lists never resize it. Sheets stay
  below the status bar; dialogs have all-round corners; icon-tile drawer;
  tinted canvas/raised card surfaces with full wallpaper dynamic-colour roles.
- Task and project editors use dropdown selector rows (Repeat, Priority,
  Subtask mode, Folder, Type, Status), single Add attachment / Add reminder
  menus, and a primary Save with a More overflow for Convert to project, Move
  to Trash, Delete series and Delete project.
- Empty notes show an **Add note** button; existing notes open in Preview with
  Write/Preview modes.
- Estimates show in hours and minutes (`45m`, `1h 30m`, `5h`) across task rows,
  details and rule summaries.
- Project icons are generated from the same Lucide paths as the Mac app, so
  named project icons match on both platforms.
- Notes open in a rendered card with Write/Preview modes and a formatting
  toolbar; tags are chosen from a searchable tag picker in task, project,
  batch, perspective and Forecast-tag editors.
- Full task editing (title, notes, dates, project, priority, flag, estimate,
  tags and repeat rules), a Forecast calendar, a home-screen widget and due
  reminders.
- **Nearby map:** a single place-search bar above a street map that defaults
  to MapLibre + keyless OpenFreeMap tiles (© OpenStreetMap · OpenFreeMap; light
  or dark style following the app; no Google Maps SDK, API key or billing)
  with a **Radar** chip for the offline Compose schematic map. Both share
  pan/pinch zoom, ± and Recenter, origin dot, tappable pins with task counts,
  selected-pin highlighting, All places, Full map/Show list and list selection
  sync; selecting a searched place keeps the map centred on it even when
  nothing is nearby, All places is scoped to the origin's country (1,500 km
  fallback when country lookup is unavailable), and the street map draws an
  accent dot at the origin. Reminder screens and status-bar silhouettes use
  the app icon shape chosen in Appearance; Android's notification header, App
  info and notification-settings header remain the manifest base icon.
  Radar labels each pin with its plain place name (home tag shows a home
  icon), moves names that would be blocked by pins, draws names above pins and
  thins distance-ring labels when zoomed in. Nearby asks for foreground
  location on open, names the active source — phone, home tag, searched place
  or library location — with **Home** / **Use my location** / **Update**
  actions, and opens on the home tag when set under More → Tags (⋮ menu or
  Edit tag). Selecting a place centres its pin in the map, and the last
  Street/Radar choice is remembered across launches. Drawer edge-swipe
  gestures pause only while a finger is inside the map box, so panning never
  opens the sidebar while edge swipes elsewhere and tapping the scrim to
  dismiss still work. Place search uses Android's geocoder like tag
  geotagging.
- Full-screen reminders draw over another app: complete, dismiss or snooze from
  the card, optionally pausing media. Tasks due together merge into one card.
- Per-item notifications cover Defer, Planned, Latest Start, Due, relative
  alerts and absolute custom times for tasks and projects, configured in each
  item's editor and enabled in Settings → Notifications.
- Cleartext HTTP is enabled for optional LAN Mac sync. Tailscale encrypts
  remote traffic; the bearer token still guards every request.
- Offline captures get a client-generated ULID, so local and synced modes
  share the same identity rules.
- On launch the app checks the latest GitHub release in the background and
  shows an **Update available** dialog with **Update** and **Cancel** when a
  newer version exists. Settings → About can check on demand.
