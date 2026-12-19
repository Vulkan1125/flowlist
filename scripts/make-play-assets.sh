#!/bin/sh
# Build the Google Play store graphics that are stored in docs/play:
# the 512 px full-square app icon and the 1024x500 feature graphic.
# Phone screenshots are real device captures, not generated here.
#
# Usage: scripts/make-play-assets.sh

set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/docs/play"
font="$root/android/app/src/main/res/font/manrope_variable.ttf"
mkdir -p "$out"

swift "$root/scripts/make-icon.swift" "$out/icon-512.png" original slate play
swift "$root/scripts/make-play-graphic.swift" \
	"$out/icon-512.png" "$out/feature-graphic.png" "$font"

echo "wrote $out/icon-512.png and $out/feature-graphic.png"
