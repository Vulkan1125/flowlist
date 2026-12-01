#!/bin/sh
# Notes reader probe: keyboard scrolling, vim keys, home/end, and read mode
# still refusing to edit the note.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-notesreader.XXXXXX")
lib=$tmp/lib; state=$tmp/state.json; helpers=$tmp/bin
mkdir -p "$lib" "$helpers"
pid=""
cleanup(){ [ -n "$pid" ] && kill "$pid" 2>/dev/null || true; rm -rf "$tmp"; }
trap cleanup EXIT
swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"

note=$(python3 - <<'PY'
lines = ["# Long note"]
for i in range(1, 26):
    lines.append(
        f"Paragraph {i}: the reader must scroll this line with the keyboard, "
        "not only with the wheel, and the whole note must stay readable."
    )
    lines.append("")
print("\n".join(lines))
PY
)
task=$("$bin" --data-dir "$lib" add 'Long note' --note "$note" --json |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
python3 - "$lib/session.json" "$task" <<'PY'
import json, sys
json.dump({"view":"inbox","window":[1250.0,950.0],"inspector":True,
 "selected":[sys.argv[2]],"vim_mode":True}, open(sys.argv[1],"w"))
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
wait_value(){ for _ in $(seq 1 80); do [ "$(value "$1")" = "$2" ] && return 0; sleep 0.1; done; echo "FAIL: $1=$(value "$1") wanted $2" >&2; exit 1; }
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
scrolls(){ python3 - "$state" <<'PY'
import json,sys
s,m=json.load(open(sys.argv[1])).get("notes_scroll") or [0,0]
print(f"{s:.0f} {m:.0f}")
PY
}
wait_scrollable(){ for _ in $(seq 1 80); do
	m=$(scrolls | cut -d' ' -f2)
	[ "${m%.*}" -gt 100 ] && return 0; sleep 0.1; done; echo "FAIL: reader never became scrollable" >&2; exit 1; }
wait_theme(){ for _ in $(seq 1 80); do
	python3 - "$state" "$1" <<'PY' && return 0
import json,sys
sys.exit(0 if sys.argv[2] in ((json.load(open(sys.argv[1])).get("theme_boxes")) or {}) else 1)
PY
	sleep 0.1; "$helpers/flowctl" move $((WX+700)) $((WY+400)); done; echo "FAIL: theme box $1" >&2; exit 1; }
track_click(){ pt=$(python3 - "$state" "$1" <<'PY'
import json,sys
x,y,w,h=json.load(open(sys.argv[1]))["theme_boxes"]["notes-scroll-track"]
print(int(x+w/2), int(y + h*float(sys.argv[2])))
PY
); "$helpers/flowctl" mouse $((WX+${pt% *})) $((WY+${pt#* })); sleep 0.5; }
note_text(){ python3 - "$state" <<'PY'
import json,sys
print(json.load(open(sys.argv[1])).get("notes_text") or "")
PY
}

wait_box open; click_box open
wait_box full-view; click_box full-view
wait_value notes_expanded True
wait_box mode-read; click_box mode-read
wait_value notes_read_mode True
wait_scrollable
before=$(scrolls)
echo "1. Long note is scrollable ($before)"
wait_theme notes-scroll-track
wait_theme notes-scroll-thumb
echo "1b. Overlay scrollbar is present"

"$helpers/flowctl" key 121
sleep 0.4
after=$(scrolls)
python3 - "$before" "$after" <<'PY'
import sys
b = float(sys.argv[1].split()[0]); a = float(sys.argv[2].split()[0])
assert a > b + 40, (b, a)
print(f"2. Page Down scrolled {b:.0f} -> {a:.0f}")
PY
before=$after

"$helpers/flowctl" key 5
sleep 0.4
top=$(scrolls)
python3 - "$top" <<'PY'
import sys
s = float(sys.argv[1].split()[0])
assert s < 1, s
print("3. g returned to the top")
PY

"$helpers/flowctl" key 38
sleep 0.4
after=$(scrolls)
python3 - "$after" <<'PY'
import sys
s = float(sys.argv[1].split()[0])
assert s > 8, s
print(f"4. j scrolled a line to {s:.0f}")
PY

"$helpers/flowctl" key 49
sleep 0.4
after=$(scrolls)
python3 - "$after" <<'PY'
import sys
s = float(sys.argv[1].split()[0])
assert s > 40, s
print(f"5. Space paged down to {s:.0f}")
PY

"$helpers/flowctl" key 5
sleep 0.4
top=$(scrolls)
python3 - "$top" <<'PY'
import sys
s = float(sys.argv[1].split()[0])
assert s < 1, s
print("6. g returned to the top")
PY

"$helpers/flowctl" key 5 shift
sleep 0.4
end=$(scrolls)
python3 - "$end" <<'PY'
import sys
s, m = (float(x) for x in sys.argv[1].split())
assert abs(s - m) < 2, (s, m)
print(f"7. G reached the end ({s:.0f}/{m:.0f})")
PY

"$helpers/flowctl" key 5
sleep 0.4
thumb=$(python3 - "$state" <<'PY'
import json,sys
x,y,w,h=json.load(open(sys.argv[1]))["theme_boxes"]["notes-scroll-thumb"]
print(int(x+w/2), int(y+h/2))
PY
)
"$helpers/flowctl" drag $((WX+${thumb% *})) $((WY+${thumb#* })) $((WX+${thumb% *})) $((WY+${thumb#* }+40))
sleep 0.4
dragged=$(scrolls | cut -d' ' -f1)
python3 - "$dragged" <<'PY'
import sys
s = float(sys.argv[1])
assert s > 20, s
print(f"8. Dragging the thumb scrolled to {s:.0f}")
PY

track_click 0.02
top=$(scrolls | cut -d' ' -f1)
python3 - "$top" <<'PY'
import sys
s = float(sys.argv[1])
assert s < 10, s
print("9. Clicking the track above the thumb jumped to the top")
PY

"$helpers/flowctl" key 5 shift
sleep 0.4
python3 - "$state" <<'PY'
import json,sys
s, m = (float(x) for x in (json.load(open(sys.argv[1])).get("notes_scroll") or [0,0]))
assert abs(s - m) < 2, (s, m)
print(f"10. G reached the end again ({s:.0f}/{m:.0f})")
PY

text_before=$(note_text)
"$helpers/flowctl" text abc
sleep 0.3
[ "$(note_text)" = "$text_before" ] || { echo "FAIL: typing edited the note in read mode" >&2; exit 1; }
echo "11. Typing does not edit the note"

"$helpers/flowctl" key 53
wait_value notes_expanded False
echo "12. Escape still closes the reader"
echo "notes reader probe: PASS"
