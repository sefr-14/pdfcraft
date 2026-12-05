//! This fork (SYNC.18b21): the page-input guards. Upstream's v0.23 replaced the page pointer, keys,
//! router and cursor modules (and their guard tests) with `PagePart` (`canvas/page_parts.rs`) and the
//! tool host (`canvas/page_tools.rs`): the canvas host (`canvas.rs`) reads the pointer once per pass,
//! hit-tests the page parts, routes a press to the one part or tool under it, and arbitrates the
//! cursor (`view.cursor` priorities); tools see only `ToolPointer`/`ToolContext`. These tests keep
//! page code on that path: a raw read of the pointer, the cursor or the keys anywhere else in page
//! code has to be one of the named, justified exceptions below.
//!
//! Behaviour stays covered by the tests that already exercise it, which these do not repeat:
//! - presses and their owner: `tests/it/pointer.rs`, `rulers_tests.rs` (`the_hand_tool_moves_selects_and_deletes_guides_and_escape_puts_one_back`);
//! - cursors: `tests/it/pointer.rs`, `tests/it/dialog_chrome.rs::page_hover_cursors_stay_off_while_a_dialog_is_open`;
//! - keys and clipboard under dialogs, menus and the palette: `tests/it/editing.rs::keys_leave_the_document_under_a_dialog_alone`,
//!   `tests/it/content.rs::delete_and_escape_under_a_dialog_leave_the_selected_added_text`,
//!   `tests/it/view.rs::delete_with_a_menu_open_and_escape_closing_a_thumbnail_menu_leave_the_pages_panel`,
//!   `tool_keys_tests.rs`, and `rulers_tests.rs::guides_keys_wait_for_what_covers_the_pages`;
//! - Escape: `measure_tests.rs::escape_for_a_dialog_the_palette_or_the_wizard_keeps_the_points`,
//!   `measure_tests.rs::escape_closes_an_open_menu_before_the_points`, `tests/it/ui.rs`;
//! - measuring, snapping, rulers and guides: `measure_tests.rs`, `rulers_tests.rs` (`a_guide_under_the_find_bar_is_not_taken`).

use std::path::{Path, PathBuf};

/// The page code: everything drawn on or over the pages and the keys the app reads for them.
const PAGE_CODE: &[&str] =
    &["canvas", "canvas.rs", "tools", "guides.rs", "rulers.rs", "tool_keys.rs", "app/keys.rs", "app/clipboard.rs", "panels/pages.rs"];

/// Raw pointer reads in page code outside the tool host, each with why it can't go through it.
const RAW_POINTER: &[(&str, &str, &str)] = &[
    // The host itself: it reads the pointer once, hit-tests the page parts and routes the press.
    ("canvas.rs", "background_context", "the host: a right-click on the pasteboard, which no page part covers"),
    ("canvas.rs", "document_area_at", "the host: which document area the pointer is over, for routing"),
    ("canvas.rs", "page_before", "the host: the pointer each pass, before the page parts are hit-tested"),
    ("canvas.rs", "page_body", "the host: the pass's pointer, press and release, handed to parts and tools"),
    ("canvas.rs", "page_parts_of", "the host: the page parts' hit test"),
    ("canvas.rs", "route_press", "the host: the press router"),
    // Strips beside the pages, not on them.
    ("canvas/bars.rs", "page_size_hint", "hover over the bottom bar's page size, beside the pages"),
    ("rulers.rs", "show", "the ruler strips' own presses (dragging a new guide out), beside the pages"),
    ("rulers.rs", "strip_pointer", "where the pointer is over a ruler strip, beside the pages"),
    // Reads that act on nothing under the pointer.
    ("tool_keys.rs", "tool_keys", "any press drops a waiting key pair; nothing is hit or taken"),
    ("tools/measure_ui.rs", "overlay", "whether the pointer left the pages, to hide the measuring readout"),
];

/// Functions in page code that read raw keys, each taking or asking `PdfCraftApp::page_keys_free`.
const RAW_KEYS: &[(&str, &str)] = &[("tool_keys.rs", "tool_keys"), ("guides.rs", "backspace")];

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// The page code's files (tests left out), as paths relative to `src`.
fn page_files() -> Vec<String> {
    let root = src();
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = PAGE_CODE.iter().map(|p| root.join(p)).collect();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            stack.extend(std::fs::read_dir(&path).unwrap().flatten().map(|e| e.path()));
            continue;
        }
        let rel = path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let name = rel.rsplit('/').next().unwrap_or_default();
        if rel.ends_with(".rs") && !name.ends_with("tests.rs") && !rel.contains("/tests/") {
            out.push(rel);
        }
    }
    out.sort();
    assert!(out.len() > 40, "the page code was found: {out:?}");
    out
}

