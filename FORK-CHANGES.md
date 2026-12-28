# PDF Overlay: what this fork changes

PDF Overlay ([sefr-14/pdfcraft](https://github.com/sefr-14/pdfcraft)) is an unofficial fork of
[PdfCraft](https://github.com/storytold/pdfcraft) by the ArtCraft team, based on upstream release
`v0.15.0` (`75360d1`) and since kept up to `v0.23.2` (`1955e563`, SYNC.18b). This page summarizes what the fork adds and changes, by area. The Git history
is the detailed record of every change, and upstream files the fork has changed say so in a line
near their top (see the fork section of [NOTICE](NOTICE)). The README's
[About this fork](README.md#about-this-fork) describes each feature in full.

This is documentation only. It is not a licence document and does not by itself meet any licence's
notice requirement.

## Features

| Area | What changes | Where |
|---|---|---|
| Overlay compare | Six-step wizard that pairs, aligns and overlays two revisions of a drawing set into one new PDF, with the revisions in two layers (Old, New); resolves the sources' own layers and annotations first. One main alignment is every pair's default; a checklist gives chosen pairs their own three-point alignment, applied only when complete, valid and current (OVERLAY.ALIGN.PAGE.1) | `crates/overlay` (new), `crates/ui-egui/src/overlay_ui.rs` (new) |
| Duplicate Tab | A second tab on the same document, navigated independently. Since SYNC.17 upstream's split view (two panes, one document shown twice) works beside it: a view has one key whichever made it, one refresh brings a document's other views up to date, and closing one of a document's views puts the typing it holds into the document rather than asking or dropping it (upstream asks) | `crates/ui-egui`, `panes.rs` |
| Tab View and Tile View | All open tabs side by side; navigation follows the pointer | `crates/ui-egui` |
| Several windows (TAB.WINDOW.1): deferred | **Deferred, not failed (SYNC.18b, the owner's Alternative C).** The preview (Move Tab to New Window, Merge All Windows, tab drags between windows, per-window state, five egui/eframe patches) was complete and tested, but upstream v0.23.2 rebuilt the interface on the craft framework (#8160), deleting the modules it stood on. It was reverted before the merge (`git revert -m 1` of the two TAB.WINDOW merges); the code stays in the history and in the annotated tag `archive/tab-window-complete` (on `99751f21`; created locally, its push awaits the owner), and the patches, review records, native checks and regression scenarios are archived under `docs/archive/tab-window-1/`. Revisiting it means rebuilding it on craft's own `WindowHost` | `docs/archive/tab-window-1/` |
| Thin lines | View › Page display › Thin lines (also Page display in the view menu) draws every stroke one device pixel wide. Since SYNC.18a hayro comes from craft-libs and this fork vendors that copy with its patch (a `hayro::with_thin_lines` scope) | `vendor/hayro` (patch), `crates/render`, `crates/ui-egui` |
| Measuring drawings | Engineering units (feet and inches), calibration, snapping, measurements kept as annotations; the drawing scale as one equation (Drawing distance = Actual distance), with Metric (1:1 to 1:5000) and Imperial (12" = 1'-0" to 1" = 400'-0") common scales saved as a plan writes them (MEASURE.1, MEASURE.2); Apply scale drawn as the panel's primary action, in the accent with white text (MEASURE.UI.1) | `crates/measure`, `crates/automation`, `crates/ui-egui/src/tools/measure_ui.rs` |
| Rulers and guides | Rulers along the page view and guides on the pages, remembered per PDF; View › Page display › Rulers and Guides | `crates/ui-egui/src/rulers.rs`, `guides.rs` |
| Drawing and Find (OV12) | Shift keeps drawn lines level or plumb (upstream's `held` since SYNC.16); Find's Next, Previous and a Search panel result move the view only for a match outside the middle half of the view, then centre it with upstream's step (#3530, since SYNC.17) | `crates/ui-egui` |
| Reduce File Size and Optimize PDF | Save the result like Save As: the same tab becomes the optimized file, unsaved changes included; never over another open document, nor over edits made during the run (COMPRESS.1). Since SYNC.17 Reduce File Size asks where first (upstream's), and a place that can't be written is asked again | `crates/ui-egui/src/workflows/create_ui.rs`, `workflows/optimize_ui.rs`, `editing/save.rs` |
| Save and Save As | Never write over a file another tab has open, including the same file under another name (symlink, letter case); a Duplicate Tab is the same document (SAVEAS.1) | `crates/ui-egui/src/editing/save.rs` |
| Check for updates | Help › Check for updates offers the latest owner-approved Windows build (a signed channel envelope in this fork's Forgejo package registry) and installs it on Update and Restart: verified download, the usual save questions, an external helper that replaces only program files, a confirmed restart or a complete rollback; Remind me later for a day, a week or a month (UPD.1, [docs/updates.md](docs/updates.md)). Upstream's `craft-update` stays out (SYNC.13) | `crates/overlay-update` (new), `apps/pdfcraft/src/updates/`, `crates/ui-egui/src/platform/updates.rs`, `xtask/src/overlay_publish.rs` |
| Tool keys | H Highlight, P Hand (was H), V Select, and the pairs D I distance, D L line, R C revision cloud, typed one after the other; never while typing (KEY.1) | `crates/ui-egui/src/tool_keys.rs` |
| Comments | Upstream's own multi-selection (#3484, as in v0.21.1) is on trial as the only one: Ctrl/⌘- and Shift-click on the page and in the Comments panel, Delete and Backspace delete them all as one undo step (a group's member clicked on the page alone), group moves, XFDF copy and paste. The fork keeps Collapse and Expand selected (the panel's "…" menu), `comment_delete_many` with its dry run (following upstream's group rules), and a guard: a selection taken in another version of the document (an automation edit, a page moved) is dropped, never applied to the comments now at its places (SYNC.16h, SYNC.17h). COMMENTS.1's panel-only selection is kept recoverable, see below | `crates/ui-egui/src/panels/comments_panel.rs`, `tools/comments/`, `editing.rs`, `crates/annot/src/bulk.rs` (new), `crates/engine`, `crates/render` |
| Bookmarks | Select several bookmarks (click, Ctrl+Click, Shift+Click, across levels) and Indent or Outdent them together, as one undo step, refused whole when any of them can't move; `bookmark_indent` and `bookmark_outdent` do the same (BOOKMARK.1); upstream's Cut, Copy and Paste take one bookmark and its subtree, and show disabled for a group (SYNC.16, SYNC.17). Drag one bookmark or the selected group to reorder or re-nest it: before a row, under it, or after it and everything under it, as one undo step that keeps each bookmark's object and every entry on it; `bookmark_move_group` does the same and has a dry run (BOOKMARK.DND.1). On upstream's craft list since SYNC.18b; the drop after an open group's whole subtree is the panel's own there, drawn where it lands, since craft's tree makes that place the first child (SYNC.18b21) | `crates/organize/src/outline/shift.rs` (new), `crates/organize/src/outline/relocate.rs` (new), `crates/ui-egui/src/panels/bookmarks.rs`, `crates/engine`, `crates/automation` |
| Home | Recommends Organize pages, Combine files, Compare files, Edit a PDF and Protect a PDF (HOME.1); the Combine files card opens the Combine tab directly, keeping a list already open (COMBINE.1) | `crates/ui-egui/src/home.rs` |
| Menus | File › Overlay compare next to Combine; Window › Duplicate tab, Tab view and Tile view; Help lists Keyboard shortcuts, Report a problem, Upstream PdfCraft on GitHub, Check for updates and About | `crates/ui-egui/src/menus.rs` |
| Translations | Upstream's catalogues come from storytold/craft-i18n at `craft-i18n.rev` (since SYNC.17, as in SYNC.16); the fork's own rows, as its in-repo catalogues had them (its labels in English and Spanish, many in other languages too), are merged over them by `build.rs`, which also gives every "PDF Overlay" string the translation of upstream's "PdfCraft" one. The Windows build fails without the translations | `crates/ui-egui/build.rs`, `crates/ui-egui/src/i18n/overlay/`, `.github/workflows/overlay-windows.yml` |

## Identity, licensing and branding (LIC.1)

| What changes | Where |
|---|---|
| The visible name is **PDF Overlay** (PdfCraft Overlay until BRAND.1), in every language: window title, Home and About headings, Help › About, and the Windows version information of both executables. The app id, settings and data folders, and the portable data folder keep upstream's names. | `apps/pdfcraft`, `apps/pdfcraft-cli`, `crates/ui-egui`, `crates/engine/src/commands.rs` |
| No Discord button. Help and About open this fork's issues and upstream's repository instead of the ArtCraft community, which does not support the fork. | `crates/engine/src/links.rs`, `crates/ui-egui/src/chrome.rs`, `crates/ui-egui/src/widgets.rs` |
| The ArtCraft marks are removed from the app, the README, the screenshots and `docs/brand/`, as their licence requires for published modified versions. Upstream's credit stays, in plain text. | `docs/brand/`, `ATTRIBUTION.toml`, `README.md`, `NOTICE` |
| The Windows build ships the full third-party licence texts in a `licenses` folder. | `licenses/`, `about.toml`, `.github/workflows/overlay-windows.yml` |

## Repository and automation

| What changes | Where |
|---|---|
| Windows x64 builds on request, as Actions artifacts, never releases | `.github/workflows/overlay-windows.yml` (new) |
| GitHub pull requests are bridged to the authoritative Forgejo repository, and upstream is trial-merged daily for review | `.github/workflows/forgejo-*.yml`, `scripts/automation` (new) |
| Upstream workflows the fork doesn't use are removed or run only on demand | `.github/workflows/` |
| `pdfcraft-cli mcp` refuses to start unless both reads and writes are confined (`--root`, or both automation roots); upstream starts unconfined without them (SYNC.18b21) | `apps/pdfcraft-cli/src/run.rs`, `docs/mcp.md` |
| Page-input guards for upstream's `PagePart` and tool host: raw pointer, cursor and key reads in page code only in named exceptions, page keys behind `page_keys_free` (also a key-fired Edit ▸ Delete under an open menu, and the guides' Backspace) (SYNC.18b21) | `crates/ui-egui/src/page_input_guard_tests.rs` (new), `crates/ui-egui/src/app.rs`, `crates/ui-egui/src/commands.rs` |
| AGENTS.md: the shared engineering rules the owner adopted from upstream, the fork's exceptions, the control channel as implemented, MCP roots and the page-input guards (SYNC.18b21) | `AGENTS.md` |
| Upstream releases come in by true merge of the release tag (`v0.15.0` in SYNC.13, `v0.18.0` in SYNC.15, `v0.21.1` in SYNC.17, resolved against `v0.18.0` as the base; SYNC.16's `v0.19.0` merge was not taken, and SYNC.17 carries its fixes forward; `v0.22.0` in SYNC.18a, resolved against `v0.21.1`); the SYNC.12 and SYNC.14 backports are part of them | see the Git history |
| Between releases, selected upstream fixes come in by `cherry-pick -x` or a manual port that names its upstream commit (SYNC.12; SYNC.14 from upstream main `f47618f5`, listed in the ROADMAP log) | see the Git history |
| Dependency security updates between syncs are Cargo.lock-only and name each crate: SYNC.18d moved nine crates ahead of upstream v0.23.2's lock (serde_json 1.0.157, p521 0.14.1, ecdsa 0.17.1, elliptic-curve 0.14.3, tokio 1.53.3 for RUSTSEC-2026-0649, -0650, -0659, -0662 and -0386; serde, serde_core, serde_derive 1.0.230 and pin-project-lite 0.2.19 because the earlier versions were yanked), with no manifest, `deny.toml` or licence-policy change, as upstream main's lock already has them | `Cargo.lock`, `licenses/THIRD-PARTY-CRATES.txt` |
| SYNC.18e moves pdfcraft-platform's exact zbus pin (Linux dependency and dev-dependency) from `=5.19.0` to `=5.19.1` for RUSTSEC-2026-0724, ahead of upstream main, which still pins `=5.19.0`; Cargo.lock changes only zbus and zbus_macros. Drop this deviation when an upstream sync brings the same or a later pin | `crates/platform/Cargo.toml`, `Cargo.lock` |
| Upstream's Windows installer-policy check (`packaging-lint.yml`) runs only in upstream's repository: the fork ships a portable zip, not an MSI | `.github/workflows/packaging-lint.yml` |

## Upstream features beside the fork's (SYNC.17, SYNC.18a, SYNC.18b)

| Upstream (v0.21.1, v0.22.0) | The fork's | How they work together |
|---|---|---|
| Split view (`view.split`, two panes, one document shown twice) | Duplicate Tab and Tile View (OV7) | Both stay. A view has one key (`DocView::key`); the fork's refresh keeps every other view of a document current; Tile View draws the tiles, split view its panes. Closing one of a document's views commits its typing; ending split view keeps a view with typing as a tab |
| Find centres every match (#3530) | OV12 Find centring | One handler: upstream's step, which runs only when the match isn't already in the middle half of the view |
| Snapping lines read on a thread (`load_paths`) | OV10's snapping worker | OV10's alone; upstream's reader and its six tests go, their behaviour covered by OV10's tests |
| The hotbar's default in the left margin | SYNC.15's bottom-right default | Upstream's for new installations; a hotbar a user already has stays where it is; Hand stays on P (KEY.1) |
| Reduce File Size asks where first | COMPRESS.1 (the result becomes the document) | Both: asked first, saved as COMPRESS.1 saves, asked again where it can't be written |
| ICU4X line breaking (Unicode-3.0) | The licence allowlist | Unicode-3.0 allowed (owner's approval), its notice in NOTICE and its licence text in the Windows zip |
| Imported compound and fractional number formats (#7115, v0.22.0) | Feet and inches scales (OV10, MEASURE.1/.2) | Both (SYNC.18a): a scale the fork writes in feet and inches reads back as such, editable and labelled `12'-5 3/8"`; every other compound, fractional or cut-off format reads as upstream's imported `formats`, labelled as the file says |
| "Esc leaves full screen" preference; Esc closes the find bar before full screen (#5302, v0.22.0) | OV11's one-step Escape | OV11's chain alone, whose last step (leaving full screen) honours upstream's preference (SYNC.18a) |
| hayro from craft-libs (v0.22.0) | Thin lines (OV9), luminosity soft masks (overlay step 3) | craft-libs' hayro at the pinned revision, vendored with the fork's patch; Thin lines is a `hayro::with_thin_lines` scope around craft-pdf's renderer (SYNC.18a) |
| The craft framework interface (#8160, v0.23.2): craft `List`, `CanvasTool`, page parts, dialogs, typed settings | Every fork panel and page module | The fork's features sit on upstream's structure (SYNC.18b): bookmarks in the craft list (multi-select bound to the fork's version-stamped selection, a tree drag = BOOKMARK.DND.1's move), the measuring tools as a `CanvasTool` (OV10's snapper, place on release), guides as page parts taken by the Hand tool, the fork's own panels (Overlay wizard, rulers' menu, Check for updates) on a small `fork_ui` module |
| App-wide rulers (`view.rulers`, v0.23.2) | Rulers and guides per PDF (OV11) | The fork's: remembered per PDF, with guides pulled out of them; upstream's tick helpers stay, its drawing is left out |
| Duplicate tab, split view's catch-up of other views (`sync_views`) | Duplicate Tab (OV7) | Upstream's mechanism with the fork's cap per document, Tab/Tile View rows in the tab menu, compare and Combine listing each document once, and reloads holding back while any tab has unsaved work |
| H for the Hand tool, Space held for a momentary Hand (v0.23.2) | KEY.1 (H Highlight, P Hand) | P for Hand in the catalog; Space-hold is upstream's momentary Hand |
| craft-update (Check for updates through GitHub) | UPD.1 | UPD.1 alone; the quit that installs an update runs through upstream's close guard |
| ArtCraft marks in About and Home (v0.23.2) | LIC.1 | Left out: About shows PDF Overlay's own icon and a plain-text credit |
| jpeg-encoder 0.6.1 through craft-libs' image codecs: `(MIT OR Apache-2.0) AND IJG` | The licence allowlist | IJG allowed for this crate only (owner's approval): NOTICE carries "This software is based in part on the work of the Independent JPEG Group.", and `licenses/jpeg-encoder-0.6.1/` its notices, shipped in the Windows zip as `licenses/jpeg-encoder-0.6.1-<file>.txt` (SYNC.18c2) |
| option-ext 0.2.0 (MPL-2.0) and webpki-roots 1.0.11 (CDLA-Permissive-2.0), through craft-libs' settings and font store | The licence allowlist | Each licence allowed for that one crate only (owner's approval, SYNC.18c2): per-crate entries in `about.toml` and `deny.toml` (upstream allows both for every crate); `licenses/option-ext-0.2.0/` carries the MPL text and where its exact source is, `licenses/webpki-roots-1.0.11/` the CDLA text; NOTICE names both, and the Windows zip carries them |

## COMMENTS.1 fallback (inactive)

SYNC.17 trials upstream's comment multi-selection (#3484, as in v0.21.1) in place of COMMENTS.1's
panel-only one, as SYNC.16 did; the owner decides after the consolidated Windows acceptance run
whether to keep it, restore COMMENTS.1 or combine them. Until then COMMENTS.1's UI is kept, not
compiled: `crates/ui-egui/src/tools/comments/comments1_fallback/` (its README lists what is
there) and `crates/ui-egui/tests/it/comments1_fallback.rs` (the COMMENTS.1c panel tests upstream's
model replaces, unchanged), with the small hooks commented out where they were (marked
`COMMENTS.1 fallback (inactive, SYNC.17; f3ccab72)`).

Restoring the panel-only model (R-a). SYNC.17f is where the switch happened, but reverting it is
only the start: upstream's comment code came in with SYNC.17a and later commits build on it.

1. On a new branch from Main, `git revert` SYNC.17f, and resolve by reading `git show f3ccab72`
   (and `ce9ade4b`'s `panels/comments_panel.rs`) hunk by hunk against the current files.
2. Turn off upstream's second model, so `CommentView::also` can never be filled: the Ctrl/Shift
   branch of `card()` in `comments_panel.rs` (back to COMMENTS.1c's `Group`), the canvas ⌘/Ctrl-
   and ⇧-click additions in `tools/comments/input.rs`, the group member pick (`member`, `target`,
   the router's group pick, #4358) or its Delete, the multi-key branch of `delete_selected`, the
   group drag and nudge, `comment_props` applying to the whole selection, the paste selecting
   every copy (select the first), and `control/host.rs`'s `selected_comments` (report the group).
3. Expect conflicts with SYNC.17a's resolutions (`comments_panel.rs`, `input.rs`, `paint.rs`,
   `state.rs`, `automation/src/comments.rs`), SYNC.17g (Collapse/Expand selected: back to `Group`),
   SYNC.17h (the stale-selection guard and its tests: keep both, pointed at `Group` as well),
   SYNC.17b (keep COMMENTS.1c's Spanish rows in the overlay) and any later upstream sync touching
   `CommentView`.
4. Check one model is active: a test that Ctrl+Click and Shift+Click in the panel and on the page
   leave `also` empty, and `git grep -n "\.also\b"` showing no write outside `clear_selection`
   and the slot pruning.
5. Before the PR: `tests/it/comments_selection.rs` as at `ce9ade4b` (the fallback file's tests),
   `group/tests.rs`, the COMMENTS.1a/1b suites in annot, engine and automation, the stale-selection
   tests, upstream's comment tests that still apply (list those dropped), and the usual gates.

Combining instead (R-b) keeps upstream's model and brings back chosen pieces over
`CommentView::selection()`; steps 3 to 5 apply.
