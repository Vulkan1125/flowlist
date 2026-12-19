# Flowlist for Android — Google Play readiness

Checked against current Google Play and Android requirements on **16 December
2026**; the store listing copy and preview assets were prepared and checked on
**19 December 2026**. This is a build and policy audit, not a release.
Sideloaded APKs keep all existing features; anything that needs a product
decision or an owner-only Play Console action is listed under
[Blockers for a Play listing](#blockers-for-a-play-listing).

Package: `dev.flowlist.android`  
Version in the tree: `0.14.6` (`versionCode 79`)

## Build requirements

| Requirement | Current state | Status |
| --- | --- | --- |
| Target Android 16, API 36 (new apps and updates since 31 Aug 2026) | `compileSdk = 36`, `targetSdk = 36`, AGP 8.10.1, Gradle 8.11.1, build-tools 36.0.0 | **Done** |
| Android App Bundle for new apps / Play publishing | `android/scripts/release.sh` builds the sideload release APK and the Play AAB (`assembleSideloadRelease` and `bundlePlayRelease`) and writes `android/dist/Flowlist-Android-<version>.apk` and `.aab` | **Done** |
| Play background-location variant | Product flavors: `sideload` keeps `ACCESS_BACKGROUND_LOCATION` and geofence arrival reminders; `play` omits the permission and disables geofence registration while keeping foreground Nearby distances | **Done** |
| 64-bit native libraries | Rust core ships `arm64-v8a` and `x86_64`; `abiFilters` keeps unused 32-bit dependency slices out | **Done** |
| 16 KB page-size support (required for updates from 1 Feb 2027) | All `LOAD` segments in `libflowlist_core.so` and `libandroidx.graphics.path.so` are aligned to `0x4000` for both ABIs | **Done** |
| Debuggable flag off in release | `apkanalyzer manifest debuggable` returns `false` on the signed release APK | **Done** |
| Release signing | Signed with `~/.config/flowlist/android-release.jks`, alias `flowlist` (keep this file and password safe; it becomes the Play upload key) | **Done locally** |
| Base module size | 17 MB AAB, far below the 4 GB cumulative limit; no asset packs | **Done** |
| Version code increments before each upload | `versionCode = 79` at present; bump for every Play upload and never reuse one | Release step |
| New personal Play developer accounts | Closed test with 12 testers for 14 days before production access, if the account was created after 13 Nov 2023 | Account step |

### Verified commands (16 Dec 2026)

```sh
export ANDROID_HOME=/opt/homebrew/share/android-commandlinetools
android/scripts/release.sh --console=plain
```

- Signed APK and AAB built successfully; `lintVitalRelease` passed.
- `apkanalyzer manifest target-sdk` → `36`; `min-sdk` → `26`; `debuggable` →
  `false`.
- `apksigner verify --print-certs` → v2 signature valid; certificate
  SHA-256 `5e510b2fa0381c16b250080176f1e8669eac31ea6df679faf7fefa5c82c2f15d`.
- `jarsigner -verify` → AAB signed, certificate valid until 2054.
- `zipalign -c -P 16 -v 4` → verification successful.
- `llvm-readelf -l` on every `.so` in the AAB → `p_align = 0x4000`.
- Installed the debug build (target 36) on the `flowlist-test` emulator and
  launched the local library: welcome and Inbox screens render correctly with
  edge-to-edge insets.

## Play Console declarations and justification text

Everything below is written to be pasted into Play Console. Items marked
**Owner** require the Play Console account owner; code-side blockers are
resolved in the repository.

### 1. App access

**No login required.** Reviewers can choose **Use Flowlist on this phone** on
the welcome screen. The unit is standalone and works without a Mac, account or
network. The optional **Or sync with a Mac** path requires a Mac running
`flowlist serve`; it is not needed to review the app.

### 2. Ads, content rating, target audience, other declarations

- **Ads:** No ads. No advertising SDK and no `AD_ID` permission.
- **Content rating (IARC):** Utility / Productivity; no user-generated public
  content, no violence, no purchases. Complete the questionnaire in Play
  Console.
- **Target audience:** General productivity users; not designed for children.
- **Health, financial features, government apps, news:** None.
- **Data deletion / account deletion:** No accounts. Library data lives in
  app-private storage and is removed by **Clear storage** or uninstall; users
  can also export and delete their data in the app. Account deletion form is
  not applicable.

### 3. Privacy policy — hosted, listing entry owner step

All apps on closed/open/production tracks need a public, non-editable privacy
policy URL with a valid certificate, linked on the store listing **and inside
the app**. The policy source is [`android-privacy.md`](android-privacy.md) and
its public page is:

<https://vulkan1125.github.io/flowlist/privacy/>

The Android app links to the same URL from **Settings → About → Privacy**.
The remaining step is to paste that URL into the Play Console store listing,
and ensure the policy's developer/entity wording matches the Play developer
name.

### 4. Data safety

Prepared answer: **No data collected or shared.**

Flowlist's library, notes, attachments, task rules and preferences stay in
app-private storage on the phone. There are no accounts, ads, analytics or
crash-reporting SDKs. Optional Mac sync sends library data directly to the
user's own Mac address over their LAN/Tailscale with the pairing token; the
developer never receives it. Location and calendar data are read on device for
optional reminders/Forecast and are not sent to the developer. Link favicons
are fetched directly from the linked site, and the manual update check calls
the public GitHub releases API; neither is used for analytics or advertising.

Before submitting, re-check the merged manifest and dependency list. The
current merged release manifest contains only the app's own permissions plus
AndroidX's signature-level `DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`; no ads,
analytics, crash or attribution SDK permissions are merged in.

### 5. Foreground service declaration — `specialUse` (**review risk**)

Play Console path: **Monitor and improve → App content → Foreground service
types** (shown for apps targeting API 34+).

`ReminderOverlayService` uses `foregroundServiceType="specialUse"` with
`FOREGROUND_SERVICE_SPECIAL_USE`. Other defined FGS types do not fit a
user-enabled reminder card drawn above the current app; `shortService` is
limited to short finishing work and is not appropriate while the user reads
the reminder. The manifest subtype is now the full explanation:

> Shows a user-enabled full-screen reminder for a task the user marked for
> full-screen reminders while another app is in front. The user can complete,
> snooze or dismiss it, and an ongoing notification stays visible while the
> overlay runs.

Paste for Play Console:

- **Functionality:** Full-screen reminders are an opt-in feature in Settings →
  Notifications. The user marks a task, project or folder for a full-screen
  reminder. At the task's due time, Flowlist posts an alarm-category
  notification and, only when the user has granted "Display over other apps",
  starts a foreground service that draws the reminder card over whichever app
  is in front. The card has Complete, Snooze and Dismiss controls and the
  service stops as soon as the reminder is answered.
- **User impact if deferred:** The reminder would arrive as a high-priority
  notification instead of covering the screen, so a user relying on the
  full-screen alert while using another app could miss it until they open the
  notification shade.
- **User impact if interrupted:** The overlay closes; the ongoing notification
  remains as the fallback and the user can open the reminder from it. No data
  is lost because the task stays in the local library.
- **Use case (custom if not listed):** User-scheduled task reminder overlay
  that no other foreground service type covers.
- **Video demo script (30–60 s):**
  1. Settings → Notifications → turn on **Full-screen reminders**; show the
     notification permission, exact-alarm / full-screen-intent settings if
     shown, and the **Display over other apps** screen.
  2. Open a task, turn on **Full screen reminder** and set a due time one
     minute ahead.
  3. Leave Flowlist and open another app (for example a browser).
  4. At due time the reminder card appears over that app; show the ongoing
     notification and the Complete / Snooze / Dismiss controls.
  5. Tap Dismiss and show the card and service notification disappearing.

**Risk:** `specialUse` is allowed only in limited scenarios where no defined
type fits, and every declaration is reviewed. If rejected, the fallback is to
ship without the overlay service and rely on the full-screen intent (lock
screen) and high-priority heads-up notification.

### 6. Full-screen intent declaration — `USE_FULL_SCREEN_INTENT`

Play Console path: **App content → Full-screen intent**. Flowlist is a task
manager, not an alarm-clock or calling app, so:

- **Core functionality of setting alarms / receiving calls:** answer **No**.
- Android 14+ therefore does not auto-grant it. Flowlist already checks
  `NotificationManager.canUseFullScreenIntent()` and links the user to
  **Allow full-screen notifications** in Settings when they enable Full-screen
  reminders. If denied, the alarm still rings as a high-priority heads-up
  notification.
- **Justification:** Users who explicitly enable Full-screen reminders and
  mark a task expect the reminder to take over the lock screen like an alarm.
  The permission is only used for those user-marked reminders at their due
  time, never for marketing, chat or general notifications. It is requested
  through Android's special app access screen; the app degrades to a
  high-priority notification when it is not granted.

### 7. Exact alarms — `SCHEDULE_EXACT_ALARM` (not `USE_EXACT_ALARM`)

Flowlist declares the user-granted `SCHEDULE_EXACT_ALARM`, not the restricted
`USE_EXACT_ALARM`. It checks `AlarmManager.canScheduleExactAlarms()` before
scheduling and falls back to `setAndAllowWhileIdle` when the permission is
denied. Settings → Notifications has a button that opens **Alarms & reminders**
for the user. No restricted exact-alarm declaration is needed; if review asks,
use:

> Users set their own task reminders and full-screen reminders at a time they
> choose. When the user allows "Alarms & reminders", Flowlist uses exact alarms
> so those reminders fire on time; without it they fall back to inexact alarms
> and may be a few minutes late. No reminder is scheduled unless the user set
> it.

### 8. `SYSTEM_ALERT_WINDOW` (no dedicated declaration form)

"Display over other apps" is a special app access granted only by the user. It
is declared solely for the full-screen reminder overlay above. It is never
requested at first launch; turning on **Full-screen reminders** opens the
Android settings screen, and without the grant the alarm still posts a
high-priority notification. The overlay is a full-screen Flowlist reminder
card with Complete, Snooze and Dismiss controls; it does not draw over system
security screens, does not hide its own identity, and stops when answered. Use
this note in review correspondence:

> Flowlist uses "Display over other apps" only to show a task reminder that
> the user explicitly marked for full-screen reminders and enabled in Settings.
> The overlay appears at the due time, shows the task and Complete / Snooze /
> Dismiss controls, and stops immediately when the user answers it. If the
> access is not granted, Flowlist shows a normal high-priority notification and
> all other app features continue to work.

### 9. Location permissions

#### Foreground location (`ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`)

Requested when the user opens **Nearby** (for phone-based Nearby distances) and
when the user turns on **Settings → Notifications → Location reminders**. The
app remains fully usable if denied; Nearby falls back to a home tag, searched
place or the library location. The street map uses MapLibre with keyless
OpenFreeMap tiles; no Google Maps SDK or API key is used.

Note: Google Play's updated minimum-scope location policy takes effect
**27 January 2027** for apps targeting Android 17 (API 37+): one-time location
requests must use the Android location button and `ACCESS_FINE_LOCATION`
requires a Play Console declaration. Flowlist targets API 36 today, so this is
not yet triggered, but revisit it before raising `targetSdk` to 37.

#### Background location (`ACCESS_BACKGROUND_LOCATION`) — resolved for Play

`ACCESS_BACKGROUND_LOCATION` is required by the Play Services Geofencing API
for arrival reminders when Flowlist is closed, which Google Play restricts to
apps whose **core functionality** requires it. The Android app now has two
distribution flavors:

- **`play`** (AAB for Google Play): omits `ACCESS_BACKGROUND_LOCATION`, never
  registers geofences, and hides the Arrival reminders settings card. Foreground
  Nearby distances and place search still work with the foreground location
  permission only.
- **`sideload`** (release APK and debug builds): keeps
  `ACCESS_BACKGROUND_LOCATION` and geofence-backed arrival reminders.

Build or inspect the variants with:

```sh
./gradlew :app:assemblePlayDebug :app:assembleSideloadDebug
```

The Play merged manifest has no `ACCESS_BACKGROUND_LOCATION`; the sideload
manifest keeps it. If a Play declaration for arrival reminders is ever desired
instead of the flavor split, the declaration text below remains a reference:

- **Feature (one feature only):** Arrival reminders for geotagged task tags.
  The user saves a place on a tag (for example a shop or office) and attaches
  tasks to it. Flowlist registers a 250 m geofence and notifies them with the
  open tasks for that tag when they arrive, even when the app is closed.
- **Why background access is needed:** Arrival happens while the user is not
  in Flowlist; foreground location cannot detect entering a geofence when the
  app is closed. The feature is opt-in under Settings → Notifications →
  Arrival reminders and can be turned off at any time.
- **Prominent disclosure wording to show in a dialog before the permission
  prompt:**

  > Flowlist collects location data to enable arrival reminders for geotagged
  > tags even when the app is closed or not in use. Location is used only on
  > this phone to measure Nearby distances and trigger arrival reminders, and
  > is shared with your Mac only if you enable Mac sync. Flowlist does not use
  > location for advertising or analytics.

  The dialog must appear before the runtime permission prompt, include the
  words "location" and "when the app is closed or not in use", and name all
  background location features. The system prompt for foreground location
  currently launches immediately from the button on the settings card, so this
  needs a product change before submission.
- **Video script (≤30 s):** show the disclosure dialog, grant foreground
  location, grant **Allow all the time** in system settings for background
  location, create/select a geotagged tag with an open task, close Flowlist,
  then simulate or walk into the geofence and show the arrival notification.

### 10. Calendar (`READ_CALENDAR`)

Runtime permission requested only when the user turns on **Settings → Calendar
→ Show Calendar events in Forecast**. The settings card explains that access
is read-only and that Flowlist never edits calendars. Events are read on device
to display in Forecast; they are not stored in the library or sent to the
Mac. No separate Play declaration form is required for calendar, and no data
safety collection is declared for it.

### 11. Networking / cleartext traffic

- `INTERNET` and `ACCESS_NETWORK_STATE` support optional Mac sync, Nearby
  street-map tiles/styles/fonts from OpenFreeMap (`tiles.openfreemap.org`),
  Android system geocoder place search, link favicon loading and the manual
  GitHub update check. The offline Radar view and the rest of the app need no
  network; Flowlist does not send library data to OpenFreeMap.
- `android:usesCleartextTraffic="true"` is required because the optional Mac
  server on the local network speaks HTTP with a bearer token; remote access is
  expected over Tailscale. The user must explicitly enter the Mac address and
  pairing code. Not a Play blocker, but document it in review notes if asked;
  a future Network Security Config could scope cleartext further.
- No user data is sent to the developer or any analytics service.

## Store listing kit (ready to upload)

The paste-ready listing copy, store graphics and alt text live in
[`docs/play/`](play/listing.md), checked against Play Console preview asset
requirements on **19 December 2026**:

- **Copy:** app name `Flowlist: Local Task Manager` (28/30), short description
  (72/80), full description (2,086/4,000), category, suggested tags and alt
  text in [`docs/play/listing.md`](play/listing.md).
- **App icon:** [`docs/play/icon-512.png`](play/icon-512.png) — 512×512,
  32-bit RGBA PNG, 204 KB, full square, Original + Slate (Play adds the corner
  radius and shadow).
- **Feature graphic:** [`docs/play/feature-graphic.png`](play/feature-graphic.png)
  — 1024×500, 24-bit RGB PNG without alpha, 475 KB; Slate gradient with the
  Original + Slate icon, Flowlist wordmark, tagline and “No account. No
  cloud.”, all inside the centre lockup.
- **Phone screenshots:** seven 1080×1920 (9:16) 24-bit RGB PNGs in
  [`docs/play/screenshots/`](play/screenshots) showing Today (light and dark),
  Nearby street map, Forecast month view, the Website Relaunch project, the
  app icon picker and Browse. Captured from the real app UI with fictional
  demo data; the only status-bar cleanup was removing the emulator's serial
  console notification icon.
- Regenerate the icon and feature graphic with
  `scripts/make-play-assets.sh`; screenshots are device captures, not
  generated.

The phone screenshots meet Play's recommended floor of at least four
≥1080 px screenshots in 9:16 portrait for screenshot-led placements. The
contact email stays an owner-entered field in Play Console and is not stored
in the repository.

## Blockers for a Play listing

| Blocker | Why it blocks | What is needed |
| --- | --- | --- |
| Play Console account & declarations | FGS `specialUse`, full-screen intent, content rating, data safety, app access, store listing and demo video must be completed by the account owner in Play Console. | Owner: enroll Play App Signing with the upload key, fill the declarations using the text above, record the FGS video, upload the Play AAB (`bundlePlayRelease`) to internal testing first. |
| Fresh Play bundle and version code | The existing `android/dist/Flowlist-Android-0.14.6.aab` was built on 17 December, before Nearby, time zones, Archive, the icon picker and the Support tile; `0.14.6` (`versionCode 79`) is already the shipped sideload release. | Release owner: bump the Android `versionCode` (and matching version in `Cargo.toml`/`docs/android-play.md`), then run `android/scripts/release.sh` to build and sign a fresh `bundlePlayRelease` AAB for upload. Never reuse a version code. |
| Privacy policy listing URL | Every app on closed/open/production tracks must link a public, non-editable HTTPS privacy policy on the listing and in the app. The hosted policy (<https://vulkan1125.github.io/flowlist/privacy/>, verified HTTP 200) and in-app **Settings → About → Privacy** link are done. | Owner: paste the URL into the Play store listing and align the developer/entity name with the Play developer account. |
| `specialUse` FGS approval | Reviewers may reject `specialUse` if they decide the reminder overlay is not a limited-scenario use case. | Owner submits with the text above; if rejected, disable the overlay service and rely on full-screen intent + high-priority notification. |
| Store assets upload, contact email and new-account testing | Listing copy, icon, feature graphic, seven screenshots and alt text are ready in [`docs/play/`](play/listing.md). Play Console still needs the owner to enter a contact email and, for new personal accounts, run a closed test with 12 testers for 14 days. | Owner: paste the copy, upload the prepared graphics, enter the contact email, and run the closed test if required. |

Resolved in the repository: the Play flavor omits background location and
geofences; the privacy policy is hosted at
<https://vulkan1125.github.io/flowlist/privacy/> and linked in-app under
Settings → About → Privacy; Settings now has a Support tile with GitHub
Sponsors, issue and wiki links; and the store listing copy, icon, feature
graphic and phone screenshots are prepared in [`docs/play/`](play/listing.md).

## Sources checked

- Google Play preview assets (icon, feature graphic, screenshots, alt text):
  <https://support.google.com/googleplay/android-developer/answer/9866151>
- Google Play target API requirement:
  <https://developer.android.com/google/play/requirements/target-sdk>
- Android App Bundle and 16 KB pages:
  <https://developer.android.com/guide/app-bundle> and
  <https://developer.android.com/guide/practices/page-sizes>
- Foreground service types and special use:
  <https://developer.android.com/develop/background-work/services/fgs/service-types>
- Play Console foreground service and full-screen intent requirements:
  <https://support.google.com/googleplay/android-developer/answer/13392821>
- Background location permissions and approval:
  <https://support.google.com/googleplay/android-developer/answer/9799150>
- Permissions and APIs that access sensitive information:
  <https://support.google.com/googleplay/android-developer/answer/16558241>
- Data safety:
  <https://support.google.com/googleplay/android-developer/answer/10787469>
