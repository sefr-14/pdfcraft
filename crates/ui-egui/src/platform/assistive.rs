//! Whether an assistive technology (a screen reader, voice control, a magnifier reading the
//! interface…) is using the app: TAB.WINDOW.1 PRD §5 keeps every document in one window then,
//! as only the first window is accessible yet.
//!
//! The signal is the platform's own: AccessKit's adapter for the first window is activated when
//! an accessibility client asks for its tree, and deactivated when the platform turns
//! accessibility off (`eframe::assistive_technology_active`). It is not a guess from running
//! processes, and the app's own use of AccessKit (the control channel) doesn't count.
//! - Linux (AT-SPI): on while the session's accessibility bus is enabled, off when it is
//!   turned off.
//! - Windows (UI Automation): on once any accessibility client asks the first window; Windows
//!   never says when clients go away, so it stays on until the app restarts. A client that only
//!   ever reads another window is not seen (that window has no adapter yet).
//! - macOS: several windows are off there anyway.
//! - The web: one window.

/// Whether the platform says an assistive technology is using the app now.
pub fn active() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        eframe::assistive_technology_active()
    }
    #[cfg(target_arch = "wasm32")]
    {
        false
    }
}
