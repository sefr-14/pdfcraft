//! TAB.WINDOW.1 PRD §5: while an assistive technology is in use, every document is kept in one
//! window (the other windows aren't accessible yet), whatever the preference says.

use egui::pos2;
use pdfcraft_engine::Edit;

use super::*;
use crate::CloseRequest;
use crate::multi_window::drag::{CrossDrag, CrossTarget};

/// Tabs a and c in the first window, b alone in a second, unsaved, at its own zoom and page.
fn b_in_its_own_window() -> (Harness<'static, PdfCraftApp>, WindowId) {
    let mut h = app_with_tabs();
    let app = h.state_mut();
    app.win.active = Some(1);
    assert!(app.apply_edit(Edit::RotatePages { pages: vec![0], degrees: 90 }));
    let mut host = Host::new(app);
    assert!(app.request_move_tab_to_new_window(1));
    app.show_other_windows(&mut host);
    let id = app.windows.others[0].id;
    let b = &mut app.windows.others[0].ui.views[0];
    b.zoom = 1.75;
    (h, id)
}

/// Every window's tabs: (view key, document, zoom), in order.
fn tabs(app: &PdfCraftApp) -> Vec<Vec<(u64, DocId, f32)>> {
    app.window_uis().into_iter().map(|(_, ui)| ui.views.iter().map(|v| (v.view_key(), v.id, v.zoom)).collect()).collect()
}

fn pass(app: &mut PdfCraftApp) {
    let mut host = Host::new(app);
    app.show_other_windows(&mut host);
}

/// Detection: with nothing forced, the platform's answer (none in the test harness) is used;
/// forced on, several windows are off with the assistive technology's reason, ahead of the
/// preference's, and the preference itself is left as the user set it.
#[test]
fn an_assistive_technology_turns_several_windows_off_over_the_preference() {
    let mut h = app_with_tabs();
    let app = h.state_mut();
    pass(app);
    assert!(!app.windows.assistive, "the harness has no assistive technology");
    assert_eq!(app.windows_unavailable(), None);
    app.force_assistive = Some(true);
    pass(app);
    assert_eq!(app.windows_unavailable(), Some(ASSISTIVE_REASON));
    assert!(!app.keep_one_window, "the preference is the user's and stays off");
    app.keep_one_window = true;
    assert_eq!(app.windows_unavailable(), Some(ASSISTIVE_REASON), "the reason given is the one that holds");
    app.force_assistive = Some(false);
    pass(app);
    assert!(app.windows_unavailable().is_some_and(|r| r.contains("Keep all documents")), "then the preference's");
}

/// Starting with windows open, every tab comes back to the first window as it was: same views
/// (zoom kept), documents still open, the unsaved edit still unsaved and undoable, and the user
/// is told once.
#[test]
fn windows_open_when_it_starts_are_gathered_without_losing_anything() {
    let (mut h, _id) = b_in_its_own_window();
    let app = h.state_mut();
    let before: Vec<(u64, DocId, f32)> = tabs(app).concat();
    let b = app.windows.others[0].ui.views[0].id;
    app.force_assistive = Some(true);
    pass(app);
    assert_eq!(app.window_count(), 1);
    let after = tabs(app).concat();
    assert_eq!(after.len(), before.len());
    for tab in &before {
        assert!(after.contains(tab), "{tab:?} kept, view and zoom included");
    }
    let doc = app.session.get(b).expect("b still open");
    assert!(doc.dirty, "its edit unsaved still");
    assert!(doc.can_undo().is_some(), "and undoable");
    assert!(toast(app).contains("assistive technology"), "told: {}", toast(app));
    app.win.toast = None;
    pass(app);
    pass(app);
    assert!(app.win.toast.is_none(), "told once");
}

/// While it is in use no tab can leave the first window: the menu command says why, a move asked
/// for just before is not carried out, and no drag can leave.
#[test]
fn no_tab_leaves_the_first_window_while_it_is_in_use() {
    let mut h = app_with_tabs();
    let app = h.state_mut();
    // Asked for, then the assistive technology starts before it is carried out.
    assert!(app.request_move_tab_to_new_window(1));
    app.force_assistive = Some(true);
    pass(app);
    assert_eq!(app.window_count(), 1, "the queued move made no window");
    assert_eq!(app.win.views.len(), 3);
    assert!(!app.request_move_tab_to_new_window(1));
    assert!(toast(app).contains("assistive technology"), "says why: {}", toast(app));
    assert!(!app.cross_drag_available());
    pass(app);
    assert_eq!(app.window_count(), 1);
}

/// A question open about a window's unsaved document holds the gathering: the window and the
/// question stay as they are, still in that window, and nothing leaves the first window
/// meanwhile. Once it is answered (Cancel), the tabs come back, the document still unsaved.
#[test]
fn an_open_question_holds_the_gathering_until_it_is_answered() {
    let (mut h, id) = b_in_its_own_window();
    let app = h.state_mut();
    let b = app.windows.others[0].ui.views[0].id;
    app.request_window_op(WindowOp::Close(Some(id)));
    pass(app);
    assert!(app.close_request.is_some(), "Close Window asks about b");
    assert_eq!(app.dialog_window(), Some(id));
    app.force_assistive = Some(true);
    pass(app);
    pass(app);
    assert_eq!(app.window_count(), 2, "not while the question is open");
    assert_eq!(app.dialog_window(), Some(id), "the question is still in its window");
    assert!(!app.request_move_tab_to_new_window(0), "and nothing leaves the first window");
    // A move queued meanwhile (a drag let go, say) makes no window either.
    let view = crate::canvas::ViewKey(app.win.views[0].view_key());
    app.request_window_op(WindowOp::MoveToNew { from: None, view, geometry: app.new_window_geometry() });
    pass(app);
    assert_eq!(app.window_count(), 2, "no third window while waiting");
    let ctx = app.ctx.clone().unwrap();
    let at = app.dialog_window();
    assert!(app.with_window(at, |a| a.resolve_close(&ctx, None)).is_some());
    assert_eq!(app.close_request, None);
    pass(app);
    assert_eq!(app.window_count(), 1, "answered: gathered");
    assert!(app.win.views.iter().any(|v| v.id == b));
    assert!(app.session.get(b).is_some_and(|d| d.dirty), "b kept, still unsaved");
}

