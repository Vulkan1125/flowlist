#!/bin/sh
# Open-with probe: double-clicking (or `open`) an .eml in Finder imports it,
# using the packaged app's declared document type.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${BIN:-$root/target/release/flowlist}
app=$root/dist/Flowlist.app

if [ "$(uname -s)" != "Darwin" ]; then
	echo "SKIP: the open-with probe needs macOS"
	exit 0
fi
if [ ! -d "$app" ]; then
	echo "SKIP: package the app first (scripts/package.sh)"
	exit 0
fi
if [ ! -x "$bin" ]; then
	echo "missing $bin; run: cargo build --release" >&2
	exit 1
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/flowlist-openmail.XXXXXX")
lib=$tmp/lib
mkdir -p "$lib"
cleanup() {
	pkill -f "$app/Contents/MacOS/flowlist" 2>/dev/null || true
	rm -rf "$tmp"
}
trap cleanup EXIT

cat >"$tmp/message.eml" <<MAIL
From: Sam <sam@example.com>
To: me@example.com
Subject: Review the proposal
MIME-Version: 1.0
Content-Type: multipart/mixed; boundary="outer"

--outer
Content-Type: text/plain; charset=utf-8

Please review the proposal.
--outer
Content-Type: application/pdf; name="brief.pdf"
Content-Disposition: attachment; filename="brief.pdf"
Content-Transfer-Encoding: base64

JVBERi0xLjQK
--outer--
MAIL

open -n -a "$app" --env FLOWLIST_HOME="$lib" \
	--env FLOWLIST_TEST_STATE="$tmp/state.json" "$tmp/message.eml"

# The import now asks first; confirm the sheet.
sleep 2
"$bin" --data-dir "$lib" list --json 2>/dev/null |
	python3 -c 'import json,sys
d = json.load(sys.stdin)
assert sum(len(g["tasks"]) for g in d["groups"]) == 0, "the task was added before confirming"
'
swiftc -O "$root/scripts/gui/flowctl.swift" -o "$tmp/flowctl" >/dev/null 2>&1
swiftc -O "$root/scripts/gui/window.swift" -o "$tmp/window" >/dev/null 2>&1
# The sheet opens with the subject as an editable title; leave the PDF out.
for _ in $(seq 1 80); do
	ready=$(python3 - "$tmp/state.json" <<'PY'
import json, sys
try:
    fields = json.load(open(sys.argv[1])).get("modal_fields") or []
except (OSError, ValueError):
    fields = []
print("yes" if fields and fields[0].get("text") == "Review the proposal" else "")
PY
)
	[ -n "$ready" ] && break
	sleep 0.1
done
[ -n "$ready" ] || { echo "FAIL: the editable title never appeared" >&2; exit 1; }
for _ in $(seq 1 80); do
	point=$(python3 - "$tmp/state.json" <<'PY'
import json, sys
try:
    box = (json.load(open(sys.argv[1])).get("theme_boxes") or {}).get("email-attachment-0")
except (OSError, ValueError):
    box = None
print("" if box is None else f"{int(box[0] + box[2] / 2)} {int(box[1] + box[3] / 2)}")
PY
)
	[ -n "$point" ] && break
	sleep 0.1
done
if [ -z "$point" ]; then
	echo "FAIL: the attachment toggle never painted" >&2
	exit 1
fi
app_pid=""
for candidate in $(pgrep -f "$app/Contents/MacOS/flowlist"); do
	case "$(ps -p "$candidate" -o args=)" in
	*" serve "*) continue ;;
	*) app_pid=$candidate; break ;;
	esac
done
if [ -z "$app_pid" ]; then
	echo "FAIL: could not find the opened Flowlist window process" >&2
	exit 1
fi
bounds=$("$tmp/window" "$app_pid" move 40 20 | head -1)
read -r _ wx wy _ <<<"$bounds"
WX=${wx%.*}; WY=${wy%.*}
"$tmp/flowctl" mouse "$((WX + ${point% *}))" "$((WY + ${point#* }))"
sleep 0.4
"$tmp/flowctl" key 36

found=""
for _ in $(seq 1 60); do
	if "$bin" --data-dir "$lib" list --json 2>/dev/null |
		python3 -c 'import json,sys
d = json.load(sys.stdin)
print(any(t["title"] == "Review the proposal" for g in d["groups"] for t in g["tasks"]))' |
		grep -q True
	then
		found=yes
		break
	fi
	sleep 0.25
done
[ "$found" = "yes" ] || {
	echo "FAIL: the opened message never became a task" >&2
	exit 1
}

"$bin" --data-dir "$lib" list --json |
	python3 -c 'import json, sys
d = json.load(sys.stdin)
task = [t for g in d["groups"] for t in g["tasks"] if t["title"] == "Review the proposal"][0]
assert "Please review the proposal." in task["notes"], task["notes"]
assert task["attachments"] == [], task["attachments"]
print("  the excluded attachment stayed out; the title kept the subject")
'

echo "open-with probe: PASS"
