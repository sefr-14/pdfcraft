//! TAB.WINDOW.1 W3: dragging a tab between windows and onto the desktop, through the Window
//! menu's moves.

use egui::{Rect, pos2, vec2};
use egui_kittest::kittest::Queryable;

use super::*;
use crate::multi_window::WindowFrame;
use crate::multi_window::drag::CrossTarget;

/// The app with a, c in the first window and b alone in a second one, and where both windows
/// are: the first at (0, 30) points, 1000×800; the second at (1200, 30), 800×600, each with a
/// strip along its top.
fn two_windows() -> (Harness<'static, PdfCraftApp>, WindowId) {
    let mut h = app_with_tabs();
    let app = h.state_mut();
    let mut host = Host::new(app);
    assert!(app.request_move_tab_to_new_window(1));
    app.show_other_windows(&mut host);
    let id = app.windows.others[0].id;
    app.win.frame = frame(Rect::from_min_size(pos2(0.0, 30.0), vec2(1000.0, 800.0)), 2);
    app.windows.others[0].ui.frame = frame(Rect::from_min_size(pos2(1200.0, 30.0), vec2(800.0, 600.0)), 1);
    (h, id)
}

fn frame(inner: Rect, tabs: usize) -> WindowFrame {
    WindowFrame {
        inner: Some(inner),
        outer: Some(Rect::from_min_max(inner.min - vec2(0.0, 30.0), inner.max)),
        ppp: 1.0,
        strip: Some(Rect::from_min_max(pos2(40.0, 0.0), pos2(inner.width() - 40.0, 37.0))),
        slots: (0..tabs).map(|i| (i, Rect::from_min_size(pos2(40.0 + 100.0 * i as f32, 0.0), vec2(95.0, 37.0)))).collect(),
    }
}

/// Window points in the first window of the desktop point `x`, `y`.
fn from_first(x: f32, y: f32) -> egui::Pos2 {
    pos2(x, y - 30.0)
}

fn drag(app: &mut PdfCraftApp, index: usize, pos: egui::Pos2, released: bool) -> bool {
    let ctx = app.ctx.clone().expect("a context");
    let view = crate::canvas::ViewKey(app.win.views[index].view_key());
    let handled = app.tab_dragged_out(&ctx, index, view, pos, released);
    if released {
        app.apply_window_ops();
    }
    handled
}

fn layout(app: &PdfCraftApp) -> Vec<(WindowKey, Vec<pdfcraft_engine::DocId>)> {
    app.window_uis().into_iter().map(|(key, ui)| (key, ids(&ui.views))).collect()
}

/// Dropped on the other window's strip, the tab goes there where it was let go, as the same tab
/// (its page, zoom and view rotation), and becomes that window's active one.
#[test]
fn a_tab_dropped_on_another_windows_strip_lands_there_as_it_was() {
    let (mut h, id) = two_windows();
    let app = h.state_mut();
    let (a, c, b) = (app.win.views[0].id, app.win.views[1].id, app.windows.others[0].ui.views[0].id);
    app.win.views[1].zoom = 1.75;
    app.win.views[1].rotation = 90;
    let key = app.win.views[1].view_key();
    // Over the second window's strip, before its only tab (b, centre at x 87.5).
    assert!(drag(app, 1, from_first(1200.0 + 60.0, 30.0 + 18.0), false), "the drag is between windows");
    assert_eq!(app.windows.drag.map(|d| d.target), Some(CrossTarget::Strip { window: Some(id), at: 0 }));
    assert!(drag(app, 1, from_first(1200.0 + 60.0, 30.0 + 18.0), true));
    assert_eq!(layout(app), vec![(None, vec![a]), (Some(id), vec![c, b])]);
    let moved = &app.windows.others[0].ui.views[0];
    assert_eq!((moved.view_key(), moved.zoom, moved.rotation), (key, 1.75, 90), "the same tab, as it was");
    assert_eq!(app.windows.others[0].ui.active, Some(0), "the window's active tab");
    assert!(app.windows.drag.is_none());
}

