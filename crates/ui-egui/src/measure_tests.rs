//! Measuring (this fork, OV10) with real pointer events in real frames: what a click keeps, what
//! it says when it keeps nothing, and what it snaps to, in a tab, a duplicate tab and tiles.

use std::collections::HashSet;
use std::sync::Arc;

use egui::{Pos2, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::{DocId, Session, measure::PageUnit, measure::snap::SnapKind};

use crate::measure_ui::{Snapper, Tool};
use crate::{PdfCraftApp, QuickTool, ViewLayout};

/// Three lines: (50, 50)–(350, 50), (50, 50)–(50, 250) and (200, 150)–(260, 150).
const LINES: &str = "0 G 2 w 50 50 m 350 50 l S 50 50 m 50 250 l S 200 150 m 260 150 l S";

/// A 400 × 300 pt page drawing `content`, with `catalog` and `page` keys and `objects` added.
fn pdf(catalog: &str, page: &str, objects: &str, content: &str) -> Vec<u8> {
    format!(
        "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R {catalog} >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Contents 4 0 R {page} >> endobj\n\
         4 0 obj << /Length {} >> stream\n{content}\nendstream endobj\n{objects}\
         trailer << /Root 1 0 R >>\n%%EOF",
        content.len()
    )
    .into_bytes()
}

fn plain() -> Vec<u8> {
    pdf("", "", "", LINES)
}

/// `plain()` with a page viewport whose `/Measure` is `measure`.
fn with_scale(measure: &str) -> Vec<u8> {
    pdf("", &format!("/VP [<< /Type /Viewport /BBox [0 0 400 300] /Measure << /Type /Measure {measure} >> >>]"), "", LINES)
}

fn harness_with(width: f32, setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(width, 1000.0)).build_eframe(move |cc| {
        crate::PdfCraftApp::install_runtime(&cc.egui_ctx);
        let mut app = PdfCraftApp::for_unit_tests();
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        setup(&mut app);
        app
    });
    h.run_steps(6);
    h
}

fn harness(bytes: Vec<u8>) -> (Harness<'static, PdfCraftApp>, DocId) {
    let h = harness_with(1600.0, move |app| {
        app.open_bytes(&egui::Context::default(), "plan.pdf", None, bytes).unwrap();
    });
    let id = h.state().views[0].id;
    (h, id)
}

/// Pick a tool as the Measure panel's buttons do (which work whatever the command's state).
fn tool(h: &mut Harness<'static, PdfCraftApp>, t: Tool) {
    let app = h.state_mut();
    app.left = crate::LeftPanel::Tool("measure");
    app.set_left_open(true);
    app.quick_tool = QuickTool::Measure(t);
    h.run_steps(3);
}

/// Screen position of user-space point (`x`, `y`) on page 1 of view `view`.
fn at(h: &Harness<'static, PdfCraftApp>, view: usize, x: f32, y: f32) -> Pos2 {
    let app = h.state();
    let v = &app.views[view];
    let r = v.page_screen_rect(0).expect("page on screen");
    let info = &app.session.get(v.id).unwrap().info.pages[0];
    let [vx, vy] = info.user_to_view(x, y);
    let p = pos2(r.left() + vx / info.width * r.width(), r.top() + vy / info.height * r.height());
    // A click outside the document area tests nothing (an earlier rotated-page probe did that).
    assert!(v.viewport_rect().contains(p), "({x}, {y}) is at {p:?}, outside the document area {:?}", v.viewport_rect());
    p
}

fn button(h: &mut Harness<'static, PdfCraftApp>, pos: Pos2, pressed: bool) {
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
}

/// Hover `p` until the page's lines have been read for snapping.
fn settle(h: &mut Harness<'static, PdfCraftApp>, p: Pos2) {
    h.hover_at(p);
    h.run_steps(1);
    for _ in 0..500 {
        h.run_steps(1);
        if h.state_mut().views.iter_mut().all(|v| !v.session.measure.snapping_loading()) {
            // A frame that uses the lines (the worker may have finished after the last one).
            h.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("snapping never finished loading");
}

/// Press at `from`, hold for `frames` frames (a quarter second each), release at `to`.
fn press_release(h: &mut Harness<'static, PdfCraftApp>, from: Pos2, to: Pos2, frames: usize) {
    settle(h, from);
    button(h, from, true);
    for k in 1..=frames {
        h.hover_at(from + (to - from) * (k as f32 / frames as f32));
        h.run_steps(1);
    }
    button(h, to, false);
    h.run_steps(3);
}

fn click(h: &mut Harness<'static, PdfCraftApp>, p: Pos2) {
    press_release(h, p, p, 1);
}

fn click_at(h: &mut Harness<'static, PdfCraftApp>, view: usize, x: f32, y: f32) {
    let p = at(h, view, x, y);
    click(h, p);
}

fn settle_at(h: &mut Harness<'static, PdfCraftApp>, view: usize, x: f32, y: f32) {
    let p = at(h, view, x, y);
    settle(h, p);
}

fn listing(h: &Harness<'static, PdfCraftApp>, id: DocId) -> pdfcraft_engine::measure::Listing {
    h.state().session.get(id).unwrap().measurements().unwrap()
}

fn kept(h: &Harness<'static, PdfCraftApp>, id: DocId) -> usize {
    listing(h, id).measurements.len()
}

/// The drawing scale's page side in points: it is kept in its page unit (upstream's ratio, "1 mm =
/// 50 mm"), so a calibration's two clicks read back as the distance between them.
fn drawing_pt(h: &Harness<'static, PdfCraftApp>) -> f64 {
    let app = h.state();
    let m = &app.views[0].session.measure;
    m.drawing_points * crate::measure_ui::page_unit_of(m.page_unit, &m.unit, app.units).points()
}

fn says(h: &Harness<'static, PdfCraftApp>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

fn close(a: [f64; 2], b: [f64; 2], within: f64) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= within
}

#[test]
fn the_second_click_keeps_a_distance_that_undo_delete_and_save_handle() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    let (a, b) = (at(&h, 0, 100.0, 100.0), at(&h, 0, 300.0, 200.0));
    click(&mut h, a);
    assert_eq!((kept(&h, id), h.state().views[0].session.measure.points.len()), (0, 1));
    let read = h.state().views[0].session.measure.lines_read;
    assert_eq!(read, 1);
    click(&mut h, b);
    let saved = listing(&h, id);
    let [m] = saved.measurements.as_slice() else { panic!("{saved:?}") };
    let points = &m.points;
    assert!(close(points[0], [100.0, 100.0], 1.0) && close(points[1], [300.0, 200.0], 1.0), "{points:?}");
    assert!(m.reading.value > 0.0);
    let app = h.state();
    assert!(app.session.get(id).unwrap().dirty, "the measurement is an edit");
    assert!(app.views[0].session.measure.points.is_empty() && app.views[0].session.measure.notice.is_none());
    // The measurement doesn't change the drawing, so its lines aren't read again (and the next
    // click isn't held up while they would be).
    assert_eq!(app.views[0].session.measure.lines_read, read);

    assert!(h.state_mut().execute(&egui::Context::default(), "edit.undo"));
    h.run_steps(2);
    assert_eq!(kept(&h, id), 0);
    assert!(h.state_mut().execute(&egui::Context::default(), "edit.redo"));
    h.run_steps(2);
    assert_eq!(kept(&h, id), 1);

    // Save, then reopen: the same measurement, value and caption.
    let bytes = h.state_mut().session.save_bytes(id).unwrap();
    let mut session = Session::new();
    let reopened = session.open("plan.pdf", None, Arc::new(bytes.as_ref().clone()), None).unwrap();
    let again = session.get(reopened).unwrap().measurements().unwrap();
    assert_eq!(again.measurements, saved.measurements);

    // Select it in the panel's list, then Delete.
    // The panel scrolls, and the list sits below the drawing scale (MEASURE.1): bring it into
    // view, letting the scroll animation finish.
    let row = format!("Page 1: {} ", m.reading.label);
    // The panel scrolls with the wheel over it (the craft scroll view, not egui's).
    let over = h.get_by_label("Snap to drawing").rect().center();
    h.hover_at(over);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    h.run_steps(10);
    h.get_by_label(&row).click();
    h.run_steps(3);
    assert_eq!(h.state().quick_tool, QuickTool::Select);
    let away = at(&h, 0, 380.0, 280.0);
    h.hover_at(away);
    h.key_press(egui::Key::Delete);
    h.run_steps(3);
    assert_eq!(kept(&h, id), 0, "Delete removes a selected measurement");
}

#[test]
fn a_slow_or_drifting_second_click_still_finishes_the_distance() {
    for (name, frames, drift) in [("held for a second", 4, 0.0), ("moved 8 px while pressed", 2, 8.0)] {
        let (mut h, id) = harness(plain());
        tool(&mut h, Tool::Distance);
        click_at(&mut h, 0, 100.0, 100.0);
        let b = at(&h, 0, 300.0, 200.0);
        press_release(&mut h, b, b + egui::vec2(drift, 0.0), frames);
        assert_eq!(kept(&h, id), 1, "{name}");
        // The point is where the button came up.
        let end = listing(&h, id).measurements[0].points[1];
        let pixels = f64::from(h.state().views[0].page_screen_rect(0).unwrap().width()) / 400.0;
        assert!(close(end, [300.0 + f64::from(drift) / pixels, 200.0], 1.0), "{name}: {end:?}");
    }
}

#[test]
fn a_second_click_on_the_first_point_says_to_click_another() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    // Both clicks snap onto the end of the bottom line.
    click_at(&mut h, 0, 351.0, 51.0);
    click_at(&mut h, 0, 349.0, 49.5);
    assert_eq!((kept(&h, id), h.state().views[0].session.measure.points.len()), (0, 1));
    assert!(says(&h, "Click a different point"));
    click_at(&mut h, 0, 300.0, 200.0);
    assert_eq!(kept(&h, id), 1);
    assert!(!says(&h, "Click a different point"));
}

