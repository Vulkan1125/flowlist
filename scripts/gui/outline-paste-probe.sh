#!/bin/sh
# Outline paste probe: ⌘⇧V turns indented text into a task tree, in one undo
# step, from the task list and from the quick-capture panel.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the outline paste probe needs macOS"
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

tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-outline.XXXXXX")
lib=$tmp/lib
state=$tmp/state.json
capture=$tmp/capture.json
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

python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({"theme": "plain", "appearance": "light", "view": "inbox",
           "window": [1250.0, 950.0], "inspector": False, "vim_mode": True,
           "selected": []}, open(sys.argv[1], "w"))
PY

launch() {
	rm -f "$state"
	FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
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
	sleep 1
}
launch

count_tasks() {
	"$bin" --data-dir "$lib" list --json 2>/dev/null |
		python3 -c 'import json,sys; d=json.load(sys.stdin); print(sum(len(g["tasks"]) for g in d["groups"]))'
}
wait_tasks() {
	for _ in $(seq 1 80); do
		[ "$(count_tasks)" = "$1" ] && return 0
		sleep 0.1
	done
	echo "FAIL: expected $1 tasks, found $(count_tasks)" >&2
	cat "$tmp/err.log" | tail -3 >&2
	exit 1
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

outline='Parent task
  Child task
    Grandchild task
  Sibling task'

echo "1. Plain ⌘V does not create tasks"
"$helpers/flowctl" mouse $((WX + 500)) $((WY + 300))
wait_value focus Content
printf '%s' "$outline" | pbcopy
"$helpers/flowctl" key 9 cmd
sleep 0.6
wait_tasks 0

echo "2. ⌘⇧V pastes the outline as a tree"
"$helpers/flowctl" key 9 cmdshift
wait_tasks 4
python3 - "$bin" "$lib" <<'PY'
import json, subprocess, sys
out = subprocess.run([sys.argv[1], "--data-dir", sys.argv[2], "list", "--json"],
                     capture_output=True, text=True, check=True)
d = json.loads(out.stdout)
tasks = {t["title"]: t for g in d["groups"] for t in g["tasks"]}
assert set(tasks) == {"Parent task", "Child task", "Grandchild task", "Sibling task"}, tasks
ids = {title: task["id"] for title, task in tasks.items()}
assert tasks["Parent task"]["parent"] is None, tasks["Parent task"]["parent"]
assert tasks["Child task"]["parent"] == ids["Parent task"], tasks["Child task"]["parent"]
assert tasks["Grandchild task"]["parent"] == ids["Child task"]
assert tasks["Sibling task"]["parent"] == ids["Parent task"], tasks["Sibling task"]["parent"]
print("  parent/child depth matches the indentation")
PY
python3 - "$state" <<'PY'
import json, sys
toast = json.load(open(sys.argv[1])).get("toast") or ""
assert toast == "Added 4 tasks to Inbox", toast
print("  the toast names the destination: Added 4 tasks to Inbox")
PY

echo "3. One undo removes the whole tree"
"$helpers/flowctl" key 6 cmd
wait_tasks 0

echo "4. The quick-capture panel accepts the same outline"
open -a Finder
sleep 0.8
"$helpers/flowctl" key 49 ctrlalt
for _ in $(seq 1 80); do
	[ -s "$capture" ] && break
	sleep 0.1
done
for _ in 1 2 3 4 5; do
	line=$("$helpers/window" "$pid" layers | awk -F'\t' '$2 >= 3 { print; exit }')
	[ -n "$line" ] || break
	set -- $(printf '%s' "$line" | awk -F'\t' '{ print $3, $4, $5 }')
	"$helpers/flowctl" mouse "$((${1%.*} + ${3%.*} / 2))" "$((${2%.*} + 40))"
	sleep 0.3
	active=$(python3 - "$capture" <<'PY'
import json, sys
try:
    print(json.load(open(sys.argv[1])).get("window_active"))
except (OSError, ValueError):
    print("")
PY
)
	[ "$active" = "True" ] && break
done
printf '%s' "$outline" | pbcopy
"$helpers/flowctl" key 9 cmdshift
wait_tasks 4
for _ in $(seq 1 40); do
	flash=$(python3 - "$capture" <<'PY'
import json, sys
try:
    print(json.load(open(sys.argv[1])).get("flash") or "")
except (OSError, ValueError):
    print("")
PY
)
	[ "$flash" = "Added 4 tasks to Inbox" ] && break
	sleep 0.1
done
python3 - "$capture" <<'PY'
import json, sys
state = json.load(open(sys.argv[1]))
assert state.get("open") is True, state
assert state.get("flash") == "Added 4 tasks to Inbox", state.get("flash")
assert state.get("text") == "", state.get("text")
print("  the panel stays open and reports 'Added 4 tasks to Inbox'")
PY
"$helpers/flowctl" key 53
for _ in $(seq 1 40); do
	closed=$(python3 - "$capture" <<'PY'
import json, sys
try: print(json.load(open(sys.argv[1])).get("open"))
except (OSError, ValueError): print("")
PY
)
	[ "$closed" = "False" ] && break
	sleep 0.1
done
python3 - "$capture" <<'PY'
import json, sys
assert json.load(open(sys.argv[1])).get("open") is False
print("  Escape closes it")
PY

echo "5. With the preference on, the panel closes immediately"
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
# Drop the tree the previous step filed, so this step starts from empty.
"$bin" --data-dir "$lib" undo >/dev/null
python3 - "$lib/session.json" <<'PY'
import json, sys
path = sys.argv[1]
session = json.load(open(path))
session["close_capture_after_paste"] = True
json.dump(session, open(path, "w"))
PY
launch
open -a Finder
sleep 0.8
"$helpers/flowctl" key 49 ctrlalt
for _ in $(seq 1 80); do [ -s "$capture" ] && break; sleep 0.1; done
for _ in 1 2 3 4 5; do
	line=$("$helpers/window" "$pid" layers | awk -F'\t' '$2 >= 3 { print; exit }')
	[ -n "$line" ] || break
	set -- $(printf '%s' "$line" | awk -F'\t' '{ print $3, $4, $5 }')
	"$helpers/flowctl" mouse "$((${1%.*} + ${3%.*} / 2))" "$((${2%.*} + 40))"
	sleep 0.3
	active=$(python3 - "$capture" <<'PY'
import json, sys
try:
    print(json.load(open(sys.argv[1])).get("window_active"))
except (OSError, ValueError):
    print("")
PY
)
	[ "$active" = "True" ] && break
done
printf '%s' "$outline" | pbcopy
"$helpers/flowctl" key 9 cmdshift
wait_tasks 4
for _ in $(seq 1 40); do
	closed=$(python3 - "$capture" <<'PY'
import json, sys
try: print(json.load(open(sys.argv[1])).get("open"))
except (OSError, ValueError): print("")
PY
)
	[ "$closed" = "False" ] && break
	sleep 0.1
done
python3 - "$capture" "$lib/session.json" <<'PY'
import json, sys
capture = json.load(open(sys.argv[1]))
session = json.load(open(sys.argv[2]))
assert capture.get("open") is False, capture
assert session.get("close_capture_after_paste") is True, session
print("  the panel closed straight after filing; the preference persisted")
PY

echo "outline paste probe: PASS"
