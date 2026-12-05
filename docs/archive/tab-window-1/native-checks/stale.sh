#!/usr/bin/env bash
# Stale-frame checks for the idle-window frame skip (eframe) and the loader rounds (egui), on
# Linux/X11 (Xvfb + openbox, no compositor: a window's pixels are what it last presented, and a
# covered window really loses them). Three windows, each with a 30-page document.
# Truth for a window's pixels: a repaint forced by resizing it by 1 px and back (the size-change
# path, independent of the redraw-request handling being checked). Each check compares what the
# window shows with that truth, pixel for pixel (ImageMagick `compare -metric AE`).
#  idle:    windows 2 and 3 idle while window 1 scrolls: they show what a forced repaint shows
#  input:   Ctrl+= typed in window 2 shows up (latency measured), and the result is not stale
#  async:   End in window 2 (last page: its tiles arrive later, asynchronously) is not stale
#  expose:  window 2 covered by window 1 and uncovered: repainted, not stale
#  hover:   the pointer over window 2's toolbar: the hover shows, and is not stale
#  icons:   window 2's toolbar after idling equals the toolbar right after it was first drawn
# Usage: stale.sh <wgpu|gl> <out dir>. Prints PASS/FAIL lines.
set -u
R=$1; OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd)
BIN=${PDFCRAFT_BIN:-$(cd "$(dirname "$0")/../.." && pwd)/target/debug}
APP=$BIN/pdfcraft; CLI=$BIN/pdfcraft-cli
mkdir -p "$OUT"; rm -rf "$OUT"/*
export DISPLAY=:88
Xvfb :88 -screen 0 1920x1080x24 -bs ${XVFB_EXTRA:-} >/dev/null 2>&1 & XV=$!
sleep 1; openbox >/dev/null 2>&1 & WM=$!; sleep 1
export HOME="$OUT/home" XDG_CONFIG_HOME="$OUT/home/.config" XDG_DATA_HOME="$OUT/home/.local/share"; mkdir -p "$XDG_CONFIG_HOME"
export PDFCRAFT_RENDERER=$R PDFCRAFT_SYSTEM_FONTS=0
for n in x y z; do python3 -I "$HERE/mkpdf30.py" "$OUT/$n.pdf" "Document $n" 30; done
ui() { "$CLI" ui --control "$OUT/ctl.json" "$@"; }
st() { ui state >"$OUT/s.json" 2>/dev/null && python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))" "$OUT/s.json" "$1"; }
xwin() { for w in $(xdotool search --onlyvisible --name "PDF Overlay" 2>/dev/null); do xdotool getwindowname "$w" | grep -q "$1" && { echo "$w"; return; }; done; }
shot() { import -window "$1" "$OUT/$2.png" 2>/dev/null; }
ae() { compare -metric AE "$OUT/$1.png" "$OUT/$2.png" null: 2>&1 | cut -d' ' -f1; }
park() { xdotool mousemove 1700 1000; sleep 0.3; }
# Window W's true picture: resize it by 1 px and back, then capture.
truth() {
  eval "$(xdotool getwindowgeometry --shell "$1")"; local w=$WIDTH h=$HEIGHT
  xdotool windowsize "$1" $((w + 20)) "$h"; sleep 0.8
  eval "$(xdotool getwindowgeometry --shell "$1")"
  [ "$WIDTH" = $((w + 20)) ] || echo "FAIL truth_$2: the resize did not happen ($w -> $WIDTH)"
  xdotool windowsize "$1" "$w" "$h"; sleep 1.5
  shot "$1" "$2"
}
check() { # check NAME WINDOW: what WINDOW shows now equals its forced repaint
  shot "$2" "$1-shown"; truth "$2" "$1-truth"; local d; d=$(ae "$1-shown" "$1-truth")
  [ "$d" = 0 ] && echo "PASS $1: matches a forced repaint (0 px differ)" || echo "FAIL $1: $d px differ from a forced repaint"
}
"$APP" --control "$OUT/ctl.json" "$OUT/x.pdf" "$OUT/y.pdf" "$OUT/z.pdf" >"$OUT/app.log" 2>&1 & APPID=$!
for i in $(seq 1 120); do [ -s "$OUT/ctl.json" ] && st 1 >/dev/null 2>&1 && break; sleep 0.5; done
ui set key=keep_one_window value=false >/dev/null 2>&1
ui command id=view.next_tab >/dev/null 2>&1
sleep 2
ui window.new window=1 tab=2 >/dev/null 2>&1; sleep 2
ui window.new window=1 tab=1 >/dev/null 2>&1; sleep 2
W1=$(xwin "x.pdf"); W2=$(xwin "y.pdf"); W3=$(xwin "z.pdf")
# Above the app's minimum window size, and inside the screen (a window past its edge can't be
# captured whole).
# (and with room for the 20 px a forced repaint adds).
xdotool windowsize "$W1" 680 1000 windowmove "$W1" 0 0
xdotool windowsize "$W2" 560 600 windowmove "$W2" 700 0
xdotool windowsize "$W3" 560 600 windowmove "$W3" 1300 0
park; sleep 3
shot "$W2" icons-first
for w in $W1 $W2 $W3; do xdotool getwindowgeometry "$w" | tr '\n' ' '; echo; done
echo "windows: $(st "[[t['name'] for t in w['tabs']] for w in d['windows']]")"

# idle: window 1 scrolls for a while; windows 2 and 3 are idle.
xdotool windowactivate --sync "$W1" >/dev/null 2>&1; xdotool mousemove 340 500; sleep 0.3
for i in $(seq 1 60); do xdotool click 5; sleep 0.03; done
for i in $(seq 1 30); do xdotool click 4; sleep 0.03; done
park; sleep 1
check idle_w2 "$W2"; check idle_w3 "$W3"

# icons: window 2's toolbar (top 80 px) is what it was when first drawn.
convert "$OUT/icons-first.png" -crop 560x80+0+0 +repage "$OUT/icons-first-bar.png"
convert "$OUT/idle_w2-shown.png" -crop 560x80+0+0 +repage "$OUT/icons-idle-bar.png"
d=$(ae icons-first-bar icons-idle-bar); colours=$(convert "$OUT/icons-idle-bar.png" -format %k info:)
[ "$d" = 0 ] && [ "$colours" -gt 8 ] && echo "PASS icons: window 2's toolbar unchanged after idling ($colours colours, 0 px differ)" || echo "FAIL icons: $d px differ, $colours colours"

# input: Ctrl+= in window 2; how long until it shows.
xdotool windowactivate --sync "$W2" >/dev/null 2>&1; park; sleep 1; shot "$W2" input-before
t0=$(date +%s%N); xdotool key ctrl+equal; shown=no
for i in $(seq 1 100); do shot "$W2" input-poll; [ "$(ae input-before input-poll)" != 0 ] && { shown=yes; break; }; done
t1=$(date +%s%N); ms=$(( (t1 - t0) / 1000000 ))
[ $shown = yes ] && echo "PASS input_shows: Ctrl+= in window 2 showed within $ms ms (capture included)" || echo "FAIL input_shows: nothing changed in $ms ms"
sleep 1; check input_settled "$W2"

# async: End in window 2 (the last pages' tiles arrive from the renderer later).
xdotool key End; sleep 3
check async "$W2"

# expose: window 1 over window 2, then away again.
xdotool windowactivate --sync "$W1" >/dev/null 2>&1; xdotool windowmove "$W1" 500 0; sleep 1.5
xdotool windowmove "$W1" 0 0; sleep 1.5
check expose "$W2"

# hover: the pointer over window 2's toolbar.
shot "$W2" hover-before
eval "$(xdotool getwindowgeometry --shell "$W2")"; xdotool mousemove $((X + 40)) $((Y + 60)); sleep 1.5
shot "$W2" hover-shown
d=$(ae hover-before hover-shown)
[ "$d" != 0 ] && echo "PASS hover_shows: the hover showed in window 2 ($d px changed)" || echo "FAIL hover_shows: nothing changed"
truth "$W2" hover-truth; d=$(ae hover-shown hover-truth)
[ "$d" = 0 ] && echo "PASS hover_settled: matches a forced repaint" || echo "FAIL hover_settled: $d px differ"
park

# moved_in: window 3's tab moved into window 2 from outside it (the control channel, no input to
# window 2 and no repaint request for it): window 2 shows it, and is not stale.
sleep 1; shot "$W2" moved-before
ui window.move window=2 tab=0 to=3 >/dev/null 2>&1; sleep 1.5
shot "$W2" moved-shown; d=$(ae moved-before moved-shown)
[ "$d" != 0 ] && echo "PASS moved_in_shows: window 2 changed ($d px) with $(st "[[t['name'] for t in w['tabs']] for w in d['windows']]")" || echo "FAIL moved_in_shows: window 2 unchanged; tabs $(st "[[t['name'] for t in w['tabs']] for w in d['windows']]")"
check moved_in "$W2"

# modal: a question opens in window 1 (Quit with an unsaved change there): window 2, not asked
# for, shows that it is held (T-3), and is not stale.
sleep 1; shot "$W2" modal-before
ui command id=page.rotate >/dev/null 2>&1; sleep 0.5
ui quit >/dev/null 2>&1; sleep 1.5
shot "$W2" modal-shown; d=$(ae modal-before modal-shown)
[ "$d" != 0 ] && echo "PASS modal_shows: window 2 changed ($d px) while window 1 asks (question open: $(st "d['close_prompt']"))" || echo "FAIL modal_shows: window 2 unchanged (question open: $(st "d['close_prompt']"))"
check modal "$W2"

kill $APPID 2>/dev/null; wait $APPID 2>/dev/null; kill $WM $XV 2>/dev/null; wait 2>/dev/null
grep -hE "panicked|ERROR" "$OUT"/app.log | head -5