#[test]
fn a_drawing_scale_that_cant_be_read_is_explained_and_feet_and_inches_are_read() {
    let fraction =
        "/Subtype /RL /R (1 in = 1 in) /X [<< /U (in) /C 0.0138889 /D 16 /F /F >>] /D [<< /U (in) /C 1 /D 16 /F /F >>] /A [<< /U (sq in) /C 1 >>]";
    // Since SYNC.18a (upstream #7115) fractional inches are read: the measurement is kept and
    // labelled as the file says, in sixteenths of an inch (200 pt is 2.78 in, 2 3/4 in).
    let (mut h, id) = harness(with_scale(fraction));
    tool(&mut h, Tool::Distance);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 100.0);
    let label = listing(&h, id).measurements.first().map(|m| m.reading.label.clone());
    assert!(label.as_deref().is_some_and(|l| l.contains("2 3/4") && l.contains("in")), "fractional inches: {label:?}");
    assert!(!says(&h, "drawing scale PDF Overlay can't read"), "fractional inches are read");
    // A scale that still can't be read: geospatial.
    let (name, measure) = ("geospatial", "/Subtype /GEO");
    let (mut h, id) = harness(with_scale(measure));
    tool(&mut h, Tool::Distance);
    click_at(&mut h, 0, 100.0, 100.0);
    assert_eq!((kept(&h, id), h.state().views[0].session.measure.points.len()), (0, 0), "{name}");
    assert!(says(&h, "drawing scale PDF Overlay can't read"), "{name}: nothing said");
    // Calibrating sets a scale: it isn't stopped by the one it replaces.
    tool(&mut h, Tool::Calibrate);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 100.0);
    assert!((drawing_pt(&h) - 200.0).abs() < 1.0, "{name}");
    // An Acrobat-style architectural scale, 1 in = 4 ft, in feet and inches.
    let (mut h, id) = harness(with_scale(
        "/Subtype /RL /R (1 in = 4 ft) /X [<< /U (ft) /C 0.0555556 /D 1 /F /D >> << /U (in) /C 12 /D 8 /F /F >>] \
         /D [<< /U (ft) /C 1 /D 1 /F /D >> << /U (in) /C 12 /D 8 /F /F >>] /A [<< /U (sq ft) /C 1 /D 100 >>]",
    ));
    tool(&mut h, Tool::Distance);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 200.0);
    let label = listing(&h, id).measurements.first().map(|m| m.reading.label.clone());
    // 223.6 pt is 12.42 ft.
    assert!(label.as_deref().is_some_and(|l| l.starts_with("12'-") && l.ends_with('"')), "{label:?}");
}

#[test]
fn a_pdf_that_forbids_comments_measures_but_says_nothing_is_kept() {
    let restricted = {
        let mut s = Session::new();
        let id = s.open("plan.pdf", None, Arc::new(plain()), None).unwrap();
        let p = pdfcraft_engine::Protection {
            permissions_password: Some("owner".into()),
            changes: pdfcraft_engine::Changes::None,
            ..pdfcraft_engine::Protection::default()
        };
        s.apply(id, pdfcraft_engine::Edit::Protect(p)).unwrap();
        s.save_bytes(id).unwrap().as_ref().clone()
    };
    let (mut h, id) = harness(restricted);
    assert!(!h.state().session.get(id).unwrap().allows_annotation());
    tool(&mut h, Tool::Distance);
    settle_at(&mut h, 0, 100.0, 100.0);
    assert!(says(&h, "doesn't allow comments"), "said before the first click");
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 200.0);
    let app = h.state();
    assert_eq!(kept(&h, id), 0);
    assert!(!app.session.get(id).unwrap().dirty);
    let reading = app.views[0].session.measure.reading.as_ref().expect("the reading stays");
    assert!(reading.value > 0.0);
    assert!(says(&h, "doesn't allow comments"));
}

#[test]
fn the_snap_target_shows_before_the_first_point_with_every_tool() {
    for t in [Tool::Distance, Tool::Perimeter, Tool::Area, Tool::Calibrate] {
        let (mut h, id) = harness(plain());
        tool(&mut h, t);
        settle_at(&mut h, 0, 351.0, 51.0);
        let m = &h.state().views[0].session.measure;
        assert!(m.points.is_empty());
        assert_eq!(m.snapped, Some(([350.0, 50.0], SnapKind::Endpoint)), "{t:?}");
        assert!(h.query_by_label("Endpoint").is_some(), "{t:?}: the target is named before the first point");
        click_at(&mut h, 0, 351.0, 51.0);
        assert_eq!(h.state().views[0].session.measure.points, vec![[350.0, 50.0]], "{t:?}: the first point snaps");
        click_at(&mut h, 0, 51.5, 249.0);
        match t {
            Tool::Distance => assert_eq!(listing(&h, id).measurements[0].points, vec![[350.0, 50.0], [50.0, 250.0]]),
            Tool::Calibrate => assert!((drawing_pt(&h) - 300f64.hypot(200.0)).abs() < 1e-9),
            _ => assert_eq!(h.state().views[0].session.measure.points, vec![[350.0, 50.0], [50.0, 250.0]], "{t:?}"),
        }
    }
}

#[test]
fn no_point_is_placed_while_the_drawing_is_read_for_snapping() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    let hold = |h: &mut Harness<'static, PdfCraftApp>| {
        let app = h.state_mut();
        let doc = app.session.get(id).unwrap();
        app.views[0].session.measure.hold_snapping(doc, 0)
    };
    let tx = hold(&mut h);
    let p = at(&h, 0, 351.0, 51.0);
    h.hover_at(p);
    h.run_steps(2);
    assert!(h.state_mut().views[0].session.measure.snapping_loading());
    assert!(says(&h, "Reading the drawing for snapping"));
    button(&mut h, p, true);
    h.run_steps(1);
    button(&mut h, p, false);
    h.run_steps(3);
    // The release waited (half a second) for lines that never came: no point, and it says why.
    assert!(h.state().views[0].session.measure.points.is_empty(), "no unsnapped point while loading");
    assert_eq!(h.state().views[0].session.measure.click_waits, 1);
    assert!(says(&h, "Reading the drawing for snapping"));
    // The lines arrive: the same click snaps.
    let bytes = h.state().session.get(id).unwrap().bytes.clone();
    tx.send(Snapper::read(bytes, None, 0, &HashSet::new())).unwrap();
    click(&mut h, p);
    assert_eq!(h.state().views[0].session.measure.points, vec![[350.0, 50.0]]);
    assert!(!says(&h, "Reading the drawing for snapping"));
    assert_eq!(kept(&h, id), 0);

    // Snap to drawing off is the way around a slow sheet: the click lands where it is.
    h.state_mut().views[0].session.measure.cancel();
    let _held = hold(&mut h);
    h.state_mut().views[0].session.measure.snap_enabled = false;
    button(&mut h, p, true);
    h.run_steps(1);
    button(&mut h, p, false);
    h.run_steps(3);
    let points = h.state().views[0].session.measure.points.clone();
    assert!(points.len() == 1 && close(points[0], [351.0, 51.0], 1.0) && points[0] != [350.0, 50.0], "{points:?}");
    assert_eq!(h.state().views[0].session.measure.click_waits, 1, "with snapping off nothing waits");
}

