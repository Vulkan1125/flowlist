#!/bin/sh
# In-cell Columns editing: project picker, tag toggles and estimate editor.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the column-edit probe needs macOS"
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
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-column-edit.XXXXXX")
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

"$bin" --data-dir "$lib" project add 'Client work' >/dev/null
other=$("$bin" --data-dir "$lib" --json project add 'Other project' | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
tag=$("$bin" --data-dir "$lib" --json tag add 'Focus' | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
task=$("$bin" --data-dir "$lib" --json add 'Edit cells' --project 'Client work' --estimate 45m --flag | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({
    "theme": "plain",
    "appearance": "light",
    "view": "flagged",
    "window": [1254.0, 1000.0],
    "inspector": False,
    "vim_mode": False,
    "view_options": {
        "flagged": {
            "layout": "columns",
            "density": "comfortable",
            "columns": ["project", "tags", "estimate", "flag"],
            "hidden_fields": [],
            "priorities": [],
            "pinned_columns": []
        }
    }
}, open(sys.argv[1], "w"))
PY
rm -f "$state"
FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
window=""
for _ in $(seq 1 30); do
	window=$("$helpers/window" "$pid" move 40 20 || true)
	if [ -n "$window" ]; then
		wx=$(printf '%s' "$window" | cut -f2); wy=$(printf '%s' "$window" | cut -f3)
		WX=${wx%.*}; WY=${wy%.*}; WX=${WX%,*}; WY=${WY%,*}
		if [ "$WX" -ge 0 ] && [ "$WX" -lt 1500 ] && [ "$WY" -ge 0 ] && [ "$WY" -lt 500 ]; then break; fi
	fi
	sleep 0.3
done
wait_state() {
	python3 - "$state" "$1" <<'PY'
import json, sys, time
path, expr = sys.argv[1], sys.argv[2]
for _ in range(100):
    try: state = json.load(open(path))
    except (OSError, ValueError): state = {}
    try:
        if eval(expr, {"s": state}): raise SystemExit(0)
    except Exception: pass
    time.sleep(0.1)
print(f"FAIL: state never matched {expr}", file=sys.stderr)
raise SystemExit(1)
PY
}
wait_map() {
	wait_state "('${2}' in ((s.get('${1}') or {})))"
}
click_map() {
	local map=$1 key=$2
	wait_map "$map" "$key"
	point=$(python3 - "$state" "$map" "$key" <<'PY'
import json, sys
b = json.load(open(sys.argv[1]))[sys.argv[2]][sys.argv[3]]
print(int(b[0] + b[2] / 2), int(b[1] + b[3] / 2))
PY
)
	set -- $point
	"$helpers/flowctl" mouse $((WX + $1)) $((WY + $2))
	sleep 0.6
}
paste() {
	printf '%s' "$1" | pbcopy
	"$helpers/flowctl" key 9 cmd
	sleep 0.25
}

wait_state 's.get("layout") == "columns"'
wait_state 's.get("view") == "flagged"'

click_map column_boxes "cell:$task:project"
wait_state 's.get("inline_edit", {}).get("kind") == "project"'
paste 'Other'
wait_state 's.get("inline_edit", {}).get("query") == "Other"'
"$helpers/flowctl" key 36
wait_state 's.get("inline_edit") is None'
python3 - "$lib/data.json" "$task" "$other" <<'PY'
import json, sys
db = json.load(open(sys.argv[1]))["db"]
assert db["tasks"][sys.argv[2]]["project"] == sys.argv[3], db["tasks"][sys.argv[2]]
print("  project cell moved the task")
PY

click_map column_boxes "cell:$task:tags"
wait_state 's.get("inline_edit", {}).get("kind") == "tags"'
paste 'Focus'
wait_state 's.get("inline_edit", {}).get("query") == "Focus"'
"$helpers/flowctl" key 36
detected=$(python3 - "$state" <<'PY'
import json, sys, time
for _ in range(80):
    state = json.load(open(sys.argv[1]))
    if (state.get("inline_edit") or {}).get("query", "") == "":
        raise SystemExit(0)
    time.sleep(0.1)
raise SystemExit(1)
PY
)
python3 - "$lib/data.json" "$task" "$tag" <<'PY'
import json, sys
db = json.load(open(sys.argv[1]))["db"]
assert sys.argv[3] in db["tasks"][sys.argv[2]]["tags"], db["tasks"][sys.argv[2]]
print("  tags cell added Focus")
PY
"$helpers/flowctl" key 53
wait_state 's.get("inline_edit") is None'

click_map column_boxes "cell:$task:estimate"
wait_state 's.get("inline_edit", {}).get("kind") == "estimate"'
"$helpers/flowctl" key 0 cmd
paste '1h 30m'
"$helpers/flowctl" key 36
wait_state 's.get("inline_edit") is None'
python3 - "$lib/data.json" "$task" <<'PY'
import json, sys
db = json.load(open(sys.argv[1]))["db"]
assert db["tasks"][sys.argv[2]]["estimate_min"] == 90, db["tasks"][sys.argv[2]]
print("  estimate cell parsed 1h 30m")
PY
echo "COLUMN EDIT PROBE PASSED"