/// Quit asking about a document in another window, when it starts: Quit's question keeps its
/// window, and Don't Save then quits as it would have; nothing is gathered under it.
#[test]
fn quits_question_keeps_its_protection() {
    let (mut h, id) = b_in_its_own_window();
    let app = h.state_mut();
    let ctx = app.ctx.clone().unwrap();
    assert!(!app.request_quit(&ctx));
    assert_eq!(app.close_request, Some(CloseRequest::Quit));
    app.force_assistive = Some(true);
    pass(app);
    assert_eq!(app.window_count(), 2);
    assert_eq!(app.dialog_window(), Some(id), "still asked where b is");
    assert_eq!(app.close_request, Some(CloseRequest::Quit), "the question is not dismissed");
}

/// A tab being dragged between windows holds the gathering too; the drag can't make a window
/// any more, and when it is over the tabs come back.
#[test]
fn a_drag_in_progress_holds_the_gathering_and_makes_no_window() {
    let (mut h, id) = b_in_its_own_window();
    let app = h.state_mut();
    let view = crate::canvas::ViewKey(app.win.views[0].view_key());
    app.windows.drag = Some(CrossDrag { from: None, view, target: CrossTarget::Desktop { at: pos2(10.0, 10.0) }, pass: 0 });
    app.force_assistive = Some(true);
    pass(app);
    assert_eq!(app.window_count(), 2, "not during the drag");
    // The drag lets go over the desktop: refused now.
    app.windows.drag = None;
    app.request_window_op(WindowOp::MoveToNew { from: None, view, geometry: app.new_window_geometry() });
    pass(app);
    assert_eq!(app.window_count(), 1, "no new window, and the second came back");
    assert!(app.windows.others.iter().all(|w| w.id != id));
    assert_eq!(app.win.views.len(), 3);
}

/// When it stops, several windows are allowed again (the preference permitting): the tabs stay
/// where they are, and moving one works.
#[test]
fn when_it_stops_several_windows_are_allowed_again() {
    let (mut h, _id) = b_in_its_own_window();
    let app = h.state_mut();
    app.force_assistive = Some(true);
    pass(app);
    assert_eq!(app.window_count(), 1);
    app.force_assistive = Some(false);
    pass(app);
    assert_eq!(app.windows_unavailable(), None);
    assert_eq!(app.window_count(), 1, "nothing moves back by itself");
    assert!(app.request_move_tab_to_new_window(0));
    pass(app);
    assert_eq!(app.window_count(), 2);
    // And if it starts again, the user is told again.
    app.win.toast = None;
    app.force_assistive = Some(true);
    pass(app);
    assert_eq!(app.window_count(), 1);
    assert!(toast(app).contains("assistive technology"));
}

/// It going on and off from pass to pass loses nothing.
#[test]
fn flapping_on_and_off_loses_nothing() {
    let (mut h, _id) = b_in_its_own_window();
    let app = h.state_mut();
    let docs: Vec<DocId> = {
        let mut d: Vec<DocId> = tabs(app).concat().into_iter().map(|t| t.1).collect();
        d.sort_by_key(|d| d.0);
        d
    };
    for i in 0..10 {
        app.force_assistive = Some(i % 2 == 0);
        pass(app);
        let mut now: Vec<DocId> = tabs(app).concat().into_iter().map(|t| t.1).collect();
        now.sort_by_key(|d| d.0);
        assert_eq!(now, docs, "pass {i}");
    }
}

/// The control channel tells the user's preference and the enforced fallback apart.
#[test]
fn the_control_channel_tells_the_preference_from_the_fallback() {
    let mut h = app_with_tabs();
    let app = h.state_mut();
    app.force_assistive = Some(true);
    pass(app);
    let w = crate::control::Host::windows(&*app);
    assert_eq!(w["available"], false);
    assert_eq!(w["keep_one_window"], false, "the preference");
    assert_eq!(w["assistive_technology"], true);
    assert_eq!(w["one_window_enforced_by"], "assistive_technology");
    let refused = app.control_window_action("ui.window.new", &serde_json::json!({ "window": 1, "tab": 1 })).expect_err("refused");
    assert!(refused.contains("assistive technology") && !refused.contains("keep_one_window"), "{refused}");
    app.force_assistive = Some(false);
    app.keep_one_window = true;
    pass(app);
    let w = crate::control::Host::windows(&*app);
    assert_eq!(w["available"], false);
    assert_eq!(w["keep_one_window"], true);
    assert_eq!(w["one_window_enforced_by"], serde_json::Value::Null, "the user's choice, not enforced");
}
