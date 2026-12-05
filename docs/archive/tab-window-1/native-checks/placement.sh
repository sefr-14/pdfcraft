#!/usr/bin/env bash
# TAB.WINDOW.1: windows are placed whole inside the screen, title bar and borders included, on
# Linux/X11 (Xvfb 1920x1080 + openbox, which draws real frames). A window's frame is its client
# rect grown by _NET_FRAME_EXTENTS; any part outside the screen fails.
#  new_tall:      a new window beside a first window as tall as the screen
#  new_maximized: a new window from a maximized first window
#  detach_low:    a tab let go on the desktop near the screen's bottom
#  restore_off:   a window saved off every screen comes back (beside the first) whole
#  restore_max:   a window saved maximized comes back maximized
#  restore_first: the first window saved hanging past the bottom comes back whole
# Usage: placement.sh <wgpu|gl> <out dir>. Prints PASS/FAIL/INFO lines.
set -u
R=$1; OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd)
BIN=${PDFCRAFT_BIN:-$(cd "$HERE/../.." && pwd)/target/debug}
APP=$BIN/pdfcraft; CLI=$BIN/pdfcraft-cli
mkdir -p "$OUT"; find "$OUT" -mindepth 1 -maxdepth 1 -exec rm -rf {} +
# Settings (the restart reads them) in the out folder, never the user's own.
export HOME="$(cd "$OUT" && pwd)/home" XDG_CONFIG_HOME="$(cd "$OUT" && pwd)/home/.config" XDG_DATA_HOME="$(cd "$OUT" && pwd)/home/.local/share"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME"
export DISPLAY=:93
Xvfb :93 -screen 0 1920x1080x24 >/dev/null 2>&1 & XV=$!
sleep 1; openbox >/dev/null 2>&1 & WM=$!; sleep 1
export PDFCRAFT_RENDERER=$R PDFCRAFT_SYSTEM_FONTS=0 RUST_LOG=info
for n in a b c d; do python3 -I "$HERE/mkpdf.py" "$OUT/$n.pdf" "Document $n"; done
ui() { "$CLI" ui --control "$OUT/ctl.json" "$@"; }
st() { ui windows >"$OUT/w.json" 2>/dev/null && python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))" "$OUT/w.json" "$1"; }
wait_for() { local v="" i; for i in $(seq 1 $(( ${3:-10} * 5 ))); do v=$(st "$1"); [ "$v" = "$2" ] && break; sleep 0.2; done; echo "$v"; }
xwin() { for w in $(xdotool search --onlyvisible --name "PDF Overlay" 2>/dev/null); do xdotool getwindowname "$w" | grep -q "$1" && { echo "$w"; return; }; done; }
others() { for w in $(xdotool search --onlyvisible --name "PDF Overlay" 2>/dev/null); do [ "$w" != "$1" ] && [ "$w" != "${2:-}" ] && { echo "$w"; return; }; done; }
# x y w h of window $1's frame (client grown by the frame extents).
frame() {
  local g ext; g=$(xwininfo -id "$1" 2>/dev/null)
  local x y w h; x=$(echo "$g" | awk '/Absolute upper-left X/{print $4}'); y=$(echo "$g" | awk '/Absolute upper-left Y/{print $4}')
  w=$(echo "$g" | awk '/Width:/{print $2}'); h=$(echo "$g" | awk '/Height:/{print $2}')
  ext=$(xprop -id "$1" _NET_FRAME_EXTENTS 2>/dev/null | sed 's/.*= //; s/,//g')
  set -- $ext; local l=${1:-0} r=${2:-0} t=${3:-0} b=${4:-0}
  echo "$((x - l)) $((y - t)) $((w + l + r)) $((h + t + b))"
}
inside() { set -- $(frame "$1"); [ $# -eq 4 ] && [ "$1" -ge 0 ] && [ "$2" -ge 0 ] && [ $(($1 + $3)) -le 1920 ] && [ $(($2 + $4)) -le 1080 ]; }
where() { set -- $(frame "$1"); echo "frame $1,$2 $3x$4 (past the screen by left $((0 > $1 ? -$1 : 0)), top $((0 > $2 ? -$2 : 0)), right $(( $1 + $3 > 1920 ? $1 + $3 - 1920 : 0 )), bottom $(( $2 + $4 > 1080 ? $2 + $4 - 1080 : 0 )))"; }
check() { if eval "$2"; then echo "PASS $1: $3"; else echo "FAIL $1: $3"; fi; }
start() {
  rm -f "$OUT/ctl.json"
  "$APP" --control "$OUT/ctl.json" "${@:2}" >"$OUT/app-$1.log" 2>&1 & APPID=$!
  local i; for i in $(seq 1 120); do [ -s "$OUT/ctl.json" ] && st 1 >/dev/null 2>&1 && break; sleep 0.5; done
  ui set key=keep_one_window value=false >/dev/null 2>&1
}
stop() { kill $APPID 2>/dev/null; wait $APPID 2>/dev/null; }
quit() { ui quit >/dev/null 2>&1; local i; for i in $(seq 1 60); do kill -0 $APPID 2>/dev/null || break; sleep 0.25; done; stop; }

# --- new windows
start g "$OUT/a.pdf" "$OUT/b.pdf" "$OUT/c.pdf"
W1=$(xwin "c.pdf")
wmctrl -i -r "$W1" -e 0,40,40,1440,1000; sleep 1.5
echo "INFO first: $(where "$W1")"
ui window.new window=1 tab=2 >/dev/null 2>&1; n=$(wait_for "len(d['windows'])" 2); sleep 1.5
NEW=$(others "$W1")
check new_tall "[ '$n' = 2 ] && [ -n '$NEW' ] && inside '$NEW'" "beside a first window as tall as the screen: windows=$n; $( [ -n "$NEW" ] && where "$NEW")"
ui window.merge >/dev/null 2>&1; wait_for "len(d['windows'])" 1 >/dev/null; sleep 1
wmctrl -i -r "$W1" -b add,maximized_vert,maximized_horz; sleep 1.5
ui window.new window=1 tab=2 >/dev/null 2>&1; n=$(wait_for "len(d['windows'])" 2); sleep 1.5
NEW=$(others "$W1")
check new_maximized "[ '$n' = 2 ] && [ -n '$NEW' ] && inside '$NEW'" "from a maximized first window: windows=$n; $( [ -n "$NEW" ] && where "$NEW")"
stop

# --- a tab let go near the bottom of the screen
start d "$OUT/a.pdf" "$OUT/b.pdf" "$OUT/c.pdf"
W1=$(xwin "c.pdf"); wmctrl -i -r "$W1" -e 0,0,0,900,700; sleep 1
ui window.new window=1 tab=2 >/dev/null 2>&1; wait_for "len(d['windows'])" 2 >/dev/null; sleep 1
W2=$(others "$W1"); wmctrl -i -r "$W2" -e 0,960,0,900,700; sleep 1
ui window.move window=1 tab=0 to=2 >/dev/null 2>&1; sleep 1   # window 2: c, a
set -- $(xdotool getwindowgeometry "$W2" | awk '/Position/{split($2,p,","); print p[1], p[2]}')
X0=$(( $1 + 187 )); Y0=$(( $2 + 18 ))
xdotool windowactivate --sync "$W2" >/dev/null 2>&1; sleep 0.3
xdotool mousemove $X0 $Y0; sleep 0.3; xdotool mousedown 1; sleep 0.2
for k in $(seq 1 24); do xdotool mousemove $(( X0 + (600 - X0) * k / 24 )) $(( Y0 + (1040 - Y0) * k / 24 )); sleep 0.04; done
sleep 0.5; xdotool mouseup 1; n=$(wait_for "len(d['windows'])" 3); sleep 1.5
NEW=$(others "$W1" "$W2")
check detach_low "[ '$n' = 3 ] && [ -n '$NEW' ] && inside '$NEW'" "let go at 600,1040: windows=$n; $( [ -n "$NEW" ] && where "$NEW"); drag notes: $(st "d['drag_events']")"
stop

# --- restarts
start r1 "$OUT/a.pdf" "$OUT/b.pdf" "$OUT/c.pdf" "$OUT/d.pdf"
ui set key=reopen_last_session value=true >/dev/null 2>&1
W1=$(xwin "d.pdf"); wmctrl -i -r "$W1" -e 0,40,40,1440,1000; sleep 1
ui window.new window=1 tab=3 >/dev/null 2>&1; wait_for "len(d['windows'])" 2 >/dev/null; sleep 1
W2=$(others "$W1"); xdotool windowmove "$W2" 6000 3000; sleep 1.5
echo "INFO moved off: $(where "$W2")"
quit
start r2
n=$(wait_for "len(d['windows'])" 2 20); sleep 2
W1=$(xwin "c.pdf"); [ -z "$W1" ] && W1=$(xwin "a.pdf")
W2=$(others "$W1")
check restore_off "[ '$n' = 2 ] && [ -n '$W2' ] && inside '$W2'" "saved off every screen, the first window as tall as the screen: windows=$n; $( [ -n "$W2" ] && where "$W2")"
wmctrl -i -r "$W2" -b add,maximized_vert,maximized_horz; sleep 1.5
quit
start r3
n=$(wait_for "len(d['windows'])" 2 20); sleep 2.5
W1=$(xwin "c.pdf"); [ -z "$W1" ] && W1=$(xwin "a.pdf")
W2=$(others "$W1")
max=$( [ -n "$W2" ] && xprop -id "$W2" _NET_WM_STATE | grep -c MAXIMIZED_VERT)
check restore_max "[ '$n' = 2 ] && [ -n '$W2' ] && [ '$max' = 1 ] && inside '$W2'" "saved maximized: windows=$n maximized=$max; $( [ -n "$W2" ] && where "$W2")"
quit
# --- the first window, saved hanging past the bottom of the screen
start f1 "$OUT/a.pdf"
ui set key=reopen_last_session value=true >/dev/null 2>&1
W1=$(xwin "a.pdf"); xdotool windowsize "$W1" 1440 900; xdotool windowmove "$W1" 200 400; sleep 1.5
echo "INFO first window before quitting: $(where "$W1")"
quit
start f2
sleep 3
W1=$(xwin "a.pdf")
check restore_first "[ -n '$W1' ] && inside '$W1'" "the first window after a restart: $( [ -n "$W1" ] && where "$W1")"
quit
kill $WM $XV 2>/dev/null; wait 2>/dev/null
grep -h "panicked" "$OUT"/app-*.log | head -3
