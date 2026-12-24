#!/bin/sh
# Native macOS menu bar probe: checks the application, File, Edit, View,
# Perspectives, Organize, Window and Help menus, their key equivalents, and
# that menu clicks run the same actions as the keyboard.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-menu.XXXXXX")
lib=$tmp/lib
helpers=$tmp/bin
mkdir -p "$lib" "$helpers"
pid=""
cleanup() {
	[ -n "$pid" ] && kill "$pid" 2>/dev/null || true
	wait "$pid" 2>/dev/null || true
	rm -rf "$tmp"
}
trap cleanup EXIT
swiftc -O "$root/scripts/gui/flowctl.swift" -o "$helpers/flowctl"
swiftc -O "$root/scripts/gui/window.swift" -o "$helpers/window"
swiftc -O "$root/scripts/gui/menubar.swift" -o "$helpers/menubar"

state=$tmp/state.json
task=$("$bin" --data-dir "$lib" --json add 'Menu probe task' |
	python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
python3 - "$lib/session.json" <<'PY'
import json, sys
json.dump({
    "view": "inbox",
    "inspector": True,
    "window": [1254.0, 1000.0],
    "vim_mode": True,
}, open(sys.argv[1], "w"))
PY

FLOWLIST_TEST_STATE="$state" "$bin" --data-dir "$lib" gui >"$tmp/out.log" 2>"$tmp/err.log" &
pid=$!
for _ in $(seq 1 100); do [ -s "$state" ] && break; sleep 0.2; done
sleep 1
osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $pid) to true" 2>/dev/null || true
sleep 0.5
"$helpers/menubar" "$pid" >"$tmp/menus.tsv"

expect() {
	if [ "$2" != "$3" ]; then
		echo "FAIL: $1: got '$2', wanted '$3'" >&2
		exit 1
	fi
	echo "  $1: $2"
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
print(f"FAIL: state never matched {expr}", file=sys.stderr)
raise SystemExit(1)
PY
}
menu_has() {
	python3 - "$tmp/menus.tsv" "$1" "$2" "$3" <<'PY'
import sys
path, menu, item, shortcut = sys.argv[1:5]
for line in open(path):
    parts = line.rstrip("\n").split("\t")
    if len(parts) >= 3 and parts[0].strip() == menu and parts[1] == item:
        if shortcut and parts[2] != shortcut:
            raise SystemExit(f"{menu} > {item}: shortcut {parts[2]!r}, wanted {shortcut!r}")
        raise SystemExit(0)
raise SystemExit(f"missing menu item {menu} > {item}")
PY
}
click_menu() {
	osascript <<EOF
tell application "System Events"
  set p to first process whose unix id is $pid
  set frontmost of p to true
  delay 0.15
  click menu item "$2" of menu "$1" of menu bar item "$1" of menu bar 1 of p
end tell
EOF
	sleep 0.5
}
click_submenu() {
	osascript <<EOF
tell application "System Events"
  set p to first process whose unix id is $pid
  set frontmost of p to true
  delay 0.15
  click menu item "$3" of menu "$2" of menu item "$2" of menu "$1" of menu bar item "$1" of menu bar 1 of p
end tell
EOF
	sleep 0.5
}
press_escape() {
	osascript -e 'tell application "System Events" to key code 53'
	sleep 0.4
}

echo "1. The menu bar has the standard menus and key equivalents"
for menu in File Edit View Perspectives Organize Window Help; do
	if ! awk -F'\t' -v menu="$menu" '$1 == menu { found = 1 } END { exit found ? 0 : 1 }' "$tmp/menus.tsv"; then
		echo "FAIL: missing menu $menu" >&2
		exit 1
	fi
	echo "  menu: $menu"
done
menu_has File "New Task" "cmd-N"
menu_has File "New Board" "shift-cmd-B"
menu_has File "Quick Open…" "cmd-O"
menu_has Edit "Undo" "cmd-Z"
menu_has Edit "Redo" "shift-cmd-Z"
menu_has Edit "Copy" "cmd-C"
menu_has Edit "Paste" "cmd-V"
menu_has Edit "Select All" "cmd-A"
menu_has Edit "Set/Clear Flag" "cmd-D"
menu_has View "Show/Hide Sidebar" "alt-cmd-S"
menu_has View "Show/Hide Inspector" "alt-cmd-I"
menu_has Perspectives "Inbox" "cmd-1"
menu_has Perspectives "Projects" "cmd-2"
menu_has Window "Minimize" "cmd-M"
menu_has Window "Quick Capture" "alt-ctrl- "
menu_has Help "Keyboard & Mouse Help" "cmd-?"
echo "  shortcuts: verified"

