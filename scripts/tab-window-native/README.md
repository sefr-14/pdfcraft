# TAB.WINDOW.1 native checks (Linux/X11)

Checks of several native windows with the real app, on a virtual X display (Xvfb + openbox,
no compositor), driven through the opt-in control channel (`--control`) and real X input
(`xdotool`). Each script starts its own display and app, prints `PASS`/`FAIL` lines and needs
`Xvfb`, `openbox`, `xdotool`, `wmctrl`, ImageMagick and Python 3. The app and CLI come from
`target/debug` unless `PDFCRAFT_BIN` names another folder (build with
`cargo build -p pdfcraft -p pdfcraft-cli`). Renderer: `wgpu` or `gl`.

- `w2c.sh <renderer> <out>`: H1 (closing the first window keeps the other, which takes its
  place) and Quit with an unsaved document in another window.
- `mkpdf.py`: the synthetic test documents.

Evidence from these is Linux/X11 with software rendering, not Windows or real GPUs.
