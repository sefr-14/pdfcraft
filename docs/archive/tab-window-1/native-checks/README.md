# TAB.WINDOW.1 native checks (Linux/X11)

Checks of several native windows with the real app, on a virtual X display (Xvfb + openbox,
no compositor), driven through the opt-in control channel (`--control`) and real X input
(`xdotool`). Each script starts its own display and app, prints `PASS`/`FAIL` lines and needs
`Xvfb`, `openbox`, `xdotool`, `wmctrl`, ImageMagick and Python 3; `latency.sh` also python-xlib (MIT), via `PYTHON`. The app and CLI come from
`target/debug` unless `PDFCRAFT_BIN` names another folder (build with
`cargo build -p pdfcraft -p pdfcraft-cli`). Renderer: `wgpu` or `gl`.

- `w2c.sh <renderer> <out>`: H1 (closing the first window keeps the other, which takes its
  place) and Quit with an unsaved document in another window.
- `frame_cost.sh <renderer> <out>`: the first window's frame time while it scrolls, one window
  against three (`ui.state` `frame_cpu_ms`).
- `stale.sh <renderer> <out>`: idle windows show what a forced repaint shows, after idling,
  input, pages arriving, uncovering, hover, a tab moved in and a question in another window.
- `latency.sh <renderer> <out>`: input latency of the active window, one window against three
  (`latency.py`: XTest input, X Damage for the response, no screenshots; needs python-xlib).
- `a11y.sh <renderer> <out>`: the one-window fallback for assistive technology (PRD §5) with
  the real Linux signal: a private D-Bus session with the AT-SPI bus launcher, accessibility
  switched on and off through `org.a11y.Status IsEnabled` (needs `dbus-run-session` and
  at-spi2-core).
- `a11y_tree.sh <renderer> <out>`: each native window exposes its own accessibility tree, read
  back over AT-SPI (`atspi_windows.py`, pyatspi under Python 3.12), through activation, the
  fallback's gathering and deactivation.
- `mkpdf.py`, `mkpdf30.py`: the synthetic test documents.

Evidence from these is Linux/X11 with software rendering, not Windows or real GPUs.