echo "2. File > New Board opens the board sheet; Esc closes it"
click_menu File "New Board"
wait_state 's.get("modal") == "New board"'
expect "new board modal" "$(value modal)" "New board"
press_escape
wait_state 's.get("modal") is None'

echo "3. View > Show/Hide Sidebar toggles the rail"
click_menu View "Show/Hide Sidebar"
wait_state 's.get("show_sidebar") is False'
expect "sidebar hidden" "$(value show_sidebar)" "False"
click_menu View "Show/Hide Sidebar"
wait_state 's.get("show_sidebar") is True'
expect "sidebar shown" "$(value show_sidebar)" "True"

echo "4. Edit > Set/Clear Flag flags the selected task"
"$helpers/flowctl" key 125
sleep 0.4
click_menu Edit "Set/Clear Flag"
for _ in $(seq 1 40); do
	flagged=$("$bin" --data-dir "$lib" --json show "$task" |
		python3 -c 'import json,sys; print(json.load(sys.stdin)["flagged"])')
	[ "$flagged" = "True" ] && break
	sleep 0.1
done
expect "task flagged" "$flagged" "True"

echo "5. Edit > Copy as TaskPaper fills the clipboard"
click_menu Edit "Copy as TaskPaper"
sleep 0.3
clipboard=$(pbpaste)
case "$clipboard" in
*"Menu probe task"*) echo "  clipboard: contains the task" ;;
*)
	echo "FAIL: clipboard did not contain the TaskPaper export" >&2
	exit 1
	;;
esac

echo "6. View > Appearance > Toggle Light/Dark Appearance switches the theme"
before=$(value appearance)
click_submenu View Appearance "Toggle Light/Dark Appearance"
wait_state 's.get("appearance") != "'"$before"'"'
after=$(value appearance)
if [ "$after" = "$before" ]; then
	echo "FAIL: appearance did not change" >&2
	exit 1
fi
echo "  appearance: $before -> $after"
click_submenu View Appearance "Toggle Light/Dark Appearance"
wait_state 's.get("appearance") == "'"$before"'"'

echo "7. Help > Keyboard & Mouse Help opens the help sheet"
click_menu Help "Keyboard & Mouse Help"
wait_state 's.get("modal") == "Keyboard & mouse"'
expect "help modal" "$(value modal)" "Keyboard & mouse"
press_escape
wait_state 's.get("modal") is None'

echo "8. Keyboard shortcuts still dispatch through the menu actions"
"$helpers/flowctl" key 11 cmdshift
wait_state 's.get("modal") == "New board"'
expect "cmd-shift-b" "$(value modal)" "New board"
press_escape
wait_state 's.get("modal") is None'

echo "9. File > New Task focuses the capture bar in Inbox"
click_menu File "New Task"
wait_state 's.get("focus") == "Capture"'
expect "capture focus" "$(value focus)" "Capture"
press_escape
wait_state 's.get("focus") == "Content"'

echo "10. Edit > Select All / Deselect All and Cmd-A work"
click_menu Edit "Deselect All"
wait_state 's.get("selected_ids") == []'
click_menu Edit "Select All"
wait_state 's.get("selected_ids") == ["'"$task"'"]'
expect "select all" "$(value selected_ids)" "['$task']"
click_menu Edit "Deselect All"
wait_state 's.get("selected_ids") == []'
"$helpers/flowctl" key 0 cmd
wait_state 's.get("selected_ids") == ["'"$task"'"]'
expect "cmd-a" "$(value selected_ids)" "['$task']"

echo "11. View > Show/Hide Inspector toggles the inspector"
click_menu View "Show/Hide Inspector"
wait_state 's.get("inspector") is False'
expect "inspector hidden" "$(value inspector)" "False"
click_menu View "Show/Hide Inspector"
wait_state 's.get("inspector") is True'
expect "inspector shown" "$(value inspector)" "True"

echo "12. Perspectives > Projects opens the Projects view"
click_menu Perspectives "Projects"
wait_state 's.get("view") == "projects"'
expect "projects view" "$(value view)" "projects"
click_menu Perspectives "Inbox"
wait_state 's.get("view") == "inbox"'
expect "inbox view" "$(value view)" "inbox"

echo "PASS: macOS menu bar probe"
