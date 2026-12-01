#!/bin/sh
# Inline Notes editor scroll probe: the wheel over the note moves the note,
# not the inspector.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-inlinescroll.XXXXXX")
lib=$tmp/lib; state=$tmp/state.json; helpers=$tmp/bin
mkdir -p "$lib" "$helpers"
pid=""
cleanup(){ [ -n "$pid" ] && kill "$pid" 2>/dev/null || true; rm -rf "$tmp"; }
trap cleanup EXIT
swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"

note=$(python3 - <<'PY'
lines = ["# Notes"]
for i in range(1, 31):
    lines.append(f"Line {i}: the compact editor scrolls inside its own box, and the inspector stays still while the pointer is over the note.")
print("\n".join(lines))
PY
)
task=$("$bin" --data-dir "$lib" add 'Long note' --note "$note" --json |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
python3 - "$lib/session.json" "$task" <<'PY'
import json, sys
json.dump({"view":"inbox","window":[1250.0,950.0],"inspector":True,
 "selected":[sys.argv[2]]}, open(sys.argv[1],"w"))
PY
FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
win=$("$helpers/window" "$pid" move 40 40 || true)
wx=$(printf '%s' "$win"|cut -f2); wy=$(printf '%s' "$win"|cut -f3)
WX=${wx%.*}; WX=${WX%,*}; WY=${wy%.*}; WY=${WY%,*}
sleep 1
value(){ python3 - "$state" "$1" <<'PY'
import json,sys
try: v=json.load(open(sys.argv[1])).get(sys.argv[2])
except Exception: v=None
print("" if v is None else v)
PY
}
wait_box(){ for _ in $(seq 1 80); do
	python3 - "$state" "$1" <<'PY' && return 0
import json,sys
sys.exit(0 if sys.argv[2] in ((json.load(open(sys.argv[1])).get("notes_boxes")) or {}) else 1)
PY
	sleep 0.1; "$helpers/flowctl" move $((WX+900)) $((WY+430)); done; echo "FAIL: box $1" >&2; exit 1; }
click_box(){ pt=$(python3 - "$state" "$1" <<'PY'
import json,sys
x,y,w,h=json.load(open(sys.argv[1]))["notes_boxes"][sys.argv[2]]
print(int(x+w/2), int(y+h/2))
PY
); "$helpers/flowctl" mouse $((WX+${pt% *})) $((WY+${pt#* })); sleep 0.6; }
inline_scroll(){ python3 - "$state" <<'PY'
import json,sys
s,m=json.load(open(sys.argv[1])).get("notes_inline_scroll") or [0,0]
print(f"{s:.0f} {m:.0f}")
PY
}
inspector_offset(){ python3 - "$state" <<'PY'
import json,sys
print(f"{json.load(open(sys.argv[1]))['inspector_scroll']['offset']:.0f}")
PY
}

wait_box open; click_box open
wait_box inline-editor
sleep 0.3
before_inline=$(inline_scroll | cut -d' ' -f1)
before_inspector=$(inspector_offset)
[ "$(inline_scroll | cut -d' ' -f2)" -gt 10 ] || { echo "FAIL: inline editor is not scrollable" >&2; exit 1; }
pt=$(python3 - "$state" <<'PY'
import json,sys
x,y,w,h=json.load(open(sys.argv[1]))["notes_boxes"]["inline-editor"]
print(int(x+w/2), int(y+h/2))
PY
)
"$helpers/flowctl" move $((WX+${pt% *})) $((WY+${pt#* }))
"$helpers/flowctl" scroll $((WX+${pt% *})) $((WY+${pt#* })) 3
sleep 0.5
after_inline=$(inline_scroll | cut -d' ' -f1)
after_inspector=$(inspector_offset)
maxi=$(inline_scroll | cut -d' ' -f2)
python3 - "$before_inline" "$after_inline" "$before_inspector" "$after_inspector" "$maxi" <<'PY'
import sys
bi, ai, bn, an, maxi = (float(x) for x in sys.argv[1:6])
assert ai > bi + 20, ("the note did not scroll", bi, ai)
assert abs(an - bn) < 1, ("the inspector moved", bn, an)
print(f"  note {bi:.0f} -> {ai:.0f} (max {maxi:.0f}), inspector stayed at {an:.0f}")
PY
inspector_max=$(python3 - "$state" <<'PY'
import json,sys
print(f"{json.load(open(sys.argv[1]))['inspector_scroll']['max']:.0f}")
PY
)
if [ "$inspector_max" -gt 20 ]; then
	"$helpers/flowctl" move $((WX+1080)) $((WY+360))
	"$helpers/flowctl" scroll $((WX+1080)) $((WY+360)) 3
	sleep 0.4
	after=$(inspector_offset)
	python3 - "$after" <<'PY'
import sys
assert abs(float(sys.argv[1])) > 1, "the inspector did not scroll outside the note"
print(f"  inspector scrolls normally outside the note ({float(sys.argv[1]):.0f})")
PY
fi
echo "inline notes scroll probe: PASS"
