# Windows readiness

**Status: public beta (0.15.0).** The installer and executables are unsigned,
and the macOS-only backends below are not in this build. The beta is a GitHub
pre-release, so it is not offered as an in-app update yet.

Flowlist has a native Windows build for **x64** and **ARM64**. The core
(task/project/tag library, undo, CLI and mobile server) is shared and covered by
the same tests; the macOS-specific desktop integrations are either replaced or
deliberately stubbed. This page tracks what works, what is missing and the order
to close the gap.

## Builds and verification

| Build | Where | Verification |
| --- | --- | --- |
| x64 | `windows-latest` | GUI smoke: launch, first frame, add, complete, quit |
| ARM64 | `windows-11-arm` | Same GUI smoke; also run interactively in a Windows 11 ARM VM |

CI uploads `flowlist-windows-x64-release` and
`flowlist-windows-arm64-release`. **Use the release build** when copying an
executable: debug builds read GPUI's HLSL from the source tree, so a moved
debug binary fails at startup with `Error creating DirectWriteTextSystem`.

## Working now

- Core library, paths, file locking, JSON/undo and cross-process reload.
- Library, sidebar, content, inspector, search, add/edit/complete tasks,
  projects, folders, tags, perspectives, forecast, review, archive.
- Custom titlebar with native-sized Windows minimize, maximize and close
  buttons, separated from the app toolbar by a divider. Help, Settings and
  Appearance live behind a `⋯` menu in the leading group, leaving the search
  and the primary actions uncluttered.
- Themes, light/dark, the settings sheet, the in-app quick-capture window.
- Attachments, folders and URLs open through the Windows shell
  (`ShellExecuteW`), including paths with spaces.
- Explorer's **Open with** list offers Flowlist for `.eml` messages. The
  installer registers a per-user ProgID without changing the default mail
  handler; opening a message starts Flowlist, imports it into the same review
  sheet as a drop, and hands it to the running instance when one exists.
- UI type uses Segoe UI (Consolas for code) instead of relying on a missing SF
  Pro fallback.
- The GPUI Windows drop target is wired to the content and inspector file-drop
  handlers; a manual Explorer drop test is still on the QA list.
- The first window is clamped to the primary display, so a library moved
  from macOS with a 1254x1404 window still fits a 1080p screen.
- The executable carries `Flowlist.ico` (16–256 px) and FileVersion/ProductVersion
  resources, so Explorer, the taskbar and Settings > Apps show the real name and
  icon instead of the generic executable.
- `packaging/windows/flowlist.iss` builds one per-user installer containing both
  native executables and picking ARM64 on Windows on ARM. It adds a Start menu
  entry, a normal Settings > Apps uninstall entry, the
  `dev.flowlist.Flowlist` AppUserModelID for notifications, and leaves the
  library untouched. Startup is controlled later from Settings > About. CI builds it from both release artifacts,
  then silently installs, runs and uninstalls it on x64; the first ARM64 and
  upgrade passes are still on the QA list.
- Launched from Explorer or the installer, the GUI removes the console window
  Windows creates for a console-subsystem executable. Started from PowerShell
  or Windows Terminal it leaves the shared console alone.
- A plain space types into the capture bar, filters and settings fields. GPUI's
  Windows backend names space as a key but used to omit its character, so the
  space leaked through to the list shortcut that completes the selected task.
- Ctrl+Alt+Space opens the floating quick-capture panel from any app using
  `RegisterHotKey`; Esc, a plain capture or another press closes it and returns
  focus to the window that had it. If another program owns the chord,
  registration fails quietly and the in-window Add task bar still works.
- Due reminders appear as native Windows toasts (WinRT) while Flowlist is
  running. The Reminders settings can keep Flowlist alive when the window is
  closed: with that option on, the close button, Alt+F4 and the taskbar's Close
  command minimize the window instead of quitting, so reminders keep firing.
  Ctrl+Q still quits. The app writes `dev.flowlist.Flowlist` onto the
  Start-menu shortcut (plus HKCU) so Windows can attribute toasts; Focus
  Assist is applied by Windows. Windows has no per-app notification settings
  until the first toast, so the app treats that first "element not found" as
  allowed and lets the first toast create the settings. The toast launch
  argument carries the library path and task id in a compact hex payload.
  Clicking it starts Flowlist with the same `--data-dir`, and the named-pipe
  handoff focuses the running window and reveals the task.
- Full-screen reminders open on every display as a topmost, tool-window pop-up,
  so a full-screen app does not leave them behind. They can pause the current
  Windows media session first; players that do not publish a media session are
  left alone.