/// Over another window's pages, or over a refused move, letting go changes nothing.
#[test]
fn a_tab_let_go_over_another_windows_pages_stays_where_it_was() {
    let (mut h, id) = two_windows();
    let app = h.state_mut();
    let before = layout(app);
    assert!(drag(app, 1, from_first(1500.0, 400.0), false));
    assert_eq!(app.windows.drag.map(|d| d.target), Some(CrossTarget::Invalid { window: Some(Some(id)), reason: None }));
    assert!(drag(app, 1, from_first(1500.0, 400.0), true));
    assert_eq!(layout(app), before);
    // The first window's last tab can't leave it: refused with the reason, nothing moves.
    let mut h = app_with_tabs();
    let app = h.state_mut();
    let mut host = Host::new(app);
    for _ in 0..2 {
        assert!(app.request_move_tab_to_new_window(1));
        app.show_other_windows(&mut host);
    }
    app.win.frame = frame(Rect::from_min_size(pos2(0.0, 30.0), vec2(1000.0, 800.0)), 1);
    app.windows.others[0].ui.frame = frame(Rect::from_min_size(pos2(1200.0, 30.0), vec2(800.0, 600.0)), 1);
    let before = layout(app);
    assert!(drag(app, 0, from_first(1260.0, 48.0), false));
    assert!(matches!(app.windows.drag.map(|d| d.target), Some(CrossTarget::Invalid { reason: Some(_), .. })));
    assert!(drag(app, 0, from_first(1260.0, 48.0), true));
    assert_eq!(layout(app), before);
    assert!(app.win.toast.is_some(), "the reason is told");
}

/// Let go over the desktop, the tab gets a new window there, with the pointer where it held the
/// tab; a window's only tab doesn't.
#[test]
fn a_tab_let_go_on_the_desktop_gets_a_new_window_under_the_pointer() {
    let (mut h, _id) = two_windows();
    let app = h.state_mut();
    let c = app.win.views[1].id;
    let pos = from_first(300.0, 1000.0);
    assert!(drag(app, 1, pos, false));
    assert_eq!(app.windows.drag.map(|d| d.target), Some(CrossTarget::Desktop { at: pos2(300.0, 1000.0) }));
    assert!(drag(app, 1, pos, true));
    assert_eq!(app.window_count(), 3);
    let new = app.windows.others.last().expect("a new window");
    assert_eq!(ids(&new.ui.views), vec![c]);
    // Placed so the pointer is where it was in the first window: (300, 1000) − (300, 970),
    // unless a monitor the system knows of is there (on Windows the test machine's own): then it
    // is kept inside that monitor's usable area, as every new window is.
    let placed = new.geometry.pos.expect("a position");
    match crate::platform::monitors::monitor_at(pos2(300.0, 1000.0) * app.windows.root_ppp) {
        None => assert!((placed - pos2(0.0, 30.0)).length() < 0.01, "{placed:?}"),
        Some(m) => {
            let ppp = app.windows.root_ppp;
            let work = Rect::from_min_max((m.work.min.to_vec2() / ppp).to_pos2(), (m.work.max.to_vec2() / ppp).to_pos2());
            let r = Rect::from_min_size(placed, new.geometry.size);
            assert!(work.expand(0.5).contains_rect(r), "{r:?} inside {work:?}");
        }
    }
    // The second window's only tab, on the desktop: nothing.
    let mut h = app_with_tabs();
    let app = h.state_mut();
    let mut host = Host::new(app);
    assert!(app.request_move_tab_to_new_window(1));
    app.show_other_windows(&mut host);
    let count = app.window_count();
    app.drawing_window = Some(app.windows.others[0].id);
    std::mem::swap(&mut app.win, &mut app.windows.others[0].ui);
    app.win.frame = frame(Rect::from_min_size(pos2(1200.0, 30.0), vec2(800.0, 600.0)), 1);
    let ctx = app.ctx.clone().unwrap();
    let view = crate::canvas::ViewKey(app.win.views[0].view_key());
    assert!(app.tab_dragged_out(&ctx, 0, view, pos2(-900.0, 900.0), false));
    assert!(matches!(app.windows.drag.map(|d| d.target), Some(CrossTarget::Invalid { window: None, reason: Some(_) })));
    std::mem::swap(&mut app.win, &mut app.windows.others[0].ui);
    app.drawing_window = None;
    app.apply_window_ops();
    assert_eq!(app.window_count(), count);
}