/// Windows build #22: the control channel's click (one hover frame, then press and release in
/// the next) came before the worker had read the page's lines, and was lost, because frames run
/// back to back. A worker 100 ms behind stands in for the slow runner, deterministically.
#[test]
fn a_click_while_the_lines_load_waits_for_them() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    let tx = {
        let app = h.state_mut();
        let doc = app.session.get(id).unwrap();
        app.views[0].session.measure.hold_snapping(doc, 0)
    };
    let bytes = h.state().session.get(id).unwrap().bytes.clone();
    let slow = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let _ = tx.send(Snapper::read(bytes, None, 0, &HashSet::new()));
    });
    let p = at(&h, 0, 351.0, 51.0);
    h.hover_at(p);
    h.run_steps(1);
    // The press alone places nothing, so it doesn't wait.
    button(&mut h, p, true);
    h.run_steps(1);
    assert_eq!((h.state().views[0].session.measure.click_waits, h.state().views[0].session.measure.points.len()), (0, 0));
    // The release does: it waits for the lines once and lands snapped, in its own frame.
    button(&mut h, p, false);
    h.run_steps(1);
    let m = &h.state().views[0].session.measure;
    assert_eq!(m.points, vec![[350.0, 50.0]], "the click is placed, snapped, in its own frame");
    assert_eq!(m.click_waits, 1);
    h.run_steps(3);
    assert_eq!(h.state().views[0].session.measure.click_waits, 1, "nothing else waits once the lines are in");
    slow.join().unwrap();
}

#[test]
fn hidden_layers_and_dense_sheets_snap_as_they_are_shown() {
    // A line in a layer, (100, 220)–(150, 220).
    let layered = pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /ON [5 0 R] >> >>",
        "/Resources << /Properties << /L1 5 0 R >> >>",
        "5 0 obj << /Type /OCG /Name (Grid) >> endobj\n",
        &format!("{LINES}\n/OC /L1 BDC 100 220 m 150 220 l S EMC"),
    );
    let (mut h, id) = harness(layered);
    tool(&mut h, Tool::Distance);
    let end = at(&h, 0, 150.5, 220.5);
    settle(&mut h, end);
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([150.0, 220.0], SnapKind::Endpoint)));
    assert!(h.state_mut().session.set_layer_visible(id, 0, false));
    settle(&mut h, end);
    assert_eq!(h.state().views[0].session.measure.snapped, None, "a hidden layer's line isn't snapped to");

    // 25,000 short segments first, then the line to snap to: past the 20,000 segments the
    // measuring snapper reads.
    let mut dense = String::from("0 G 0.1 w\n");
    for i in 0..25_000u32 {
        let (x, y) = (300.0 + f64::from(i % 160) * 0.5, 200.0 + f64::from(i / 160) * 0.5);
        dense.push_str(&format!("{x} {y} m {} {y} l\n", x + 0.2));
    }
    dense.push_str("S 2 w 100 100 m 160 100 l S");
    let (mut h, _) = harness(pdf("", "", "", &dense));
    tool(&mut h, Tool::Distance);
    settle_at(&mut h, 0, 160.5, 100.5);
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([160.0, 100.0], SnapKind::Endpoint)));
}

#[test]
fn a_duplicate_tab_and_a_tile_keep_their_measurements() {
    let mut h = harness_with(1600.0, |app| {
        app.open_bytes(&egui::Context::default(), "plan.pdf", None, plain()).unwrap();
        app.duplicate_view(0);
    });
    assert_eq!(h.state().views.len(), 2);
    let view = h.state().active.unwrap();
    let id = h.state().views[view].id;
    tool(&mut h, Tool::Distance);
    click_at(&mut h, view, 100.0, 100.0);
    click_at(&mut h, view, 300.0, 200.0);
    assert_eq!(kept(&h, id), 1, "the duplicate tab keeps it");

    let mut h = harness_with(2600.0, |app| {
        app.open_bytes(&egui::Context::default(), "plan.pdf", None, plain()).unwrap();
        app.open_bytes(&egui::Context::default(), "detail.pdf", None, plain()).unwrap();
        app.set_view_layout(ViewLayout::Tiles);
        app.active = Some(0);
    });
    let (first, second) = (h.state().views[0].id, h.state().views[1].id);
    tool(&mut h, Tool::Distance);
    // A press in the tile that isn't active only picks it (tile_view.rs, D1).
    click_at(&mut h, 1, 100.0, 100.0);
    assert_eq!((h.state().active, h.state().views[1].session.measure.points.len()), (Some(1), 0));
    click_at(&mut h, 1, 100.0, 100.0);
    click_at(&mut h, 1, 300.0, 200.0);
    h.run_steps(3);
    assert_eq!((kept(&h, first), kept(&h, second)), (0, 1), "a tile keeps its own measurement");
}

/// The known-distance field for feet and inches (showing what was typed or converted).
fn feet_field<'a>(h: &'a Harness<'static, PdfCraftApp>, shown: &'a str) -> egui_kittest::Node<'a> {
    h.query_all_by(|n| n.value().as_deref() == Some(shown) && n.role() == egui::accesskit::Role::TextInput)
        .next()
        .unwrap_or_else(|| panic!("no feet-and-inches field showing {shown:?}"))
}

fn type_feet(h: &mut Harness<'static, PdfCraftApp>, text: &str) {
    let shown = h.state().views[0].session.measure.known_text.clone();
    feet_field(h, &shown).click();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    feet_field(h, &shown).type_text(text);
    h.run_steps(2);
    assert_eq!(h.state().views[0].session.measure.known_text, text);
}

/// Scrolls the Measure panel with the wheel until the node labelled `label` is inside the window
/// (the panel is taller than the window; craft's scroll view doesn't follow `scroll_to_me`).
fn reveal(h: &mut Harness<'static, PdfCraftApp>, label: &str) {
    for _ in 0..40 {
        let window = h.ctx.content_rect();
        let rect = h.get_by_label(label).rect();
        if window.contains_rect(rect) {
            return;
        }
        let dy = if rect.max.y > window.max.y { -150.0 } else { 150.0 };
        h.hover_at(egui::pos2(150.0, window.center().y));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Unknown,
        });
        h.run_steps(4);
    }
    panic!("{label:?} never scrolled into the window");
}

