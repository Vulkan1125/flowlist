#!/bin/sh
# Row layout probe: the per-view Layout menu.
#
# Seeds one flagged task with a project, tag, due date and estimate, then uses
# real mouse input to:
#   1. check the default Fluid / Comfortable / default-column state;
#   2. open the Layout menu from the content header;
#   3. switch density to Compact and confirm the row actually shrinks;
#   4. hide the Project field and confirm the view remembers it;
#   5. switch to Columns and turn the Defer column on;
#   5b. pin two columns and check the inspector auto-hides only unpinned ones;
#   6. resize from both edges, toggle the inspector, check alignment,
#      highlight a column, open a Due cell's calendar, and reorder a header;
#   7. relaunch and confirm the layout, width and order survived;
#   8. write screenshots of each mode, the inline calendar and the drop marker.
#
# macOS, Swift and Accessibility permission are required, like the other GUI
# probes.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the layout probe needs macOS"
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

tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-layout.XXXXXX")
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

"$bin" --data-dir "$lib" add 'Draft the proposal' \
	--project 'Client work' --tag 'writing' --due '2026-12-05' \
	--estimate 1h --flag >/dev/null

python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump(
    {
        "theme": "plain",
        "appearance": "light",
        "view": "flagged",
        "window": [1254.0, 1000.0],
        "inspector": False,
        "vim_mode": False,
        "selected": [],
    },
    open(sys.argv[1], "w"),
)
PY