/// No drag between windows with one window ("Keep all documents in one window"), or while a
/// dialog holds the windows (T-3): the window's own drag handles it.
#[test]
fn no_drag_leaves_the_window_in_one_window_mode_or_under_a_dialog() {
    let (mut h, _id) = two_windows();
    let app = h.state_mut();
    let before = layout(app);
    app.keep_one_window = true;
    assert!(!drag(app, 1, from_first(1260.0, 48.0), true));
    app.keep_one_window = false;
    app.dialog = Some(crate::Dialog::About);
    assert!(!drag(app, 1, from_first(1260.0, 48.0), true));
    app.dialog = None;
    app.apply_window_ops();
    assert_eq!(layout(app), before);
}

/// A drag the source window's passes no longer continue (the button let go elsewhere, the tab
/// closed) is forgotten, and no strip keeps its marker.
#[test]
fn a_drag_no_pass_continues_is_forgotten() {
    let (mut h, id) = two_windows();
    let app = h.state_mut();
    assert!(drag(app, 1, from_first(1260.0, 48.0), false));
    app.drawing_window = Some(id);
    assert_eq!(app.cross_drag_marker(), Some(0), "the second window shows where it would land");
    app.drawing_window = None;
    if let Some(d) = app.windows.drag.as_mut() {
        d.pass = 0;
    }
    h.run_steps(3);
    assert!(h.state().windows.drag.is_none());
}

/// How each drag out of a window ended is kept, in order, and reported by `ui.windows`: a drag
/// that makes no window says why (the Windows check `d_detach` reads it). Only endings and the
/// leaving are noted, never every pass, and only the latest are kept.
#[test]
fn how_each_drag_out_of_a_window_ended_is_kept_and_reported() {
    let (mut h, id) = two_windows();
    let app = h.state_mut();
    assert!(app.drag_events().is_empty());
    // Onto the desktop: a new window.
    let pos = from_first(300.0, 1000.0);
    assert!(drag(app, 1, pos, false));
    assert!(drag(app, 1, pos, false));
    assert!(drag(app, 1, pos, true));
    assert_eq!(app.drag_events(), ["left its window", "released: on the desktop"]);
    let _ = id;
    let w = crate::control::Host::windows(&*app);
    assert_eq!(w["drag_events"][1], "released: on the desktop");
    // Let go back over its own window after leaving it: said so.
    let (mut h, _id) = two_windows();
    let app = h.state_mut();
    assert!(drag(app, 1, from_first(300.0, 1000.0), false));
    assert!(!drag(app, 1, from_first(300.0, 300.0), true));
    assert_eq!(app.drag_events(), ["left its window", "released: over its own window"]);
    assert_eq!(app.window_count(), 2, "nothing made");
    // Several windows turned off during the drag.
    assert!(drag(app, 1, from_first(300.0, 1000.0), false));
    app.keep_one_window = true;
    assert!(!drag(app, 1, from_first(300.0, 1000.0), false));
    assert!(!drag(app, 1, from_first(300.0, 1000.0), true));
    assert_eq!(
        &app.drag_events()[2..],
        [
            "left its window",
            "ended: moving tabs between windows became unavailable",
            "released outside its window while moving tabs between windows is unavailable"
        ]
    );
    app.keep_one_window = false;
    // A drag that no pass continues.
    assert!(drag(app, 1, from_first(300.0, 1000.0), false));
    if let Some(d) = app.windows.drag.as_mut() {
        d.pass = 0;
    }
    h.run_steps(3);
    assert_eq!(h.state().drag_events().last(), Some(&"abandoned: the window it came from stopped continuing it"));
    // Only the latest are kept.
    let app = h.state_mut();
    for _ in 0..40 {
        app.note_drag("left its window");
    }
    assert_eq!(app.drag_events().len(), crate::multi_window::drag::DRAG_EVENTS);
}

