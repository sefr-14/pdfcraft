#!/usr/bin/env bash
# TAB.WINDOW.1 PRD §5 on Linux/X11 (Xvfb + openbox), with the real platform signal: a private
# D-Bus session running the AT-SPI bus launcher, whose org.a11y.Status IsEnabled property is the
# switch a desktop flips when an assistive technology is turned on (AccessKit watches it).
#  control:  the app's own AccessKit use (the control channel) is not taken for an assistive
#            technology: several windows stay available
#  gather:   accessibility turned on with two windows open: they become one, every document kept
#  refuse:   while on, no new window can be made
#  question: a Close Window question open when it turns on holds the gathering; answered
#            (Cancel), the windows become one, the unsaved document kept
#  release:  accessibility turned off: several windows are allowed again
#  start:    on before the app starts: no window can be made
# Usage: a11y.sh <wgpu|gl> <out dir>. Prints PASS/FAIL lines.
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
export DISPLAY=:91
Xvfb :91 -screen 0 1920x1080x24 >/dev/null 2>&1 & XV=$!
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

# --- control, gather, refuse, release
start main
ui window.new window=1 tab=2 >/dev/null 2>&1
n=$(wait_for "len(d['windows'])" 2)
[ "$n" = 2 ] && [ "$(st "d['assistive_technology']")" = False ] && [ "$(st "d['available']")" = True ] \
  && echo "PASS control: with the control channel's own AccessKit on, no assistive technology is seen; 2 windows" \
  || echo "FAIL control: windows=$n $(cat "$OUT/w.json" | head -c 300)"
before=$(docs)
a11y true
got=$(wait_for "(d['assistive_technology'], len(d['windows']))" "(True, 1)")
sleep 1
[ "$got" = "(True, 1)" ] && [ "$(nwin)" = 1 ] && [ "$(docs)" = "$before" ] && [ "$(st "d['keep_one_window']")" = False ] && [ "$(st "d['one_window_enforced_by']")" = assistive_technology ] \
  && echo "PASS gather: accessibility on: one native window, documents $(docs) kept, preference still off, enforced by assistive_technology" \
  || echo "FAIL gather: $got native=$(nwin) docs $before -> $(docs) $(head -c 400 "$OUT/w.json")"
r=$(ui window.new window=1 tab=1 2>&1); sleep 1
[ "$(st "len(d['windows'])")" = 1 ] && [ "$(nwin)" = 1 ] && echo "$r" | grep -qi "assistive" \
  && echo "PASS refuse: ui.window.new refused with the reason" || echo "FAIL refuse: windows=$(st "len(d['windows'])") reply: $(echo "$r" | head -c 300)"
a11y false
got=$(wait_for "(d['assistive_technology'], d['available'])" "(False, True)")
ui window.new window=1 tab=1 >/dev/null 2>&1
n=$(wait_for "len(d['windows'])" 2)
[ "$got" = "(False, True)" ] && [ "$n" = 2 ] && [ "$(nwin)" = 2 ] \
  && echo "PASS release: accessibility off: several windows allowed again (a new window made)" \
  || echo "FAIL release: $got windows=$n native=$(nwin)"
stop

# --- question: Close Window asking about c's unsaved change when accessibility turns on.
start question
ui command id=page.rotate >/dev/null 2>&1; sleep 0.5             # c (active) unsaved
ui window.new window=1 tab=2 >/dev/null 2>&1; wait_for "len(d['windows'])" 2 >/dev/null
W2=$(xwin "c.pdf"); wmctrl -i -c "$W2"; sleep 1.5
asked=$(ss "d['close_prompt']")
a11y true
wait_for "d['assistive_technology']" True >/dev/null; sleep 1.5
held=$(st "(len(d['windows']), d['available'])"); still=$(ss "d['close_prompt']")
xdotool windowactivate --sync "$W2" >/dev/null 2>&1; sleep 0.3; xdotool key Escape; sleep 1
got=$(wait_for "len(d['windows'])" 1)
dirty=$(st "[t['dirty'] for w in d['windows'] for t in w['tabs'] if t['name']=='c.pdf']")
[ "$asked" = True ] && [ "$held" = "(2, False)" ] && [ "$still" = True ] && [ "$got" = 1 ] && [ "$dirty" = "[True]" ] \
  && echo "PASS question: held while asked (2 windows, none can be made), then gathered after Cancel; c still unsaved" \
  || echo "FAIL question: asked=$asked held=$held still=$still after=$got dirty=$dirty"
stop
a11y false

# --- start: accessibility already on when the app starts.
a11y true
start onstart
sleep 2
r=$(ui window.new window=1 tab=2 2>&1); sleep 1
[ "$(st "d['assistive_technology']")" = True ] && [ "$(st "len(d['windows'])")" = 1 ] && [ "$(nwin)" = 1 ] \
  && echo "PASS start: on before the app started: one window, none can be made" || echo "FAIL start: $(head -c 300 "$OUT/w.json") reply $r"
stop
a11y false
kill $AT $WM $XV 2>/dev/null; wait 2>/dev/null
grep -hE "panicked|assistive technology" "$OUT"/app-*.log | cut -c1-160 | head -8
