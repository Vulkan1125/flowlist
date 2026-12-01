#!/bin/sh
# Redundant Project and Tags columns: a view that already says the answer does
# not repeat it in a column, and the Layout menu greys the choice out.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the redundant columns probe needs macOS"
	exit 0
fi
if ! command -v swiftc >/dev/null 2>&1; then
	echo "SKIP: swiftc is not installed"
	exit 0
fi
if [ ! -x "$bin" ]; then
	echo "missing $bin; run: cargo build --release" >&2
	exit 1
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-redundant.XXXXXX")
lib=$tmp/lib
state=$tmp/state.json
shots=$tmp/shots
helpers=$tmp/bin
mkdir -p "$lib" "$helpers" "$shots"
pid=""
cleanup() {
	if [ -n "$pid" ]; then
		kill "$pid" 2>/dev/null || true
		wait "$pid" 2>/dev/null || true
	fi
	rm -rf "$tmp"
}
trap cleanup EXIT

swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"

today=$(date +%F)
"$bin" --data-dir "$lib" folder add 'Work' >/dev/null
work=$("$bin" --data-dir "$lib" folder list --json |
	python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["id"])')
"$bin" --data-dir "$lib" project add 'Website' --folder 'Work' >/dev/null
"$bin" --data-dir "$lib" project add 'Personal' >/dev/null
"$bin" --data-dir "$lib" project add 'Marketing' --folder 'Work' >/dev/null
website=$("$bin" --data-dir "$lib" project list --json |
	python3 -c 'import json,sys; print([p["id"] for p in json.load(sys.stdin) if p["name"]=="Website"][0])')
"$bin" --data-dir "$lib" add 'Fix the login redirect' --project 'Website' --tag 'Work/Client' --due "$today" >/dev/null
"$bin" --data-dir "$lib" add 'Review the invoice' --project 'Personal' --tag 'Work/Client' --due "$today" >/dev/null
"$bin" --data-dir "$lib" add 'Plan the campaign' --project 'Marketing' --tag 'Work/Client' --due "$today" >/dev/null
"$bin" --data-dir "$lib" tag add 'Areas/Home' >/dev/null
"$bin" --data-dir "$lib" tag add 'Areas/Office' >/dev/null
areas=$("$bin" --data-dir "$lib" tags --json |
	python3 -c 'import json,sys; print([t["id"] for t in json.load(sys.stdin) if t["path"]=="Areas"][0])')
home=$("$bin" --data-dir "$lib" tags --json |
	python3 -c 'import json,sys; print([t["id"] for t in json.load(sys.stdin) if t["path"]=="Areas / Home"][0])')
"$bin" --data-dir "$lib" add 'Water the plants' --tag 'Areas/Home' >/dev/null
"$bin" --data-dir "$lib" add 'Clear the desk' --tag 'Areas/Office' >/dev/null

