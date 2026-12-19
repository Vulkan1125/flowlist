# Flowlist for Android — Google Play listing

Prepared on **19 December 2026** for package `dev.flowlist.android`.
Everything in this folder is ready to upload or paste into Play Console; the
remaining owner-only Play Console steps are tracked in
[`../android-play.md`](../android-play.md#blockers-for-a-play-listing).

## Store settings

| Field | Value |
| --- | --- |
| App name | `Flowlist: Local Task Manager` (28/30 characters) |
| Short description | `Offline, local-first to-do list with projects, reminders and no account.` (72/80) |
| Full description | Below (2,086/4,000 characters) |
| App category | Productivity |
| Tags (suggested) | Task management, To-do list, Reminders, Productivity, Offline |
| Contact email | **Owner:** enter the Play Console developer contact email; it is not stored in this repository |
| Website | `https://github.com/Vulkan1125/flowlist` (optional) |
| Privacy policy | `https://vulkan1125.github.io/flowlist/privacy/` |
| App access | No login required — reviewers can choose **Use Flowlist on this phone** |
| Ads | No ads |
| Target audience | General productivity users; not designed for children |
| Content rating | Utility / Productivity; complete the IARC questionnaire (see [`../android-play.md`](../android-play.md)) |

## Listing copy

### App name

```text
Flowlist: Local Task Manager
```

### Short description

```text
Offline, local-first to-do list with projects, reminders and no account.
```

### Full description

```text
Flowlist is a fast, local-first task manager for Android. Keep your tasks, projects, notes and reminders on your phone — no account, no ads, no tracking, and it works offline.

Capture a task in seconds, plan your day in Today, and see the month ahead in Forecast. Organise projects in folders, break work into subtasks and checklists, attach notes and links, and use tags to group related tasks across projects.

PLAN YOUR DAY
• Inbox for unscheduled tasks, Today for what is due, Forecast for the month ahead
• Due dates, defer dates, planned dates and time estimates
• Floating or fixed time zones for every date
• Optional reminders for tasks and due dates, including full-screen reminders
• Repeating tasks, priorities, flags and project reviews

FIND THINGS NEARBY
• Nearby shows geotagged tags on a street map with distances from your phone or a home tag
• Switch to the offline radar view when you are out of coverage
• Search for a place or address, or use your phone, home tag or library location
• Street map built with MapLibre and OpenFreeMap — no Google Maps SDK or API key

MAKE IT YOURS
• Projects with icons, notes, headings and progress
• Tags, saved perspectives, checklists and attachments
• Light and dark appearance with theme families and accent colours
• 9 app icon shapes and 8 colour choices, including a theme-following option

PRIVATE BY DESIGN
• Your library lives in app-private storage on your phone
• No sign-up, no cloud service, no analytics and no advertising
• Works completely offline; the street map and place search need a connection
• Export or import a JSON backup at any time
• Optional sync with Flowlist on your Mac over your local network or Tailscale, using a pairing code — data goes directly between your devices

ON YOUR MAC
Flowlist is also available for macOS with a command-line tool and an MCP server. Use the same local-first library on your desktop, or pair your phone with your Mac for direct sync.

Flowlist is free and open source under the MIT licence. If it saves you time, you can support development through GitHub Sponsors.
```

## Graphics

All graphics in this folder are upload-ready.

| Asset | File | Spec | Notes |
| --- | --- | --- | --- |
| App icon | [`icon-512.png`](icon-512.png) | 512×512, 32-bit RGBA PNG, 204 KB | Full square, Original + Slate default; Play applies the 30% corner radius and shadow. Regenerate with `scripts/make-play-assets.sh`. |
| Feature graphic | [`feature-graphic.png`](feature-graphic.png) | 1024×500, 24-bit RGB PNG (no alpha), 475 KB | Slate gradient, Original + Slate icon, Manrope wordmark, tagline and “No account. No cloud.” Key content stays in the centre 607×~190 px lockup. Regenerate with `scripts/make-play-assets.sh`. |
| Phone screenshots | [`screenshots/`](screenshots) | 7 × 1080×1920, 24-bit RGB PNG (no alpha), 126–402 KB each | 9:16 portrait, ≥1080 px long side, real app UI from the `sideload` debug build (`0.14.6`, `versionCode 79`) on an Android 15 (API 35) emulator at 420 dpi. No device frames, added text or captions. |

### Feature graphic alt text (max 140 characters)

```text
Flowlist on a blue background with the checklist app icon, the word Flowlist, and Local-first tasks & reminders. No account. No cloud.
```

### Phone screenshots (upload in this order)

| # | File | Alt text (max 140 characters) |
| --- | --- | --- |
| 1 | [`screenshots/01-today.png`](screenshots/01-today.png) | `Flowlist Today view in light mode showing an overdue bill and four tasks with projects, times, tags and flags.` |
| 2 | [`screenshots/02-nearby.png`](screenshots/02-nearby.png) | `Flowlist Nearby street map of San Francisco with red pins for geotagged home, errands, work, reading and coffee tags.` |
| 3 | [`screenshots/03-forecast.png`](screenshots/03-forecast.png) | `Flowlist Forecast month grid for December 2026 with dots marking scheduled days and a selected day with no tasks.` |
| 4 | [`screenshots/04-project.png`](screenshots/04-project.png) | `Flowlist project page for Website Relaunch with its rocket icon, 2 of 6 progress bar, and open tasks with flags and checklists.` |
| 5 | [`screenshots/05-app-icon.png`](screenshots/05-app-icon.png) | `Flowlist appearance settings showing nine app icon shapes and eight colour swatches, with Original and Slate selected.` |
| 6 | [`screenshots/06-library.png`](screenshots/06-library.png) | `Flowlist Browse screen with Personal and Work folders; Work is expanded to show Client Onboarding and Website Relaunch.` |
| 7 | [`screenshots/07-today-dark.png`](screenshots/07-today-dark.png) | `Flowlist Today view in dark mode showing an overdue bill and four tasks with projects, times and tags.` |

### Screenshot notes

- Captured with the default appearance (Plain theme, Tomato accent, Original +
  Slate icon) and the light Today, Nearby, Forecast, project, icon picker and
  Browse screens, plus dark mode Today for screenshot 7.
- Demo library data is fictional (projects, tasks, tags and San Francisco
  coordinates) and contains no personal data or Mac pairing information.
- The status bar clock was set to 9:41 and the emulator's ongoing “Serial
  console enabled” notification icon was removed from the status bar; nothing
  in the app UI was edited.
- Play requires at least two phone screenshots; seven 1080×1920 9:16 captures
  meet the ≥4 screenshots at ≥1080 px recommendation for screenshot-led
  placements.

### Regenerating the graphics

```sh
scripts/make-play-assets.sh
```

This writes `docs/play/icon-512.png` (via `scripts/make-icon.swift` in `play`
mode, Original + Slate) and `docs/play/feature-graphic.png` (via
`scripts/make-play-graphic.swift`, using the bundled Manrope variable font).
Screenshots are captured from a running build and are not generated.

## Before uploading

Play Console needs a fresh signed AAB from the current tree; the existing
`android/dist/Flowlist-Android-0.14.6.aab` predates Nearby, time zones,
Archive, the icon picker and the Support tile. Bump
`android/app/build.gradle.kts` `versionCode` (and the matching version in
`Cargo.toml`, `docs/android-play.md`) before building
`bundlePlayRelease` with `android/scripts/release.sh`, and never reuse a
version code. Do not include the sideload-only arrival reminders feature in
the Play listing copy — the `play` flavor omits background location and
geofences.
