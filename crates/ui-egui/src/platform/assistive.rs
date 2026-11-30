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
//!   ever reads another window is not seen (that window has no adapter yet). Windows' own
//!   screen-reader flag (`SPI_GETSCREENREADER`) is not used: it can only be read with `unsafe`
//!   code here, Narrator doesn't set it (Microsoft's documentation says so), voice control and
//!   magnifiers don't either, and where it is kept is not documented.
//! - macOS: several windows are off there anyway.
//! - The web: one window.

/// What Preferences says under "Keep all documents in one window" while the fallback holds.
/// Windows never says when an accessibility client goes away, so there it lasts until restart.
pub const FALLBACK_NOTE: &str = if cfg!(target_os = "windows") { NOTE_UNTIL_RESTART } else { NOTE_WHILE_IN_USE };

/// Where the platform says when an assistive technology stops (Linux).
pub const NOTE_WHILE_IN_USE: &str =
    "On while an assistive technology, such as a screen reader, is in use. Your choice here applies again when it isn't.";

/// Where it never says (Windows).
pub const NOTE_UNTIL_RESTART: &str = "On because an assistive technology, such as a screen reader, has used PDF Overlay since it started. Your choice here applies again after PDF Overlay restarts without one.";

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Preferences tells the truth about when the fallback ends: on Windows, which never reports
    /// accessibility going off, only a restart lifts it.
    #[test]
    fn the_note_says_when_the_fallback_ends_on_this_platform() {
        #[cfg(target_os = "windows")]
        assert_eq!(FALLBACK_NOTE, NOTE_UNTIL_RESTART);
        #[cfg(not(target_os = "windows"))]
        assert_eq!(FALLBACK_NOTE, NOTE_WHILE_IN_USE);
        assert!(NOTE_UNTIL_RESTART.contains("restarts"));
        assert!(!NOTE_UNTIL_RESTART.contains("when it isn't"));
    }

    /// The test harness has no accessibility adapter: nothing reports an assistive technology.
    #[test]
    fn nothing_is_reported_without_an_adapter() {
        assert!(!active());
    }
}
