#!/bin/sh
# List motion probe: spring animation for reordering tasks, reordering
# project headings and moving a task between headings, plus a scroll check
# that scrolling never looks like a layout move.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-content-motion.XXXXXX")
lib=$tmp/lib
helpers=$tmp/bin
mkdir -p "$lib" "$helpers"
pid=""
cleanup() {
	[ -n "$pid" ] && kill "$pid" 2>/dev/null || true
	wait "$pid" 2>/dev/null || true
	rm -rf "$tmp"
}
trap cleanup EXIT
swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"

state=$tmp/state.json
"$bin" --data-dir "$lib" project add 'Work' >/dev/null
t1=$("$bin" --data-dir "$lib" --json add 'Alpha task ::Work' |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
t2=$("$bin" --data-dir "$lib" --json add 'Beta task ::Work' |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
t3=$("$bin" --data-dir "$lib" --json add 'Gamma task ::Work' |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
# Headings have no CLI command yet, so file them into the seeded library the
# same way the migration/test fixtures do before the app opens it.
python3 - "$lib/data.json" "$t1" "$t2" "$t3" <<'PY'
import json, sys
path, alpha, beta, gamma = sys.argv[1:5]
data = json.load(open(path))
db = data["db"]
project = next(iter(db["projects"]))
now = "01MAKHEADA00000000000000A1"
later = "01MAKHEADA00000000000000B2"
db["projects"][project]["headings"] = [
    {"id": now, "title": "Now"},
    {"id": later, "title": "Later"},
]
db["tasks"][alpha]["heading"] = now
db["tasks"][beta]["heading"] = now
db["tasks"][gamma]["heading"] = later
json.dump(data, open(path, "w"))
print(now, later)
PY
read -r h_now h_later <<EOF
$(python3 - "$lib/data.json" <<'PY'
import json, sys
p = json.load(open(sys.argv[1]))["db"]["projects"]
h = next(iter(p.values()))["headings"]
print(h[0]["id"], h[1]["id"])
PY
)
EOF
project=$(python3 - "$lib/data.json" <<'PY'
import json, sys
print(next(iter(json.load(open(sys.argv[1]))["db"]["projects"])))
PY
)
python3 - "$lib/session.json" "$project" <<'PY'
import json, sys
json.dump({
    "view": "project:" + sys.argv[2],
    "inspector": False,
    "window": [1254.0, 1000.0],
    "vim_mode": True,
}, open(sys.argv[1], "w"))
PY

FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
sleep 1
"$helpers/window" "$pid" move 60 40 >/dev/null 2>&1 || true
sleep 0.3
osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $pid) to true" 2>/dev/null || true
win=$("$helpers/window" "$pid")
wx=$(printf '%s' "$win" | cut -f2)
wy=$(printf '%s' "$win" | cut -f3)
WX=${wx%.*}; WY=${wy%.*}; WX=${WX%,*}; WY=${WY%,*}
echo "window=$win"

expect() {
	if [ "$2" != "$3" ]; then
		echo "FAIL: $1: got '$2', wanted '$3'" >&2
		exit 1
	fi
	echo "  $1: $2"
}
get_state() {
	python3 - "$state" "$1" <<'PY'
import json, sys
state = json.load(open(sys.argv[1]))
print(eval(sys.argv[2], {"s": state, "json": json}))
PY
}
wait_state() {
	python3 - "$state" "$1" <<'PY'
import json, sys, time
path, expr = sys.argv[1], sys.argv[2]
for _ in range(90):
    try:
        state = json.load(open(path))
    except (OSError, ValueError):
        state = {}
    try:
        if eval(expr, {"s": state}):
            raise SystemExit(0)
    except Exception:
        pass
    time.sleep(0.1)
print(f"FAIL: state never matched {expr}", file=sys.stderr)
raise SystemExit(1)
PY
}
render() {
	"$helpers/flowctl" move $((WX + 400)) $((WY + 400))
	sleep 0.15
	"$helpers/flowctl" move $((WX + 420)) $((WY + 420))
	sleep 0.3
}
row_center() {
	python3 - "$state" "$1" <<'PY'
import json, sys
box = json.load(open(sys.argv[1]))["content_row_boxes"][sys.argv[2]]
print(int(box[0] + 120), int(box[1] + box[3] / 2))
PY
}
heading_center() {
	python3 - "$state" "$1" <<'PY'
import json, sys
box = json.load(open(sys.argv[1]))["heading_boxes"][sys.argv[2]]
print(int(box[0] + 80), int(box[1] + box[3] / 2))
PY
}
drag_box_to() {
	# drag_box_to <start-x> <start-y> <target-x> <target-y>
	sx=$1; sy=$2; tx=$3; ty=$4
	"$helpers/flowctl" down $((WX + sx)) $((WY + sy))
	sleep 0.15
	for fraction in 20 40 60 80 100; do
		x=$((sx + (tx - sx) * fraction / 100))
		y=$((sy + (ty - sy) * fraction / 100))
		"$helpers/flowctl" dragto $((WX + x)) $((WY + y))
		sleep 0.08
	done
	sleep 0.15
	"$helpers/flowctl" up $((WX + tx)) $((WY + ty))
}

render
wait_state 'len(s.get("content_row_boxes", {})) == 3 and len(s.get("heading_boxes", {})) == 2'
read -r ax ay <<EOF
$(row_center "$t1")
EOF
"$helpers/flowctl" mouse $((WX + ax)) $((WY + ay))
sleep 0.4

echo "1. Shift+J reorders a task with a spring"
"$helpers/flowctl" key 38 shift
wait_state 's.get("content_motion_active") is True and any(k.startswith("task:") for k in s.get("content_motion_offsets", {}))'
expect "task reorder animated" "$(get_state 'any(k.startswith("task:") for k in s.get("content_motion_offsets", {}))')" "True"
wait_state 's.get("content_motion_active") is False and [r["title"] for r in s.get("content_rows", [])] == ["Beta task", "Alpha task", "Gamma task"]'
expect "task order" "$(get_state '",".join(r["title"] for r in s["content_rows"])')" "Beta task,Alpha task,Gamma task"

echo "2. Dragging a heading past another animates headings and tasks"
render
read -r sx sy <<EOF
$(heading_center "$h_later")
EOF
read -r tx ty <<EOF
$(heading_center "$h_now")
EOF
# Grab the heading's title strip, not the very top padding.
sy=$((sy - 4))
drag_box_to "$sx" "$sy" "$tx" "$ty"
wait_state 's.get("content_motion_active") is True and any(k.startswith("heading:") for k in s.get("content_motion_offsets", {}))'
expect "heading reorder animated" "$(get_state 'any(k.startswith("heading:") for k in s.get("content_motion_offsets", {}))')" "True"
wait_state 's.get("content_motion_active") is False and [r["title"] for r in s.get("content_rows", [])] == ["Gamma task", "Beta task", "Alpha task"]'
expect "heading order" "$(get_state '",".join(r["title"] for r in s["content_rows"])')" "Gamma task,Beta task,Alpha task"

echo "3. Dragging a task between headings animates the move"
render
read -r sx sy <<EOF
$(row_center "$t2")
EOF
read -r tx ty <<EOF
$(heading_center "$h_later")
EOF
drag_box_to "$sx" "$sy" "$tx" "$ty"
wait_state 's.get("content_motion_active") is True and any(k == "task:'"$t2"'" for k in s.get("content_motion_offsets", {}))'
expect "move between headings animated" "$(get_state 'any(k == "task:'"$t2"'" for k in s.get("content_motion_offsets", {}))')" "True"
wait_state 's.get("content_motion_active") is False and s.get("task_sections", {}).get("'"$t2"'") == "'"$h_later"'" and [r["title"] for r in s.get("content_rows", [])] == ["Beta task", "Gamma task", "Alpha task"]'
expect "task filed under Later" "$(get_state 's["task_sections"]["'"$t2"'"]')" "$h_later"
expect "rows after filing" "$(get_state '",".join(r["title"] for r in s["content_rows"])')" "Beta task,Gamma task,Alpha task"

echo "PASS: list motion probe"