value() {
	python3 - "$state" "$1" <<'PY'
import json, sys
try:
    value = json.load(open(sys.argv[1])).get(sys.argv[2])
except (OSError, ValueError):
    value = None
print("" if value is None else value)
PY
}
wait_value() {
	for _ in $(seq 1 80); do
		[ "$(value "$1")" = "$2" ] && return 0
		sleep 0.1
	done
	echo "FAIL: $1 is '$(value "$1")', wanted '$2'" >&2
	exit 1
}
wait_map() {
	for _ in $(seq 1 80); do
		if python3 - "$state" "$1" "$2" <<'PY'
import json, sys
try:
    boxes = json.load(open(sys.argv[1])).get(sys.argv[2]) or {}
except (OSError, ValueError):
    boxes = {}
sys.exit(0 if sys.argv[3] in boxes else 1)
PY
		then return 0; fi
		"$helpers/flowctl" move $((WX + 600)) $((WY + 300))
		sleep 0.1
	done
	echo "FAIL: $1 box '$2' never painted" >&2
	exit 1
}
click_map() {
	point=$(python3 - "$state" "$1" "$2" <<'PY'
import json, sys
b = json.load(open(sys.argv[1]))[sys.argv[2]][sys.argv[3]]
print(int(b[0] + b[2] / 2), int(b[1] + b[3] / 2))
PY
)
	"$helpers/flowctl" mouse $((WX + ${point% *})) $((WY + ${point#* }))
	sleep 0.5
}

launch() {
	rm -f "$state"
	FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui \
		>"$tmp/out.log" 2>"$tmp/err.log" &
	pid=$!
	for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
	window=""
	for _ in $(seq 1 30); do
		window=$("$helpers/window" "$pid" move 40 20 || true)
		wx=$(printf '%s' "$window" | cut -f2)
		wy=$(printf '%s' "$window" | cut -f3)
		WX=${wx%.*}; WX=${WX%,*}; WY=${wy%.*}; WY=${WY%,*}
		[ "$WX" -ge 0 ] && [ "$WY" -ge 0 ] && break
		sleep 0.3
	done
	"$helpers/flowctl" move $((WX + 20)) $((WY + 20))
}

# restart <view-key> <layout> [group]
restart() {
	kill "$pid" 2>/dev/null || true
	wait "$pid" 2>/dev/null || true
	python3 - "$lib/session.json" "$@" <<'PY'
import json, sys
path, view, layout = sys.argv[1], sys.argv[2], sys.argv[3]
options = {"layout": layout}
if len(sys.argv) > 4:
    options["group"] = sys.argv[4]
json.dump({
    "theme": "plain",
    "appearance": "light",
    "view": view,
    "window": [1254.0, 1000.0],
    "inspector": False,
    "vim_mode": False,
    "selected": [],
    "view_options": {view: options},
}, open(path, "w"))
PY
	launch
	sleep 1
}

# assert_columns <expect-project> <expect-tags>
assert_columns() {
	python3 - "$state" "$1" "$2" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
columns = d.get("effective_columns") or []
assert ("project" in columns) == (sys.argv[2] == "yes"), columns
assert ("tags" in columns) == (sys.argv[3] == "yes"), columns
print("  effective columns: " + " ".join(columns))
PY
}

echo "1. A project view drops the Project column"
restart "project:$website" columns
wait_value layout columns
assert_columns no yes
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert "project" in (d.get("columns") or []), d.get("columns")
assert "project" in (d.get("redundant_fields") or []), d.get("redundant_fields")
print("  saved column kept, only the paint is suppressed")
PY

echo "2. The Layout menu greys the redundant column and field out"
click_map header_view_boxes chip
wait_value header_view_menu True
click_map header_view_boxes tab:layout
wait_map header_view_boxes column:project
wait_map header_view_boxes field:project
cp "$state" "$tmp/before.json"
click_map header_view_boxes column:project
click_map header_view_boxes field:project
python3 - "$state" "$tmp/before.json" <<'PY'
import json, sys
now = json.load(open(sys.argv[1]))
before = json.load(open(sys.argv[2]))
assert now["columns"] == before["columns"], (before["columns"], now["columns"])
assert now["hidden_fields"] == before["hidden_fields"], (
    before["hidden_fields"], now["hidden_fields"])
print("  clicking Project changes nothing")
PY
click_map header_view_boxes column:tags
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert "tags" not in (d.get("columns") or []), d.get("columns")
print("  Tags is still selectable and turns off")
PY
click_map header_view_boxes column:tags

echo "3. A folder view drops the Project column while it paints project sections"
restart "folder:$work" columns
assert_columns no yes
echo "3b. Grouping the folder by something else brings the column back"
restart "folder:$work" columns due
assert_columns yes yes

echo "4. A cross-project view keeps it"
restart today columns
assert_columns yes yes

echo "5. Grouping by Project drops the column, other groupings keep it"
restart inbox columns project
assert_columns no yes
restart inbox columns due
assert_columns yes yes

echo "6. A tag view drops the Tags column when every row carries the same tag"
restart "tag:$home" columns
assert_columns yes no
echo "6b. Grouping the tag view by something else brings the column back"
restart "tag:$home" columns due
assert_columns yes yes

echo "7. A parent tag view keeps it, because the children differ"
restart "tag:$areas" columns
assert_columns yes yes

echo "8. A cross-project view keeps the Tags column"
restart today columns
assert_columns yes yes

echo "redundant columns probe: PASS"
