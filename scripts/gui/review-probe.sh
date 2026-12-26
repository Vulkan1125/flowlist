#!/bin/sh
# Review calendar probe: queue/calendar membership, archived exclusion, date
# filtering, hide/show and width persistence, and opening a project chip.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the review probe needs macOS"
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
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-review.XXXXXX")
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

today=$(python3 -c 'import datetime; print(datetime.date.today().isoformat())')
tomorrow=$(python3 -c 'import datetime; print((datetime.date.today()+datetime.timedelta(days=1)).isoformat())')
project=$("$bin" --data-dir "$lib" --json project add 'Due today' | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
"$bin" --data-dir "$lib" project edit "$project" --next-review "$today" >/dev/null
other=$("$bin" --data-dir "$lib" --json project add 'Due tomorrow' | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
"$bin" --data-dir "$lib" project edit "$other" --next-review "$tomorrow" >/dev/null
archived=$("$bin" --data-dir "$lib" --json project add 'Archived project' | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
"$bin" --data-dir "$lib" project edit "$archived" --next-review "$today" >/dev/null
"$bin" --data-dir "$lib" project archive "$archived" >/dev/null
python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({
    "theme": "plain",
    "appearance": "light",
    "view": "review",
    "window": [1254.0, 1000.0],
    "inspector": False,
    "vim_mode": False,
}, open(sys.argv[1], "w"))
PY
launch() {
	if [ -n "$pid" ]; then
		kill "$pid" 2>/dev/null || true
		wait "$pid" 2>/dev/null || true
		pid=""
	fi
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
}
value() {
	python3 - "$state" "$1" <<'PY'
import json, sys
try: value = json.load(open(sys.argv[1])).get(sys.argv[2])
except (OSError, ValueError): value = None
print("" if value is None else value)
PY
}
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

launch
wait_state 's.get("view") == "review"'
wait_map theme_boxes "review-chip:$project"
wait_map theme_boxes "review-date:$today"
if python3 - "$state" "$archived" <<'PY'
import json, sys
boxes = json.load(open(sys.argv[1])).get("theme_boxes") or {}
raise SystemExit(0 if f"review-chip:{sys.argv[2]}" in boxes else 1)
PY
then
	echo "FAIL: archived project appeared in the review calendar" >&2
	exit 1
fi
echo "  active review projects appear; archived project excluded"

click_map theme_boxes "review-date:$tomorrow"
wait_state "s.get('review_date') == '$tomorrow'"
echo "  clicking a calendar day filters the Review queue"
click_map theme_boxes "review-chip:$project"
wait_state "s.get('view') == 'project:$project'"
echo "  clicking a project chip opened its project"
"$helpers/flowctl" key 23 cmd
wait_state 's.get("view") == "review"'

click_map theme_boxes "review-hide"
wait_state 's.get("review_calendar_open") is False'
python3 - "$lib/session.json" <<'PY'
import json, sys
session = json.load(open(sys.argv[1]))
assert session.get("review_calendar_open") is False, session.get("review_calendar_open")
print("  hiding the calendar saved to the session")
PY
launch
wait_state 's.get("review_calendar_open") is False'
wait_map theme_boxes "review-show"
echo "  hidden calendar stayed hidden after relaunch"
click_map theme_boxes "review-show"
wait_state 's.get("review_calendar_open") is True'
wait_map theme_boxes "review-resize"
width_before=$(value review_calendar_width)
point=$(python3 - "$state" <<'PY'
import json, sys
b = json.load(open(sys.argv[1]))["theme_boxes"]["review-resize"]
print(int(b[0] + b[2] / 2), int(b[1] + b[3] / 2))
PY
)
set -- $point
"$helpers/flowctl" down $((WX + $1)) $((WY + $2))
sleep 0.2
"$helpers/flowctl" dragto $((WX + $1 - 30)) $((WY + $2))
sleep 0.1
"$helpers/flowctl" dragto $((WX + $1 - 65)) $((WY + $2))
sleep 0.1
"$helpers/flowctl" up $((WX + $1 - 65)) $((WY + $2))
sleep 0.8
python3 - "$state" "$width_before" <<'PY'
import json, sys
width = float(json.load(open(sys.argv[1])).get("review_calendar_width") or 0)
before = float(sys.argv[2])
assert width > before + 20, (before, width)
print(f"  calendar resized {before:.0f} -> {width:.0f}")
PY
saved_width=$(value review_calendar_width)
launch
wait_state "abs(float(s.get('review_calendar_width') or 0) - $saved_width) < 2"
echo "  resized calendar width survived relaunch"
echo "REVIEW PROBE PASSED"