fn pick_unit(h: &mut Harness<'static, PdfCraftApp>, from: &str, to: &str) {
    // Nothing read in the background changes the panel between finding the list and clicking it.
    for _ in 0..500 {
        if h.state_mut().views.iter_mut().all(|v| !v.session.measure.snapping_loading()) {
            break;
        }
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.get_by_value(from).click();
    h.run_steps(2);
    assert!(h.query_by_label(to).is_some(), "the unit list didn't open from {from:?}");
    h.get_by_label(to).click();
    h.run_steps(2);
}

#[test]
fn calibrating_in_feet_and_inches_from_the_panel() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Calibrate);
    // Both ends of the bottom line, snapped: 300 pt apart.
    click_at(&mut h, 0, 50.5, 50.5);
    click_at(&mut h, 0, 349.5, 50.5);
    assert!((drawing_pt(&h) - 300.0).abs() < 1e-9);
    assert!(says(&h, "Type the real distance between the two points"));
    assert!(
        h.query_all_by(|n| n.is_focused() && n.role() == egui::accesskit::Role::SpinButton).next().is_some(),
        "the known distance takes the keyboard"
    );
    assert!(!says(&h, "All pages"), "a scale is set per page or region");

    // Inches to feet and inches: the 1 in the page started with is converted, not reset.
    pick_unit(&mut h, "Inches (in)", "Feet and inches (ft-in)");
    let m = &h.state().views[0].session.measure;
    assert!(m.feet_inches && m.unit == "ft" && m.known_text == "0'-1\"", "{} {}", m.unit, m.known_text);
    assert!(says(&h, "Nearest 1/8 inch"));
    type_feet(&mut h, "100'-0\"");
    assert!((h.state().views[0].session.measure.real_distance - 100.0).abs() < 1e-12);
    let read = h.state().views[0].session.measure.lines_read;
    reveal(&mut h, "Apply scale");
    h.get_by_label("Apply scale").click();
    h.run_steps(3);
    let scale = h.state().session.get(id).unwrap().measurement_scale(0, [100.0, 100.0]).unwrap();
    assert_eq!((scale.unit.as_str(), scale.feet_inches), ("ft", Some(8)));
    assert!(!says(&h, "Type the real distance between the two points"));

    // 200 pt at 300 pt = 100 ft is 66'-8".
    tool(&mut h, Tool::Distance);
    click_at(&mut h, 0, 50.5, 50.5);
    click_at(&mut h, 0, 50.5, 249.5);
    let listed = listing(&h, id);
    assert_eq!(listed.measurements[0].reading.label, "66'-8\"");
    // The new scale is used at once, and the page's lines weren't read again for it.
    assert_eq!(h.state().views[0].session.measure.lines_read, read);
    let bytes = h.state_mut().session.save_bytes(id).unwrap();
    let mut session = Session::new();
    let reopened = session.open("plan.pdf", None, Arc::new(bytes.as_ref().clone()), None).unwrap();
    let again = session.get(reopened).unwrap().measurements().unwrap();
    assert_eq!((again.measurements[0].reading.label.as_str(), again.unsupported.len()), ("66'-8\"", 0));

    // What isn't a length is said and not applied.
    type_feet(&mut h, "twelve feet");
    assert!(says(&h, "Type a length such as"));
    let edits = h.state().session.get(id).unwrap().edit_generation();
    reveal(&mut h, "Apply scale");
    h.get_by_label("Apply scale").click();
    h.run_steps(3);
    assert_eq!(h.state().session.get(id).unwrap().edit_generation(), edits, "no scale from the last length that could be read");
    type_feet(&mut h, "12' 6\"");
    assert!((h.state().views[0].session.measure.real_distance - 12.5).abs() < 1e-12);

    // Feet and inches to metres keeps the scale: 12.5 ft is 3.81 m.
    pick_unit(&mut h, "Feet and inches (ft-in)", "Meters (m)");
    let m = &h.state().views[0].session.measure;
    assert!(!m.feet_inches && m.unit == "m" && (m.real_distance - 3.81).abs() < 1e-9, "{} {}", m.unit, m.real_distance);
    assert!(!says(&h, "Nearest 1/8 inch"), "decimals again");
    // Custom keeps the label as it is, to type another.
    pick_unit(&mut h, "Meters (m)", "Custom");
    let m = &h.state().views[0].session.measure;
    assert!(m.custom_unit && m.unit == "m");
    assert!(h.query_all_by_value("m").next().is_some(), "the unit is typed in");
}

/// H3 of the "nothing was kept" report: page dictionaries a little out of the ordinary keep the
/// measurement too.
#[test]
fn unusual_annotation_arrays_and_rotated_pages_keep_the_measurement() {
    for (name, page, objects) in [
        ("an annotation written inline in /Annots", "/Annots [<< /Type /Annot /Subtype /Square /Rect [10 10 20 20] >>]", ""),
        ("an indirect /Annots array", "/Annots 5 0 R", "5 0 obj [] endobj\n"),
        ("/Rotate 90", "/Rotate 90", ""),
        ("/Rotate 270 and a crop box", "/Rotate 270 /CropBox [20 10 380 290]", ""),
    ] {
        let (mut h, id) = harness(pdf("", page, objects, LINES));
        // A turned page stands taller than the window at the default zoom: show all of it.
        h.state_mut().set_option(&egui::Context::default(), "zoom", "100").unwrap();
        h.run_steps(3);
        tool(&mut h, Tool::Distance);
        click_at(&mut h, 0, 100.0, 100.0);
        click_at(&mut h, 0, 300.0, 200.0);
        let listed = listing(&h, id);
        assert_eq!(listed.measurements.len(), 1, "{name}: {listed:?}");
        let points = &listed.measurements[0].points;
        // Points are listed in displayed coordinates; their distance doesn't depend on the turn.
        let shown = (points[1][0] - points[0][0]).hypot(points[1][1] - points[0][1]);
        assert!((shown - 200f64.hypot(100.0)).abs() < 1.5, "{name}: {points:?}");
    }
}

// ── Escape: one step back per press (this fork, OV11) ───────────────────────────────────────

fn escape(h: &mut Harness<'static, PdfCraftApp>) {
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
}

/// Nothing was edited: no change to save and no undo step.
fn untouched(h: &Harness<'static, PdfCraftApp>, id: DocId) {
    let doc = h.state().session.get(id).unwrap();
    assert!(!doc.dirty, "Escape changed the document");
    assert_eq!(doc.can_undo(), None, "Escape added an undo step");
}

#[test]
fn escape_cancels_the_points_in_progress_then_leaves_the_tool() {
    for (t, points) in [(Tool::Distance, 1), (Tool::Perimeter, 3), (Tool::Area, 3)] {
        let (mut h, id) = harness(plain());
        tool(&mut h, t);
        for (x, y) in [(100.0, 100.0), (300.0, 200.0), (300.0, 100.0)].into_iter().take(points) {
            click_at(&mut h, 0, x, y);
        }
        assert_eq!(h.state().views[0].session.measure.points.len(), points, "{t:?}");
        escape(&mut h);
        let app = h.state();
        assert!(app.views[0].session.measure.points.is_empty() && app.views[0].session.measure.reading.is_none(), "{t:?}: the first press cancels");
        assert_eq!(app.quick_tool, QuickTool::Measure(t), "{t:?}: the first press keeps the tool");
        assert_eq!(kept(&h, id), 0, "{t:?}: nothing is kept");
        untouched(&h, id);
        escape(&mut h);
        assert_eq!(h.state().quick_tool, QuickTool::Select, "{t:?}: the second press leaves the idle tool");
        untouched(&h, id);
    }
}

#[test]
fn escape_after_a_measurement_leaves_the_tool_and_keeps_the_measurement() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 200.0);
    assert_eq!(kept(&h, id), 1);
    escape(&mut h);
    assert_eq!(h.state().quick_tool, QuickTool::Select);
    assert_eq!(kept(&h, id), 1, "the measurement stays");
}

#[test]
fn escape_cancels_a_pending_calibration_and_puts_the_scale_fields_back() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Calibrate);
    let before = {
        let m = &h.state().views[0].session.measure;
        (m.drawing_points, m.real_distance, m.unit.clone(), m.known_text.clone(), m.page_unit)
    };
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 100.0);
    let m = &h.state().views[0].session.measure;
    assert!(m.calibrating() && m.points.is_empty(), "two clicks ask for the known distance");
    assert!((drawing_pt(&h) - 200.0).abs() < 1.0, "{}", m.drawing_points);
    // The known-distance field takes the keyboard; Escape there is the calibration's own step.
    assert!(h.ctx.memory(|mem| mem.focused()).is_some(), "the known-distance field has the keyboard");
    escape(&mut h);
    let m = &h.state().views[0].session.measure;
    assert!(!m.calibrating(), "the first press cancels the calibration");
    assert_eq!((m.drawing_points, m.real_distance, m.unit.clone(), m.known_text.clone(), m.page_unit), before, "the fields are back");
    assert_eq!(h.state().quick_tool, QuickTool::Measure(Tool::Calibrate), "the tool stays for the next press");
    untouched(&h, id);
    escape(&mut h);
    assert_eq!(h.state().quick_tool, QuickTool::Select);

    // Without the field focused (clicked away to the page's margin), the same single step.
    tool(&mut h, Tool::Calibrate);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 100.0);
    h.ctx.memory_mut(|mem| mem.stop_text_input());
    h.run_steps(2);
    escape(&mut h);
    assert!(!h.state().views[0].session.measure.calibrating());
    assert_eq!(h.state().quick_tool, QuickTool::Measure(Tool::Calibrate));
    untouched(&h, id);
}

