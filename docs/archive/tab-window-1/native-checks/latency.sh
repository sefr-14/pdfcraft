#!/usr/bin/env bash
# TAB.WINDOW.1 W0-10, "no input lag in the active one", on Linux/X11 (Xvfb + openbox): input
# latency of the active window with one window, then with three (each a 30-page document), the
# active one being the first window and then a second window. latency.py times a key press
# (XTest) to the window's next change on screen (X Damage): no screenshots, no polling.
# Usage: latency.sh <wgpu|gl> <out dir> [samples]. Needs python-xlib (PYTHON names a python
# that has it; default python3).
set -u
R=$1; OUT=$2; N=${3:-40}; HERE=$(cd "$(dirname "$0")" && pwd)
BIN=${PDFCRAFT_BIN:-$(cd "$(dirname "$0")/../.." && pwd)/target/debug}
APP=$BIN/pdfcraft; CLI=$BIN/pdfcraft-cli; PY=${PYTHON:-python3}
mkdir -p "$OUT"; rm -rf "$OUT"/*
export DISPLAY=:90
Xvfb :90 -screen 0 1920x1080x24 >/dev/null 2>&1 & XV=$!
sleep 1; openbox >/dev/null 2>&1 & WM=$!; sleep 1
export HOME="$OUT/home" XDG_CONFIG_HOME="$OUT/home/.config" XDG_DATA_HOME="$OUT/home/.local/share"; mkdir -p "$XDG_CONFIG_HOME"
export PDFCRAFT_RENDERER=$R PDFCRAFT_SYSTEM_FONTS=0
for n in x y z; do python3 -I "$HERE/mkpdf30.py" "$OUT/$n.pdf" "Document $n" 30; done
ui() { "$CLI" ui --control "$OUT/ctl.json" "$@"; }
st() { ui state >"$OUT/s.json" 2>/dev/null && python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))" "$OUT/s.json" "$1"; }
xwin() { for w in $(xdotool search --onlyvisible --name "PDF Overlay" 2>/dev/null); do xdotool getwindowname "$w" | grep -q "$1" && { echo "$w"; return; }; done; }
measure() { # measure NAME WINDOW: focus it, park the pointer, time key presses
  xdotool windowactivate --sync "$2" >/dev/null 2>&1; xdotool mousemove 1900 1060; sleep 1
  "$PY" -I "$HERE/latency.py" "$2" "$N" >"$OUT/$1.txt" 2>&1
  echo "$1 ($R): $(grep RESULT "$OUT/$1.txt" || tail -1 "$OUT/$1.txt")"
}
"$APP" --control "$OUT/ctl.json" "$OUT/x.pdf" "$OUT/y.pdf" "$OUT/z.pdf" >"$OUT/app.log" 2>&1 & APPID=$!
for i in $(seq 1 120); do [ -s "$OUT/ctl.json" ] && st 1 >/dev/null 2>&1 && break; sleep 0.5; done
ui set key=keep_one_window value=false >/dev/null 2>&1
ui command id=view.next_tab >/dev/null 2>&1; sleep 2
W1=$(xwin "x.pdf"); xdotool windowsize "$W1" 680 1000 windowmove "$W1" 0 0; sleep 2
measure one_window "$W1"
ui window.new window=1 tab=2 >/dev/null 2>&1; sleep 2
ui window.new window=1 tab=1 >/dev/null 2>&1; sleep 2
W2=$(xwin "y.pdf"); W3=$(xwin "z.pdf")
xdotool windowsize "$W2" 560 600 windowmove "$W2" 700 0; xdotool windowsize "$W3" 560 600 windowmove "$W3" 1300 0; sleep 2
echo "windows: $(st "[[t['name'] for t in w['tabs']] for w in d['windows']]")"
measure three_windows_first "$W1"
measure three_windows_second "$W2"
kill $APPID 2>/dev/null; wait $APPID 2>/dev/null; kill $WM $XV 2>/dev/null; wait 2>/dev/null
grep -hE "panicked|ERROR" "$OUT"/app.log | head -3
