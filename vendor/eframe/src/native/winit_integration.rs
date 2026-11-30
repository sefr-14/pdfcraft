use std::{sync::Arc, time::Instant};

use winit::{
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};

use egui::ViewportId;
#[cfg(feature = "accesskit")]
use egui_winit::accesskit_winit;

/// Returns `true` if the window is invisible or minimized.
///
/// These windows don't receive `RedrawRequested` events on Windows,
/// so they need special handling to keep processing viewport commands.
pub fn is_invisible_or_minimized(window: &Window) -> bool {
    window.is_visible() == Some(false) || window.is_minimized() == Some(true)
}

/// On Mac, a minimized window uses up all CPU:
/// <https://github.com/emilk/egui/issues/325>
///
/// On Windows, an invisible window also uses up all CPU:
/// <https://github.com/emilk/egui/issues/7776>
pub fn sleep_if_invisible_or_minimized(window: Option<&Window>) {
    if window.is_some_and(is_invisible_or_minimized) {
        profiling::scope!("minimized_sleep");
        std::thread::sleep(core::time::Duration::from_millis(10));
    }
}

/// What [`WinitApp::run_ui_and_paint`] runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassMode {
    /// Run [`crate::App::logic`], plus the ui and painting if the viewport is visible.
    Full,

    /// Run only [`crate::App::logic`]: no egui pass and no painting.
    ///
    /// Used when the window was asked to redraw, but the windowing system hasn't let it
    /// (e.g. a Wayland compositor withholding frame callbacks from a hidden window).
    LogicOnly,
}

/// Create an egui context, restoring it from storage if possible.
pub fn create_egui_context(storage: Option<&dyn crate::Storage>) -> egui::Context {
    profiling::function_scope!();

    pub const IS_DESKTOP: bool = cfg!(any(
        target_os = "freebsd",
        target_os = "linux",
        target_os = "macos",
        target_os = "openbsd",
        target_os = "windows",
    ));

    let egui_ctx = egui::Context::default();

    egui_ctx.set_embed_viewports(!IS_DESKTOP);

    egui_ctx.options_mut(|o| {
        // eframe supports multi-pass (Context::request_discard).
        #[expect(clippy::unwrap_used)]
        {
            o.max_passes = 2.try_into().unwrap();
        }
    });

    let memory = crate::native::epi_integration::load_egui_memory(storage).unwrap_or_default();
    egui_ctx.memory_mut(|mem| *mem = memory);

    egui_ctx
}

/// The custom even `eframe` uses with the [`winit`] event loop.
#[derive(Debug)]
pub enum UserEvent {
    /// A repaint is requested.
    RequestRepaint {
        /// What to repaint.
        viewport_id: ViewportId,

        /// When to repaint.
        when: Instant,

        /// What the cumulative pass number was when the repaint was _requested_.
        cumulative_pass_nr: u64,
    },

    /// A request related to [`accesskit`](https://accesskit.dev/).
    #[cfg(feature = "accesskit")]
    AccessKitActionRequest(accesskit_winit::Event),
}

#[cfg(feature = "accesskit")]
impl From<accesskit_winit::Event> for UserEvent {
    fn from(inner: accesskit_winit::Event) -> Self {
        Self::AccessKitActionRequest(inner)
    }
}

pub trait WinitApp {
    fn egui_ctx(&self) -> Option<&egui::Context>;

    fn window(&self, window_id: WindowId) -> Option<Arc<Window>>;

    fn window_id_from_viewport_id(&self, id: ViewportId) -> Option<WindowId>;

    fn save(&mut self);

    fn save_and_destroy(&mut self);

    fn run_ui_and_paint(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        mode: PassMode,
    ) -> crate::Result<EventResult>;

    fn suspended(&mut self, event_loop: &ActiveEventLoop) -> crate::Result<EventResult>;