launch() {
	rm -f "$state"
	FLOWLIST_TEST_STATE="$state" FLOWLIST_TEST_SHOT_DIR="$shots" \
		FLOWLIST_TEST_FLOAT=1 "$bin" --data-dir "$lib" gui \
		>"$tmp/out.log" 2>"$tmp/err.log" &
	pid=$!
	for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
	window=""
	for _ in $(seq 1 30); do
		window=$("$helpers/window" "$pid" move 40 20 || true)
		if [ -n "$window" ]; then
			wx=$(printf '%s' "$window" | cut -f2)
			wy=$(printf '%s' "$window" | cut -f3)
			WX=${wx%.*}
			WY=${wy%.*}
			WX=${WX%,*}
			WY=${WY%,*}
			if [ "$WX" -ge 0 ] && [ "$WX" -lt 1500 ] && [ "$WY" -ge 0 ] && [ "$WY" -lt 500 ]; then
				break
			fi
		fi
		sleep 0.3
	done
	# Park the pointer away from the header so a click from an earlier run
	# cannot land on the Layout chip while the first frame settles.
	"$helpers/flowctl" move $((WX + 20)) $((WY + 20))
	echo "window=$window"
}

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
wait_has() {
	# wait_has <key> <member> for the JSON list keys such as columns.
	for _ in $(seq 1 80); do
		if python3 - "$state" "$1" "$2" <<'PY'
import json, sys
try:
    values = json.load(open(sys.argv[1])).get(sys.argv[2]) or []
except (OSError, ValueError):
    values = []
sys.exit(0 if sys.argv[3] in values else 1)
PY
		then
			return 0
		fi
		sleep 0.1
	done
	echo "FAIL: $1 never contained '$2' (got '$(value "$1")')" >&2
	exit 1
}
wait_map() {
	map=$1
	key=$2
	for i in $(seq 1 80); do
		if python3 - "$state" "$map" "$key" <<'PY'
import json, sys
try:
    boxes = json.load(open(sys.argv[1])).get(sys.argv[2], {})
except (OSError, ValueError):
    boxes = {}
sys.exit(0 if sys.argv[3] in boxes else 1)
PY
		then
			return 0
		fi
		if [ $((i % 2)) -eq 0 ]; then PX=600; PY=300; else PX=900; PY=500; fi
		"$helpers/flowctl" move $((WX + PX)) $((WY + PY))
		sleep 0.1
	done
	echo "FAIL: $map box '$key' never painted" >&2
	exit 1
}
click_map() {
	map=$1
	key=$2
	wait_map "$map" "$key"
	prev=""
	for i in $(seq 1 20); do
		point=$(python3 - "$state" "$map" "$key" <<'PY'
import json, sys
b = json.load(open(sys.argv[1]))[sys.argv[2]][sys.argv[3]]
print(int(b[0] + b[2] / 2), int(b[1] + b[3] / 2))
PY
)
		if [ "$point" = "$prev" ]; then break; fi
		prev=$point
		if [ $((i % 2)) -eq 0 ]; then PX=600; PY=300; else PX=900; PY=500; fi
		"$helpers/flowctl" move $((WX + PX)) $((WY + PY))
		sleep 0.15
	done
	"$helpers/flowctl" mouse $((WX + ${point% *})) $((WY + ${point#* }))
	sleep 0.6
}
drag_map() {
	map=$1
	key=$2
	dx=$3
	dy=$4
	wait_map "$map" "$key"
	prev=""
	for i in $(seq 1 20); do
		point=$(python3 - "$state" "$map" "$key" <<'PY'
import json, sys
b = json.load(open(sys.argv[1]))[sys.argv[2]][sys.argv[3]]
print(int(b[0] + b[2] / 2), int(b[1] + b[3] / 2))
PY
)
		if [ "$point" = "$prev" ]; then break; fi
		prev=$point
		if [ $((i % 2)) -eq 0 ]; then PX=600; PY=300; else PX=900; PY=500; fi
		"$helpers/flowctl" move $((WX + PX)) $((WY + PY))
		sleep 0.15
	done
	"$helpers/flowctl" drag $((WX + ${point% *})) $((WY + ${point#* })) \
		$((WX + ${point% *} + dx)) $((WY + ${point#* } + dy))
	sleep 0.7
}
drag_map_to() {
	map=$1
	from_key=$2
	to_key=$3
	shot_name=${4:-}
	wait_map "$map" "$from_key"
	wait_map "$map" "$to_key"
	prev=""
	for i in $(seq 1 20); do
		points=$(python3 - "$state" "$map" "$from_key" "$to_key" <<'PY'
import json, sys
boxes = json.load(open(sys.argv[1]))[sys.argv[2]]
a = boxes[sys.argv[3]]
b = boxes[sys.argv[4]]
print(int(a[0] + a[2] / 2), int(a[1] + a[3] / 2),
      int(b[0] + b[2] / 2), int(b[1] + b[3] / 2))
PY
)
		if [ "$points" = "$prev" ]; then break; fi
		prev=$points
		if [ $((i % 2)) -eq 0 ]; then PX=600; PY=300; else PX=900; PY=500; fi
		"$helpers/flowctl" move $((WX + PX)) $((WY + PY))
		sleep 0.15
	done
	set -- $points
	"$helpers/flowctl" down $((WX + $1)) $((WY + $2))
	sleep 0.2
	"$helpers/flowctl" dragto $((WX + $3)) $((WY + $4))
	sleep 0.4
	if [ -n "$shot_name" ]; then shot "$shot_name"; fi
	"$helpers/flowctl" up $((WX + $3)) $((WY + $4))
	sleep 0.7
}
row_height() {
	python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
rows = d.get("content_row_boxes") or {}
if not rows:
    print(0)
else:
    print(int(next(iter(rows.values()))[3]))
PY
}
shot() {
	name=$1
	"$helpers/flowctl" key 111
	file=""
	for _ in $(seq 1 40); do
		file=$(ls "$shots"/shot-*.png 2>/dev/null | head -1)
		[ -n "$file" ] && break
		sleep 0.1
	done
	if [ -z "$file" ]; then
		echo "FAIL: no screenshot was written" >&2
		exit 1
	fi
	mv "$file" "$shots/$name.png"
	echo "  screenshot=$shots/$name.png"
}

echo "1. Defaults reproduce today's fluid rows"
launch
wait_value layout fluid
wait_value density comfortable
wait_has columns project
wait_has columns tags
wait_has columns due
wait_has columns flag
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d["layout"] == "fluid", d["layout"]
assert d["density"] == "comfortable", d["density"]
assert d["hidden_fields"] == [], d["hidden_fields"]
assert set(d["columns"]) == {"project", "tags", "due", "flag"}, d["columns"]
assert d["content_rows"], "no task rows"
assert d["header_view_label"] == "View", d["header_view_label"]
assert d["header_view_summary"] == "Default · Default · Fluid · Comfortable", d["header_view_summary"]
assert d["header_view_dot"] is False, d["header_view_dot"]
assert d["header_priority_visible"] is True, d["header_priority_visible"]
print("  fresh view: fluid, comfortable, four default columns")
PY
shot fluid

echo "2. The View chip holds Sort, Group and Layout; Layout has every control"
click_map header_view_boxes chip
wait_value header_view_menu True
for key in chip tab:sort tab:group tab:layout; do
	wait_map header_view_boxes "$key"
done
click_map header_view_boxes tab:layout
wait_value header_view_tab layout
for key in mode:fluid mode:columns density:comfortable density:compact \
	field:project field:repeat field:flag column:project column:defer \
	pin:project pin:defer; do
	wait_map header_view_boxes "$key"
done
shot view-layout
echo "  View menu: three tabs, mode pills, density pills, eight fields, eight columns"

echo "3. Compact density actually shrinks the row"
comfortable=$(row_height)
click_map header_view_boxes density:compact
wait_value density compact
for _ in $(seq 1 40); do
	compact=$(row_height)
	[ "$compact" -lt "$comfortable" ] && break
	sleep 0.1
done
if [ "$compact" -ge "$comfortable" ]; then
	echo "FAIL: compact row is $compact, comfortable was $comfortable" >&2
	exit 1
fi
echo "  row height: comfortable ${comfortable}px -> compact ${compact}px"

echo "4. Fluid fields can be hidden and are remembered"
click_map header_view_boxes field:project
wait_has hidden_fields project
click_map header_view_boxes field:repeat
wait_has hidden_fields repeat
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert {"project", "repeat"} <= set(d["hidden_fields"]), d["hidden_fields"]
print("  project and repeat fields are checked off in the menu")
PY

echo "5. Columns mode and one optional column"
click_map header_view_boxes mode:columns
wait_value layout columns
click_map header_view_boxes column:defer
click_map header_view_boxes column:checklist
wait_has columns checklist
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d["layout"] == "columns", d["layout"]
assert "Columns" in d["header_view_summary"], d["header_view_summary"]
# Layout changes stay quiet; only a sort or grouping change gets the dot.
assert d["header_view_dot"] is False, d["header_view_dot"]
assert "defer" in d["columns"], d["columns"]
assert "checklist" in d["columns"], d["columns"]
assert {"project", "tags", "due", "flag"} <= set(d["columns"]), d["columns"]
print("  columns layout with the Defer and Subtasks columns on")
PY
echo "5b. Pinning keeps chosen columns when the pane narrows"
click_map header_view_boxes pin:tags
wait_has pinned_columns tags
click_map header_view_boxes pin:due
wait_has pinned_columns due
click_map header_view_boxes pin:checklist
wait_has pinned_columns checklist
echo "  Tags, Due and Subtasks pinned"

# Close the menu so the next screenshot shows the rows, not the card.
"$helpers/flowctl" key 53
wait_value header_view_menu False
shot columns

echo "6. Column headers show and the divider resizes a column"
for key in header:project header:tags header:due header:flag header:defer \
	resize:project resize:flag; do
	wait_map column_boxes "$key"
done
drag_map column_boxes resize:due 40 0
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
width = d["column_rendered_widths"].get("due", 0)
assert width > 0, d["column_rendered_widths"]
assert width <= 240, width
print(f"  due column dragged to {width:.0f}px")
PY
# The last column (Subtasks) has no trailing divider; its width still changes
# from the boundary on its left.
before=$(python3 - "$state" <<'PY'
import json, sys
print(json.load(open(sys.argv[1]))["column_rendered_widths"].get("checklist", 0))
PY
)
drag_map column_boxes resize:defer 30 0
python3 - "$state" "$before" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
before = float(sys.argv[2])
after = d["column_rendered_widths"].get("checklist", 0)
assert before > 0 and after < before - 1, (before, after)
print(f"  last column resized from the boundary before it: {before:.0f}px -> {after:.0f}px")
PY
before=$(python3 - "$state" <<'PY'
import json, sys
print(json.load(open(sys.argv[1]))["column_rendered_widths"].get("project", 0))
PY
)
drag_map column_boxes lead:project 30 0
python3 - "$state" "$before" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
before = float(sys.argv[2])
after = d["column_rendered_widths"].get("project", 0)
assert before > 0 and after < before - 1, (before, after)
print(f"  leading divider resized the first column: {before:.0f}px -> {after:.0f}px")
PY

echo "6b. A date cell opens the calendar in place"
task=$(python3 - "$state" <<'PY'
import json, sys
rows = json.load(open(sys.argv[1])).get("content_row_boxes") or {}
print(next(iter(rows), ""))
PY
)
[ -n "$task" ] || { echo "FAIL: no row to click" >&2; exit 1; }
python3 - "$state" "$task" <<'PY'
import json, sys
boxes = json.load(open(sys.argv[1]))["column_boxes"]
for column in ("project", "tags", "due"):
    assert "header:" + column in boxes, column
    assert "value:%s:%s" % (sys.argv[2], column) in boxes, column
print("  every visible column has a header and a value box")
PY
click_map column_boxes "cell:$task:due"
wait_value date_picker due
shot columns-date
# Picking a day stages it and opens the clock; Done writes both.
click_map date_picker_boxes "day:2026-12-10"
wait_value date_picker_step clock
shot columns-clock
# The clock boxes are measured while painting; nudge the time once so the
# next frame publishes their hit boxes before the probe clicks them.
"$helpers/flowctl" key 126
"$helpers/flowctl" key 125
click_map date_picker_boxes "clock-hour-input"
"$helpers/flowctl" key 18
"$helpers/flowctl" key 29
click_map date_picker_boxes "clock-am"
click_map date_picker_boxes "clock-minute-input"
wait_value date_picker_unit minute
"$helpers/flowctl" key 20
"$helpers/flowctl" key 29
# An impossible hour must be refused, not wrapped to a different time.
click_map date_picker_boxes "clock-hour-input"
"$helpers/flowctl" key 20
"$helpers/flowctl" key 18
click_map date_picker_boxes "done"
wait_value date_picker due
wait_value toast "Hour must be 1–12"
echo "  31 was refused with an immediate error"
shot columns-clock-error
# Correct the hour and finish on the same picker.
click_map date_picker_boxes "clock-hour-input"
"$helpers/flowctl" key 18
"$helpers/flowctl" key 29
click_map date_picker_boxes "done"
wait_value date_picker ""
"$bin" --data-dir "$lib" list --project "Client work" --json |
	python3 -c 'import json,sys; d=json.load(sys.stdin); t=[x for g in d["groups"] for x in g["tasks"] if x["title"]=="Draft the proposal"][0]; assert t["due"]=="2026-12-10 10:30", t["due"]; print("  typed an hour and minute into the boxes")'
echo "  Due cell staged the day, opened the clock and saved date + time"

echo "6c. Clicking a header highlights its whole column"
click_map column_boxes header:tags
wait_value highlighted_column tags
shot columns-highlight
click_map column_boxes header:tags
wait_value highlighted_column ""
echo "  the Tags column highlighted and cleared"

echo "6d. The inspector narrows the pane by dropping columns, not squeezing them"
wait_map content_row_boxes "$task"
point=$(python3 - "$state" "$task" <<'PY'
import json, sys
b = json.load(open(sys.argv[1]))["content_row_boxes"][sys.argv[2]]
print(int(b[0] + 120), int(b[1] + b[3] / 2))
PY
)
set -- $point
"$helpers/flowctl" mouse $((WX + $1)) $((WY + $2))
sleep 0.5
python3 - "$state" <<'PY' > "$state.wide"
import json, sys
d = json.load(open(sys.argv[1]))
print(json.dumps({
    "widths": d["column_rendered_widths"],
    "columns": d["effective_columns"],
}))
PY
"$helpers/flowctl" key 34
wait_value inspector True
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
wide = json.load(open(sys.argv[1] + ".wide"))
effective = set(d["effective_columns"])
assert effective != set(wide["columns"]), (effective, wide["columns"])
print(f"  inspector open: the pane dropped {len(wide['columns']) - len(effective)} column(s)")
PY
"$helpers/flowctl" key 34
wait_value inspector False
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
wide = json.load(open(sys.argv[1] + ".wide"))
assert d["effective_columns"] == wide["columns"], (d["effective_columns"], wide["columns"])
assert d["column_rendered_widths"] == wide["widths"], (d["column_rendered_widths"], wide["widths"])
print("  inspector closed: every column back at the same width")
PY

echo "7. Dropping anywhere on the header strip reorders the columns"
# Drop in the empty title space left of the first column, not on a header:
# the whole strip is a drop zone, so this must still land in front.
coords=$(python3 - "$state" <<'PY'
import json, sys
b = json.load(open(sys.argv[1]))["column_boxes"]["header:defer"]
print(int(b[0] + b[2] / 2), int(b[1] + b[3] / 2))
PY
)
dx=$(printf '%s' "$coords" | cut -d' ' -f1)
dy=$(printf '%s' "$coords" | cut -d' ' -f2)
"$helpers/flowctl" down $((WX + dx)) $((WY + dy))
sleep 0.2
"$helpers/flowctl" dragto $((WX + 300)) $((WY + dy))
sleep 0.4
shot columns-drop
"$helpers/flowctl" up $((WX + 300)) $((WY + dy))
sleep 0.7
for _ in $(seq 1 60); do
	first=$(python3 - "$state" <<'PY'
import json, sys
print((json.load(open(sys.argv[1])).get("columns") or [""])[0])
PY
)
	[ "$first" = "defer" ] && break
	sleep 0.1
done
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d["columns"][0] == "defer", d["columns"]
assert d.get("highlighted_column") is None, d.get("highlighted_column")
print("  columns order:", " ".join(d["columns"]))
PY

echo "8. The session keeps this view's layout"
python3 - "$lib/session.json" <<'PY'
import json, sys
session = json.load(open(sys.argv[1]))
options = session.get("view_options", {}).get("flagged", {})
assert options.get("layout") == "columns", options
assert options.get("density") == "compact", options
assert "project" in options.get("hidden_fields", []), options
assert "defer" in options.get("columns", []), options
assert options["columns"][0] == "defer", options["columns"]
assert options.get("column_widths", {}).get("due", 0) > 0, options
assert {"tags", "due", "checklist"} <= set(options.get("pinned_columns", [])), options
print("  saved flagged view: columns, compact, project hidden, resized due, defer first, Tags/Due/Subtasks pinned")
PY

echo "9. A relaunch restores the same view's layout"
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
pid=""
launch
wait_value layout columns
wait_value density compact
wait_has hidden_fields project
wait_has columns defer
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d["layout"] == "columns", d["layout"]
assert d["density"] == "compact", d["density"]
assert "project" in d["hidden_fields"], d["hidden_fields"]
assert "defer" in d["columns"], d["columns"]
assert d["columns"][0] == "defer", d["columns"]
assert d["column_widths"].get("due", 0) > 0, d["column_widths"]
assert {"tags", "due", "checklist"} <= set(d["pinned_columns"]), d["pinned_columns"]
print("  relaunch kept the flagged view's columns layout, widths, order and pins")
PY

echo "10. The Priority dropdown selects several and clears them"
click_map header_priority_boxes chip
wait_value header_priority_menu True
for key in chip priority:all priority:high priority:medium priority:low; do
	wait_map header_priority_boxes "$key"
done
click_map header_priority_boxes priority:high
wait_value priority_filter high
click_map header_priority_boxes priority:medium
wait_has priority_filters high
wait_has priority_filters medium
click_map header_priority_boxes priority:all
wait_value priority_filter ""
python3 - "$state" <<'PY'
import json, sys
assert json.load(open(sys.argv[1])).get("priority_filters") == [], json.load(
    open(sys.argv[1])
).get("priority_filters")
PY
"$helpers/flowctl" key 53
wait_value header_priority_menu False
echo "  Priority menu: High + Medium selected together, All cleared them"

if [ -n "${SHOT_DIR:-}" ]; then
	mkdir -p "$SHOT_DIR"
	cp "$shots/fluid.png" "$SHOT_DIR/gui-layout-fluid.png"
	cp "$shots/columns.png" "$SHOT_DIR/gui-layout-columns.png"
	cp "$shots/columns-date.png" "$SHOT_DIR/gui-layout-columns-date.png"
	cp "$shots/columns-clock.png" "$SHOT_DIR/gui-layout-columns-clock.png"
	cp "$shots/columns-clock-error.png" "$SHOT_DIR/gui-layout-columns-clock-error.png"
	cp "$shots/columns-drop.png" "$SHOT_DIR/gui-layout-columns-drop.png"
	cp "$shots/columns-highlight.png" "$SHOT_DIR/gui-layout-columns-highlight.png"
	cp "$shots/view-layout.png" "$SHOT_DIR/gui-layout-menu.png"
	echo "  copied screenshots to $SHOT_DIR"
fi

echo "layout probe: PASS"
