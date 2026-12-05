# Review: `eframe::assistive_technology_active()`

Patch: `eframe/0003-eframe-assistive_technology_active-follows-the-platf.patch` (`48793f3` in the
local egui review clone), on top of 0001 and 0002. `crates/eframe/src/lib.rs` (+4: the export) and
`crates/eframe/src/native/winit_integration.rs` (+47: the flag, its reader, its test).

## What it does

An app cannot tell from egui whether an assistive technology is using it: egui's AccessKit switch
(`Context::is_accesskit_enabled`) is also turned on by the app itself (PDF Overlay's control
channel and its tests do). eframe already receives the platform adapter's own events. The patch
records them in one process-wide `AtomicBool`:

- `accesskit_winit::WindowEvent::InitialTreeRequested` sets it;
- `AccessibilityDeactivated` clears it (patch 0004 then clears it only when the last active window
  deactivates);
- `eframe::assistive_technology_active()` reads it; always `false` without the `accesskit`
  feature or on wasm.

## Review

- **API:** one free function, native only, behind the same `cfg` as `native_window`. Nothing
  existing changes.
- **Platforms:** Linux (AT-SPI) sends both events, so the flag follows the session's
  accessibility switch both ways. Windows (UI Automation) sends activation only, so the flag stays
  on until the process ends; PDF Overlay says so to the user. macOS is not used by the app's
  multi-window code (one window there).
- **Process-wide state:** an `AtomicBool`, not per `Context`. Right for eframe (one event loop per
  process); a second eframe app in one process would share it, which eframe does not support
  anyway. `Relaxed` ordering is enough: a single flag, no data published with it.
- **No `unsafe`, no new dependency.** One unit test (the events set and clear it).
- **Evidence:** Linux, both renderers, the real AT-SPI switch (fallback 12/12); Windows run #57,
  UI Automation reads from a separate client process (10/10 on wgpu and glow, with patch 0004).
  Not tested with a screen reader (deferred by the owner).
