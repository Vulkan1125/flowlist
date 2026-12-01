#!/bin/sh
# Fluid row geometry: circle, title, chevron, one-circle gap, flag, then the
# metadata line at the far right. Guards the layout against visual regressions
# that behaviour probes cannot see.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-fluidrow.XXXXXX")
lib=$tmp/lib; state=$tmp/state.json; helpers=$tmp/bin
mkdir -p "$lib" "$helpers"
pid=""
cleanup(){ [ -n "$pid" ] && kill "$pid" 2>/dev/null || true; rm -rf "$tmp"; }
trap cleanup EXIT
swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"

parent=$("$bin" --data-dir "$lib" add 'Parent task' --flag --tag kind/feature --json |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
"$bin" --data-dir "$lib" add 'Child' --parent "$parent" >/dev/null
"$bin" --data-dir "$lib" add 'Other row' >/dev/null
python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({"view":"inbox","window":[1254.0,900.0],"inspector":False,
 "view_options":{"inbox":{"layout":"fluid"}}}, open(sys.argv[1],"w"))
PY
FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
"$helpers/window" "$pid" move 40 40 >/dev/null 2>&1 || true
sleep 1

python3 - "$state" "$parent" <<'PY'
import json, sys
state, task = sys.argv[1], sys.argv[2]
d = json.load(open(state))
flag = (d.get("task_flags") or {}).get(task)
chev = (d.get("task_disclosures") or {}).get(task)
meta = (d.get("task_meta") or {}).get(task)
assert flag, ("no flag box", sorted((d.get("task_flags") or {}).keys()))
assert chev, ("no chevron box", sorted((d.get("task_disclosures") or {}).keys()))
assert meta, ("no meta box", sorted((d.get("task_meta") or {}).keys()))
fx, fy, fw, fh = flag
cx, cy, cw, ch = chev
assert fx > cx, ("flag is not after the chevron", chev, flag)
# The chevron container carries the one-circle gap as right padding, so the
# flag starts at its right edge and the container is wider than the icon.
gap = fx - (cx + cw)
assert -1 <= gap <= 2, ("flag is not right after the chevron gap", gap, chev, flag)
assert cw >= 28, ("chevron hit area does not cover the gap", chev)
mx, my, mw, mh = meta
assert mx > fx, ("metadata is not after the flag", flag, meta)
row = (d.get("content_row_boxes") or {}).get(task)
assert row, ("no row box", sorted((d.get("content_row_boxes") or {}).keys()))
row_right = row[0] + row[2]
right = mx + mw
# The row box includes its own padding and the pane gutter; allow that
# margin while still catching a line that sits next to the title.
assert row_right - right <= 72, ("metadata is not right-aligned", row, meta)
print(f"  gap {gap:.0f}px, metadata ends at {right:.0f}px of {row_right:.0f}px")
PY
echo "fluid row probe: PASS"