- Settings → About has a Windows **Start at sign-in** switch backed by the
  HKCU Run key; the installer removes any Startup-folder shortcut left by older
  builds.
- Settings → About checks GitHub and, when a newer release has a
  `-windows-setup.exe` asset, downloads it, starts the per-user installer and
  closes Flowlist so the files can be replaced. Reopen Flowlist from the Start
  menu afterwards.
- Settings → About's uninstall button opens Windows Settings > Apps, where the
  installer's uninstaller is listed; the library is left in place.
- Settings hides the macOS-only backends rather than showing dead switches:
  Calendar, Mobile, Dock icon and custom background. The Reminders section,
  including the media-pause switch, plus Updates, Startup and the uninstall
  shortcut are available on Windows.
- CLI, `install-cli`, PowerShell completions, mobile server (start it with
  `flowlist serve` until Windows startup lands).

## Deliberately stubbed or missing

| Area | Current Windows state | Plan |
| --- | --- | --- |
| Explorer drag/drop | GPUI has a drop target; not exercised | test and enable |
| Notifications | WinRT toasts, click-to-open, installed AUMID | opt-in minimize keeps reminders alive; verify Focus Assist |
| Full-screen reminders | topmost in-app window | scheduled reminder while the app is closed |
| Global quick capture | Ctrl+Alt+Space from any app | test chord conflicts, panel z-order |
| Media pause | pauses the current Windows media session | verify Spotify/browser; report players without a session |
| Calendar | EventKit stub | shared ICS source, optional Outlook/Graph |
| Nearby map | schematic fallback; no place search | OSM/MapTiler or raster tiles |
| Installer | x64 silent install/run/uninstall green in CI; ARM64 install/run/uninstall green in the VM | verify upgrade from a published release |
| Updates | downloads and runs the Windows installer | verify in-place update from a real release asset |
| Uninstall/startup | uninstall verified on ARM64; startup writes the HKCU Run key | verify the login launch |
| Mobile server agent | gated ("macOS-only for now") | login task |
| Emoji / high DPI / IME | not exercised | verify Segoe UI Emoji, 100–200% scaling, IME, clipboard |

The missing features are **not accidental breakage**: they are macOS-only
backends that currently return no-ops or a clear "not available" message. The
task data and editing paths are shared and already work.

## Delivery order

1. **Desktop chrome and input.** Caption buttons (done), Ctrl shortcuts (done),
   file/URL opening (done), Explorer drag/drop, fonts/emoji, DPI, hide dead
   macOS-only settings.
2. **Packaging.** `.ico` (done), x64+ARM64 installer (done), updates (done),
   uninstall (Settings > Apps, verified), startup (done), signing. A single
   installer installs the matching executable and provides the Settings > Apps
   uninstall entry.
3. **Notifications and reminders.** Toasts (done for a running app),
   full-screen reminder (done), click-to-open (done), opt-in background
   reminders while minimized (done).
4. **Quick capture and media.** Global hotkey (done), focus restore (done),
   media pause (done).
5. **Optional enrichment.** ICS calendars, Outlook, Nearby map/place search.
6. **QA matrix.** CI smoke on both architectures plus a manual pass for window
   controls, file drops, shortcuts, install/update/uninstall and DPI.

## Verification notes

- CI builds and smoke-tests the GUI on `windows-latest` (x64) and
  `windows-11-arm`, verifies the embedded icon/version, and silently installs,
  runs and uninstalls the x64 installer.
- The ARM64 release was also installed on Windows 11 on ARM in UTM: the
  installer selected the native `0xAA64` executable, the installed app started,
  and uninstall removed the app while keeping the library.
- Interactive checks on that VM passed for the top capture bar (spaces type
  correctly), Ctrl+Alt+Space quick capture, and a due reminder producing a
  native “Flowlist — Toast verification” notification.
- Toast activation now carries the library path, so clicking a toast from a
  custom `--data-dir` instance can find and focus that instance.
- The Windows header was checked live: the leading utility group, centered
  search, toolbar, divider and native-sized caption buttons no longer overlap;
  close hover uses the saturated Windows red.
- The earlier white empty-state overlay could not be reproduced with the mouse
  away. Window enumeration at the due moment found only the main Flowlist
  window, so it was most likely a Windows taskbar thumbnail/compositor overlay,
  not an app window.

## Acceptance for the first Windows beta

- Clean install and launch on Windows 11 x64 and ARM64.
- Add, edit, complete and undo tasks; open an existing library.
- Window drag, resize, minimize, maximize and close; Ctrl shortcuts.
- Attach/open a file and a URL; drop a file from Explorer.
- Uninstall keeps the library by default; update replaces the app in place.
