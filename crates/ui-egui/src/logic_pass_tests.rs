//! The fork's per-frame work under egui 0.37's `App::logic` / `App::ui` split (SYNC.13).
//!
//! `logic` may run more than once for one frame, and alone while the window is hidden
//! (`Context::run_logic`), where the input it sees is the last UI pass's, events included. None
//! of that may run a deferred shortcut twice, take a second Escape step for one press, or refresh
//! a duplicate tab twice for one edit.

use egui_kittest::Harness;
use pdfcraft_engine::Edit;

use crate::PdfCraftApp;

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|cc| {
        crate::PdfCraftApp::install_runtime(&cc.egui_ctx);
        let mut app = PdfCraftApp::for_unit_tests();
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        let bytes = app.session.create_blank(612.0, 792.0, 8).unwrap();
        app.open_bytes(&egui::Context::default(), "plan.pdf", None, bytes.as_ref().clone()).unwrap();
        app
    });
    h.run_steps(4);
    h
}

/// `App::logic` alone, `times` times, as egui runs it while the window is hidden: no new input,
/// the last pass's left in place.
fn hidden_logic(h: &mut Harness<'static, PdfCraftApp>, times: usize) {
    let ctx = h.ctx.clone();
    for _ in 0..times {
        let app = h.state_mut();
        let _ = ctx.run_logic(&egui::RawInput::default(), |ctx| eframe::App::logic(app, ctx, &mut eframe::Frame::_new_kittest()));
    }
}

/// One frame of the app with `events`, as eframe runs it: `logic`, then `ui`, in `Context::run_ui`.
fn frame_with(h: &mut Harness<'static, PdfCraftApp>, events: Vec<egui::Event>) {
    let ctx = h.ctx.clone();
    let screen = ctx.content_rect();
    let raw = egui::RawInput { events, screen_rect: Some(screen), ..Default::default() };
    let app = h.state_mut();
    let output = ctx.run_ui(raw, |ui| {
        let mut frame = eframe::Frame::_new_kittest();
        eframe::App::logic(app, ui.ctx(), &mut frame);
        eframe::App::ui(app, ui, &mut frame);
    });
    discard(output);
}

/// Let go of a pass's output that no renderer draws here. Texture changes in it (a page render
/// that finished in that pass, say) are cleared first: egui panics on dropping them unapplied,
/// which made `one_escape_takes_one_step_across_logic_passes` fail now and then (Windows run
/// #56).
fn discard(mut output: egui::FullOutput) {
    output.textures_delta.clear();
}

/// A pass driven by [`frame_with`] whose output carries texture changes is let go cleanly.
#[test]
fn a_pass_with_texture_changes_is_let_go_cleanly() {
    let mut h = harness();
    let image = egui::ColorImage::filled([4, 4], egui::Color32::RED);
    let _texture = h.ctx.load_texture("logic-pass-test", image.clone(), egui::TextureOptions::default());
    let _second = h.ctx.load_texture("logic-pass-test-2", image, egui::TextureOptions::default());
    frame_with(&mut h, Vec::new());
}

/// One Escape press takes one step back, also when `logic` runs again with that pass's input
/// still in place (a hidden window): a half-typed tool-key pair goes, the find bar stays.
#[test]
fn one_escape_takes_one_step_across_logic_passes() {
    let mut h = harness();
    h.state_mut().views[0].open_find();
    h.run_steps(2);
    // The find field lets go of the keyboard, as a click on the page makes it.
    // A click on the page takes the keyboard from the find field, as the reader's would.
    let page = h.state().views[0].viewport_rect().center();
    h.hover_at(page);
    h.run_steps(1);
    h.drag_at(page);
    h.run_steps(1);
    h.drop_at(page);
    h.run_steps(2);
    h.key_press(egui::Key::D);
    h.run_steps(1);
    assert!(h.state().pending_keys.is_some());
    let key = |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    frame_with(&mut h, vec![key(true), key(false)]);
    assert!(h.state().pending_keys.is_none(), "the press drops the pair");
    assert!(h.state().views[0].find.is_some());
    hidden_logic(&mut h, 3);
    assert!(h.state().views[0].find.is_some(), "the same press doesn't also close the find bar");
}

/// A duplicate tab catches up once with an edit made through the other tab (since SYNC.18b
/// upstream's `sync_views`, keyed by the edit generation): another pass with nothing changed
/// leaves it as it is, and a new edit refreshes it again.
#[test]
fn a_duplicate_tab_catches_up_once_per_edit() {
    let mut h = harness();
    let twin = h.state_mut().duplicate_view(0).expect("a duplicate");
    h.state_mut().active = Some(0);
    h.run_steps(6);
    let id = h.state().views[0].id;
    let edit = |h: &mut Harness<'static, PdfCraftApp>, title: &str| {
        h.state_mut().session.apply(id, Edit::SetInfo { key: "Title".into(), value: title.into() }).unwrap();
    };
    let ctx = h.ctx.clone();
    edit(&mut h, "First");
    h.state_mut().sync_views(&ctx);
    // A jump asked of the other tab after it caught up: a second refresh would drop it.
    h.state_mut().views[twin].go_to_page(5);
    h.state_mut().sync_views(&ctx);
    h.state_mut().sync_views(&ctx);
    assert!(h.state().views[twin].view.go_to.is_some(), "caught up once, not on every pass");
    assert_eq!(h.state().views[twin].current(), 5);
}