/// The window's own position not being known when a dragged tab is let go is said too.
#[test]
fn a_tab_let_go_with_its_windows_position_unknown_says_so() {
    let (mut h, _id) = two_windows();
    let app = h.state_mut();
    app.win.frame.inner = None;
    app.win.frame.outer = None;
    assert!(!drag(app, 1, from_first(300.0, 1000.0), true));
    assert_eq!(app.drag_events(), ["released: the window's own position is not known"]);
    assert_eq!(app.window_count(), 2);
}

/// A tab drag in the real strip: press on tab `name`'s centre, move in steps to `to`, and let go
/// when `release`.
fn strip_drag(h: &mut Harness<'static, PdfCraftApp>, name: &str, to: egui::Pos2, release: bool) {
    let from = h.get_by_role_and_label(egui::accesskit::Role::Tab, name).rect().center();
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    for k in 1..=6 {
        h.event(egui::Event::PointerMoved(from.lerp(to, k as f32 / 6.0)));
        h.run_steps(1);
    }
    if release {
        h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
}

/// Diagnostics (Windows run #59): each window counts the presses and releases its passes saw and
/// the passes its strip had a tab dragged, so a drag that does nothing says whether the window
/// saw the button at all; `ui.windows` reports them per window with whether a drag can leave.
#[test]
fn each_window_counts_the_presses_releases_and_tab_drags_it_saw() {
    let mut h = app_with_tabs();
    let before = h.state().win.input_trace;
    let to = h.get_by_role_and_label(egui::accesskit::Role::Tab, "c.pdf").rect().right_center() + egui::vec2(20.0, 0.0);
    strip_drag(&mut h, "a.pdf", to, true);
    let after = h.state().win.input_trace;
    assert_eq!(after.presses, before.presses + 1);
    assert_eq!(after.releases, before.releases + 1);
    assert!(after.tab_drag_passes > before.tab_drag_passes, "{after:?}");
    assert!(!after.down);
    let w = crate::control::Host::windows(h.state());
    assert_eq!(w["windows"][0]["input"]["presses"], after.presses);
    assert_eq!(w["windows"][0]["input"]["cancelled_drag"], false);
    assert_eq!(w["cross_drag_available"], true);
}

/// A drag the window drops because an earlier cancel still holds (that drag's release never
/// seen there: a new press arrives while the window still has the button down) says so, once,
/// instead of doing nothing silently. (An Escape doesn't leave one: egui ends its own drag on
/// Escape, which the strip takes as the drag's end, so only the window losing the keyboard or a
/// dialog can.)
#[test]
fn a_drag_an_earlier_cancel_still_holds_says_so_once() {
    let mut h = app_with_tabs();
    let to = h.get_by_role_and_label(egui::accesskit::Role::Tab, "c.pdf").rect().right_center() + egui::vec2(20.0, 0.0);
    strip_drag(&mut h, "a.pdf", to, false);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().win.cancelled_drag, "egui ends the drag on Escape: nothing is left held");
    strip_drag(&mut h, "a.pdf", to, false);
    h.input_mut().focused = false;
    h.run_steps(1);
    h.input_mut().focused = true;
    h.run_steps(1);
    assert!(h.state().win.cancelled_drag, "losing the keyboard cancels while the button is held");
    assert!(!h.state().drag_events().iter().any(|e| e.starts_with("ignored")), "not within that drag: {:?}", h.state().drag_events());
    // No release reaches this window; the next press starts a new drag, which the cancel holds.
    strip_drag(&mut h, "a.pdf", to, false);
    let held: Vec<_> = h.state().drag_events().iter().filter(|e| e.starts_with("ignored")).collect();
    assert_eq!(held, [&"ignored: an earlier cancel holds until the button is seen let go"], "said once: {:?}", h.state().drag_events());
}