/// Each line of `file` before its inline test module that holds one of `patterns`, with the function it is in.
/// Code comments are skipped.
fn reads(file: &str, patterns: &[&str]) -> Vec<(String, usize)> {
    let text = std::fs::read_to_string(src().join(file)).unwrap();
    let mut current = String::from("<top>");
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (n, line) in lines.iter().enumerate() {
        let code = line.trim_start();
        // An inline test module ends the code; a test-only item or a `mod …;` doesn't.
        if code.starts_with("#[cfg(test)]")
            && lines.get(n + 1).is_some_and(|next| next.trim_start().starts_with("mod ") && next.trim_end().ends_with('{'))
        {
            break;
        }
        if code.starts_with("//") {
            continue;
        }
        if let Some(at) = code.find("fn ").filter(|&at| at == 0 || !code.as_bytes()[at - 1].is_ascii_alphanumeric()) {
            let name: String = code[at + 3..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !name.is_empty() {
                current = name;
            }
        }
        if patterns.iter().any(|p| code.contains(p)) {
            out.push((current.clone(), n + 1));
        }
    }
    out
}

#[test]
fn page_code_reads_the_raw_pointer_only_in_the_host_and_named_exceptions() {
    let pointer = &["i.pointer", "input.pointer", "pointer_hover_pos", "pointer_latest_pos", "pointer_interact_pos", ".interact("];
    let mut stray = Vec::new();
    let mut seen = Vec::new();
    for file in page_files() {
        for (func, line) in reads(&file, pointer) {
            if RAW_POINTER.iter().any(|(f, n, _)| *f == file && *n == func) {
                seen.push((file.clone(), func));
            } else {
                stray.push(format!("{file}:{line} in {func}"));
            }
        }
    }
    assert!(
        stray.is_empty(),
        "page code reads the pointer outside the tool host: go through PagePart/ToolPointer, or name the exception and why in RAW_POINTER: {stray:#?}"
    );
    for (file, func, _) in RAW_POINTER {
        assert!(seen.iter().any(|(f, n)| f == file && n == func), "RAW_POINTER lists {file}::{func}, which no longer reads the pointer: remove it");
    }
}

#[test]
fn page_code_never_sets_the_cursor_itself() {
    // The host settles one cursor a pass from the priorities parts and tools claim (`view.cursor`).
    let set = &["set_cursor_icon", ".cursor_icon =", "output_mut"];
    let stray: Vec<String> =
        page_files().iter().flat_map(|f| reads(f, set).into_iter().map(move |(func, line)| format!("{f}:{line} in {func}"))).collect();
    assert!(stray.is_empty(), "page code sets the cursor: claim it through the host's cursor priorities instead: {stray:#?}");
}

#[test]
fn page_code_reads_raw_keys_only_behind_page_keys_free() {
    let keys = &[
        "consume_key",
        "key_pressed",
        "key_released",
        "key_down",
        "consume_shortcut",
        "Event::Key {",
        "Event::Key{",
        "Event::Paste",
        "Event::Copy",
        "Event::Cut",
    ];
    let mut stray = Vec::new();
    for file in page_files() {
        for (func, line) in reads(&file, keys) {
            if !RAW_KEYS.iter().any(|(f, n)| *f == file && *n == func) {
                stray.push(format!("{file}:{line} in {func}"));
            }
        }
    }
    assert!(
        stray.is_empty(),
        "page code reads raw keys: use a command, or check PdfCraftApp::page_keys_free (or take its PageKeysFree) and list it in RAW_KEYS: {stray:#?}"
    );
    // Each listed function asks for, or is handed, the proof that nothing covers the pages.
    for (file, func) in RAW_KEYS {
        let text = std::fs::read_to_string(src().join(file)).unwrap();
        let start = text.find(&format!("fn {func}(")).unwrap_or_else(|| panic!("{file}::{func} is gone: update RAW_KEYS"));
        let body = &text[start..];
        let end = body.find("\n}\n").or_else(|| body.find("\n    }\n")).unwrap_or(body.len());
        let body = &body[..end];
        assert!(body.contains("page_keys_free(") || body.contains("PageKeysFree"), "{file}::{func} reads raw keys without page_keys_free");
    }
}
