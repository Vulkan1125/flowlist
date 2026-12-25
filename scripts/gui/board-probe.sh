#!/bin/sh
# Kanban board probe: sidebar board view, selector and keyboard moves, WIP
# block/override, quick add, Done completion/reopen, drag and drop, column and
# board editors, column reorder and creating another board.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-board.XXXXXX")
lib=$tmp/lib
helpers=$tmp/bin
shots=$tmp/shots
mkdir -p "$lib" "$helpers" "$shots"
pid=""
cleanup() {
	[ -n "$pid" ] && kill "$pid" 2>/dev/null || true
	wait "$pid" 2>/dev/null || true
	rm -rf "$tmp"
}
trap cleanup EXIT
swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"

state=$tmp/state.json
"$bin" --data-dir "$lib" project add 'Android' >/dev/null
t1=$("$bin" --data-dir "$lib" --json add 'Task one ::Android' |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
t2=$("$bin" --data-dir "$lib" --json add 'Task two ::Android' |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
inbox=$("$bin" --data-dir "$lib" --json add 'Inbox errand' |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
board=$("$bin" --data-dir "$lib" --json board add 'Sprint' \
	--filter 'project:Android' --columns 'Backlog,Doing,Review,Done' |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
"$bin" --data-dir "$lib" board column edit 'Sprint' Doing --wip 1 >/dev/null
python3 - "$lib/session.json" "$board" <<'PY'
import json, sys
json.dump({
    "view": "board:" + sys.argv[2],
    "inspector": True,
    "window": [1254.0, 1000.0],
    "vim_mode": True,
}, open(sys.argv[1], "w"))
PY

FLOWLIST_TEST_STATE="$state" FLOWLIST_TEST_SHOT_DIR="$shots" \
	"$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
sleep 1
osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $pid) to true" 2>/dev/null || true
sleep 0.5
window=$("$helpers/window" "$pid")
wx=$(printf '%s' "$window" | cut -f2)
wy=$(printf '%s' "$window" | cut -f3)
WX=${wx%.*}; WY=${wy%.*}; WX=${WX%,*}; WY=${WY%,*}
echo "window=$window board=$board"
# A first mouse move makes GPUI paint the board and write the measured boxes.
"$helpers/flowctl" move $((WX + 500)) $((WY + 400))
sleep 0.4
"$helpers/flowctl" move $((WX + 520)) $((WY + 420))
sleep 0.5

expect() {
	if [ "$2" != "$3" ]; then
		echo "FAIL: $1: got '$2', wanted '$3'" >&2
		exit 1
	fi
	echo "  $1: $2"
}
get_state() {
	python3 - "$state" "$1" <<'PY'
import json, sys
state = json.load(open(sys.argv[1]))
print(eval(sys.argv[2], {"s": state, "json": json}))
PY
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
wait_state() {
	python3 - "$state" "$1" <<'PY'
import json, sys, time
path, expr = sys.argv[1], sys.argv[2]
for _ in range(90):
    try:
        state = json.load(open(path))
    except (OSError, ValueError):
        state = {}
    try:
        if eval(expr, {"s": state}):
            raise SystemExit(0)
    except Exception:
        pass
    time.sleep(0.1)
try:
    state = json.load(open(path))
except Exception:
    state = {}
print(f"FAIL: state never matched {expr}\n{json.dumps(state, indent=2)[:4000]}", file=sys.stderr)
raise SystemExit(1)
PY
}
click_box() {
	# click_box <map> <key> [x-offset] [y-offset]
	box=$(python3 - "$state" "$1" "$2" <<'PY'
import json, sys
state = json.load(open(sys.argv[1]))
box = state.get(sys.argv[2], {}).get(sys.argv[3])
if not box:
    raise SystemExit(f"missing box {sys.argv[2]}:{sys.argv[3]}")
x, y, w, h = box
print(int(x + w / 2), int(y + h / 2))
PY
)
	bx=$(printf '%s' "$box" | cut -d' ' -f1)
	by=$(printf '%s' "$box" | cut -d' ' -f2)
	"$helpers/flowctl" mouse $((WX + bx + ${3:-0})) $((WY + by + ${4:-0}))
	sleep 0.4
}
click_card() {
	box=$(python3 - "$state" "$1" <<'PY'
import json, sys
state = json.load(open(sys.argv[1]))
x, y, w, h = state["board_card_boxes"][sys.argv[2]]
print(int(x + w / 2), int(y + h / 2))
PY
)
	bx=$(printf '%s' "$box" | cut -d' ' -f1)
	by=$(printf '%s' "$box" | cut -d' ' -f2)
	"$helpers/flowctl" mouse $((WX + bx)) $((WY + by))
	sleep 0.4
}
paste() {
	printf '%s' "$1" | pbcopy
	"$helpers/flowctl" key 9 cmd
	sleep 0.4
}
render() {
	"$helpers/flowctl" move $((WX + 600)) $((WY + 450))
	sleep 0.2
}

echo "1. The board view shows columns, WIP limits and cards"
wait_state 's.get("view") == "board:'"$board"'" and len(s.get("board", {}).get("columns", [])) == 4'
expect "board name" "$(get_state 's["board"]["name"]')" "Sprint"
expect "backlog cards" "$(get_state 's["board"]["columns"][0]["count"]')" "2"
expect "doing WIP" "$(get_state 's["board"]["columns"][1]["wip_limit"]')" "1"
render
wait_state 'len(s.get("board_card_boxes", {})) == 2'

echo "1b. Add existing task from Inbox as an explicit card, then undo"
render
wait_state '"board-add-existing" in s.get("view_boxes", {})'
click_box view_boxes board-add-existing
wait_state 's.get("modal") == "Add existing task"'
paste 'Inbox errand'
"$helpers/flowctl" key 36
wait_state 's.get("modal") is None and any(card["task"] == "'"$inbox"'" and card.get("manual") is True for card in s["board"]["columns"][0]["cards"])'
expect "manual card added" "$(get_state 'next(card.get("manual") for card in s["board"]["columns"][0]["cards"] if card["task"] == "'"$inbox"'")')" "True"
"$helpers/flowctl" key 6 cmd
wait_state 's["board"]["columns"][0]["count"] == 2'

echo "2. Select a card, colour it, and move it right with the keyboard"
click_card "$t1"
wait_state "s.get('selected_ids') == ['$t1']"
"$helpers/flowctl" key 16
wait_state 'any(card["task"] == "'"$t1"'" and card.get("color") == "red" for c in s["board"]["columns"] for card in c["cards"])'
expect "Y cycles colour" "$(get_state 'next(card.get("color") for c in s["board"]["columns"] for card in c["cards"] if card["task"] == "'"$t1"'")')" "red"
"$helpers/flowctl" key 16
wait_state 'any(card["task"] == "'"$t1"'" and card.get("color") == "orange" for c in s["board"]["columns"] for card in c["cards"])'
"$helpers/flowctl" key 16 shift
wait_state 'all(card.get("color") is None for c in s["board"]["columns"] for card in c["cards"] if card["task"] == "'"$t1"'")'
render
wait_state '"board-card-color:teal" in s.get("view_boxes", {})'
click_box view_boxes board-card-color:teal
wait_state 'any(card["task"] == "'"$t1"'" and card.get("color") == "teal" for c in s["board"]["columns"] for card in c["cards"])'
expect "swatch sets colour" "$(get_state 'next(card.get("color") for c in s["board"]["columns"] for card in c["cards"] if card["task"] == "'"$t1"'")')" "teal"
"$helpers/flowctl" key 124
wait_state '[c["name"] for c in s["board"]["columns"] if any(x["task"] == "'"$t1"'" for x in c["cards"])] == ["Doing"]'
expect "undo label" "$(value toast)" "Moved “Task one” to “Doing” on board “Sprint”"
wait_state 'any(card["task"] == "'"$t1"'" and card.get("color") == "teal" for c in s["board"]["columns"] for card in c["cards"])'

echo "3. A Block WIP limit asks before the second card enters, then forces"
render
click_card "$t2"
"$helpers/flowctl" key 124
wait_state 's.get("modal") == "WIP limit reached"'
expect "blocked modal" "$(value modal)" "WIP limit reached"
"$helpers/flowctl" key 36
wait_state 's.get("modal") is None and s["board"]["columns"][1]["over_wip"] is True'
expect "over WIP" "$(get_state 's["board"]["columns"][1]["over_wip"]')" "True"

echo "4. N opens Add card; override WIP and create with quick entry"
"$helpers/flowctl" key 45
wait_state 's.get("modal") == "Add card"'
paste 'Task three ::Android'
render
wait_state '"board-card-force" in s.get("view_boxes", {})'
click_box view_boxes board-card-force
"$helpers/flowctl" key 36
wait_state 's.get("modal") is None and s["board"]["columns"][1]["count"] == 3'
new_id=$(value selected_ids | python3 -c 'import ast,sys; print(ast.literal_eval(sys.stdin.read())[0])')
expect "new card selected" "$(value selected_ids)" "['$new_id']"

echo "5. Moving into Done completes; Space reopens back into Review"
"$helpers/flowctl" key 124
wait_state '[c["name"] for c in s["board"]["columns"] if any(x["task"] == "'"$new_id"'" for x in c["cards"])] == ["Review"]'
"$helpers/flowctl" key 124
wait_state 's["board"]["columns"][3]["count"] == 1 and s["board"]["columns"][3]["cards"][0]["task"] == "'"$new_id"'"'
expect "task completed" "$("$bin" --data-dir "$lib" --json show "$new_id" | python3 -c 'import json,sys; print(json.load(sys.stdin)["completed"])')" "True"
"$helpers/flowctl" key 49
wait_state 's["board"]["columns"][3]["count"] == 0 and any(x["task"] == "'"$new_id"'" for x in s["board"]["columns"][2]["cards"])'
expect "task reopened" "$("$bin" --data-dir "$lib" --json show "$new_id" | python3 -c 'import json,sys; print(json.load(sys.stdin)["completed"])')" "False"

echo "6. Dragging a card between columns moves it"
render
python3 - "$state" "$t1" <<'PY' >"$tmp/drag"
import json, sys
state = json.load(open(sys.argv[1]))
def center(box):
    x, y, w, h = box
    return int(x + w / 2), int(y + h / 2)
print(*center(state["board_card_boxes"][sys.argv[2]]))
cells = sorted(
    [v for k, v in state["board_column_boxes"].items() if k.startswith("cell:")],
    key=lambda box: box[0],
)
print(*center(cells[0]))
PY
sx=$(sed -n 1p "$tmp/drag" | cut -d' ' -f1)
sy=$(sed -n 1p "$tmp/drag" | cut -d' ' -f2)
tx=$(sed -n 2p "$tmp/drag" | cut -d' ' -f1)
ty=$(sed -n 2p "$tmp/drag" | cut -d' ' -f2)
"$helpers/flowctl" down $((WX + sx)) $((WY + sy)); sleep 0.25
"$helpers/flowctl" dragto $((WX + tx)) $((WY + ty + 80)); sleep 0.5
"$helpers/flowctl" up $((WX + tx)) $((WY + ty + 80)); sleep 0.6
wait_state 'any(x["task"] == "'"$t1"'" for x in s["board"]["columns"][0]["cards"])'
expect "dragged card back to Backlog" "$(get_state 's["board"]["columns"][0]["count"]')" "1"

echo "7. C adds a column; B edits board swimlanes and card fields"
"$helpers/flowctl" key 8
wait_state 's.get("modal") == "New column"'
render
wait_state '"board-column-color:teal" in s.get("view_boxes", {})'
click_box view_boxes board-column-color:teal
paste 'Blocked'
"$helpers/flowctl" key 36
wait_state 's.get("modal") is None and len(s["board"]["columns"]) == 5 and s["board"]["columns"][4]["name"] == "Blocked"'
expect "new column colour" "$(get_state 's["board"]["columns"][4]["color"]')" "teal"
"$helpers/flowctl" key 11
wait_state 's.get("modal") == "Edit board"'
wait_state 's.get("modal_fields", [{}, {}, {}])[2].get("text") == "project:Android"'
expect "readable filter" "$(get_state 's["modal_fields"][2]["text"]')" "project:Android"
render
wait_state '"board-color:teal" in s.get("view_boxes", {})'
click_box view_boxes board-color:teal
wait_state '"board-modal-swimlane:flag" in s.get("view_boxes", {})'
click_box view_boxes board-modal-swimlane:flag
wait_state '"board-field:estimate" in s.get("view_boxes", {})'
"$helpers/flowctl" scroll $((WX + 600)) $((WY + 500)) 12
sleep 0.3
render
wait_state '"board-field:estimate" in s.get("view_boxes", {})'
click_box view_boxes board-field:estimate
"$helpers/flowctl" key 36
wait_state 's.get("modal") is None and s["board"]["swimlane_by"] == "flag"'
expect "board colour" "$(get_state 's["board"]["color"]')" "teal"
expect "swimlane" "$(get_state 's["board"]["swimlane_by"]')" "flag"
expect "card fields include estimate" "$(get_state '"estimate" in s["board"]["card_fields"]')" "True"

echo "8. Shift+C edits the selected card's column; [ reorders it"
render
click_card "$new_id"
"$helpers/flowctl" key 8 shift
wait_state 's.get("modal") == "Edit column"'
"$helpers/flowctl" key 0 cmd
sleep 0.2
paste 'QA'
"$helpers/flowctl" key 36
wait_state 's.get("modal") is None and s["board"]["columns"][2]["name"] == "QA"'
"$helpers/flowctl" key 33
wait_state 's["board"]["columns"][1]["name"] == "QA"'
expect "reordered columns" "$(get_state '",".join(c["name"] for c in s["board"]["columns"])')" "Backlog,QA,Doing,Done,Blocked"

echo "9. Undo restores the column order"
"$helpers/flowctl" key 6 cmd
wait_state 's["board"]["columns"][2]["name"] == "QA"'
expect "undo order" "$(get_state '",".join(c["name"] for c in s["board"]["columns"])')" "Backlog,Doing,QA,Done,Blocked"

echo "10. Shift+Backspace removes a column, moving its cards to a chosen column"
render
backlog_id=$(get_state 's["board"]["columns"][0]["id"]')
"$helpers/flowctl" key 51 shift
wait_state 's.get("modal") == "Remove column"'
render
wait_state '"board-column-move-to:'"$backlog_id"'" in s.get("view_boxes", {})'
click_box view_boxes "board-column-move-to:$backlog_id"
"$helpers/flowctl" key 36
wait_state 's.get("modal") is None and ",".join(c["name"] for c in s["board"]["columns"]) == "Backlog,Doing,Done,Blocked"'
expect "moved card to Backlog" "$(get_state 'any(x["task"] == "'"$new_id"'" for x in s["board"]["columns"][0]["cards"])')" "True"

echo "11. Shift+Cmd+B creates a new board and opens it"
"$helpers/flowctl" key 11 cmdshift
wait_state 's.get("modal") == "New board"'
paste 'Roadmap'
"$helpers/flowctl" key 36
wait_state 's.get("modal") is None and s.get("board", {}).get("name") == "Roadmap"'
expect "new board columns" "$(get_state '",".join(c["name"] for c in s["board"]["columns"])')" "Backlog,Doing,Done"

wait_state 's.get("board_motion_active") is False'
expect "card motion settled" "$(get_state 's["board_motion_active"]')" "False"
"$helpers/flowctl" key 111
sleep 0.6
if [ ! -s "$shots/shot-00.png" ]; then
	echo "FAIL: the final board screenshot was not captured" >&2
	exit 1
fi
echo "PASS: board UI probe"