    fn resumed(&mut self, event_loop: &ActiveEventLoop) -> crate::Result<EventResult>;

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) -> crate::Result<EventResult>;

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: winit::event::WindowEvent,
    ) -> crate::Result<EventResult>;

    #[cfg(feature = "accesskit")]
    fn on_accesskit_event(&mut self, event: accesskit_winit::Event) -> crate::Result<EventResult>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventResult {
    Wait,

    /// Causes a synchronous repaint inside the event handler. This should only
    /// be used in special situations if the window must be repainted while
    /// handling a specific event. This occurs on Windows when handling resizes.
    ///
    /// `RepaintNow` creates a new frame synchronously, and should therefore
    /// only be used for extremely urgent repaints.
    RepaintNow(WindowId),

    /// Queues a repaint for once the event loop handles its next redraw. Exists
    /// so that multiple input events can be handled in one frame. Does not
    /// cause any delay like `RepaintNow`.
    RepaintNext(WindowId),

    RepaintAt(WindowId, Instant),

    /// Causes a save of the client state when the persistence feature is enabled.
    Save,

    /// Starts the process of ending eframe execution whilst allowing for proper
    /// clean up of resources.
    ///
    /// # Warning
    /// This event **must** occur before [`Exit`] to correctly exit eframe code.
    /// If in doubt, return this event.
    ///
    /// [`Exit`]: [EventResult::Exit]
    CloseRequested,

    /// The event loop will exit, now.
    /// The correct circumstance to return this event is in response to a winit "Destroyed" event.
    ///
    /// # Warning
    /// The [`CloseRequested`] **must** occur before this event to ensure that winit
    /// is able to remove any open windows. Otherwise the window(s) will remain open
    /// until the program terminates.
    ///
    /// [`CloseRequested`]: EventResult::CloseRequested
    Exit,
}

/// Whether a platform accessibility client (a screen reader or other assistive technology)
/// is reading the app's accessibility tree, as AccessKit's platform adapter reports it.
static ASSISTIVE_TECHNOLOGY: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// Whether an assistive technology is using this app's accessibility tree now.
///
/// Set when a window's AccessKit adapter is first asked for its tree
/// (`accesskit_winit::WindowEvent::InitialTreeRequested`) and cleared when the platform turns
/// accessibility off (`accesskit_winit::WindowEvent::AccessibilityDeactivated`). Unlike egui's
/// own AccessKit switch ([`egui::Context::enable_accesskit`]), which an app may turn on itself
/// (for testing, say), it follows only the platform. What that means per platform:
/// - Linux (AT-SPI): on while the session's accessibility bus is enabled, off when it is turned
///   off.
/// - Windows (UI Automation): on once any UI Automation or MSAA client asks a window with an
///   adapter for its tree; Windows never says when clients go away, so it stays on.
/// - macOS: on when an accessibility client asks for the tree (when it goes off there has not
///   been checked).
///
/// Always `false` without the `accesskit` feature.
pub fn assistive_technology_active() -> bool {
    ASSISTIVE_TECHNOLOGY.load(core::sync::atomic::Ordering::Relaxed)
}

#[cfg_attr(not(any(feature = "accesskit", test)), expect(dead_code))]
fn note_assistive_technology(active: bool) {
    ASSISTIVE_TECHNOLOGY.store(active, core::sync::atomic::Ordering::Relaxed);
}

/// The windows whose AccessKit adapter is active.
///
/// AccessKit is switched on and off for the whole [`egui::Context`], but each native window
/// has its own adapter, so AccessKit is switched off only when the last active adapter
/// deactivates.
#[cfg(feature = "accesskit")]
#[derive(Default)]
pub(crate) struct ActiveAccessKitWindows(ahash::HashSet<WindowId>);

#[cfg(feature = "accesskit")]
impl ActiveAccessKitWindows {
    /// The adapter of `window_id` became active.
    pub(crate) fn activated(&mut self, window_id: WindowId) {
        self.0.insert(window_id);
    }

    /// The adapter of `window_id` deactivated. Returns `true` when no adapter is active any
    /// more, so AccessKit should be switched off.
    pub(crate) fn deactivated(&mut self, window_id: WindowId) -> bool {
        self.0.remove(&window_id);
        self.0.is_empty()
    }

    /// Forgets the windows for which `is_open` is false. A closed window's adapter is dropped
    /// without reporting a deactivation, so it must not keep AccessKit on.
    pub(crate) fn retain_open(&mut self, is_open: impl Fn(&WindowId) -> bool) {
        self.0.retain(|id| is_open(id));
    }
}

