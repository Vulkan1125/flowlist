#!/bin/sh
# Group fold probe: content groups and sidebar rows keep separate fold state.
#
# Seeds one folder with a project and a task due today, groups Forecast by
# folder, opens the folder in the sidebar, then folds the matching Forecast
# group. The sidebar folder must stay open.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the group fold probe needs macOS"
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

tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-group-fold.XXXXXX")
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

"$bin" --data-dir "$lib" folder add 'Work' >/dev/null
folder=$("$bin" --data-dir "$lib" folder list --json | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["id"])')
"$bin" --data-dir "$lib" project add 'Client work' --folder 'Work' >/dev/null
today=$(date +%F)
"$bin" --data-dir "$lib" add 'Due today in a folder' --project 'Client work' --due "$today" >/dev/null
# A second group (No Folder) makes Forecast paint group headers.
"$bin" --data-dir "$lib" add 'Loose task due today' --due "$today" >/dev/null

python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({
    "view": "forecast",
    "window": [1300.0, 1000.0],
    "inspector": False,
    "selected": [],
    "vim_mode": True,
    "forecast_calendar_open": False,
    "view_options": {"forecast": {"group": "folder"}},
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
wait_contains() {
	key=$1
	want=$2
	i=0
	for _ in $(seq 1 80); do
		if python3 - "$state" "$key" "$want" <<'PY'
import json, sys
values = json.load(open(sys.argv[1])).get(sys.argv[2]) or []
sys.exit(0 if sys.argv[3] in values else 1)
PY
		then return 0; fi
		i=$((i + 1))
		if [ $((i % 2)) -eq 0 ]; then PX=600; PY=300; else PX=900; PY=500; fi
		"$helpers/flowctl" move $((WX + PX)) $((WY + PY))
		sleep 0.1
	done
	echo "FAIL: $key never contained '$want'" >&2
	exit 1
}
click_box() {
	point=$(python3 - "$state" "$1" "$2" <<'PY'
import json, sys
box = json.load(open(sys.argv[1]))[sys.argv[2]][sys.argv[3]]
x, y, w, h = box
print(int(x + w / 2), int(y + h / 2))
PY
)
	"$helpers/flowctl" mouse $((WX + ${point% *})) $((WY + ${point#* }))
	sleep 0.7
}

wait_contains content_groups "folder:$folder"
wait_contains sidebar_toggles "folder:$folder"
click_box sidebar_toggles "folder:$folder"
wait_contains expanded "folder:$folder"
echo "  sidebar folder opened"

click_box content_groups "folder:$folder"
wait_contains collapsed "group:folder:$folder"
python3 - "$state" "$folder" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
folder = "folder:" + sys.argv[2]
group = "group:" + folder
assert folder in d["expanded"], d["expanded"]
assert folder not in d["collapsed"], d["collapsed"]
assert group in d["collapsed"], d["collapsed"]
print("  Forecast group folded without touching the sidebar")
PY

echo "group fold probe: PASS"
