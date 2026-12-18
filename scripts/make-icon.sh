#!/bin/sh
# Build the Flowlist icon system from the Core Graphics drawing script:
# 8 shapes × 8 palettes for Android adaptive foregrounds, macOS Dock parts,
# and the default Origami F + Paper bundle icon in .icns/.png.
#
# Usage: scripts/make-icon.sh

set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
icons="$root/assets/icons"
parts="$icons/parts"
res="$root/android/app/src/main/res"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-icon.XXXXXX")
setdir="$tmp/Flowlist.iconset"
trap 'rm -rf "$tmp"' EXIT

rm -rf "$parts"
mkdir -p "$parts" "$res/drawable-xxxhdpi" "$setdir"

shapes="origami_f plane stack fan folio cascade folded checklist original"
palettes="paper ink terracotta slate sage amber plum graphite"

for palette in $palettes; do
	swift "$root/scripts/make-icon.swift" \
		"$parts/background_$palette.png" background "$palette" background
	for shape in $shapes; do
		swift "$root/scripts/make-icon.swift" \
			"$res/drawable-xxxhdpi/ic_launcher_foreground_${shape}_${palette}.png" \
			"$shape" "$palette" foreground
		swift "$root/scripts/make-icon.swift" \
			"$parts/foreground_${shape}_${palette}.png" \
			"$shape" "$palette" mac
	done
done

swift "$root/scripts/make-icon.swift" "$tmp/icon_1024.png" origami_f paper master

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
	sips -z "$scale" "$scale" "$tmp/icon_1024.png" --out "$setdir/$name" >/dev/null
done

iconutil -c icns "$setdir" -o "$icons/Flowlist.icns"
cp "$tmp/icon_1024.png" "$icons/Flowlist.png"
echo "wrote $icons/Flowlist.icns, Flowlist.png, 8 shapes × 8 palettes"
