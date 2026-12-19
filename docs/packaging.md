# Packaging Flowlist for macOS

Flowlist ships as one executable. The GPUI app, the CLI and the MCP server are
the same binary, so the app bundle only needs that file, the icon and a small
`Info.plist`.

## Build the app

```sh
scripts/package.sh
```

The script:

1. regenerates `assets/icons/Flowlist.icns` when it is missing;
2. reads the version from the workspace `Cargo.toml`;
3. runs `cargo build --release --locked`;
4. creates `dist/Flowlist.app` with `Contents/MacOS/flowlist`,
   `Contents/Resources/Flowlist.icns` and `Contents/Info.plist`;
5. validates the plist and ad-hoc signs the bundle (`codesign --sign -`);
6. packs `dist/Flowlist-<version>.zip`, the release asset the in-app updater
   expects, and `dist/Flowlist-<version>.dmg` with a drag-to-Applications
   shortcut.

The result can be launched from Finder or with:

```sh
open dist/Flowlist.app
```

`dist/` is ignored by Git; build it locally or attach it to a release.

## A separate dev build

For everyday work, package a bundle with its own identity:

```sh
scripts/package.sh --dev
open "dist/Flowlist Dev.app"
```

That writes `dist/Flowlist Dev.app` with bundle identifier
`dev.flowlist.Flowlist.dev`, the name "Flowlist Dev", and no release zip or dmg.
Because the identity differs, Spotlight, Launch Services and `open -a` keep it
apart from an installed release instead of showing two "Flowlist" apps. The
login-time server never pins a `dist/` build, release or dev.

## Publish a release

The in-app update check reads
`https://api.github.com/repos/Vulkan1125/flowlist/releases/latest`, compares
the tag with the running `Cargo.toml` version and downloads the first `.zip`
asset. To publish one:

```sh
# 1. Bump the workspace version in Cargo.toml, then commit.
# 2. Build the app and its zip.
scripts/package.sh

# 3. Build and sign the Android release APK and Play AAB. The sideloaded APK
#    is attached to the GitHub release and read by Android's update checker;
#    the AAB is for Google Play Console uploads.
android/scripts/release.sh --console=plain

# 4. Build a GitHub-ready notes file from the changelog. This joins the
#    editor-wrapped lines, because GitHub turns every source newline into <br>.
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
scripts/release-notes.sh "$version" > "dist/notes-$version.md"

# 5. Tag the release commit and publish a normal (not draft or prerelease)
#    release with the macOS and Android downloads attached.
gh release create "v$version" \
  "dist/Flowlist-$version.zip" \
  "dist/Flowlist-$version.dmg" \
  "android/dist/Flowlist-Android-$version.apk" \
  --title "Flowlist $version" \
  --notes-file "dist/notes-$version.md" \
  --latest
```

Always attach `android/dist/Flowlist-Android-$version.apk` to the release
(not the `.aab`, which Google Play accepts); Android's update checker looks
for an asset whose name starts with `Flowlist-Android-` and ends with `.apk`.
The signed Play bundle stays in `android/dist/Flowlist-Android-$version.aab`
for upload to Play Console.

The app only offers an update when the release tag is numerically newer than
the running version (`v0.2.0` beats `0.1.0`; a suffix such as `-beta.1` is
ignored for the comparison). The zip must keep `Flowlist.app` at its root;
`package.sh` does this. Downloads made by the app go through `curl`, so they
do not carry the quarantine flag that a browser download would.

## Bundle layout

```
dist/Flowlist.app/
  Contents/
    Info.plist
    MacOS/flowlist          the only executable
    Resources/Flowlist.icns
    _CodeSignature/         ad-hoc signature
```

Useful bundle identifiers:

| Key | Value |
| --- | --- |
| `CFBundleIdentifier` | `dev.flowlist.Flowlist` |
| `CFBundleShortVersionString` | workspace version (`0.1.0`) |
| `LSMinimumSystemVersion` | `13.0` |
| `LSApplicationCategoryType` | `public.app-category.productivity` |

## Launch with a specific library

The app accepts the same flags as the CLI. Pass them after `--args`:

```sh
open dist/Flowlist.app --args --data-dir "$HOME/Library/Application Support/Flowlist"
```

When no directory is given, Flowlist uses the platform data directory. The
`FLOWLIST_HOME` environment variable works for launched-from-shell runs:

```sh
FLOWLIST_HOME=/path/to/library dist/Flowlist.app/Contents/MacOS/flowlist
```

## Use the bundled binary as a CLI

```sh
dist/Flowlist.app/Contents/MacOS/flowlist list --json
dist/Flowlist.app/Contents/MacOS/flowlist add 'Draft release notes due:tomorrow'
dist/Flowlist.app/Contents/MacOS/flowlist mcp        # stdio MCP server
```

The same library can be open in the GUI and the CLI at once: writes are
serialized through a cross-process lock and the GUI reloads when another
process changes the library.

## Signing

Ad-hoc bundles carry a stable identifier-based designated requirement. That
lets macOS privacy grants such as Calendar access survive later rebuilds
signed the same way. A real Apple Development or Developer ID identity is still
required for UserNotifications.
 and Gatekeeper

