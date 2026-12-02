"""Input latency of a window: time from a key press reaching the X server to the window's next
change on screen. TAB.WINDOW.1 W0-10, "no input lag in the active one".

Input is injected with XTest; the response is seen with the X Damage extension, which reports
the moment a window's pixels change, so nothing is captured or polled. Each sample:
  1. hold Ctrl and wait until the window has been quiet for QUIET seconds;
  2. note the time, send the key ('=' or '-', zooming in or out by one step: the page and the
     zoom field change in the frame that handles it) and flush;
  3. wait for the first damage to the window;
  4. release the keys and wait for quiet again (pages re-render after a zoom).
Prints one line per sample, then the median, p90 and max in milliseconds.

Usage: python3 latency.py <X window id> <samples>   (DISPLAY must be set; needs python-xlib)
"""

import statistics
import sys
import time

from Xlib import X, XK, display
from Xlib.ext import damage, xtest

QUIET = 0.6
TIMEOUT = 3.0


def main() -> int:
    window_id = int(sys.argv[1], 0)
    samples = int(sys.argv[2])
    d = display.Display()
    if not d.has_extension("DAMAGE") or not d.has_extension("XTEST"):
        print("FAIL: the X server lacks DAMAGE or XTEST")
        return 2
    d.damage_query_version()
    damage_event = d.query_extension("DAMAGE").first_event + damage.DamageNotifyCode
    win = d.create_resource_object("window", window_id)
    dmg = win.damage_create(damage.DamageReportNonEmpty)
    ctrl = d.keysym_to_keycode(XK.XK_Control_L)
    keys = [d.keysym_to_keycode(XK.XK_equal), d.keysym_to_keycode(XK.XK_minus)]

    def damaged(deadline: float) -> float | None:
        """The time of the next damage to the window, or None by the deadline."""
        while time.perf_counter() < deadline:
            while d.pending_events():
                ev = d.next_event()
                if ev.type == damage_event:
                    t = time.perf_counter()
                    d.damage_subtract(dmg)
                    d.flush()
                    return t
            time.sleep(0.0005)
        return None

    def settle() -> None:
        while damaged(time.perf_counter() + QUIET) is not None:
            pass

    results = []
    for i in range(samples):
        xtest.fake_input(d, X.KeyPress, ctrl)
        d.flush()
        settle()
        key = keys[i % 2]
        t0 = time.perf_counter()
        xtest.fake_input(d, X.KeyPress, key)
        d.sync()
        t1 = damaged(t0 + TIMEOUT)
        xtest.fake_input(d, X.KeyRelease, key)
        xtest.fake_input(d, X.KeyRelease, ctrl)
        d.flush()
        if t1 is None:
            print(f"sample {i}: no change within {TIMEOUT} s")
        else:
            ms = (t1 - t0) * 1000.0
            results.append(ms)
            print(f"sample {i}: {ms:.2f} ms")
        settle()
    win.damage_destroy(dmg) if hasattr(win, "damage_destroy") else d.damage_destroy(dmg)
    if not results:
        print("FAIL: no response")
        return 1
    s = sorted(results)
    p90 = s[min(len(s) - 1, int(len(s) * 0.9))]
    print(f"RESULT median {statistics.median(s):.2f} ms, p90 {p90:.2f} ms, max {s[-1]:.2f} ms over {len(s)} of {samples} samples")
    return 0


if __name__ == "__main__":
    sys.exit(main())
