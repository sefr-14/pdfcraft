# Review: an AccessKit adapter for every secondary eframe viewport

Review record for PDF Overlay's TAB.WINDOW.1 (copied from the local egui review clone where it was
written); it is not in storytold/egui, and nothing has been submitted there.

## 1. What this is

| Item | Value |
|---|---|
| Base commit `dda595c` (branch `base-725a39f`) | pristine storytold/egui `725a39fca940f77149ffbb9c58eef405a16997bc`, the rev PDF Overlay pins. It was taken from the cargo git checkout with `git archive` and is byte-identical to it (`diff -rq` reports no differences). |
| `ddc3978` (branch `a11y-secondary-viewports`) | the W0 probe's `w0-spike/a11y-patch/eframe.diff`, applied unchanged. The resulting files are identical to the probe's patched copy in `a11y-patch/eframe/src/native/`. |
| `eead8fc` (branch `a11y-secondary-viewports`, HEAD) | review addition: moves the activation tracking into `ActiveAccessKitWindows` and adds unit tests. No behaviour change. |
| Patches (`git format-patch dda595c..HEAD`) | `patches/0001-eframe-give-secondary-native-viewports-their-own-Acc.patch` and `patches/0002-eframe-isolate-AccessKit-activation-tracking-and-tes.patch` |
| Combined diff | `patches/a11y-secondary-viewports.diff` (3 files, +189 / −10, of which 99 lines are tests) |

## 2. Files and functions touched

All three files are under `crates/eframe/src/native/`. Nothing in `egui`, `egui-winit` or any
other crate changes. egui already builds one AccessKit tree per viewport, and egui-winit already
forwards each viewport's update to its own adapter and routes action requests by window.

**`winit_integration.rs`**
- New `ActiveAccessKitWindows`: the set of windows whose adapter is active, with three methods:
  - `activated`;
  - `deactivated`, which returns true when no window is left active;
  - `retain_open`.
- `on_accesskit_window_event` takes `&mut ActiveAccessKitWindows`:
  - `InitialTreeRequested` records the window, then calls `enable_accesskit()` as before.
  - `AccessibilityDeactivated` calls `disable_accesskit()` only when no window remains active.
- New `#[cfg(all(test, feature = "accesskit"))] mod tests`.

**`wgpu_integration.rs`**
- `SharedState` gets two fields:
  - `accesskit_proxy: Option<EventLoopProxy<UserEvent>>`, which is `None` without the feature;
  - `accesskit_active` (cfg `accesskit`).

  `init_run_state` fills both when it builds `SharedState`.
- `Viewport::initialize_window` gets an `accesskit_proxy: Option<&EventLoopProxy<UserEvent>>`
  parameter. For a non-root viewport it does three things:
  1. builds the window from `self.builder.clone().with_visible(false)`;
  2. calls `egui_winit.init_accesskit(event_loop, &window, proxy)`;
  3. calls `window.set_visible(true)` unless the builder asked for a hidden window.
- These callers pass the proxy:
  - `initialized_all_windows`, for deferred viewports;
  - `render_immediate_viewport`, for immediate viewports.
- `recreate_window` (the root, Android resume) passes `None`.
- `WinitApp::on_accesskit_event` first calls `retain_open`, which drops windows no longer in
  `viewport_from_window`, then passes the set on.

**`glow_integration.rs`**
- `GlutinWindowContext` gets the same two fields.
- `init_run_state` stores the proxy just before the root's existing `init_accesskit` call.
- `GlutinWindowContext::initialize_window` does the same three steps for a non-root viewport whose
  window is being created. It handles both deferred and immediate viewports, because both go
  through it.
- `WinitApp::on_accesskit_event` changes the same way as in wgpu.

## 3. The root window's path is unchanged

- **Root adapter.** The root's adapter is still created only in each `init_run_state`:
  - wgpu: `wgpu_integration.rs:330-333`;
  - glow: `glow_integration.rs:394-409`.

  Neither the `init_accesskit` call nor its surroundings appear in the diff. The glow hunk at the old
  line 387 only adds `glutin.accesskit_proxy = Some(event_loop_proxy.clone());` before the
  unchanged call.
- **Every new branch requires `viewport_id != ViewportId::ROOT`.** This applies to the hidden
  create, `init_accesskit` and `set_visible`:
  - wgpu: `attach_accesskit = accesskit_proxy.is_some() && viewport_id != ViewportId::ROOT`;
  - glow: `attach_accesskit = viewport.window.is_none() && viewport_id != ViewportId::ROOT &&
    self.accesskit_proxy.is_some()`.
