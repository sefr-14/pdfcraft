#!/usr/bin/env bash
# TAB.WINDOW.1: every native window exposes its own accessibility tree (eframe's secondary-window
# AccessKit adapters), read back over AT-SPI with pyatspi, on Linux/X11 (Xvfb + openbox) with a
# private
# D-Bus session running the AT-SPI bus launcher, whose org.a11y.Status IsEnabled property is the
# switch a desktop flips when an assistive technology is turned on (AccessKit watches it).
#  closed:    with accessibility off nothing is on the bus, though the control channel has turned
#             AccessKit on (no assistive technology is seen)
#  per_window: a second window opened while accessibility was off, held open by a question (Close
#             Window asking about its unsaved document) when accessibility turns on: AT-SPI shows
#             two windows, each with its own content (the second window's document and question)
#  gathered:  the question answered (Cancel): one window holds every document; the second window
#             has left the accessibility tree
#  off:       accessibility turned off: no window on the bus, no assistive technology seen
# Usage: a11y_tree.sh <wgpu|gl> <out dir>. Prints PASS/FAIL lines. Needs python3.12 with pyatspi
# (PYATSPI_PYTHON names another).
set -u
if [ -z "${A11Y_IN_SESSION:-}" ]; then
  # The session's own services (dconf, which keeps the accessibility switch) inherit this HOME:
  # nothing is written to the user's own settings.
  mkdir -p "$2/home/.config"
  export HOME="$(cd "$2" && pwd)/home" XDG_CONFIG_HOME="$(cd "$2" && pwd)/home/.config" XDG_DATA_HOME="$(cd "$2" && pwd)/home/.local/share"
  A11Y_IN_SESSION=1 exec dbus-run-session -- bash "$0" "$@"
fi
R=$1; OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd)
BIN=${PDFCRAFT_BIN:-$(cd "$(dirname "$0")/../.." && pwd)/target/debug}
APP=$BIN/pdfcraft; CLI=$BIN/pdfcraft-cli
mkdir -p "$OUT"; find "$OUT" -mindepth 1 -maxdepth 1 ! -name home -exec rm -rf {} +
export DISPLAY=:92
Xvfb :92 -screen 0 1920x1080x24 >/dev/null 2>&1 & XV=$!
sleep 1; openbox >/dev/null 2>&1 & WM=$!; sleep 1
/usr/libexec/at-spi-bus-launcher --launch-immediately >"$OUT/atspi.log" 2>&1 & AT=$!
sleep 1
a11y() { # turn the session's accessibility on or off
  dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus org.freedesktop.DBus.Properties.Set \
    string:org.a11y.Status string:IsEnabled variant:boolean:"$1" >/dev/null
}
a11y false
export PDFCRAFT_RENDERER=$R PDFCRAFT_SYSTEM_FONTS=0 RUST_LOG=info
for n in a b c; do python3 -I "$HERE/mkpdf.py" "$OUT/$n.pdf" "Document $n"; done
ui() { "$CLI" ui --control "$OUT/ctl.json" "$@"; }
st() { ui windows >"$OUT/w.json" 2>/dev/null && python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))" "$OUT/w.json" "$1"; }
ss() { ui state >"$OUT/s.json" 2>/dev/null && python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))" "$OUT/s.json" "$1"; }
wait_for() { local v="" i; for i in $(seq 1 $(( ${3:-10} * 5 ))); do v=$(st "$1"); [ "$v" = "$2" ] && break; sleep 0.2; done; echo "$v"; }
nwin() { xdotool search --onlyvisible --name "PDF Overlay" 2>/dev/null | wc -l; }
xwin() { for w in $(xdotool search --onlyvisible --name "PDF Overlay" 2>/dev/null); do xdotool getwindowname "$w" | grep -q "$1" && { echo "$w"; return; }; done; }
start() {
  rm -f "$OUT/ctl.json"
  "$APP" --control "$OUT/ctl.json" "$OUT/a.pdf" "$OUT/b.pdf" "$OUT/c.pdf" >"$OUT/app-$1.log" 2>&1 & APPID=$!
  local i; for i in $(seq 1 120); do [ -s "$OUT/ctl.json" ] && st 1 >/dev/null 2>&1 && break; sleep 0.5; done
  ui set key=keep_one_window value=false >/dev/null 2>&1
}
stop() { kill $APPID 2>/dev/null; wait $APPID 2>/dev/null; }
docs() { st "sorted(t['doc'] for w in d['windows'] for t in w['tabs'])"; }

