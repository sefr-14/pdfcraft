#!/usr/bin/env bash
# W2c native checks on Linux/X11 (Xvfb + openbox) with the real app and its control channel:
# H1 (closing the first window keeps the other one, which takes its place) and Quit with the
# unsaved document in another window (asked there; Cancel keeps both windows; T-3 notice).
# Usage: w2c.sh <wgpu|gl> <out dir>. Prints PASS/FAIL lines.
set -u
R=$1; OUT=$2; HERE=$(dirname "$0")
BIN=${PDFCRAFT_BIN:-$(cd "$(dirname "$0")/../.." && pwd)/target/debug}
APP=$BIN/pdfcraft; CLI=$BIN/pdfcraft-cli
mkdir -p "$OUT"; rm -rf "$OUT"/*
export DISPLAY=:78
Xvfb :78 -screen 0 1920x1080x24 >/dev/null 2>&1 & XV=$!
sleep 1; openbox >/dev/null 2>&1 & WM=$!; sleep 1
export HOME="$OUT/home" XDG_CONFIG_HOME="$OUT/home/.config" XDG_DATA_HOME="$OUT/home/.local/share"
mkdir -p "$XDG_CONFIG_HOME"
export PDFCRAFT_RENDERER=$R PDFCRAFT_SYSTEM_FONTS=0 RUST_LOG=info
for n in a b c; do python3 -I "$HERE/mkpdf.py" "$OUT/$n.pdf" "Document $n"; done
windows() { for w in $(xdotool search --onlyvisible --name "PDF Overlay" 2>/dev/null); do echo "$w $(xdotool getwindowname $w)"; done; }
geo() { xwininfo -id "${1:-0}" 2>/dev/null | awk '/Absolute upper-left X/{x=$4}/Absolute upper-left Y/{y=$4}/Width/{w=$2}/Height/{h=$2}END{print x, y, w, h}'; }
start() {
  "$APP" --control "$OUT/ctl.json" "$OUT/a.pdf" "$OUT/b.pdf" "$OUT/c.pdf" >"$OUT/app-$1.log" 2>&1 & APPID=$!
  for i in $(seq 1 120); do [ -s "$OUT/ctl.json" ] && break; sleep 0.5; done
  sleep 4
}
ui() { "$CLI" ui --control "$OUT/ctl.json" "$@"; }
# Make window W active, checked, retrying: a key sent before the window manager has made it
# active goes elsewhere (the cause of an earlier intermittent H1 failure).
activate() { local i; for i in 1 2 3 4 5 6; do xdotool windowactivate --sync "$1" >/dev/null 2>&1; [ "$(xdotool getactivewindow 2>/dev/null)" = "$1" ] && return 0; sleep 0.3; done; return 1; }
# Poll until the number of app windows is N (at most 10 s).
wait_windows() { local i; for i in $(seq 1 50); do [ "$(windows | grep -c .)" = "$1" ] && return 0; sleep 0.2; done; return 1; }
stop() { kill $APPID 2>/dev/null; wait $APPID 2>/dev/null; rm -f "$OUT/ctl.json"; }

# --- H1: close the first window while another is open.
start h1
ui set key=keep_one_window value=false >/dev/null 2>&1
ui command id=window.move_tab_to_new >/dev/null 2>&1; sleep 3
root=$(windows | grep "b.pdf" | awk '{print $1}' | head -1)
second=$(windows | grep "c.pdf" | awk '{print $1}' | head -1)
read sx sy sw sh <<<"$(geo $second)"
echo "before: root $root $(geo $root); second $second $sx $sy $sw $sh" | tee "$OUT/h1-before.txt"
# The window manager's close request for exactly this window (what its title-bar close sends):
# Alt+F4 went to whichever window had the keyboard, which raced with the new window's focus.
wmctrl -i -c "$root"; wait_windows 1; sleep 1
after=$(windows)
echo "after: $after" | tee "$OUT/h1-after.txt"
n=$(echo "$after" | grep -c .)
alive=$(kill -0 $APPID 2>/dev/null && echo yes || echo no)
left=$(echo "$after" | awk '{print $1}' | head -1)
read ax ay aw ah <<<"$(geo $left)"
dx=$(( ax > sx ? ax - sx : sx - ax )); dy=$(( ay > sy ? ay - sy : sy - ay )); dw=$(( aw > sw ? aw - sw : sw - aw )); dh=$(( ah > sh ? ah - sh : sh - ah ))
import -window root "$OUT/h1-after-$R.png" 2>/dev/null
[ "$alive" = yes ] && [ "$n" -eq 1 ] && echo "$after" | grep -q "c.pdf" && echo "PASS h1_handoff: app alive, one window left showing c.pdf" || echo "FAIL h1_handoff: alive=$alive windows=$n ($after)"
[ "$left" = "$root" ] && echo "PASS h1_same_native_window: the first window (id $root) took the other's place" || echo "FAIL h1_same_native_window: left=$left root=$root"
[ $dx -le 4 ] && [ $dy -le 4 ] && [ $dw -le 4 ] && [ $dh -le 4 ] && echo "PASS h1_geometry: within ($dx,$dy,$dw,$dh) px of the other window's place" || echo "FAIL h1_geometry: off by ($dx,$dy,$dw,$dh)"
stop

# --- Quit with c unsaved in the second window: asked there, Cancel keeps both windows.
start quit
ui set key=keep_one_window value=false >/dev/null 2>&1
ui command id=page.rotate >"$OUT/rotate.json" 2>&1
ui command id=window.move_tab_to_new >/dev/null 2>&1; sleep 3
before=$(windows | sort)
ui quit >"$OUT/quit.json" 2>&1; sleep 3
import -window root "$OUT/quit-asked-$R.png" 2>/dev/null
grep -q '"needs_confirmation": true' "$OUT/quit.json" && echo "PASS quit_asks: $(tr -d '\n ' <"$OUT/quit.json" | cut -c1-80)" || echo "FAIL quit_asks: $(tr -d '\n' <"$OUT/quit.json")"
second=$(windows | grep "c.pdf" | awk '{print $1}' | head -1)
activate "$second" || echo "note: window $second never became active"
xdotool key Escape; sleep 2
after=$(windows | sort)
alive=$(kill -0 $APPID 2>/dev/null && echo yes || echo no)
[ "$alive" = yes ] && [ "$before" = "$after" ] && echo "PASS quit_cancel: both windows as they were" || echo "FAIL quit_cancel: alive=$alive before=[$before] after=[$after]"
import -window root "$OUT/quit-cancelled-$R.png" 2>/dev/null
stop
kill $WM $XV 2>/dev/null; wait 2>/dev/null
grep -hE "panicked|ERROR" "$OUT"/app-*.log | head -5
