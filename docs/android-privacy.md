# Flowlist for Android — Privacy Policy

**Effective date:** 18 December 2026

Public URL: <https://vulkan1125.github.io/flowlist/privacy/> (generated from this
document at `docs/privacy/index.html`).

This Privacy Policy describes how the Flowlist Android app
(`dev.flowlist.android`), published by the Flowlist project ("Flowlist", "we",
"us"), handles information. Flowlist is a local-first task manager: your
tasks, projects, notes, tags, attachments, dates, notification rules and
preferences are stored on your device, and you do not need an account, a Mac
or an internet connection to use the app.

## Information you create

Content you enter in Flowlist — tasks, projects, folders, tags, notes,
attachments, saved views, checklist items and related dates — is stored in
app-private storage on your device. We do not operate a cloud service and do
not receive this content.

If you choose to pair Flowlist with a Mac running Flowlist's local server,
your library is sent directly between your phone and your Mac at the address
you enter (on your local network, or over a private network such as Tailscale),
authenticated with a pairing code/token. That transfer is between your own
devices; we do not receive it. You can disconnect the Mac at any time in
Settings → Connection, and the phone keeps its library.

You can export your library as a JSON backup or import a backup from Settings
→ Library → Backup. Files you export or attachments you share leave the app
only where you choose to send them.

## Permissions and optional features

- **Notifications:** Flowlist posts task reminders, full-screen reminders and
  due summaries on your device. On Android 13 and later you can grant or deny
  the notification permission. Notification dismissals are sent to your paired
  Mac only when you enable Mac sync.
- **Location (optional):** Nearby asks for foreground location when you open
  it; if you grant location permission, Flowlist uses your device's location
  while the app is open to measure distances in Nearby and save place
  coordinates to tags. Enabling Settings → Notifications → Location reminders
  also registers arrival reminders (geofences) for geotagged tags, which can
  notify you when you arrive even when the app is closed. Flowlist requests
  background location only for this feature. Place coordinates you
  save to a tag are part of your library and are also synced to your paired Mac
  if Mac sync is enabled. Location is processed on your device for these
  features; we do not receive it, and we do not use it for advertising or
  analytics. You can turn Location reminders off or revoke location permission
  in Android settings at any time.
- **Calendar (optional):** If you enable Settings → Calendar, Flowlist reads
  events from the calendars on your device (read-only) so it can show them in
  Forecast. Calendar events are read on your device, are not added to your
  Flowlist library and are not sent to your Mac or to us. You can turn this off
  or revoke Calendar permission at any time.
- **Full-screen reminders and display over other apps (optional):** If you
  enable Full-screen reminders, Flowlist may use Android's notification,
  full-screen-intent, exact-alarm, and display-over-other-apps features to show
  a reminder card for tasks you marked for full-screen reminders. These
  features are controlled by you in Settings and Android's special app access
  screens.
- **Phone/contact (optional):** on a task you can tap **Pick contact** to
  choose one phone number through Android's system contacts picker, or type a
  name and number manually. Flowlist does not request the contacts permission,
  does not read or import your address book, and only stores the selected name
  and number with that task in your library (and therefore in Mac sync if
  enabled). Tapping the Contact card opens the dialer with the number
  prefilled; Flowlist does not request call permission and never places a call
  itself. Contact numbers are not shown in notifications or widgets.
- **Files and attachments:** Flowlist only accesses files you pick with the
  Android file picker or share to Flowlist.

## Network requests

Flowlist does not include advertising, analytics, crash-reporting or tracking
SDKs, and does not sell or share personal data.

The app makes network requests only for:

- **Optional Mac sync:** directly to the Mac address you configure, as
  described above.
- **Map tiles:** when the Nearby street map is shown, the app requests the map
  style, vector tiles and fonts from OpenFreeMap (`tiles.openfreemap.org`),
  which also receives standard request information such as your IP address and
  user agent and the map area you are viewing, under OpenFreeMap's own privacy
  practices. Flowlist sends no account, task or personal library data with
  these requests. The offline **Radar** view makes no network requests.
- **Place search:** when you search for a place or address to geotag a tag or
  centre Nearby, the query text is resolved by Android's system geocoder; the
  phone's configured geocoding service processes that query under its own
  privacy policy. Flowlist sends no task or library content with it.
- **Link favicons:** when you attach a web link, the app may request the
  site's favicon directly from that site to display beside the link.
- **Update check:** when you ask Flowlist to check for an Android update, it
  requests the public GitHub releases API for the Flowlist repository
  (`api.github.com`). Like any web request, GitHub receives standard request
  information such as your IP address and user agent under GitHub's own
  privacy policy. We do not receive that request.

## Data retention and deletion

Your library stays on your device until you delete it. You can remove
individual items in the app, move tasks to Trash, delete saved attachments,
export a backup, or remove all app data with Android's **Clear storage** or by
uninstalling Flowlist. If you paired a Mac, disconnecting Mac sync stops
further transfers; data already on your Mac is managed by you there. Automatic
backups are disabled for the app (`allowBackup="false"`), so Android cloud
backup does not copy your library.

## Security

Flowlist runs its shared Rust core locally and keeps app data in app-private
storage. Mac sync requires a pairing code and bearer token; local-network sync
uses HTTP on your own network, and we recommend Tailscale or another encrypted
private network for remote access. No method of transmission or storage is
perfectly secure, so protect your device and your exported backups.

## Children

Flowlist is a general productivity app and is not directed to children under
13 (or the minimum age required in your country). We do not knowingly collect
personal information from children.

## Changes to this policy

We may update this policy if Flowlist's features or legal requirements change.
The updated policy will show a new effective date, and material changes will be
reflected in the app or store listing before they take effect.

## Contact

Questions about this policy or Flowlist's privacy practices can be sent through
<https://github.com/Vulkan1125/flowlist/issues>.