#[test]
fn a_pending_calibration_is_not_taken_for_points_in_progress() {
    // A first point of a new pair while the known distance is still asked for: the points go
    // first, the calibration with the next press, the tool with the one after.
    let (mut h, _) = harness(plain());
    tool(&mut h, Tool::Calibrate);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 100.0);
    h.ctx.memory_mut(|mem| mem.stop_text_input());
    click_at(&mut h, 0, 100.0, 200.0);
    let m = &h.state().views[0].session.measure;
    assert!(m.calibrating() && m.points.len() == 1);
    escape(&mut h);
    let m = &h.state().views[0].session.measure;
    assert!(m.calibrating() && m.points.is_empty(), "the points first");
    escape(&mut h);
    assert!(!h.state().views[0].session.measure.calibrating(), "then the calibration");
    assert_eq!(h.state().quick_tool, QuickTool::Measure(Tool::Calibrate));
    escape(&mut h);
    assert_eq!(h.state().quick_tool, QuickTool::Select);
}

#[test]
fn escape_in_a_measure_panel_field_only_leaves_the_field() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Perimeter);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 200.0);
    // The panel's Label field takes the keyboard, as a click on it gives it.
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Label").click();
    h.run_steps(2);
    assert!(h.ctx.egui_wants_keyboard_input(), "the Label field has the keyboard");
    escape(&mut h);
    assert_eq!(h.state().views[0].session.measure.points.len(), 2, "the perimeter in progress stays");
    assert_eq!(h.state().quick_tool, QuickTool::Measure(Tool::Perimeter));
    let field_focused = craft::ui::runtime::focus::focused_rec(&h.ctx).is_some_and(|rec| craft::ui::runtime::focus::takes_letters(&rec.stop.keys));
    assert!(!field_focused, "the field let go of the keyboard");
    escape(&mut h);
    assert!(h.state().views[0].session.measure.points.is_empty(), "the next press cancels it");
    untouched(&h, id);
}

#[test]
fn one_escape_never_also_closes_the_find_bar_or_full_screen() {
    let (mut h, id) = harness(plain());
    let steps = |h: &Harness<'static, PdfCraftApp>| {
        let app = h.state();
        (app.views[0].session.measure.points.len(), app.views[0].find.is_some(), app.quick_tool, app.full_screen())
    };
    // Measuring with the find bar open: the points, then the find bar, then the tool.
    tool(&mut h, Tool::Distance);
    h.state_mut().views[0].find = Some(Default::default());
    h.run_steps(3);
    click_at(&mut h, 0, 100.0, 100.0);
    assert_eq!(steps(&h), (1, true, QuickTool::Measure(Tool::Distance), false));
    escape(&mut h);
    assert_eq!(steps(&h), (0, true, QuickTool::Measure(Tool::Distance), false), "the points only");
    escape(&mut h);
    assert_eq!(steps(&h), (0, false, QuickTool::Measure(Tool::Distance), false), "then the find bar");
    escape(&mut h);
    assert_eq!(steps(&h), (0, false, QuickTool::Select, false), "then the tool");

    // Full screen hides the tools and selects Select there, giving the tool back on leaving
    // (upstream, review on #2070), so nothing is measured in it. With the find bar open, one
    // press closes the find bar and the next leaves full screen, never both at once.
    tool(&mut h, Tool::Distance);
    h.state_mut().views[0].find = Some(Default::default());
    h.state_mut().set_full_screen(true);
    h.run_steps(3);
    assert_eq!(steps(&h), (0, true, QuickTool::Select, true));
    escape(&mut h);
    assert_eq!(steps(&h), (0, false, QuickTool::Select, true), "the find bar only");
    escape(&mut h);
    assert_eq!(steps(&h), (0, false, QuickTool::Measure(Tool::Distance), false), "then full screen, the tool back");
    untouched(&h, id);
}

#[test]
fn escape_for_a_dialog_the_palette_or_the_wizard_keeps_the_points() {
    for over in ["dialog", "palette", "wizard"] {
        let (mut h, id) = harness(plain());
        tool(&mut h, Tool::Distance);
        click_at(&mut h, 0, 100.0, 100.0);
        match over {
            "dialog" => h.state_mut().open_preferences(),
            "palette" => h.state_mut().palette_open = true,
            _ => h.state_mut().overlay_open(),
        }
        h.run_steps(4);
        if over == "wizard" {
            // The pointer over the wizard's window, which covers the page.
            let r = h.ctx.memory(|mem| mem.area_rect(crate::overlay_ui::wizard_id())).expect("the wizard is shown");
            h.hover_at(r.center());
            h.run_steps(2);
        }
        escape(&mut h);
        let app = h.state();
        assert_eq!(app.views[0].session.measure.points.len(), 1, "{over}: Escape there leaves the measurement alone");
        assert_eq!(app.quick_tool, QuickTool::Measure(Tool::Distance), "{over}");
        match over {
            "dialog" => assert!(!app.modal_open(), "the dialog closes"),
            "palette" => assert!(!app.palette_open, "the palette closes"),
            _ => {}
        }
        untouched(&h, id);
    }
}

#[test]
fn the_wizard_over_the_page_doesnt_drive_the_measure_tool() {
    let (mut h, _) = harness(plain());
    tool(&mut h, Tool::Distance);
    // The middle of the line from (200, 150) to (260, 150): a snap target while nothing covers it.
    let p = at(&h, 0, 230.0, 150.0);
    settle(&mut h, p);
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([230.0, 150.0], SnapKind::Midpoint)));
    h.state_mut().overlay_open();
    h.run_steps(4);
    let r = h.ctx.memory(|mem| mem.area_rect(crate::overlay_ui::wizard_id())).expect("the wizard is shown");
    assert!(r.contains(p), "the wizard covers that point");
    h.hover_at(p + egui::vec2(0.5, 0.0));
    h.run_steps(3);
    assert_eq!(h.state().views[0].session.measure.snapped, None, "no snap target through the wizard");
}

#[test]
fn escape_in_an_inactive_tile_leaves_its_measurement_alone() {
    let mut h = harness_with(2600.0, |app| {
        app.open_bytes(&egui::Context::default(), "plan.pdf", None, plain()).unwrap();
        app.open_bytes(&egui::Context::default(), "detail.pdf", None, plain()).unwrap();
        app.set_view_layout(ViewLayout::Tiles);
        app.active = Some(0);
    });
    tool(&mut h, Tool::Perimeter);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 200.0);
    h.state_mut().active = Some(1);
    h.run_steps(2);
    escape(&mut h);
    assert_eq!(h.state().views[0].session.measure.points.len(), 2, "the inactive tile keeps its perimeter");
    assert_eq!(h.state().quick_tool, QuickTool::Select, "the active tile had nothing to cancel");
}

#[test]
fn backspace_removes_a_vertex_and_never_a_selected_comment_too() {
    let annot = "5 0 obj << /Type /Annot /Subtype /Square /Rect [300 200 360 260] /C [1 0 0] >> endobj\n";
    let (mut h, id) = harness(pdf("", "/Annots [5 0 R]", annot, LINES));
    tool(&mut h, Tool::Perimeter);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 50.0);
    // A comment selected meanwhile (a right-click selects one with any tool).
    h.state_mut().views[0].session.comments.select_only((0, 0));
    h.key_press(egui::Key::Backspace);
    h.run_steps(3);
    assert_eq!(h.state().views[0].session.measure.points.len(), 1, "Backspace removed the last vertex");
    assert_eq!(h.state().session.get(id).unwrap().info.annotations.len(), 1, "and not the comment");
    untouched(&h, id);
    // Picking a measuring tool leaves no comment selected for a later Backspace to delete.
    h.state_mut().views[0].session.comments.select_only((0, 0));
    h.state_mut().execute(&egui::Context::default(), "measure.distance");
    h.run_steps(2);
    assert_eq!(h.state().views[0].session.comments.primary(), None);
}

