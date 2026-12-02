# egui: the loaders count rounds, not one viewport's passes

**Problem.** `Context` gives the shared loaders (`Loaders::end_pass`) the pass counter of whichever
viewport just ended. Every viewport counts its own passes, so the counts differ: a viewport opened
later counts lower. `DefaultTextureLoader` and egui_extras' `SvgLoader` evict an entry of a URI
held at several sizes when it wasn't used in the current or previous pass, so the next pass of the
root viewport evicted what only another viewport was drawing. In an app with secondary windows,
every frame of every secondary window re-rasterised and re-uploaded its multi-size SVGs (about 16
icon textures per frame per window, measured in PdfCraft), and no two of its frames were alike.

**Change** (`crates/egui/src/context.rs`, one call site plus `LoaderRounds`). The loaders are told
a *round*: a round ends when a viewport ends a second pass in it, so each drawn viewport passes at
most once per round. With one viewport a round is a pass, so nothing changes there. Loader trait
and its implementations are untouched.

**What it keeps.**
- An entry stays while any viewport drawing it keeps drawing it, nested (immediate) or not.
- An entry no viewport used in the current or previous round is evicted, as before.
- The cache stays bounded when only one viewport repaints (each of its passes is a round).
- Cost: one set insert per pass.

**Tests** (`loader_round_tests`, 4): once-per-size across viewports, sequential and nested
(fails with the old counter); sizes no viewport draws are evicted; a viewport repainting alone
keeps the cache bounded (fails if eviction runs on root passes only); sizes nobody draws go
after two rounds (fails if eviction never runs). `cargo test -p egui` and
`cargo clippy -p egui --all-targets -- -D warnings` pass.
