#!/bin/sh
# Notes probe: Markdown reading, the expanded editor and paste-to-attachment.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the notes probe needs macOS"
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

tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-notes.XXXXXX")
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

"$bin" --data-dir "$lib" folder add 'Personal' >/dev/null
"$bin" --data-dir "$lib" project add 'Entertainment' --folder 'Personal' >/dev/null
task=$("$bin" --data-dir "$lib" add 'Notes probe' --note $'# Plan\nA **bold** line with *italics*.\n\n- first\n- second' --json |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
empty=$("$bin" --data-dir "$lib" add 'Empty note' --json |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')

python3 - "$lib/session.json" "$task" <<'PY'
import json, sys
json.dump({
    "view": "inbox",
    "window": [1250.0, 950.0],
    "inspector": True,
    "selected": [sys.argv[2]],
    "vim_mode": True,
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
wait_value() {
	for _ in $(seq 1 80); do
		[ "$(value "$1")" = "$2" ] && return 0
		sleep 0.1
	done
	echo "FAIL: $1 is '$(value "$1")', wanted '$2'" >&2
	exit 1
}
wait_note_contains() {
	needle=$1
	for _ in $(seq 1 80); do
		if python3 - "$state" "$needle" <<'PY'
import json, sys
text = json.load(open(sys.argv[1])).get("notes_text") or ""
sys.exit(0 if sys.argv[2] in text else 1)
PY
		then return 0; fi
		sleep 0.1
	done
	echo "FAIL: the note never contained '$needle'" >&2
	exit 1
}
wait_box() {
	key=$1
	i=0
	for _ in $(seq 1 80); do
		if python3 - "$state" "$key" <<'PY'
import json, sys
boxes = json.load(open(sys.argv[1])).get("notes_boxes") or {}
sys.exit(0 if sys.argv[2] in boxes else 1)
PY
		then return 0; fi
		i=$((i + 1))
		if [ $((i % 2)) -eq 0 ]; then PX=900; PY=430; else PX=1100; PY=500; fi
		"$helpers/flowctl" move $((WX + PX)) $((WY + PY))
		sleep 0.1
	done
	echo "FAIL: notes box '$key' never painted" >&2
	exit 1
}
click_box() {
	point=$(python3 - "$state" "$1" <<'PY'
import json, sys
boxes = json.load(open(sys.argv[1]))["notes_boxes"]
box = boxes[sys.argv[2]]
x, y, w, h = box
print(int(x + w / 2), int(y + h / 2))
PY
)
	"$helpers/flowctl" mouse $((WX + ${point% *})) $((WY + ${point#* }))
	sleep 0.6
}
attachments() {
	"$bin" --data-dir "$lib" list --json |
		python3 -c 'import json,sys; d=json.load(sys.stdin); t=[x for g in d["groups"] for x in g["tasks"] if x["title"]=="Notes probe"][0]; print("\n".join(t["attachments"]))'
}
notes_text() {
	"$bin" --data-dir "$lib" list --json |
		python3 -c 'import json,sys; d=json.load(sys.stdin); t=[x for g in d["groups"] for x in g["tasks"] if x["title"]=="Notes probe"][0]; print(t["notes"], end="")'
}

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
echo "  expanded editor opened"

wait_box mode-read
click_box mode-read
wait_value notes_read_mode True
wait_box mode-edit
click_box mode-edit
wait_value notes_read_mode False
wait_box preview-toggle
python3 - "$state" <<'PY'
import json, sys
assert json.load(open(sys.argv[1]))["notes_edit_preview"] is False
PY
click_box preview-toggle
wait_value notes_edit_preview True
python3 - "$lib/session.json" <<'PY'
import json, sys
assert json.load(open(sys.argv[1])).get("notes_edit_preview") is True
PY
"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_value notes_edit_preview True
click_box preview-toggle
wait_value notes_edit_preview False
echo "  preview choice survives reopening full view"
wait_box notes-font-plus
click_box notes-font-plus
python3 - "$state" <<'PY'
import json, sys
size = json.load(open(sys.argv[1]))["notes_font_size"]
assert size > 14, size
print("  read mode and font size work")
PY
wait_box notes-font-minus
click_box notes-font-minus

wait_box expanded-editor
click_box expanded-editor
printf 'https://example.com/design-doc' | pbcopy
"$helpers/flowctl" key 9 cmd
wait_value notes_pending 1
[ -z "$(attachments)" ] || {
	echo "FAIL: pasted URL was attached before Done" >&2
	exit 1
}
[ "$(notes_text)" = $'# Plan\nA **bold** line with *italics*.\n\n- first\n- second' ] || {
	echo "FAIL: pasted URL landed in the note" >&2
	exit 1
}
echo "  pasted URL stays pending until Done"

click_box expanded-editor
printf 'https://example.com/design-doc' | pbcopy
"$helpers/flowctl" key 9 cmd
wait_value toast "Already attached"
echo "  duplicate link skipped"

"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
wait_value toast "Attached example.com/design-doc"
[ "$(attachments)" = "https://example.com/design-doc" ] || {
	echo "FAIL: pasted URL was not attached on Done" >&2
	exit 1
}
echo "  Done saved the pending URL attachment"

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
pending=0
for file in Cargo.toml CHANGELOG.md README.md; do
	pending=$((pending + 1))
	printf '%s' "$root/$file" | pbcopy
	"$helpers/flowctl" key 9 cmd
	wait_value notes_pending "$pending"
done
"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
wait_value toast "3 files attached"
for file in Cargo.toml CHANGELOG.md README.md; do
	attachments | grep -q "$root/$file" || {
		echo "FAIL: $file was not attached on Done" >&2
		exit 1
	}
done
echo "  several files get one summary on Done"

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
"$helpers/flowctl" text " changed"
"$helpers/flowctl" key 53
wait_value notes_expanded False
[ "$(notes_text)" = $'# Plan\nA **bold** line with *italics*.\n\n- first\n- second' ] || {
	echo "FAIL: Cancel kept the edited note" >&2
	exit 1
}
echo "  Cancel discarded the edit"

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
printf ' saved' | pbcopy
"$helpers/flowctl" key 9 cmd
sleep 0.3
"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
notes_text | grep -q "saved" || {
	echo "FAIL: Done did not save the edit" >&2
	exit 1
}
echo "  Done saved the edit"

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
printf '%s' "$root/docs/images/hero.png" | pbcopy
"$helpers/flowctl" key 9 cmd
wait_value notes_pending 1
if attachments | grep -q "$root/docs/images/hero.png"; then
	echo "FAIL: image was attached before Done" >&2
	exit 1
fi
"$helpers/flowctl" key 6 cmd
sleep 0.3
"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
if attachments | grep -q "$root/docs/images/hero.png"; then
	echo "FAIL: image removed before Done was still attached" >&2
	exit 1
fi
notes_text | grep -q '!\[hero.png\]' && {
	echo "FAIL: removed image reference was saved" >&2
	exit 1
}
echo "  image removed before Done is not attached"

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
printf '%s' "$root/docs/images/hero.png" | pbcopy
"$helpers/flowctl" key 9 cmd
wait_value notes_pending 1
"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
wait_value toast "Attached hero.png"
notes_text | grep -q '!\[hero.png\]' || {
	echo "FAIL: image paste did not insert an inline reference" >&2
	exit 1
}
attachments | grep -q "$root/docs/images/hero.png" || {
	echo "FAIL: image paste did not attach the file on Done" >&2
	exit 1
}
echo "  pasted image attaches and inserts inline on Done"

wait_box open
click_box open
printf '%s' "$root/docs/features.md" | pbcopy
"$helpers/flowctl" key 9 cmd
wait_value notes_pending 1
if attachments | grep -q "$root/docs/features.md"; then
	echo "FAIL: inline edit attached a file before finishing" >&2
	exit 1
fi
"$helpers/flowctl" key 53
wait_value notes_pending 0
if attachments | grep -q "$root/docs/features.md"; then
	echo "FAIL: inline Cancel kept a pending attachment" >&2
	exit 1
fi
echo "  inline Cancel drops pending attachments"

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
printf 'zz' | pbcopy
"$helpers/flowctl" key 9 cmd
sleep 0.2
"$helpers/flowctl" key 36
sleep 0.4
python3 - "$state" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d.get("modal") is None, d.get("modal")
assert d.get("notes_expanded") is True
print("  Enter stayed in the note without opening a project sheet")
PY
"$helpers/flowctl" key 6 cmd
sleep 0.3
python3 - "$state" <<'PY'
import json, sys
text = json.load(open(sys.argv[1])).get("notes_text") or ""
assert not text.endswith("zz\n"), repr(text)
PY
"$helpers/flowctl" key 6 cmdshift
sleep 0.3
python3 - "$state" <<'PY'
import json, sys
text = json.load(open(sys.argv[1])).get("notes_text") or ""
assert text.endswith("zz\n"), repr(text)
print("  note undo and redo work")
PY
"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
if notes_text | grep -q "Personal / Entertainment"; then
	echo "FAIL: project autocomplete leaked into the note" >&2
	exit 1
fi
notes_text | grep -q "zz$" || {
	echo "FAIL: Enter did not start a new line in the note" >&2
	exit 1
}

# Keep note files out of Attachments when the setting is off. Relaunching is
# the cheapest way to set the device preference without driving the sheet.
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
pid=""
python3 - "$lib/session.json" <<'PY'
import json, sys
session = json.load(open(sys.argv[1]))
session["notes_to_attachments"] = False
json.dump(session, open(sys.argv[1], "w"))
PY
cp "$root/docs/images/hero.png" "$tmp/second.png"
rm -f "$state"
FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
for _ in $(seq 1 30); do
	window=$("$helpers/window" "$pid" move 40 20 || true)
	wx=$(printf '%s' "$window" | cut -f2)
	wy=$(printf '%s' "$window" | cut -f3)
	WX=${wx%.*}; WX=${WX%,*}
	WY=${wy%.*}; WY=${WY%,*}
	[ "$WX" -ge 0 ] && [ "$WY" -ge 0 ] && break
	sleep 0.3
done
wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
printf '%s' "$tmp/second.png" | pbcopy
"$helpers/flowctl" key 9 cmd
wait_note_contains 'second.png'
"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
notes_text | grep -q '!\[second.png\]' || {
	echo "FAIL: setting off dropped the inline image" >&2
	exit 1
}
if attachments | grep -q "$tmp/second.png"; then
	echo "FAIL: setting off still attached a note file" >&2
	exit 1
fi
echo "  setting off keeps note files out of Attachments"

if sips -s format heic "$root/docs/images/hero.png" --out "$tmp/photo.heic" >/dev/null 2>&1; then
	wait_box open
	click_box open
	wait_box full-view
	click_box full-view
	wait_value notes_expanded True
	wait_box expanded-editor
	click_box expanded-editor
	printf '%s' "$tmp/photo.heic" | pbcopy
	"$helpers/flowctl" key 9 cmd
	wait_note_contains 'note-image-'
	"$helpers/flowctl" key 36 cmd
	wait_value notes_expanded False
	converted=$("$bin" --data-dir "$lib" list --json |
		python3 -c 'import json,re,sys
d = json.load(sys.stdin)
t = [x for g in d["groups"] for x in g["tasks"] if x["title"] == "Notes probe"][0]
found = re.findall(r"\((/[^)]*note-image-[^)]*\.png)\)", t["notes"])
print(found[-1] if found else "")')
	[ -n "$converted" ] && [ -f "$converted" ] || {
		echo "FAIL: converted HEIC image was deleted while still referenced" >&2
		exit 1
	}
	if attachments | grep -q "$tmp/photo.heic"; then
		echo "FAIL: setting off still attached the HEIC file" >&2
		exit 1
	fi
	echo "  a HEIC image stays inline when the setting is off"
fi

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
"$helpers/flowctl" key 0 cmd
printf 'alpha beta\n\nsecond line\nthird line' | pbcopy
"$helpers/flowctl" key 9 cmd
wait_value notes_cursor 34
"$helpers/flowctl" key 126
wait_value notes_cursor 22
"$helpers/flowctl" key 126
wait_value notes_cursor 11
"$helpers/flowctl" key 126
wait_value notes_cursor 10
"$helpers/flowctl" key 126
wait_value notes_cursor 0
"$helpers/flowctl" key 125
wait_value notes_cursor 11
"$helpers/flowctl" key 125
wait_value notes_cursor 22
"$helpers/flowctl" key 125
wait_value notes_cursor 34
"$helpers/flowctl" key 125
wait_value notes_cursor 34
echo "  Up and Down move line by line through pasted paragraphs"
"$helpers/flowctl" key 53
wait_value notes_expanded False

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box expanded-editor
click_box expanded-editor
"$helpers/flowctl" key 0 cmd
for line in $(seq 1 40); do printf 'line %s\n' "$line"; done | pbcopy
"$helpers/flowctl" key 9 cmd
sleep 0.3
"$helpers/flowctl" key 36 cmd
wait_value notes_expanded False
wait_box open
click_box open
wait_box inline-editor
python3 - "$state" <<'PY'
import json, sys
height = json.load(open(sys.argv[1]))["notes_boxes"]["inline-editor"][3]
assert height <= 181, height
print(f"  inline notes stay capped at {height:.0f}px")
PY
"$helpers/flowctl" key 53

relaunch() {
	kill "$pid" 2>/dev/null || true
	wait "$pid" 2>/dev/null || true
	rm -f "$state"
	FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out2.log" 2>"$tmp/err2.log" &
	pid=$!
	for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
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
click_task_row() {
	for _ in $(seq 1 60); do
		point=$(python3 - "$state" "$1" <<'PY'
import json, sys
box = (json.load(open(sys.argv[1])).get("content_row_boxes") or {}).get(sys.argv[2])
print("" if box is None else f"{int(box[0] + box[2] / 2)} {int(box[1] + box[3] / 2)}")
PY
)
		[ -n "$point" ] && break
		sleep 0.1
	done
	"$helpers/flowctl" mouse $((WX + ${point% *})) $((WY + ${point#* }))
	sleep 0.5
}
click_box_top() {
	point=$(python3 - "$state" "$1" <<'PY'
import json, sys
x, y, w, _h = json.load(open(sys.argv[1]))["notes_boxes"][sys.argv[2]]
print(int(x + w / 2), int(y + 8))
PY
)
	"$helpers/flowctl" mouse $((WX + ${point% *})) $((WY + ${point#* }))
	sleep 0.6
}
click_section() {
	point=$(python3 - "$state" "$1" <<'PY'
import json, sys
x, y, w, h = json.load(open(sys.argv[1]))["inspector_section_boxes"][sys.argv[2]]
print(int(x + w / 2), int(y + 8))
PY
)
	"$helpers/flowctl" mouse $((WX + ${point% *})) $((WY + ${point#* }))
	sleep 0.4
}
open_full_view() {
	# A task without a note starts with the section folded, so open it first.
	# The probe boxes are never cleared, so ask the app state instead.
	if [ "$(value notes_section_open)" != "True" ]; then
		click_section task:notes
		wait_value notes_section_open True
	fi
	if [ "$(value notes_inline)" != "True" ]; then
		click_box_top open
		wait_value notes_inline True
	fi
	click_box full-view
	wait_value notes_expanded True
}
wait_selected() {
	for _ in $(seq 1 60); do
		if python3 - "$state" "$1" <<'PY'
import json, sys
sys.exit(0 if sys.argv[2] in (json.load(open(sys.argv[1])).get("selected_ids") or []) else 1)
PY
		then return 0; fi
		sleep 0.1
	done
	echo "FAIL: task $1 was never selected" >&2
	exit 1
}

echo "13. The reader remembers the read/edit choice"
click_task_row "$empty"
wait_selected "$empty"
open_full_view
wait_value notes_read_mode False
echo "  an empty note always opens in edit"
"$helpers/flowctl" key 53
wait_value notes_expanded False

click_task_row "$task"
wait_selected "$task"
open_full_view
wait_value notes_read_mode False
wait_box mode-read
click_box mode-read
wait_value notes_read_mode True
"$helpers/flowctl" key 53
wait_value notes_expanded False
open_full_view
wait_value notes_read_mode True
echo "  read mode is reused on the next open"
"$helpers/flowctl" key 53
wait_value notes_expanded False

relaunch
open_full_view
wait_value notes_read_mode True
python3 - "$lib/session.json" <<'PY'
import json, sys
assert json.load(open(sys.argv[1])).get("notes_read_mode") is True
PY
echo "  read mode survives a relaunch"
"$helpers/flowctl" key 53
wait_value notes_expanded False

wait_box open
click_box open
wait_box full-view
click_box full-view
wait_value notes_expanded True
wait_box mode-edit
click_box mode-edit
wait_value notes_read_mode False
"$helpers/flowctl" key 53
wait_value notes_expanded False
relaunch
open_full_view
wait_value notes_read_mode False
echo "  edit mode survives a relaunch too"

echo "notes probe: PASS"
