# Review: `eframe::native_window(viewport)` (TAB.WINDOW.1, file-dialog parenting)

Base: pristine `storytold/egui` at `725a39fca940f77149ffbb9c58eef405a16997bc` (`dda595c` here).
Branch: `review/native-window-by-viewport`. Not merged into `storytold/egui`.

## Why

PDF Overlay opens native file dialogs (`rfd`) from any of its windows. To parent a dialog to the
window that asked, the app needs that window's `raw_window_handle` at the time of the call.
eframe exposes only the root window's handles, and only in `CreationContext`, as raw handles.
Turning a stored raw handle back into a usable `WindowHandle` needs `unsafe`
(`WindowHandle::borrow_raw`), which PdfCraft forbids. This patch gives the app the window itself.

## What

- `eframe::native_window(viewport: ViewportId) -> Option<Arc<winit::window::Window>>`
  (`native/viewport_hooks.rs`, re-exported from the crate root). `winit::window::Window`
  implements `HasWindowHandle` and `HasDisplayHandle` safely, so `rfd::FileDialog::set_parent(&*w)`
  works with no `unsafe` in the app.
- eframe keeps a `Weak<Window>` per viewport: it never keeps a closed window alive. Registered
  where eframe holds the window's `Arc` (wgpu: root and every other viewport; glow:
  `initialize_window`, which runs for every viewport, root included); removed beside the existing
  `window_destroyed` hook calls. A replaced window for the same viewport replaces the entry; dead
  entries are pruned on each insert.
- No change to `ViewportHooks`, to any existing signature or to behaviour. No `unsafe`.

## Size

4 files, +104 / −2, of which 23 lines are a unit test of the registry (weak holding, replacement,
removal, unknown viewport).

## Risks for review

- glow calls `window_live` on every frame for each viewport (`initialize_window` runs every
  frame): one uncontended mutex lock and a small map scan. wgpu registers only on creation.
- Holding the returned `Arc` keeps that window alive until dropped. A synchronous dialog blocks
  the event loop while it is open, so eframe can't drop the window meanwhile; callers should drop
  the `Arc` when the dialog returns.
- `None` for embedded viewports and before a window exists: callers fall back to an unparented
  dialog (today's behaviour).

## Evidence

- `cargo test -p eframe --lib --features "glow wgpu" -- viewport_hooks`: 2 passed (new registry
  test, existing hooks test).
- `cargo clippy -p eframe --all-targets --features "glow wgpu" -- -D warnings`: clean.
- Runtime (Linux/X11, Xvfb + openbox, both renderers): see the TAB.WINDOW.1 W2d report.
