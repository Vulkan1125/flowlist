#!/bin/sh
# A grouping the user picked shows its header even when the view resolves to a
# single group. Ungrouped views keep their header-free single "all" list.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the group single probe needs macOS"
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

tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-group-single.XXXXXX")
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

swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"

"$bin" --data-dir "$lib" project add 'Website' >/dev/null
project=$("$bin" --data-dir "$lib" project list --json |
	python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["id"])')
today=$(date +%F)
"$bin" --data-dir "$lib" add 'One task' --project 'Website' --tag 'Work' --due "$today" >/dev/null
"$bin" --data-dir "$lib" add 'Another task' --project 'Website' --tag 'Work' --due "$today" >/dev/null
tag=$("$bin" --data-dir "$lib" tags --json |
	python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["id"])')
# A nested tag whose view spans its children.
"$bin" --data-dir "$lib" tag add 'Areas/Home' >/dev/null
areas=$("$bin" --data-dir "$lib" tags --json |
	python3 -c 'import json,sys; print([t["id"] for t in json.load(sys.stdin) if t["path"] == "Areas"][0])')
home=$("$bin" --data-dir "$lib" tags --json |
	python3 -c 'import json,sys; print([t["id"] for t in json.load(sys.stdin) if t["path"] == "Areas / Home"][0])')
"$bin" --data-dir "$lib" add 'Water the plants' --tag 'Areas/Home' >/dev/null
"$bin" --data-dir "$lib" add 'Fix the shelf' --tag 'Areas/Home' >/dev/null

python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({
    "view": "today",
    "window": [1200.0, 900.0],
    "inspector": False,
    "selected": [],
    "vim_mode": True,
    "view_options": {"today": {"group": "project"}},
}, open(sys.argv[1], "w"))
PY

FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done

window=""
for _ in $(seq 1 30); do
	window=$("$helpers/window" "$pid" move 40 20 || true)
	wx=$(printf '%s' "$window" | cut -f2)
	wy=$(printf '%s' "$window" | cut -f3)
	WX=${wx%.*}; WX=${WX%,*}
	WY=${wy%.*}; WY=${WY%,*}
	[ "$WX" -ge 0 ] && [ "$WY" -ge 0 ] && break
	sleep 0.3
done

wait_value() {
	for _ in $(seq 1 60); do
		if python3 - "$state" "$1" "$2" <<'PY'
import json, sys
sys.exit(0 if str(json.load(open(sys.argv[1])).get(sys.argv[2])) == sys.argv[3] else 1)
PY
		then return 0; fi
		sleep 0.1
	done
	echo "FAIL: $1 never became $2" >&2
	exit 1
}

wait_groups() {
	want=$1
	for _ in $(seq 1 80); do
		if python3 - "$state" "$want" <<'PY'
import json, sys
groups = json.load(open(sys.argv[1])).get("content_groups") or {}
sys.exit(0 if sys.argv[2] in groups else 1)
PY
		then return 0; fi
		"$helpers/flowctl" move $((WX + 600)) $((WY + 300))
		sleep 0.1
	done
	echo "FAIL: content_groups never contained '$want'" >&2
	exit 1
}

wait_groups "project:$project"
python3 - "$state" "$project" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
groups = d["content_groups"]
rows = d.get("content_rows") or []
assert "project:" + sys.argv[2] in groups, groups
assert len(rows) == 2, rows
print(f"  one project, grouped by project: header shown, {len(rows)} rows")
PY

