#!/bin/sh
# Convert a selected Inbox task to a project with the Organize shortcut and
# check that planned dates, notes, flags and subtasks carry across as one undo.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the convert probe needs macOS"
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
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-convert.XXXXXX")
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

task=$("$bin" --data-dir "$lib" --json add 'Launch the site' \
	--planned '2027-02-03' --flag --note 'Ship notes' | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
"$bin" --data-dir "$lib" add 'Write copy' --parent "$task" >/dev/null
python3 - "$lib/session.json" "$task" <<'PY'
import json, sys
json.dump({
    "theme": "plain",
    "appearance": "light",
    "view": "inbox",
    "selected": [sys.argv[2]],
    "window": [1254.0, 1000.0],
    "inspector": False,
    "vim_mode": False,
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
for _ in range(90):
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
wait_state 's.get("view") == "inbox"'
"$helpers/flowctl" move $((WX + 400)) $((WY + 400))
"$helpers/flowctl" key 46 cmdshift
wait_state 'str(s.get("view") or "").startswith("project:")'
project_id=$(python3 - "$state" <<'PY'
import json, sys
print(json.load(open(sys.argv[1])).get("view", "").split(":", 1)[1])
PY
)
python3 - "$lib/data.json" "$project_id" <<'PY'
import json, sys
db = json.load(open(sys.argv[1]))["db"]
project = db["projects"][sys.argv[2]]
assert project["name"] == "Launch the site", project
assert project["notes"] == "Ship notes", project
assert "2027-02-03" in json.dumps(project["planned"]), project
assert project["flagged"] is True, project
assert len(project["task_order"]) == 1, project
print("  converted with planned date, note, flag and one subtask")
PY
echo "  shortcut opened new project $project_id"
"$helpers/flowctl" key 6 cmd
sleep 0.7
python3 - "$lib/data.json" "$task" <<'PY'
import json, sys
db = json.load(open(sys.argv[1]))["db"]
assert sys.argv[2] in db["tasks"], "undo did not restore the task"
assert len(db["projects"]) == 0, db["projects"]
print("  undo restored the Inbox task")
PY
echo "CONVERT PROBE PASSED"
