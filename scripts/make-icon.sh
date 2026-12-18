#!/bin/sh
# Build the Flowlist app icon set from the Core Graphics drawing script:
# the signature Origami F .icns/PNG, all eight full icons for macOS Dock
# choices, the eight Android adaptive foregrounds and their preview thumbnails.
#
# Usage: scripts/make-icon.sh

set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
icons="$root/assets/icons"
res="$root/android/app/src/main/res"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-icon.XXXXXX")
setdir="$tmp/Flowlist.iconset"
trap 'rm -rf "$tmp"' EXIT

mkdir -p "$icons" "$res/drawable-xxxhdpi" "$res/drawable-nodpi" "$setdir"

variants="origami_f plane stack folio cascade folded_ink folded_paper checklist"
for variant in $variants; do
	swift "$root/scripts/make-icon.swift" "$icons/Flowlist-$variant.png" "$variant"
	swift "$root/scripts/make-icon.swift" \
		"$res/drawable-xxxhdpi/ic_launcher_foreground_$variant.png" "$variant" foreground
	sips -z 192 192 "$icons/Flowlist-$variant.png" \
		--out "$res/drawable-nodpi/ic_icon_$variant.png" >/dev/null
done

for spec in \
	"16:icon_16x16.png" \
	"32:icon_16x16@2x.png" \
	"32:icon_32x32.png" \
	"64:icon_32x32@2x.png" \
	"128:icon_128x128.png" \
	"256:icon_128x128@2x.png" \
	"256:icon_256x256.png" \
	"512:icon_256x256@2x.png" \
	"512:icon_512x512.png" \
	"1024:icon_512x512@2x.png"; do
	scale=${spec%%:*}
	name=${spec#*:}
	sips -z "$scale" "$scale" "$icons/Flowlist-origami_f.png" \
		--out "$setdir/$name" >/dev/null
done

iconutil -c icns "$setdir" -o "$icons/Flowlist.icns"
cp "$icons/Flowlist-origami_f.png" "$icons/Flowlist.png"
echo "wrote $icons/Flowlist.icns, Flowlist.png, 8 designs and Android foregrounds"
