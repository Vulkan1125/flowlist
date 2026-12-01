#!/bin/sh
# Column resize probe: dividers move freely with no fixed width ceiling, stop
# only at a column's content floor, and keep the block's edges where they are.
# Uses short content so no column sits on its own measured text floor.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-colresize.XXXXXX")
lib=$tmp/lib
state=$tmp/state.json
helpers=$tmp/bin
mkdir -p "$lib" "$helpers"
pid=""
cleanup() {
	if [ -n "$pid" ]; then
		kill "$pid" 2>/dev/null || true
		wait "$pid" 2>/dev/null || true
	fi
	rm -rf "$tmp"
}
trap cleanup EXIT

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the column resize probe needs macOS"
	exit 0
fi
swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"

"$bin" --data-dir "$lib" add 'First task' >/dev/null
"$bin" --data-dir "$lib" add 'Second task' >/dev/null
"$bin" --data-dir "$lib" add 'Third task' >/dev/null

python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({
    "view": "inbox",
    "window": [1252.0, 702.0],
    "inspector": False,
    "view_options": {
        "inbox": {
            "layout": "columns",
            "columns": ["due", "flag"],
            "column_widths": {"due": 240.0, "flag": 240.0},
            "column_width_basis": 768.0,
        }
    },
}, open(sys.argv[1], "w"))
PY

FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
window=$("$helpers/window" "$pid" move 40 40 || true)
wx=$(printf '%s' "$window" | cut -f2); wy=$(printf '%s' "$window" | cut -f3)
WX=${wx%.*}; WX=${WX%,*}; WY=${wy%.*}; WY=${WY%,*}
sleep 0.8

wait_box() {
	for _ in $(seq 1 60); do
		python3 - "$state" "$1" <<'PY' && return 0
import json, sys
boxes = json.load(open(sys.argv[1])).get("column_boxes") or {}
sys.exit(0 if sys.argv[2] in boxes else 1)
PY
		"$helpers/flowctl" move $((WX + 700)) $((WY + 300))
		sleep 0.1
	done
	echo "FAIL: column box '$1' never painted" >&2
	exit 1
}
drag_grip() {
	wait_box "$1"
	point=""
	previous=""
	for _ in $(seq 1 20); do
		point=$(python3 - "$state" "$1" <<'PY'
import json, sys
x, y, w, h = json.load(open(sys.argv[1]))["column_boxes"][sys.argv[2]]
print(int(x + w / 2), int(y + h / 2))
PY
)
		[ "$point" = "$previous" ] && break
		previous=$point
		"$helpers/flowctl" move $((WX + 700)) $((WY + 300))
		sleep 0.15
	done
	"$helpers/flowctl" drag $((WX + ${point% *})) $((WY + ${point#* })) \
		$((WX + ${point% *} + $2)) $((WY + ${point#* }))
	sleep 0.6
}
# A drag writes every visible column from the widths on screen, so the stored
# set can never drift from the painted one and force a re-fit next frame.
check_stored_matches_painted() {
	python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
stored = d.get("column_widths") or {}
painted = d.get("column_rendered_widths") or {}
for key, width in painted.items():
    assert key in stored, (key, sorted(stored))
    assert abs(stored[key] - width) <= 1.0, (key, stored[key], width)
PY
}

python3 - "$state" <<'PY'
import json, sys
painted = json.load(open(sys.argv[1]))["column_rendered_widths"]
assert abs(painted["due"] - 240) <= 1 and abs(painted["flag"] - 240) <= 1, painted
print("1. Both columns start at 240px")
PY

drag_grip "resize:due" -40
python3 - "$state" <<'PY'
import json, sys
painted = json.load(open(sys.argv[1]))["column_rendered_widths"]
assert painted["due"] <= 205, painted
assert painted["flag"] >= 275, painted
print(f"2. No ceiling: Due {painted['due']:.0f}px, Flag grew past 240 to {painted['flag']:.0f}px")
PY
check_stored_matches_painted

drag_grip "resize:due" 40
python3 - "$state" <<'PY'
import json, sys
painted = json.load(open(sys.argv[1]))["column_rendered_widths"]
assert 235 <= painted["due"] <= 250, painted
assert 230 <= painted["flag"] <= 250, painted
print(f"3. The same divider moves back: Due {painted['due']:.0f}px, Flag {painted['flag']:.0f}px")
PY
check_stored_matches_painted

# A long drag grows the left column until the neighbour reaches its content
# floor (36px), not at any fixed maximum.
drag_grip "resize:due" 120
drag_grip "resize:due" 120
python3 - "$state" <<'PY'
import json, sys
painted = json.load(open(sys.argv[1]))["column_rendered_widths"]
assert painted["due"] >= 400, painted
assert painted["flag"] <= 50, painted
print(f"4. The drag runs until the floor: Due {painted['due']:.0f}px, Flag {painted['flag']:.0f}px")
PY
check_stored_matches_painted

before=$(python3 - "$state" <<'PY'
import json, sys
p = json.load(open(sys.argv[1]))["column_rendered_widths"]
print(f"{p['due']:.1f} {p['flag']:.1f}")
PY
)
drag_grip "resize:due" 40
python3 - "$state" "$before" <<'PY'
import json, sys
p = json.load(open(sys.argv[1]))["column_rendered_widths"]
before = [float(x) for x in sys.argv[2].split()]
assert abs(p["due"] - before[0]) <= 1, (before[0], p["due"])
assert abs(p["flag"] - before[1]) <= 1, (before[1], p["flag"])
print("5. At the content floor the divider stops; nothing else moves")
PY

echo "ALL COLUMN RESIZE CHECKS PASSED"