- **Root creation.** It keeps its own `with_visible(false)` and show-after-first-frame logic
  (#3631), which the diff does not touch:
  - glow: `GlutinWindowContext::new` creates the root through `initialize_window(ROOT)` while
    `accesskit_proxy` is still `None`;
  - wgpu: `recreate_window` passes `None`.
- **Activation with only the root.** The behaviour is the same as before: any deactivation with no
  other active window switches AccessKit off. Two tests pin this:
  `a_single_window_deactivating_switches_accesskit_off` and
  `a_deactivation_with_nothing_active_switches_accesskit_off`.
- **Hunk headers.** Every hunk in the two integration files falls in one of these places:
  - the struct definitions;
  - the window-creation helpers for non-root viewports (`Viewport::initialize_window`,
    `GlutinWindowContext::initialize_window`);
  - the three callers that pass the proxy;
  - the two `on_accesskit_event` handlers;
  - the `SharedState` / `GlutinWindowContext` initialisers.

  To list them: `git diff dda595c HEAD -- crates/eframe/src/native/{wgpu,glow}_integration.rs |
  grep '^@@'`.

## 4. Lifecycle of a secondary adapter

1. **Open.** The app adds a deferred or immediate viewport. eframe creates its window hidden,
   creates an `egui_winit::State`, and attaches an `accesskit_winit::Adapter` to it with the shared
   event-loop proxy. The window is then shown, unless the builder said `with_visible(false)`, in
   which case it stays hidden until the app shows it. `accesskit_winit` panics if the adapter is
   created for a visible window (`accesskit_winit-0.34.1/src/lib.rs:197-200`), so this order is
   required.
2. **Activation.** When an assistive technology asks for the tree, the adapter sends
   `InitialTreeRequested` for that window. The window is recorded, `enable_accesskit()` turns trees
   on for the whole context (if they are not on already), and the viewport repaints at once.
3. **Updates.** Each viewport pass produces its own `accesskit_update`, which egui-winit hands to
   that window's adapter. Action requests come back through the adapter, by window id, to that
   viewport's `State`.
4. **Deactivation.** `AccessibilityDeactivated` removes the window. AccessKit is switched off only
   when no window remains.
   - Only `accesskit_unix` delivers deactivation. It deactivates every adapter when
     `org.a11y.Status.IsEnabled` goes false.
   - The Windows and macOS platform layers in `accesskit_winit` 0.34.1 ignore the deactivation
     handler.
5. **Close.** The viewport, its `State` and its adapter are dropped. Dropping an `accesskit_unix`
   adapter sends `RemoveAdapter` and no deactivation. eframe removes the window from
   `viewport_from_window`, and the next AccessKit event's `retain_open` forgets it, so a closed
   window never keeps AccessKit on.

## 5. Risks per platform

**Linux X11 (observed).** The probe ran on Xvfb with a private AT-SPI bus, both renderers, a
pyatspi dump, root plus A plus B (`w0-spike/a11y-patch/runs/patched/`):
- three top-level windows, each with its own widgets;
- correct after B closed and C opened;
- an empty application list after `IsEnabled=false`;
- all three windows back after `IsEnabled=true`.

Regressions against the unpatched build (`runs/base` and `runs/patched`, `results.txt`): the only
differences are frame counters and the order of a hash map in a log line.

With `accesskit_atspi_common` 0.21.0, a second adapter panicked at `adapter.rs:463`
(`runs/patched-crash/`). The fix is in `accesskit_unix` 0.24.1 and `accesskit_atspi_common`
0.21.1, which PDF Overlay's lockfile change (branch `claude/accesskit-deps`) brings in. **This
eframe patch must not ship without that dependency update.** Note that this review repository's
own `Cargo.lock` still has `accesskit_atspi_common` 0.21.0. For PDF Overlay only PDF Overlay's
lockfile matters.

**Linux Wayland (not run).**
- winit ignores `with_visible(false)` on Wayland, and `Window::is_visible()` returns `None`. The
  adapter's visibility check therefore cannot fire, and the window maps on its first buffer commit.
  The root has the same property today.
- Not observed: whether Orca follows focus between Wayland toplevels.
- In this container, glow without the `wayland` feature failed only because `wayland-sys` could
  not find pkg-config / libwayland. That is an environment issue unrelated to the patch.

**Windows UIA (not run).**
- `accesskit_windows` subclasses each HWND and answers `WM_GETOBJECT` per window, so activation is
  per window. A screen reader may activate only the windows it visits; that is correct with the
  counting.
- Deactivation is never delivered on Windows. AccessKit stays on once activated, as it did before.
- Risk to verify:
  - the window is shown right after the adapter is attached;
  - closing a secondary while Narrator or NVDA is reading it;
  - both renderers.
- In PDF Overlay's dependency graph for the Windows target, `cargo check` of `accesskit_winit`
  succeeded. The patched eframe has not been compiled for Windows.

**macOS NSAccessibility / KVO (not run).**
- Each window gets an `accesskit_macos` `SubclassingAdapter` on its view.
- `accesskit_macos` 0.27.2 (#835) fully drops the subclassing adapter when it detects KVO on the
  view. Without it, a KVO-observed window can misbehave when the adapter is dropped, and the
  secondary windows are where adapters are now created and dropped repeatedly. PDF Overlay's
  lockfile change includes 0.27.2.
- In PDF Overlay's graph, `cargo check` of `accesskit_winit` for `aarch64-apple-darwin`
  succeeded. Nothing has been run on macOS.

**On every platform.**
- **Window-created hooks.** The storytold fork's `viewport_hooks::window_created` now sees a
  secondary window while it is still hidden, as it already did for the root. PDF Overlay `Main`
  does not implement the hooks.
- **Window flash.** A secondary window is shown before its first frame, as before the patch. This
  differs from #8810 (§6).
- **Duplicate root ids.** Each tree uses the same `accesskit_root_id()`. That is fine because each
  adapter is a separate tree.

## 6. Relation to upstream egui #8810 and #8785

**How they were read.**
- `gh api` and `curl https://api.github.com/...` were refused in this session (HTTP 403, repository
  not enabled for this session).
- `add_repo` was denied.
- The public git refs were readable with `git ls-remote` and `git fetch` into a scratch bare
  repository, so the comparison below is from the actual PR commits. The PR's state, review
  comments and CI status could not be read.

| PR | Head | Base | Content |
|---|---|---|---|
| #8810 "Give child viewports an AccessKit adapter in eframe" | `e2728d9ca000d6b0fb58399e3ca1d6ce381975a4` | upstream main `fc9d66d` (after 0.37.0) | eframe `wgpu_integration.rs` and `glow_integration.rs`, +89 / −8 |
| #8785 "Label the AccessKit root node with the viewport title" | `d4b803b8ff96fd9c7ebbd712d129faf424bfac28` | same base | `egui/src/context.rs` +5, plus a kittest test |

Neither PR is in upstream `main` as of `9c20804` (2026-11-17).

**What #8810 shares with this patch.**
- Child windows of both renderers are created with `with_visible(false)`.
- `init_accesskit` is called for every non-root viewport, deferred and immediate.
- The event-loop proxy is kept in `SharedState` / `GlutinWindowContext`.
- The root's path is untouched.
- A builder that says `with_visible(false)` stays hidden.

**Differences.**

1. **When the window is shown.**
   - #8810 adds `show_after_first_paint` to both `Viewport` structs and shows the window after its
     first painted frame, in `run_ui_and_paint` and in `render_immediate_viewport`, exactly like
     the root (#3631). That also removes the white flash of new child windows.
   - This patch shows the window right after attaching the adapter, before any paint, as children
     were shown before.
   - #8810's way is better and consistent with the root. Its extra risk: a child that is never
     painted is never shown. Today the root relies on the same mechanism.
2. **Activation counting.**
   - #8810 has none: any window's `AccessibilityDeactivated` calls `disable_accesskit()`.
   - With the current AccessKit platform layers, this makes no observable difference. Deactivation
     is delivered only on Unix, where `IsEnabled=false` deactivates every adapter at once, and a
     dropped adapter reports nothing.
   - The counting here is defensive, against a future backend with per-window deactivation. It
     costs one hash set and a `retain` per AccessKit event.
3. **Proxy typing.**
   - #8810 stores a `#[cfg(feature = "accesskit")] EventLoopProxy<UserEvent>`.
   - This patch stores `Option<EventLoopProxy<UserEvent>>` without a cfg (wgpu fills it with
     `cfg!(feature = "accesskit").then(...)`).
   - #8810's form is tidier.
4. **Glow coverage.** Equal: both handle deferred and immediate glow viewports through
   `GlutinWindowContext::initialize_window`. #8810 also adds the show-after-paint step to glow's
   `render_immediate_viewport`.
5. **Fit with the pinned fork.** #8810 does not apply cleanly to `725a39f`. `git apply --reject`
   rejected 3 of its 29 hunks:
   - wgpu `Viewport::initialize_window`, where the fork adds a `viewport_hooks::with(...)` line next
     to `create_window`;
   - the show-after-paint hunk in wgpu's `render_immediate_viewport`;
   - the same hunk in glow's `render_immediate_viewport`.

   All three are context conflicts, simple to port by hand.

#8785 is complementary and orthogonal. It names each window's AccessKit root after the viewport
title, which matters on Linux, where the probe's AT-SPI frames had an empty name (`[frame] ''`).
With per-window adapters, it is what lets a screen reader tell PDF Overlay's windows apart.

**Recommendation.**
- Adopt #8810's version as the base, to stay on upstream's path and get the first-paint show, and
  port it onto `725a39f` (three hand-resolved hunks).
- Keep the activation counting only if the owner wants the defensive behaviour. It would be better
  proposed upstream as its own small PR, with these unit tests, than kept as a fork-only delta.
- Also take #8785.
- Before switching, re-run the Linux probe (§7) against the #8810 port, because the probe validated
  only this patch.
- If #8810 is closed or stalls upstream, this patch (two commits) is a working alternative.

## 7. Tests

**Run here (Linux x86_64, egui toolchain 1.95.0, separate target dir):**

| Command | Result |
|---|---|
| `cargo fmt -p eframe --check` | clean |
| `cargo check --locked -p eframe --no-default-features --features default_fonts,accesskit,glow,wgpu,x11,wayland` | ok |
| `… --features default_fonts,glow,wgpu,x11` (no accesskit) | ok |
| `… --features default_fonts,accesskit,wgpu,x11` | ok |
| `… --features default_fonts,accesskit,glow,x11,wayland` | ok |
| `… --features default_fonts,accesskit,glow,x11` | fails in the `wayland-sys` build script (no libwayland pkg-config here; environment, not the patch) |
| `cargo test --locked -p eframe --lib --no-default-features --features default_fonts,accesskit,glow,x11,wayland` | 33 passed, 0 failed (7 new `native::winit_integration::tests::*`) |
| `cargo clippy --locked -p eframe --all-targets --no-default-features --features default_fonts,accesskit,glow,wgpu,x11,wayland -- -D warnings` | clean |

**Proof that the tests fail without the fix.**
- With `deactivated` returning `true` unconditionally (eframe's pre-patch rule), 3 of the 7 tests
  fail:
  - `accesskit_stays_on_until_the_last_window_deactivates`;
  - `a_window_that_never_activated_keeps_the_others_on`;
  - `a_window_reactivated_after_deactivation_is_counted_again`.

  The 4 that pass are the root-behaviour tests and two that are true under either rule.
- With `retain_open` made a no-op, `a_closed_window_does_not_keep_accesskit_on` fails.
- Both mutations were reverted.

**Not unit-testable here.** The hidden-create → `init_accesskit` → show sequence needs a real
window and event loop. egui's test setup (kittest) has no native window or adapter. It is covered
by the probe and by the manual procedures below.

**Linux (the W0 probe's own scripts, not published; with Xvfb, dbus,
at-spi-bus-launcher and pyatspi):**
1. Build the spike against the patched eframe (`a11y-patch/` shim, `[patch.crates-io] eframe`).
2. Run `xvfb-run -a -s "-screen 0 1920x1080x24" a11y/a11ymw.sh <wgpu|glow> <outdir>`. Expect:
   - at t1, three top-level frames (root, A, B), each with its label, entry and toggle (the root
     also has its push button);
   - at t2, root, A and C (after B closed and C opened);
   - at t3, no applications (after `IsEnabled=false`);
   - at t4, three frames again;
   - `spike rc=0` and no panic in `*.stderr`.
3. Run `xvfb-run -a a11y/h1-at.sh <wgpu|glow> <outdir>`. The root close re-homes S into the root
   window, and the screen-reader view follows.
4. Run `a11y-patch/regress.sh <bin dir> <outdir>`, then compare `results.txt` with
   `a11y-patch/runs/base/results.txt`. Only counters and ordering may differ.
5. Repeat step 2 with `accesskit_atspi_common` 0.21.0 to see the known crash, which confirms the
   dependency update is still needed.

**Windows 10/11, x64, wgpu and glow (not run).**
1. Start Narrator (Ctrl+Win+Enter). Open the root and two secondary windows.
2. Alt+Tab into each window. Narrator announces the window and reads its widgets with
   Caps Lock+arrows.
3. Activate a button in a secondary window by keyboard and check that the action reaches that
   viewport.
4. Close a secondary while Narrator is reading it. Expect no crash, and the root still readable.
5. Open a new secondary. It is readable.
6. Repeat steps 1-5 with NVDA.
7. Accessibility Insights for Windows (or Inspect.exe) shows one UIA tree per HWND.
8. Watch for a missing window, or a window that appears without content.

**macOS 14 or later (not run).**
1. VoiceOver (Cmd+F5). Move between windows with VO+F2 / Cmd+`.
2. Each window's elements are reachable with VO+arrows, and VO+Space activates them in the right
   window.
3. Close a secondary while VoiceOver focuses it. Expect no crash, and the root still readable.
4. Repeat with Accessibility Inspector, checking the hierarchy per window.
5. With `accesskit_macos` 0.27.2, also check a window that another process observes by KVO, if one
   can be arranged. Otherwise rely on AccessKit's #835 test.

**Wayland (not run).** Run the same as Linux, under a Wayland compositor (for example `weston
--backend=headless` with the probe's AT-SPI setup), plus Orca by hand.
