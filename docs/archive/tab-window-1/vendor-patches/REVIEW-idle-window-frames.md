# eframe: an immediate viewport's unchanged frame is not painted

**Problem.** An immediate viewport (a secondary window drawn from inside its parent's pass) runs a
pass, tessellates, paints and presents every time its parent repaints, whether or not anything in
it changed. Measured in PdfCraft (software rendering, the first window scrolling): an idle
secondary window cost 6.5 ms (glow) / 9.4–10.3 ms (wgpu) per frame, of which 1.3–1.8 ms was its UI
pass; three windows cost about 5× one.

**Change.** `native/idle_frame.rs` (new) decides, after an immediate viewport's pass and before
tessellation, whether its frame would show what the window already shows; then tessellation,
painting and presentation are left out. Both integrations wire it the same way. The pass itself,
platform output and viewport commands are untouched. Root and deferred viewports are unchanged.

Identical shapes are not enough on their own. A frame is painted unless all of these hold:
- the last frame was presented: not after a surface status the painter reported (wgpu: eframe
  wraps `WgpuConfiguration::on_surface_status`, which egui-wgpu calls for every frame it did not
  present), nor after a failed `swap_buffers` or a surface not current (glow), nor for a new or
  recreated window or surface;
- nothing asked for this window since: a redraw request for it (`RedrawRequested` from the system,
  e.g. an exposed window, or one egui scheduled for its repaint requests: input, animations,
  `request_repaint_of`), `Occluded`, `Resized`, `ScaleFactorChanged`;
- the same physical size and pixels per point;
- no texture changes of its own waiting;
- no texture its shapes draw was set, updated or freed since it was presented, in any viewport's
  pass (`TextureLog`; the font texture's partial growth into unused space doesn't count, its
  replacement does; bounded at 4096 entries, and forgetting paints);
- no paint callbacks;
- the same shapes.

**Tests.** `idle_frame::tests` (6): each rule above is mutation-checked (10 mutations, all caught).
`cargo test -p eframe --lib`; clippy `-D warnings` with default features and with
`--no-default-features --features glow,x11`.