/// An open menu takes Escape first, as upstream does since #3535: the menu closes and the
/// points stay; the next press cancels them (SYNC.10b, where the two Escape rules meet).
#[test]
fn escape_closes_an_open_menu_before_the_points() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    click_at(&mut h, 0, 100.0, 100.0);
    h.get_by_label("Page display").click();
    h.run_steps(3);
    // The craft menu is not an egui popup: its rows show it open.
    assert!(h.query_by_label("Thin lines").is_some(), "the rail's Page display menu is open");
    escape(&mut h);
    assert!(h.query_by_label("Thin lines").is_none(), "the menu closed");
    assert_eq!(h.state().views[0].session.measure.points.len(), 1, "and the points stay");
    escape(&mut h);
    assert!(h.state().views[0].session.measure.points.is_empty(), "the next press cancels them");
    assert_eq!(h.state().quick_tool, QuickTool::Measure(Tool::Distance));
    untouched(&h, id);
}

/// Upstream's ratio (the page side in a page unit) with this fork's feet and inches and Escape
/// (SYNC.10b): a calibration's page side is in the picked page unit, Escape gives the page unit
/// back with the other fields, and the scale applied is a centimetre ratio shown in feet and
/// inches.
#[test]
fn a_centimetre_ratio_calibrated_in_feet_and_inches_escape_then_apply() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Calibrate);
    pick_unit(&mut h, "Inches (in)", "Feet and inches (ft-in)");
    h.state_mut().views[0].session.measure.page_unit = Some(PageUnit::Cm);
    h.run_steps(2);
    let fields = |h: &Harness<'static, PdfCraftApp>| {
        let m = &h.state().views[0].session.measure;
        (m.drawing_points, m.real_distance, m.unit.clone(), m.feet_inches, m.page_unit)
    };
    let before = fields(&h);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 100.0);
    let cm = 72.0 / 2.54;
    assert!((h.state().views[0].session.measure.drawing_points - 200.0 / cm).abs() < 0.05, "200 pt in centimetres");
    // Inches picked for the page side meanwhile: Escape gives the centimetres back too.
    h.state_mut().views[0].session.measure.page_unit = Some(PageUnit::In);
    escape(&mut h);
    assert!(!h.state().views[0].session.measure.calibrating());
    assert_eq!(fields(&h), before, "every field back, the page unit included");
    // Calibrate again and apply: 200 pt is 50 ft, a centimetre ratio shown in feet and inches.
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 100.0);
    type_feet(&mut h, "50'-0\"");
    reveal(&mut h, "Apply scale");
    h.get_by_label("Apply scale").click();
    h.run_steps(3);
    let scale = h.state().session.get(id).unwrap().measurement_scale(0, [100.0, 100.0]).unwrap();
    assert_eq!((scale.unit.as_str(), scale.feet_inches), ("ft", Some(8)));
    assert!(scale.ratio.contains(" cm = "), "{}", scale.ratio);
    tool(&mut h, Tool::Distance);
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 100.0);
    assert_eq!(listing(&h, id).measurements[0].reading.label, "50'-0\"");
}

/// A typed 1:N keeps the unit system (this fork, MEASURE.2; upstream's field switched to metres):
/// in feet and inches one inch of paper is N inches, written in feet and inches. A Custom unit has
/// no system and still becomes metres, or the next Apply would read its label as the unit (SYNC.11).
#[test]
fn a_typed_ratio_keeps_imperial_units_and_a_custom_unit_becomes_metres() {
    let mut m = crate::measure_ui::MeasureView::default();
    (m.feet_inches, m.unit) = (true, "ft".into());
    assert!(crate::measure_ui::set_ratio(&mut m, 48.0));
    assert!(m.feet_inches && !m.custom_unit);
    assert_eq!((m.unit.as_str(), m.page_unit, m.drawing_points), ("ft", Some(PageUnit::In), 1.0));
    assert!((m.real_distance - 4.0).abs() < 1e-12, "{}", m.real_distance);
    assert_eq!((m.known_text.as_str(), m.ratio_text.as_str()), ("4'-0\"", "1:48"));

    let mut m = crate::measure_ui::MeasureView::default();
    (m.custom_unit, m.unit) = (true, "ft".into());
    assert!(crate::measure_ui::set_ratio(&mut m, 50.0));
    assert!(!m.feet_inches && !m.custom_unit);
    assert_eq!((m.unit.as_str(), m.page_unit, m.drawing_points), ("m", Some(PageUnit::Mm), 1.0));
    assert!((m.real_distance - 0.05).abs() < 1e-12, "{}", m.real_distance);
    assert_eq!(m.ratio_text, "1:50");
}

/// The drawing scale reads as one equation, each side labelled above its value (MEASURE.1), on
/// two rows in a panel too narrow for one.
#[test]
fn the_scale_equation_labels_both_sides() {
    let (mut h, _) = harness(plain());
    tool(&mut h, Tool::Distance);
    // Each value is named by its label (screen readers say "Drawing distance, 1"), and the label
    // is drawn above it.
    let (drawing, drawing_value) = (
        h.query_all_by_value("Drawing distance").map(|n| n.rect()).reduce(|a, b| a.union(b)).expect("Drawing distance"),
        h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Drawing distance").rect(),
    );
    let (actual, actual_value) = (
        h.query_all_by_value("Actual distance").map(|n| n.rect()).reduce(|a, b| a.union(b)).expect("Actual distance"),
        h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Actual distance").rect(),
    );
    assert!(drawing_value.min.y >= drawing.max.y - 1.0, "{drawing:?} above {drawing_value:?}");
    assert!(actual_value.min.y >= actual.max.y - 1.0, "{actual:?} above {actual_value:?}");
    let panel = h.state().views[0].viewport_rect().left();
    if panel - drawing.min.x < 420.0 {
        assert!(actual.min.y >= drawing_value.max.y - 1.0, "two rows in a narrow panel: {drawing_value:?} {actual:?}");
    } else {
        assert!((actual.min.y - drawing.min.y).abs() < 1.0, "one row in a wide panel");
    }
}

/// Picking another actual unit converts the actual distance only: the scale stays the same
/// (MEASURE.1; the page side used to follow the unit, so 1 in = 1 in became 1 mm = 25.4 mm).
#[test]
fn switching_the_actual_unit_keeps_the_physical_scale() {
    let (mut h, _) = harness(plain());
    tool(&mut h, Tool::Distance);
    assert_eq!(h.state().views[0].session.measure.ratio_text, "1:1");
    for (from, to) in [("Inches (in)", "Millimeters (mm)"), ("Millimeters (mm)", "Centimeters (cm)"), ("Centimeters (cm)", "Meters (m)")] {
        pick_unit(&mut h, from, to);
        assert_eq!(h.state().views[0].session.measure.ratio_text, "1:1", "{from} to {to}");
    }
    let m = &h.state().views[0].session.measure;
    assert_eq!((m.page_unit, m.drawing_points, m.unit.as_str()), (Some(PageUnit::In), 1.0, "m"));
    assert!((m.real_distance - 0.0254).abs() < 1e-12, "{}", m.real_distance);
}

/// Metric or Imperial picks which common scales are listed and changes no field (MEASURE.2).
#[test]
fn the_unit_system_only_changes_the_list() {
    let (mut h, _) = harness(plain());
    tool(&mut h, Tool::Distance);
    let fields = |h: &Harness<'static, PdfCraftApp>| {
        let m = &h.state().views[0].session.measure;
        (m.drawing_points, m.real_distance, m.unit.clone(), m.page_unit, m.ratio_text.clone())
    };
    let before = fields(&h);
    let open = |h: &mut Harness<'static, PdfCraftApp>| {
        h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.label().is_some_and(|v| v == "Common scales")).click();
        h.run_steps(2);
    };
    for (system, listed, not_listed) in [("Metric", "1:50", "1/4\" = 1'-0\"   (1:48)"), ("Imperial", "1/4\" = 1'-0\"   (1:48)", "1:50")] {
        h.get_by_label(system).click();
        h.run_steps(2);
        assert_eq!(fields(&h), before, "{system}");
        open(&mut h);
        assert!(says(&h, listed), "{system} lists {listed}");
        assert!(h.query_by_label(not_listed).is_none(), "{system} doesn't list {not_listed}");
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    }
}