#[cfg(feature = "accesskit")]
pub(crate) fn on_accesskit_window_event(
    egui_winit: &mut egui_winit::State,
    window_id: WindowId,
    event: &accesskit_winit::WindowEvent,
    active_windows: &mut ActiveAccessKitWindows,
) -> EventResult {
    match event {
        accesskit_winit::WindowEvent::InitialTreeRequested => {
            active_windows.activated(window_id);
            egui_winit.egui_ctx().enable_accesskit();
            note_assistive_technology(true);
            // Because we can't provide the initial tree synchronously
            // (because that would require the activation handler to access
            // the same mutable state as the winit event handler), some
            // AccessKit platform adapters will use a placeholder tree
            // until we send the first tree update. To minimize the possible
            // bad effects of that workaround, repaint and send the tree
            // immediately.
            EventResult::RepaintNow(window_id)
        }
        accesskit_winit::WindowEvent::ActionRequested(request) => {
            egui_winit.on_accesskit_action_request(request.clone());
            // As a form of user input, accessibility actions should cause
            // a repaint, but not until the next regular frame.
            EventResult::RepaintNext(window_id)
        }
        accesskit_winit::WindowEvent::AccessibilityDeactivated => {
            if active_windows.deactivated(window_id) {
                egui_winit.egui_ctx().disable_accesskit();
                note_assistive_technology(false);
            }
            // Disabling AccessKit support should have no visible effect,
            // so there's no need to repaint.
            EventResult::Wait
        }
    }
}

#[cfg(test)]
mod assistive_technology_tests {
    use super::{assistive_technology_active, note_assistive_technology};

    /// The flag follows the platform's activation and deactivation, and nothing else.
    #[test]
    fn follows_activation_and_deactivation() {
        note_assistive_technology(false);
        assert!(!assistive_technology_active());
        note_assistive_technology(true);
        assert!(assistive_technology_active());
        note_assistive_technology(false);
        assert!(!assistive_technology_active());
    }
}

#[cfg(all(test, feature = "accesskit"))]
mod tests {
    use super::ActiveAccessKitWindows;
    use winit::window::WindowId;

    fn window(id: u64) -> WindowId {
        WindowId::from(id)
    }

    #[test]
    fn a_single_window_deactivating_switches_accesskit_off() {
        // The root-only case keeps eframe's previous behaviour.
        let mut active = ActiveAccessKitWindows::default();
        active.activated(window(1));
        assert!(active.deactivated(window(1)));
    }

    #[test]
    fn accesskit_stays_on_until_the_last_window_deactivates() {
        let mut active = ActiveAccessKitWindows::default();
        active.activated(window(1));
        active.activated(window(2));
        active.activated(window(3));
        assert!(!active.deactivated(window(2)));
        assert!(!active.deactivated(window(1)));
        assert!(active.deactivated(window(3)));
    }

    #[test]
    fn a_repeated_activation_counts_once() {
        let mut active = ActiveAccessKitWindows::default();
        active.activated(window(1));
        active.activated(window(1));
        assert!(active.deactivated(window(1)));
    }

    #[test]
    fn a_window_that_never_activated_keeps_the_others_on() {
        let mut active = ActiveAccessKitWindows::default();
        active.activated(window(1));
        assert!(!active.deactivated(window(2)));
        assert!(active.deactivated(window(1)));
    }

    #[test]
    fn a_deactivation_with_nothing_active_switches_accesskit_off() {
        let mut active = ActiveAccessKitWindows::default();
        assert!(active.deactivated(window(1)));
    }

    #[test]
    fn a_closed_window_does_not_keep_accesskit_on() {
        let mut active = ActiveAccessKitWindows::default();
        active.activated(window(1));
        active.activated(window(2));
        // Window 2 closes: its adapter is dropped without a deactivation.
        active.retain_open(|id| *id == window(1));
        assert!(active.deactivated(window(1)));
    }

    #[test]
    fn a_window_reactivated_after_deactivation_is_counted_again() {
        let mut active = ActiveAccessKitWindows::default();
        active.activated(window(1));
        active.activated(window(2));
        assert!(!active.deactivated(window(1)));
        assert!(active.deactivated(window(2)));
        active.activated(window(1));
        active.activated(window(2));
        assert!(!active.deactivated(window(2)));
        assert!(active.deactivated(window(1)));
    }
}
