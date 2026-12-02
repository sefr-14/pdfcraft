<!-- This fork (sefr-14/pdfcraft, PDF Overlay): archive of a deferred feature. -->
# TAB.WINDOW.1: several native windows (deferred)

PDF Overlay's own several-native-windows feature (TAB.WINDOW.1, W1–W4) was completed and merged
into Main on 2026-12-02 (PR #38 / GH #50, merge `99751f21`), as a preview that was off by default.
In SYNC.18b the owner **deferred** it (Alternative C): upstream PdfCraft v0.23.2 rebuilt its
interface on the shared craft framework, and keeping this implementation would have meant
porting it onto that framework, along with five vendored egui/eframe patches. Upstream is
building native multi-window support on the craft framework itself. That work is the preferred
foundation if PDF Overlay adopts several windows later. The feature was not found faulty and is
not abandoned.

Nothing was deleted from history.

| What | Where |
|---|---|
| The complete implementation, as merged | commit `99751f21` (W2–W4) and `c203de30` (W1), still in Main's history; local annotated tag `archive/tab-window-complete` on `99751f21` (the hosting proxy refused pushing it) |
| How it was taken out | `SYNC.18b1` (revert of `99751f21`), `SYNC.18b2` (revert of `c203de30`); reverting those two commits brings it back on top of v0.22.0 |
| The five egui/eframe patches, their review records and how they were made | [`vendor-patches/`](vendor-patches/), copied unchanged from `vendor/patches/` at `99751f21` |
| The native checks (Linux AT-SPI, placement, frame cost, latency) | [`native-checks/`](native-checks/), copied unchanged from `scripts/tab-window-native/`; they are records and are not run |
| The multi-window regression scenarios | [`regression-tests/`](regression-tests/), the test modules of `crates/ui-egui/src/multi_window/` as plain text (`.rs.txt`, so nothing compiles them) |
| Windows validation (runs #54–#61), status and decisions | the TAB.WINDOW.1 entries of the [ROADMAP](../../../ROADMAP.md) progress log |

What is **not** part of TAB.WINDOW.1, and stays: Duplicate Tab, split view, Tab View and Tile View.

Two general fixes made during TAB.WINDOW.1 stay in the product: `0b6e8f92` (xtask checks the
checkout it runs in) and `9d18f8cc` (a logic-pass test frame's texture changes are cleared),
cherry-picked back in SYNC.18b.
