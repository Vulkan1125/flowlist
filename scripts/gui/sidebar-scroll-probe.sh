#!/bin/sh
# Sidebar scroll probe: a section heading that scrolls past the top of the
# rail's scrolling area is repeated as a sticky label, so its rows never read
# as belonging to the section above.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the sidebar scroll probe needs macOS"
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

tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-sidebar-scroll.XXXXXX")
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

"$bin" --data-dir "$lib" add 'A task' >/dev/null
i=1
while [ $i -le 40 ]; do
	"$bin" --data-dir "$lib" tag add "Project tag number $i area" >/dev/null
	i=$((i + 1))
done

python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump(
    {
        "theme": "plain",
        "appearance": "light",
        "view": "inbox",
        "window": [1250.0, 950.0],
        "inspector": False,
        "vim_mode": False,
        "selected": [],
    },
    open(sys.argv[1], "w"),
)
PY

FLOWLIST_TEST_STATE="$state" FLOWLIST_TEST_SHOT_DIR="$shots" \
	"$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
window=""
for _ in $(seq 1 30); do
	window=$("$helpers/window" "$pid" move 40 40 || true)
	wx=$(printf '%s' "$window" | cut -f2)
	wy=$(printf '%s' "$window" | cut -f3)
	WX=${wx%.*}; WX=${WX%,*}; WY=${wy%.*}; WY=${WY%,*}
	[ "$WX" -ge 0 ] && [ "$WY" -ge 0 ] && break
	sleep 0.3
done
sleep 1

sticky() {
	python3 - "$state" <<'PY'
import json, sys
print(json.load(open(sys.argv[1])).get("sidebar_sticky") or "")
PY
}
scroll_to() { # scroll_to <signed ticks>
	"$helpers/flowctl" move $((WX + 120)) $((WY + 880))
	"$helpers/flowctl" scroll $((WX + 120)) $((WY + 880)) "$1"
	sleep 0.5
}
wait_sticky() {
	for _ in $(seq 1 40); do
		[ "$(sticky)" = "$1" ] && return 0
		sleep 0.1
	done
	echo "FAIL: sticky label is '$(sticky)', wanted '$1'" >&2
	exit 1
}

[ "$(sticky)" = "" ] || { echo "FAIL: a sticky label showed before any scroll" >&2; exit 1; }
echo "1. Resting rail has no sticky label"

scroll_to 20
wait_sticky TAGS
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
sections = d.get("sidebar_sections") or {}
top = d.get("sidebar_viewport_top") or 0.0
assert sections["tags"][1] < top, (sections["tags"], top)
print("  scrolled past the TAGS heading: it is pinned at the top")
PY

scroll_to 2
wait_sticky TAGS
echo "2. Scrolling further keeps the same pinned heading"

scroll_to -40
wait_sticky ""
echo "3. Back at the top, the pinned label clears"

# Scrolled to the end, the last section stays pinned and no earlier heading
# can steal the band. The ordering itself is unit-tested.
scroll_to 60
wait_sticky TAGS
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
sections = d.get("sidebar_sections") or {}
top = d.get("sidebar_viewport_top") or 0.0
above = [key for key, box in sections.items()
         if key in ("saved", "library", "tags") and box[1] < top]
assert above and above[-1] == "tags" or "tags" in above, above
assert sections["tags"][1] < top, (sections["tags"], top)
print("  at the end, TAGS is still the section under the band")
PY
echo "4. Scrolled to the end, TAGS stays pinned"

"$helpers/flowctl" key 111
for _ in $(seq 1 40); do f=$(ls "$shots"/shot-*.png 2>/dev/null | head -1); [ -n "$f" ] && break; sleep 0.1; done
cp "$f" /tmp/sidebar-sticky-$(date +%s).png
echo "  screenshot=$(ls -t /tmp/sidebar-sticky-*.png | head -1)"

echo "sidebar scroll probe: PASS"