# The header folds like any other.
"$helpers/flowctl" mouse $((WX + 300)) $((WY + 150))
sleep 0.2
box=$(python3 - "$state" "$project" <<'PY'
import json, sys
x, y, w, h = json.load(open(sys.argv[1]))["content_groups"]["project:" + sys.argv[2]]
print(int(x + w / 2), int(y + h / 2))
PY
)
"$helpers/flowctl" mouse $((WX + ${box% *})) $((WY + ${box#* }))
sleep 0.6
python3 - "$state" "$project" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert "group:project:" + sys.argv[2] in (d.get("collapsed") or []), d.get("collapsed")
print("  the single-group header folds")
PY
"$helpers/flowctl" mouse $((WX + ${box% *})) $((WY + ${box#* }))
sleep 0.6

# Ungrouped Today with one date section stays header-free.
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
pid=""
rm -f "$state"
python3 - "$lib/session.json" <<'PY'
import json, sys
path = sys.argv[1]
d = json.load(open(path))
d["view_options"] = {"today": {}}
json.dump(d, open(path, "w"))
PY
FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out2.log" 2>"$tmp/err2.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
for _ in $(seq 1 30); do
	window=$("$helpers/window" "$pid" move 40 20 || true)
	wx=$(printf '%s' "$window" | cut -f2)
	WX=${wx%.*}; WX=${WX%,*}
	[ "$WX" -ge 0 ] && break
	sleep 0.3
done
sleep 1
"$helpers/flowctl" move $((WX + 600)) $((WY + 300))
sleep 0.4
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
groups = d.get("content_groups") or {}
rows = d.get("content_rows") or []
assert "all" not in groups, groups
assert len(rows) == 2, rows
print(f"  ungrouped Today: no header, {len(rows)} rows")
PY

# A project view grouped by its own project repeats the page title, so it
# keeps the flat list.
restart() {
	kill "$pid" 2>/dev/null || true
	wait "$pid" 2>/dev/null || true
	rm -f "$state"
	python3 - "$lib/session.json" "$@" <<'PY'
import json, sys
path = sys.argv[1]
d = json.load(open(path))
d["view"] = sys.argv[2]
d["view_options"] = {sys.argv[2]: {"group": sys.argv[3]}}
json.dump(d, open(path, "w"))
PY
	FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out3.log" 2>"$tmp/err3.log" &
	pid=$!
	for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
	for _ in $(seq 1 30); do
		window=$("$helpers/window" "$pid" move 40 20 || true)
		wx=$(printf '%s' "$window" | cut -f2)
		WX=${wx%.*}; WX=${WX%,*}
		[ "$WX" -ge 0 ] && break
		sleep 0.3
	done
	sleep 1
	"$helpers/flowctl" move $((WX + 600)) $((WY + 300))
	sleep 0.4
}

restart "project:$project" project
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
groups = d.get("content_groups") or {}
rows = d.get("content_rows") or []
assert not groups, groups
assert len(rows) == 2, rows
print(f"  project view grouped by its own project: no header, {len(rows)} rows")
PY

restart "project:$project" due
for _ in $(seq 1 80); do
	if python3 - "$state" "due:$today" <<'PY'
import json, sys
groups = json.load(open(sys.argv[1])).get("content_groups") or {}
sys.exit(0 if sys.argv[2] in groups else 1)
PY
	then break; fi
	"$helpers/flowctl" move $((WX + 600)) $((WY + 300))
	sleep 0.1
done
python3 - "$state" "due:$today" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert sys.argv[2] in (d.get("content_groups") or {}), d.get("content_groups")
print("  project view grouped by due date: header shown")
PY

click_map() {
	map=$1
	key=$2
	point=$(python3 - "$state" "$map" "$key" <<'PY'
import json, sys
x, y, w, h = json.load(open(sys.argv[1]))[sys.argv[2]][sys.argv[3]]
print(int(x + w / 2), int(y + h / 2))
PY
)
	"$helpers/flowctl" mouse $((WX + ${point% *})) $((WY + ${point#* }))
	sleep 0.5
}

wait_map() {
	for _ in $(seq 1 60); do
		if python3 - "$state" "$1" "$2" <<'PY'
import json, sys
sys.exit(0 if sys.argv[3] in (json.load(open(sys.argv[1])).get(sys.argv[2]) or {}) else 1)
PY
		then return 0; fi
		sleep 0.1
	done
	echo "FAIL: $1 never had $2" >&2
	exit 1
}

# The Group menu greys out "Project" inside a project view.
restart "project:$project" none
click_map header_view_boxes chip
wait_value header_view_menu True
click_map header_view_boxes tab:group
wait_map header_view_boxes group:project
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("header_view_disabled") == ["group:project"], d.get("header_view_disabled")
print("  project view: Group > Project is greyed out")
PY
click_map header_view_boxes group:project
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("group") == "none", d.get("group")
print("  clicking it does nothing")
PY
click_map header_view_boxes group:due
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("group") == "due", d.get("group")
print("  the other groupings still work")
PY

# Outside a project view the choice stays available.
restart today none
click_map header_view_boxes chip
wait_value header_view_menu True
click_map header_view_boxes tab:group
wait_map header_view_boxes group:project
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("header_view_disabled") == [], d.get("header_view_disabled")
print("  Today: Group > Project is selectable")
PY
click_map header_view_boxes group:project
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("group") == "project", d.get("group")
print("  and selecting it groups by project")
PY

# The same applies to a tag view grouped by its own tag.
restart "tag:$tag" tag
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
groups = d.get("content_groups") or {}
rows = d.get("content_rows") or []
assert not groups, groups
assert len(rows) == 2, rows
print(f"  tag view grouped by its own tag: no header, {len(rows)} rows")
PY

restart "tag:$tag" due
for _ in $(seq 1 80); do
	if python3 - "$state" "due:$today" <<'PY'
import json, sys
groups = json.load(open(sys.argv[1])).get("content_groups") or {}
sys.exit(0 if sys.argv[2] in groups else 1)
PY
	then break; fi
	"$helpers/flowctl" move $((WX + 600)) $((WY + 300))
	sleep 0.1
done
python3 - "$state" "due:$today" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert sys.argv[2] in (d.get("content_groups") or {}), d.get("content_groups")
print("  tag view grouped by due date: header shown")
PY

restart "tag:$tag" none
click_map header_view_boxes chip
wait_value header_view_menu True
click_map header_view_boxes tab:group
wait_map header_view_boxes group:tag
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("header_view_disabled") == ["group:tag"], d.get("header_view_disabled")
print("  tag view: Group > Tag is greyed out")
PY
click_map header_view_boxes group:tag
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("group") == "none", d.get("group")
print("  clicking it does nothing")
PY
click_map header_view_boxes group:due
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("group") == "due", d.get("group")
print("  the other groupings still work")
PY

# A parent tag's view spans its children, so grouping by tag stays available
# and heads each group with the child name alone.
restart "tag:$areas" none
click_map header_view_boxes chip
wait_value header_view_menu True
click_map header_view_boxes tab:group
wait_map header_view_boxes group:tag
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("header_view_disabled") == [], d.get("header_view_disabled")
print("  parent tag view: Group > Tag is selectable")
PY
click_map header_view_boxes group:tag
wait_value group tag
for _ in $(seq 1 80); do
	if python3 - "$state" "tag:$home" <<'PY'
import json, sys
titles = json.load(open(sys.argv[1])).get("content_group_titles") or {}
sys.exit(0 if sys.argv[2] in titles else 1)
PY
	then break; fi
	sleep 0.1
done
python3 - "$state" "tag:$home" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
titles = d.get("content_group_titles") or {}
assert sys.argv[2] in titles, titles
assert titles[sys.argv[2]] == "Home", titles[sys.argv[2]]
print("  child group is headed 'Home', not 'Areas / Home'")
PY

# The child tag's own view still greys the redundant choice.
restart "tag:$home" tag
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
groups = d.get("content_groups") or {}
rows = d.get("content_rows") or []
assert not groups, groups
assert len(rows) == 2, rows
assert d.get("header_view_disabled") == ["group:tag"], d.get("header_view_disabled")
print(f"  child tag view grouped by its own tag: no header, {len(rows)} rows")
PY

echo "group single probe: PASS"
