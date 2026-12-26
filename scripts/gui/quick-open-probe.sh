#!/bin/sh
# Quick Open command palette: entity navigation, commands, settings sections
# and keyboard selection.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the quick-open probe needs macOS"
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
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-quick-open.XXXXXX")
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

"$bin" --data-dir "$lib" add 'Alpha task' >/dev/null
"$bin" --data-dir "$lib" project add 'Alpha project' >/dev/null
"$bin" --data-dir "$lib" tag add 'Focus' >/dev/null
python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({
    "theme": "plain",
    "appearance": "light",
    "view": "inbox",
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
paste() {
	printf '%s' "$1" | pbcopy
	"$helpers/flowctl" key 9 cmd
	sleep 0.25
}

wait_state 's.get("view") == "inbox"'
"$helpers/flowctl" move $((WX + 400)) $((WY + 400))

"$helpers/flowctl" key 31 cmd
wait_state 's.get("quick_open") is not None'
paste 'show/hide sidebar'
wait_state 'any("Show/Hide Sidebar" == x for x in (s.get("quick_open") or {}).get("labels", []))'
"$helpers/flowctl" key 36
wait_state 's.get("quick_open") is None and s.get("show_sidebar") is False'
echo "  command: Show/Hide Sidebar hid the rail"

"$helpers/flowctl" key 31 cmd
paste 'settings sync'
wait_state 'any("Settings · Sync" == x for x in (s.get("quick_open") or {}).get("labels", []))'
"$helpers/flowctl" key 36
wait_state 's.get("modal") == "Settings" and s.get("settings_section") == "sync"'
echo "  command: Settings · Sync opened the Sync section"
"$helpers/flowctl" key 53
wait_state 's.get("modal") is None'

"$helpers/flowctl" key 31 cmd
paste 'alpha project'
wait_state 'any("Alpha project" == x for x in (s.get("quick_open") or {}).get("labels", []))'
"$helpers/flowctl" key 36
wait_state 'str(s.get("view") or "").startswith("project:")'
echo "  entity: Alpha project opened"

"$helpers/flowctl" key 31 cmd
paste 'new task'
wait_state 'any("New Task" == x for x in (s.get("quick_open") or {}).get("labels", []))'
"$helpers/flowctl" key 36
wait_state 's.get("focus") == "Capture"'
echo "  command: New Task focused the capture bar"

"$helpers/flowctl" key 31 cmd
"$helpers/flowctl" key 53
wait_state 's.get("quick_open") is None'
echo "QUICK OPEN PROBE PASSED"
