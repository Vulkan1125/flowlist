#!/bin/sh
# Build assets/icons/Flowlist.ico from the source app icon.
#
# Usage: scripts/make-windows-icon.sh
#
# Windows icons sit closer to the edge of their tile than macOS icons, so the
# 1024px artwork is trimmed and scaled to 96% of the canvas before the ICO
# frames are generated. The ICO stores PNG-compressed frames, which Windows
# Vista and newer accept.

set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
source="$root/assets/icons/Flowlist.png"
out="$root/assets/icons/Flowlist.ico"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-icon.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

mkdir -p "$tmp/frames"
swift "$root/scripts/make-windows-icon.swift" "$source" "$tmp/source.png" >/dev/null

for size in 16 24 32 48 64 128 256; do
	sips -z "$size" "$size" "$tmp/source.png" --out "$tmp/frames/$size.png" >/dev/null
done

python3 - "$out" "$tmp/frames" <<'PY'
import struct
import sys
from pathlib import Path

out = Path(sys.argv[1])
frames = sorted(Path(sys.argv[2]).glob("*.png"), key=lambda path: int(path.stem))
images = []
for frame in frames:
    size = int(frame.stem)
    images.append((size, frame.read_bytes()))

# ICONDIR then one ICONDIRENTRY per image, followed by the PNG payloads.
header = struct.pack("<HHH", 0, 1, len(images))
offset = len(header) + 16 * len(images)
entries = bytearray()
payload = bytearray()
for size, data in images:
    # 0 means 256 in the width/height byte.
    dimension = 0 if size >= 256 else size
    entries += struct.pack(
        "<BBBBHHII",
        dimension,
        dimension,
        0,
        0,
        1,  # planes
        32,  # bits per pixel
        len(data),
        offset,
    )
    payload += data
    offset += len(data)

out.write_bytes(header + entries + payload)
print(f"wrote {out} ({len(out.read_bytes())} bytes, {len(images)} frames)")
PY
