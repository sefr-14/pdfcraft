# egui and eframe patches (TAB.WINDOW.1)

The five framework patches several windows need, as patch files against storytold/egui
`725a39fca940f77149ffbb9c58eef405a16997bc` (the revision every egui crate is pinned to), with
their review records. `vendor/egui` and `vendor/eframe` are that revision with these patches
applied, and nothing else in their `src/` differs (checked 2026-12-01: the review branches' trees
and the vendored `src/` compare equal).

**Status: vendored, by the owner's decision of 2026-12-01.** The owner approved keeping these five
patches as vendored dependencies (`vendor/egui`, `vendor/eframe`) for the proposed integration
pull request, with these review records and their provenance. No upstream submission has been
made, and none is to be made at this stage.

| # | Patch | Files | Review | Evidence |
|---|---|---|---|---|
| egui 0001 | The shared image and texture loaders count rounds over windows, not one window's passes, so a second window's icons are not re-rasterised every frame | `crates/egui/src/context.rs` (+233 / −1, 4 tests) | `REVIEW-loader-rounds.md` | Frame cost measured on Linux, both renderers |
| eframe 0001 | `native_window(viewport)`: the native window of any viewport, so file dialogs are owned by the window that asked (no `unsafe`) | 4 files (+104 / −2, 1 test) | `REVIEW-native-window.md` | Windows CI: each file dialog owned by its window (both renderers) |
| eframe 0002 | An immediate viewport's frame that would show what it already shows is not painted (redraws kept for input, animations, repaint requests, expose, resize, scale, lost frames, texture changes) | `idle_frame.rs` (new), both integrations, `mod.rs` (6 tests) | `REVIEW-idle-window-frames.md` | Frame cost and stale-frame checks on Linux, both renderers |
| eframe 0003 | `assistive_technology_active()`: whether a platform accessibility client is using the app | `lib.rs`, `winit_integration.rs` (+51, 1 test) | `REVIEW-assistive-technology.md` | Linux AT-SPI; Windows run #57 |
| eframe 0004–0005 | Every secondary native window gets its own AccessKit adapter; activation is tracked per window | the three integration files (7 tests) | `REVIEW-secondary-adapters.md` | Linux AT-SPI per-window trees; Windows run #57, UI Automation 10/10 on wgpu and glow |

eframe 0004 needs the AccessKit update already in `Cargo.lock` (accesskit_unix 0.24.1,
accesskit_atspi_common 0.21.1: a second adapter panicked with 0.21.0).

## Integration options

1. **Vendor them in the integration pull request** (as the development branches already do):
   `vendor/egui` and `vendor/eframe` with these patches, `[patch]` entries pointing both crates
   there. Self-contained and already tested on Linux and Windows CI. Cost: each egui upgrade must
   re-apply them (the patch files here are what to re-apply), and a vendored egui crate replaces
   the pinned one for the whole workspace.
2. **Submit them to storytold/egui**, then point the egui pin at a revision that has them and drop
   the copies (the steps are in `vendor/README.md`). Needs the owner's approval to submit; the
   timing is the receiving project's, so this release would still need option 1 meanwhile.
3. **Hold several windows back** (the "Keep all documents in one window" preference is on by
   default and stays so): the patches would still be needed before several windows ship.

Decided (2026-12-01): option 1, vendored, each patch kept as its own reviewable file here; option
2 only if the owner later approves submitting them.