`scripts/package.sh` produces an ad-hoc signature, which is enough for local
use. It is not Developer ID signed or notarized. On another Mac, Gatekeeper may
refuse the first launch; use **System Settings → Privacy & Security → Open
Anyway**, or remove the quarantine flag:

```sh
xattr -d com.apple.quarantine /Applications/Flowlist.app
```

For distribution, sign with a Developer ID certificate and notarize the bundle
before attaching it to a release.

### Signing for notifications

macOS refuses `UNUserNotificationCenter` authorization to an ad-hoc signed
bundle with `Notifications are not allowed for this application`. Notifications
therefore need an Apple-issued identity. Set the identity when packaging:

```sh
FLOWLIST_SIGN_IDENTITY="Apple Development: Your Name (TEAMID)" scripts/package.sh
# or
FLOWLIST_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" scripts/package.sh
```

The script signs with hardened runtime when an identity is supplied and falls
back to ad-hoc, with a warning, otherwise. The app's Settings → Workflow →
Reminders sheet detects the ad-hoc refusal and explains the signing requirement
instead of leaving a toggle that silently does nothing.

## Regenerating the icon

```sh
scripts/make-icon.sh
```

![Flowlist icon system: eight shapes and eight palettes as independent choices](images/icon-designs.png)

The icons are drawn with Core Graphics by `scripts/make-icon.swift` as
**9 shapes × 8 palettes**: shapes `original` (default — the classic
checklist), `origami_f`, `plane`, `stack`, `fan` (Paper Fan), `folio`,
`cascade`, `folded` and `checklist`; palettes `slate` (default — classic
Flowlist blue), `paper`, `ink`, `terracotta`, `sage`, `amber`, `plum` and
`graphite`.
The script writes the 72 transparent 512 px macOS parts under
`assets/icons/parts/` (plus 8 background plates), the 72 Android adaptive
foregrounds
(`android/app/src/main/res/drawable-xxxhdpi/ic_launcher_foreground_<shape>_<palette>.png`),
and the default Original + Slate master into an `.iconset` with `sips`,
packed with `iconutil` for the bundle `.icns`/`.png`. Users choose Shape and
Colour separately (plain gradient swatches for colour); `Theme` maps the
app's family/appearance/accent to the nearest palette, while `Origami F + Ink`
keeps the previous dark icon. macOS composites the chosen Dock icon at
runtime, while Android uses the 72 generated adaptive-icon aliases behind the
two selectors. This needs macOS with the Swift toolchain; the checked-in
`.icns` keeps Linux and CI builds working without it.

## Build without GPUI

For servers or CI where a windowing toolkit is unnecessary:

```sh
cargo build --release --locked --no-default-features
```

That binary keeps the CLI and MCP server and omits the GUI code and its
dependencies.

## Windows

Build a standalone executable on Windows:

```powershell
cargo build --release
.\target\release\flowlist.exe
```

For Windows on ARM:

```powershell
rustup target add aarch64-pc-windows-msvc
cargo build --release --target aarch64-pc-windows-msvc
.\target\aarch64-pc-windows-msvc\release\flowlist.exe
```

The executable embeds `assets/icons/Flowlist.ico` and its version metadata
through `crates/flowlist/build.rs`, so Explorer and Settings > Apps show the
Flowlist name and icon.

## Windows installer

The CI job `windows-installer` downloads both release artifacts and builds one
setup executable with Inno Setup 6.3 or newer:

```powershell
choco install innosetup
./scripts/package-windows.ps1 `
  -X64 dist/windows/x64/flowlist.exe `
  -Arm64 dist/windows/arm64/flowlist.exe
```

That writes `dist/Flowlist-<version>-windows-setup.exe`. The installer:

- runs per user and installs under `%LOCALAPPDATA%\Programs\Flowlist`, so it
  needs no administrator prompt;
- carries both native executables and installs the ARM64 one on Windows on ARM;
- adds a Start menu entry and an optional “Start Flowlist when I sign in”
  shortcut, both carrying the `dev.flowlist.Flowlist` AppUserModelID that
  Windows needs for toast notifications;
- registers the notification identity, an **Open with** entry for `.eml`
  messages, and a normal Settings > Apps uninstall entry;
- never touches the task library, which stays in the user's data directory.

Regenerate the icon after changing the artwork:

```sh
scripts/make-windows-icon.sh
```

It trims the transparent macOS canvas around the ink artwork, scales the result
to 96% of a 1024 px canvas (Windows tiles expect a smaller margin than macOS
icons), then uses `sips` to make 16–256 px frames and packs them as
PNG-compressed entries in `assets/icons/Flowlist.ico`. Run it after
`scripts/make-icon.sh` whenever the icon artwork changes.

CI publishes `flowlist-windows-x64-release` and `flowlist-windows-arm64-release`
from the `windows-latest` and `windows-11-arm` runners.

**Use the release build when copying the executable.** A debug build compiles
its HLSL shaders at runtime from `vendor/gpui/src/platform/windows` using the
build machine's source path. Copying a debug `flowlist.exe` to another machine
makes GPUI fail at startup with `Error creating DirectWriteTextSystem`, which
looks like a GPU problem but is a missing shader source. Release builds embed
the compiled shaders.

The Windows installer has not had a real release/install/uninstall pass yet,
and signing is still outstanding.

