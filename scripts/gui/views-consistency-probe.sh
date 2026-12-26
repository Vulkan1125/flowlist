#!/bin/sh
# Active-view consistency probe: sidebar counts match Today/Forecast/Completed/
# Tags after archived exclusion, deferred-today work and forecast-due counts.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the views-consistency probe needs macOS"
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
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-views.XXXXXX")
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
plus3=$(python3 -c 'import datetime; print((datetime.date.today()+datetime.timedelta(days=3)).isoformat())')
plus5=$(python3 -c 'import datetime; print((datetime.date.today()+datetime.timedelta(days=5)).isoformat())')
"$bin" --data-dir "$lib" project add 'Active project' >/dev/null
"$bin" --data-dir "$lib" project add 'Archived project' >/dev/null
"$bin" --data-dir "$lib" tag add 'Focus' >/dev/null
"$bin" --data-dir "$lib" add 'Due today' --project 'Active project' --due "$today" >/dev/null
"$bin" --data-dir "$lib" add 'Defer today' --defer "$today" >/dev/null
"$bin" --data-dir "$lib" add 'Defer today due later' --defer "$today" --due "$plus3" >/dev/null
"$bin" --data-dir "$lib" add 'Due future' --due "$plus5" --tag Focus >/dev/null
"$bin" --data-dir "$lib" add 'Planned today' --planned "$today" >/dev/null
"$bin" --data-dir "$lib" add 'Archived due today' --project 'Archived project' --due "$today" >/dev/null
"$bin" --data-dir "$lib" add 'Completed active' --completed >/dev/null
"$bin" --data-dir "$lib" add 'Completed archived' --project 'Archived project' --completed >/dev/null
archived=$("$bin" --data-dir "$lib" --json project list | python3 -c 'import json,sys; print(next(p["id"] for p in json.load(sys.stdin) if p["name"] == "Archived project"))')
"$bin" --data-dir "$lib" project archive "$archived" >/dev/null
python3 - "$lib/data.json" <<'PY'
import json, sys
path = sys.argv[1]
data = json.load(open(path))
sidebar = data["db"]["settings"]["sidebar"]
sidebar["counts_perspectives"] = True
sidebar["counts_tags"] = True
sidebar["counts_priorities"] = True
sidebar["counts_library"] = True
json.dump(data, open(path, "w"))
PY
python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({
    "theme": "plain",
    "appearance": "light",
    "view": "forecast",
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
wait_counts() {
	python3 - "$state" "$1" "$2" <<'PY'
import json, sys, time
path, key, wanted = sys.argv[1], sys.argv[2], sys.argv[3]
for _ in range(120):
    try:
        state = json.load(open(path))
    except (OSError, ValueError):
        state = {}
    values = state.get("sidebar_count_values") or {}
    if str(values.get(key)) == wanted:
        raise SystemExit(0)
    time.sleep(0.1)
print(f"FAIL: {key} count is {values.get(key)!r}, wanted {wanted}", file=sys.stderr)
raise SystemExit(1)
PY
}
wait_forecast_count() {
	python3 - "$state" "$1" <<'PY'
import json, sys, time
path, wanted = sys.argv[1], sys.argv[2]
for _ in range(120):
    try:
        state = json.load(open(path))
    except (OSError, ValueError):
        state = {}
    if str(state.get("forecast_count")) == wanted:
        raise SystemExit(0)
    time.sleep(0.1)
print(f"FAIL: forecast_count is {state.get('forecast_count')!r}, wanted {wanted}", file=sys.stderr)
raise SystemExit(1)
PY
}

launch
wait_forecast_count 5
wait_counts builtin:forecast 5
wait_counts builtin:today 4
wait_counts builtin:completed 1
wait_counts builtin:tags 1
echo "  sidebar counts match Forecast 5, Today 4, Completed 1, Tags 1"

kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; pid=""
"$bin" --data-dir "$lib" settings set forecast_due_counts=true >/dev/null
launch
wait_forecast_count 3
wait_counts builtin:forecast 3
echo "  due-only Forecast count ignores planned and deferred work and archives"
echo "VIEWS CONSISTENCY PROBE PASSED"
