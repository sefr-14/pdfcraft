#!/usr/bin/env bash
# W2 acceptance criterion 9 (Linux/X11, software rendering): the first window's frame CPU time
# (eframe's cpu_usage, every window's passes included) while its 30-page document scrolls, with
# one window (three documents as tabs) and with three windows (one document each).
# Usage: frame_cost.sh <wgpu|gl> <out dir>. Prints the medians.
set -u
R=$1; OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd)
BIN=${PDFCRAFT_BIN:-$(cd "$(dirname "$0")/../.." && pwd)/target/debug}
APP=$BIN/pdfcraft; CLI=$BIN/pdfcraft-cli
mkdir -p "$OUT"; rm -rf "$OUT"/*
export DISPLAY=:87
Xvfb :87 -screen 0 1920x1080x24 >/dev/null 2>&1 & XV=$!
sleep 1; openbox >/dev/null 2>&1 & WM=$!; sleep 1
export HOME="$OUT/home" XDG_CONFIG_HOME="$OUT/home/.config" XDG_DATA_HOME="$OUT/home/.local/share"; mkdir -p "$XDG_CONFIG_HOME"
export PDFCRAFT_RENDERER=$R PDFCRAFT_SYSTEM_FONTS=0
for n in x y z; do python3 -I "$HERE/mkpdf30.py" "$OUT/$n.pdf" "Document $n" 30; done
ui() { "$CLI" ui --control "$OUT/ctl.json" "$@"; }
st() { ui state >"$OUT/s.json" 2>/dev/null && python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))" "$OUT/s.json" "$1"; }
measure() { # scroll window W for a while, sampling the frame time; prints the median
  local w=$1 i; : >"$OUT/samples"
  xdotool windowactivate --sync "$w" >/dev/null 2>&1; eval "$(xdotool getwindowgeometry --shell "$w")"
  xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)); sleep 0.5
  for i in $(seq 1 40); do xdotool click 5; sleep 0.05; st "d['frame_cpu_ms']" >>"$OUT/samples"; done
  for i in $(seq 1 40); do xdotool click 4; sleep 0.05; st "d['frame_cpu_ms']" >>"$OUT/samples"; done
  python3 -I -c "
import sys, statistics; v=[float(x) for x in open(sys.argv[1]) if x.strip() not in ('', 'None')]
print(f'median {statistics.median(v):.2f} ms, p90 {sorted(v)[int(len(v)*0.9)]:.2f} ms over {len(v)} samples')" "$OUT/samples"
}
"$APP" --control "$OUT/ctl.json" "$OUT/x.pdf" "$OUT/y.pdf" "$OUT/z.pdf" >"$OUT/app.log" 2>&1 & APPID=$!
for i in $(seq 1 120); do [ -s "$OUT/ctl.json" ] && st 1 >/dev/null 2>&1 && break; sleep 0.5; done
ui set key=keep_one_window value=false >/dev/null 2>&1
ui command id=view.next_tab >/dev/null 2>&1   # x.pdf in front (tabs wrap)
sleep 2
W1=$(xdotool search --onlyvisible --name "PDF Overlay" | head -1)
xdotool windowsize "$W1" 900 1000 windowmove "$W1" 0 0; sleep 2
echo "one window ($R): $(measure "$W1")"
ui window.new window=1 tab=2 >/dev/null 2>&1; sleep 2
ui window.new window=1 tab=1 >/dev/null 2>&1; sleep 2
n=$(st "len(d['windows'])")
for w in $(xdotool search --onlyvisible --name "PDF Overlay"); do [ "$w" = "$W1" ] && continue; xdotool windowsize "$w" 480 500; done
sleep 2
echo "three windows ($R, $n windows, $(st "[[t['name'] for t in w['tabs']] for w in d['windows']]")): $(measure "$W1")"
kill $APPID 2>/dev/null; wait $APPID 2>/dev/null; kill $WM $XV 2>/dev/null; wait 2>/dev/null