/// An imperial common scale applies at once, in the imperial unit shown, and is saved as a plan
/// writes it (MEASURE.2).
#[test]
fn an_imperial_scale_applies_at_once_as_a_plan_writes_it() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    pick_unit(&mut h, "Inches (in)", "Feet and inches (ft-in)");
    h.get_by_label("Imperial").click();
    h.run_steps(2);
    h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.label().is_some_and(|v| v == "Common scales")).click();
    h.run_steps(2);
    h.get_by_label("1/8\" = 1'-0\"   (1:96)").click_accesskit();
    h.run_steps(3);
    let scale = h.state().session.get(id).unwrap().measurement_scale(0, [100.0, 100.0]).unwrap();
    assert_eq!((scale.ratio.as_str(), scale.unit.as_str(), scale.feet_inches), ("1/8\" = 1'-0\"", "ft", Some(8)));
    let reading = pdfcraft_engine::measure::reading(pdfcraft_engine::measure::Kind::Distance, &[[0.0, 0.0], [72.0, 0.0]], &scale).unwrap();
    assert_eq!(reading.label, "8'-0\"");
    assert_eq!(h.state().views[0].session.measure.ratio_text, "1:96");
}

/// The drawing's lines arriving for snapping don't move the panel (FIX.1): the Windows build
/// clicked the unit list in one frame and, the "Reading the drawing" row gone by the next, landed
/// a row below it. A person clicking as the lines arrive would too.
#[test]
fn the_snapping_notice_doesnt_move_the_panel() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Calibrate);
    let tx = {
        let app = h.state_mut();
        let doc = app.session.get(id).unwrap();
        app.views[0].session.measure.hold_snapping(doc, 0)
    };
    h.run_steps(2);
    assert!(h.state_mut().views[0].session.measure.snapping_loading());
    assert!(says(&h, "Reading the drawing for snapping"));
    let unit = |h: &Harness<'static, PdfCraftApp>| h.get_by_value("Inches (in)").rect();
    let before = unit(&h);
    let bytes = h.state().session.get(id).unwrap().bytes.clone();
    tx.send(Snapper::read(bytes, None, 0, &HashSet::new())).unwrap();
    h.run_steps(2);
    assert!(!h.state_mut().views[0].session.measure.snapping_loading());
    assert_eq!(unit(&h), before, "the unit list stays where it was");
}

/// A held read takes over the page's lines (FIX.2): an earlier read of the same page, here a held
/// one that never answers, standing for a worker that hasn't finished, no longer counts as
/// loading. The Windows build of SYNC.14 failed `the_snapping_notice_doesnt_move_the_panel` twice
/// because the Calibrate tool's own read of page 0 was still running beside the held one.
#[test]
fn a_held_read_replaces_the_pages_earlier_read() {
    let (mut h, id) = harness(plain());
    let hold = |h: &mut Harness<'static, PdfCraftApp>| {
        let app = h.state_mut();
        let doc = app.session.get(id).unwrap();
        app.views[0].session.measure.hold_snapping(doc, 0)
    };
    let _never_answers = hold(&mut h);
    let tx = hold(&mut h);
    assert!(h.state_mut().views[0].session.measure.snapping_loading());
    let bytes = h.state().session.get(id).unwrap().bytes.clone();
    tx.send(Snapper::read(bytes, None, 0, &HashSet::new())).unwrap();
    assert!(!h.state_mut().views[0].session.measure.snapping_loading(), "only the held read counts");
}

/// This fork (MEASURE.UI.1): Apply scale, as drawn: its rect, whether an accent-filled shape
/// covers it, whether its text is white, and whether it is enabled.
fn apply_scale_look(h: &Harness<'static, PdfCraftApp>) -> (egui::Rect, bool, bool, bool) {
    use egui_kittest::kittest::NodeT;
    let node = h.get_by_label("Apply scale");
    let (rect, enabled) = (node.rect(), !node.accesskit_node().is_disabled());
    // The craft theme's accent, which primary buttons are filled with.
    let [r, g, b, a] = craft::ui::runtime::env::Env::of_root(&h.ctx).tokens.color.accent.solid.0;
    let accent = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
    let (mut filled, mut white) = (false, false);
    fn walk(shape: &egui::Shape, rect: egui::Rect, accent: egui::Color32, filled: &mut bool, white: &mut bool) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, rect, accent, filled, white)),
            egui::Shape::Rect(r) if r.fill == accent && r.rect.expand(1.0).contains_rect(rect) && rect.expand(1.0).contains_rect(r.rect) => {
                *filled = true
            }
            egui::Shape::Text(t) if rect.contains(t.pos) => {
                let colored = t.galley.job.sections.iter().any(|s| s.format.color == egui::Color32::WHITE);
                *white |= colored || t.override_text_color == Some(egui::Color32::WHITE) || t.fallback_color == egui::Color32::WHITE;
            }
            _ => {}
        }
    }
    for clipped in &h.output().shapes {
        walk(&clipped.shape, rect, accent, &mut filled, &mut white);
    }
    (rect, filled, white, enabled)
}

/// MEASURE.UI.1: Apply scale is the Measure panel's primary action, drawn in the accent with white
/// text like the app's other primary buttons; disabled (the PDF forbids comments) it is the
/// neutral button it was, and the same size either way.
#[test]
fn apply_scale_is_the_primary_action_and_keeps_its_size_and_disabled_look() {
    let (mut h, _) = harness(plain());
    tool(&mut h, Tool::Calibrate);
    h.run_steps(2);
    let (on, filled, white, enabled) = apply_scale_look(&h);
    assert!(enabled, "a PDF that allows comments can take a scale");
    assert!(filled, "enabled, it is filled with the accent");
    assert!(white, "with white text");

    let restricted = {
        let mut s = Session::new();
        let id = s.open("plan.pdf", None, Arc::new(plain()), None).unwrap();
        let p = pdfcraft_engine::Protection {
            permissions_password: Some("owner".into()),
            changes: pdfcraft_engine::Changes::None,
            ..pdfcraft_engine::Protection::default()
        };
        s.apply(id, pdfcraft_engine::Edit::Protect(p)).unwrap();
        s.save_bytes(id).unwrap().as_ref().clone()
    };
    let (mut h, id) = harness(restricted);
    tool(&mut h, Tool::Calibrate);
    h.run_steps(2);
    let (off, filled, white, enabled) = apply_scale_look(&h);
    assert!(!enabled, "disabled where the PDF forbids comments");
    assert!(!filled && !white, "disabled, it keeps the neutral look it had");
    assert_eq!(on.size(), off.size(), "the same size enabled and disabled (the disabled one is drawn as before)");
    let edits = h.state().session.get(id).unwrap().edit_generation();
    reveal(&mut h, "Apply scale");
    h.get_by_label("Apply scale").click();
    h.run_steps(3);
    assert_eq!(h.state().session.get(id).unwrap().edit_generation(), edits, "and it can't be used");
}

// ── The snapping worker (OV10), over upstream's own snapping reader (SYNC.17) ──────────────────
//
// v0.21.1 brought a second reader of a page's lines for snapping (`load_paths`); this fork keeps
// OV10's worker, so upstream's six tests of its reader went with it. What each checked is held
// here or above, against the worker:
// - a small file read on the window's thread, a large one on a thread; a small file past a
//   frame's limits on a thread: OV10 reads every page on its worker, never on the window's
//   thread (`no_point_is_placed_while_the_drawing_is_read_for_snapping`,
//   `a_click_while_the_lines_load_waits_for_them`), and caps a dense sheet itself
//   (`hidden_layers_and_dense_sheets_snap_as_they_are_shown`);
// - one read at a time: one read per page and drawing version
//   (`each_page_and_drawing_version_is_read_once`);
// - a read that stops is an error: `a_snapping_worker_that_stops_says_so_and_the_next_version_reads_again`;
// - the reading message goes once the drawing is read, and clicks wait only with snapping on:
//   `no_point_is_placed_while_the_drawing_is_read_for_snapping`.