PYA=${PYATSPI_PYTHON:-/usr/bin/python3.12}
tree() { "$PYA" "$HERE/atspi_windows.py" "${APPNAME:-pdf}" 2>/dev/null; }
# tree_has N WORD...: the app has N windows on the bus; then for each WORD, which windows name it
count() { tree | python3 -I -c "import json,sys; print(len(json.load(sys.stdin)))"; }
where() { tree | python3 -I -c "
import json,sys
t=json.load(sys.stdin)
print([[i for i,w in enumerate(t) if any(sys.argv[k] in n for n in w['names'])] for k in range(1,len(sys.argv))])" "$@"; }
wait_tree() { local v="" i; for i in $(seq 1 50); do v=$(count); [ "$v" = "$1" ] && break; sleep 0.3; done; echo "$v"; }

start main
ui command id=page.rotate >/dev/null 2>&1; sleep 0.5             # c (active) unsaved
ui window.new window=1 tab=2 >/dev/null 2>&1; wait_for "len(d['windows'])" 2 >/dev/null
sleep 1
n=$(count)
[ "$n" = 0 ] && [ "$(st "d['assistive_technology']")" = False ] \
  && echo "PASS closed: accessibility off: nothing on the bus and no assistive technology seen, with the control channel's AccessKit on" \
  || echo "FAIL closed: windows on the bus $n, assistive $(st "d['assistive_technology']")"
W2=$(xwin "c.pdf"); wmctrl -i -c "$W2"; sleep 1.5
asked=$(ss "d['close_prompt']")
a11y true
wait_for "d['assistive_technology']" True >/dev/null
n=$(wait_tree 2)
tree >"$OUT/tree-two.json"
w=$(where a.pdf c.pdf "Don't save")
held=$(st "len(d['windows'])")
python3 -I -c "
import json,sys; t=json.load(open(sys.argv[1]))
for i,x in enumerate(t): print('  window', i, repr(x['window']), len(x['names']), 'names; first:', x['names'][:8])" "$OUT/tree-two.json"
# Each window's own content: a.pdf only in one window, c.pdf and the question only in the other.
[ "$asked" = True ] && [ "$held" = 2 ] && [ "$n" = 2 ] && python3 -I -c "
import sys; a,c,q=eval(sys.argv[1]); sys.exit(0 if len(c)==1 and q==c and a and c[0] not in a else 1)" "$w" \
  && echo "PASS per_window: two windows on the bus, each with its own tree; windows naming (a.pdf, c.pdf, Don't save): $w" \
  || echo "FAIL per_window: asked=$asked held=$held bus windows=$n where(a.pdf, c.pdf, Don't save)=$w"
xdotool windowactivate --sync "$W2" >/dev/null 2>&1; sleep 0.3; xdotool key Escape; sleep 1
got=$(wait_for "len(d['windows'])" 1)
n=$(wait_tree 1)
w=$(where a.pdf b.pdf c.pdf)
dirty=$(st "[t['dirty'] for w in d['windows'] for t in w['tabs'] if t['name']=='c.pdf']")
[ "$got" = 1 ] && [ "$n" = 1 ] && [ "$w" = "[[0], [0], [0]]" ] && [ "$dirty" = "[True]" ] \
  && echo "PASS gathered: one window on the bus holding a, b and c ($w); the second window left the tree; c still unsaved" \
  || echo "FAIL gathered: windows=$got bus=$n where=$w dirty=$dirty"
a11y false
got=$(wait_for "d['assistive_technology']" False)
n=$(wait_tree 0)
[ "$got" = False ] && [ "$n" = 0 ] && echo "PASS off: accessibility off: nothing on the bus, no assistive technology seen" || echo "FAIL off: assistive=$got bus=$n"
stop
a11y false
kill $AT $WM $XV 2>/dev/null; wait 2>/dev/null
grep -hE "panicked" "$OUT"/app-*.log | head -3