/// Screen position of user-space point (`x`, `y`) on page `page` of view `view`.
fn at_page(h: &Harness<'static, PdfCraftApp>, view: usize, page: usize, x: f32, y: f32) -> Pos2 {
    let app = h.state();
    let v = &app.views[view];
    let r = v.page_screen_rect(page).expect("page on screen");
    let info = &app.session.get(v.id).unwrap().info.pages[page];
    let [vx, vy] = info.user_to_view(x, y);
    pos2(r.left() + vx / info.width * r.width(), r.top() + vy / info.height * r.height())
}

/// The worker reads a page's lines once per drawing version: hovering for many frames, or a
/// measurement kept on the page (a comment, which doesn't change what the page draws), reads
/// nothing again; an edit that changes the drawing (a page turned) reads it again, and snapping
/// follows it; another page is a read of its own, and the first page's lines are kept.
#[test]
fn each_page_and_drawing_version_is_read_once() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    settle_at(&mut h, 0, 351.0, 51.0);
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([350.0, 50.0], SnapKind::Endpoint)));
    assert_eq!(h.state().views[0].session.measure.lines_read, 1);
    h.run_steps(20);
    assert_eq!(h.state().views[0].session.measure.lines_read, 1, "hovering reads nothing again");
    click_at(&mut h, 0, 100.0, 100.0);
    click_at(&mut h, 0, 300.0, 200.0);
    assert_eq!(kept(&h, id), 1);
    settle_at(&mut h, 0, 351.0, 51.0);
    assert_eq!(h.state().views[0].session.measure.lines_read, 1, "a measurement kept doesn't change the drawing");
    // The page turned over: its drawing is another version.
    assert!(h.state_mut().apply_edit(&egui::Context::default(), pdfcraft_engine::Edit::RotatePages { pages: vec![0], degrees: 180 }));
    h.run_steps(4);
    settle_at(&mut h, 0, 351.0, 51.0);
    assert_eq!(h.state().views[0].session.measure.lines_read, 2, "a changed drawing is read again");
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([350.0, 50.0], SnapKind::Endpoint)), "and snapped to as it is now");
    // A second page: a read of its own.
    assert!(h.state_mut().apply_edit(&egui::Context::default(), pdfcraft_engine::Edit::DuplicatePages { pages: vec![0], at: None }));
    h.run_steps(4);
    settle_at(&mut h, 0, 351.0, 51.0);
    let before = h.state().views[0].session.measure.lines_read;
    h.state_mut().views[0].go_to_page(1);
    h.run_steps(6);
    let p = at_page(&h, 0, 1, 351.0, 51.0);
    settle(&mut h, p);
    assert_eq!(h.state().views[0].session.measure.lines_read, before + 1, "page 2 is read once");
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([350.0, 50.0], SnapKind::Endpoint)), "and snaps on page 2");
    h.state_mut().views[0].go_to_page(0);
    h.run_steps(6);
    settle_at(&mut h, 0, 351.0, 51.0);
    assert_eq!(h.state().views[0].session.measure.lines_read, before + 1, "page 1's lines were kept");
}

/// A worker that stops without an answer (upstream's `a_snapping_read_that_stops_is_an_error`):
/// the page says snapping isn't available and why, nothing waits for it any more, and a click
/// places its point where it is. The next version of the drawing is read again and snaps.
#[test]
fn a_snapping_worker_that_stops_says_so_and_the_next_version_reads_again() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    let tx = {
        let app = h.state_mut();
        let doc = app.session.get(id).unwrap();
        app.views[0].session.measure.hold_snapping(doc, 0)
    };
    drop(tx);
    let p = at(&h, 0, 351.0, 51.0);
    h.hover_at(p);
    h.run_steps(3);
    assert!(!h.state_mut().views[0].session.measure.snapping_loading(), "nothing waits for a stopped worker");
    let error = h.state().views[0].session.measure.error.clone().unwrap_or_default();
    assert!(error.contains("Snapping isn't available on this page") && error.contains("the worker stopped"), "{error}");
    click(&mut h, p);
    let points = h.state().views[0].session.measure.points.clone();
    assert!(points.len() == 1 && close(points[0], [351.0, 51.0], 1.0) && points[0] != [350.0, 50.0], "placed where it is: {points:?}");
    h.state_mut().views[0].session.measure.cancel();
    assert!(h.state_mut().apply_edit(&egui::Context::default(), pdfcraft_engine::Edit::RotatePages { pages: vec![0], degrees: 180 }));
    h.run_steps(4);
    settle_at(&mut h, 0, 351.0, 51.0);
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([350.0, 50.0], SnapKind::Endpoint)), "the next version is read and snaps");
}

/// A read the view no longer wants: its answer, arriving after the drawing changed, is never
/// taken for the new version's lines (the new version has a read of its own), and a worker whose
/// view was closed finishes quietly (its answer goes nowhere).
#[test]
fn a_late_or_unwanted_read_never_stands_in_for_the_current_drawing() {
    let (mut h, id) = harness(plain());
    tool(&mut h, Tool::Distance);
    let stale = {
        let app = h.state_mut();
        let doc = app.session.get(id).unwrap();
        app.views[0].session.measure.hold_snapping(doc, 0)
    };
    assert!(h.state_mut().apply_edit(&egui::Context::default(), pdfcraft_engine::Edit::RotatePages { pages: vec![0], degrees: 180 }));
    h.run_steps(4);
    // The old version's answer: another drawing altogether (no lines at all).
    let blank = Session::new().create_blank(400.0, 300.0, 1).unwrap();
    stale.send(Snapper::read(blank, None, 0, &HashSet::new())).unwrap();
    settle_at(&mut h, 0, 351.0, 51.0);
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([350.0, 50.0], SnapKind::Endpoint)), "the current drawing's own lines");
    // A read held for a tab that then closes: sending its answer neither fails loudly nor lands anywhere.
    let orphan = {
        let app = h.state_mut();
        let doc = app.session.get(id).unwrap();
        app.views[0].session.measure.hold_snapping(doc, 0)
    };
    h.state_mut().close_tab(0);
    h.run_steps(2);
    assert!(h.state().views.is_empty());
    assert!(orphan.send(Err("late".into())).is_err(), "nobody is listening any more");
}

/// Two views of one document (Duplicate Tab) read and keep their lines each: one still waiting
/// for its read holds up neither the other view's snapping nor its own once the answer comes.
#[test]
fn each_view_of_a_document_snaps_with_its_own_read() {
    let mut h = harness_with(1600.0, |app| {
        app.open_bytes(&egui::Context::default(), "plan.pdf", None, plain()).unwrap();
        app.duplicate_view(0);
        app.active = Some(1);
    });
    let id = h.state().views[0].id;
    tool(&mut h, Tool::Distance);
    let held = {
        let app = h.state_mut();
        let doc = app.session.get(id).unwrap();
        app.views[0].session.measure.hold_snapping(doc, 0)
    };
    // The active view, the duplicate, reads and snaps while the first view's read is held.
    let p = at(&h, 1, 351.0, 51.0);
    h.hover_at(p);
    for _ in 0..200 {
        h.run_steps(1);
        if h.state().views[1].session.measure.snapped.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(h.state().views[1].session.measure.snapped, Some(([350.0, 50.0], SnapKind::Endpoint)));
    assert!(h.state_mut().views[0].session.measure.snapping_loading(), "the first view's read is still its own, and still held");
    let bytes = h.state().session.get(id).unwrap().bytes.clone();
    held.send(Snapper::read(bytes, None, 0, &HashSet::new())).unwrap();
    h.state_mut().active = Some(0);
    h.run_steps(4);
    settle_at(&mut h, 0, 351.0, 51.0);
    assert_eq!(h.state().views[0].session.measure.snapped, Some(([350.0, 50.0], SnapKind::Endpoint)));
    assert_eq!(h.state().views[0].session.measure.lines_read, 0, "the held read was the first view's only one");
}
