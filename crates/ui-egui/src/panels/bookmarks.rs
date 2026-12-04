// Modified by the PdfCraft Overlay fork (sefr-14/pdfcraft); changes are recorded in its Git history.
use super::right::PanelResult;
use super::{Nav, PdfCraftApp};
use craft::behavior::IconId;
use craft::behavior::{DisplayOrder, EditEvent, GesturePhase, ItemSource, Mixed, ReorderKeys, Selection};
use craft::keymap::CommandRef;
use craft::ui::buttons::IconButton;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{
    ActivateOn, Bind, CollectionEvent, Props, ReorderMove, ReorderRule, SelectMode, Show, ShowCollection, ShowContainer, TooltipSpec, request_rename,
};
use craft::ui::list::{HueTarget, List, ListRow, OpenSet};
use craft::ui::menu::{Menu, MenuItem, PanelRow};
use craft::ui::notices::Notice;
use craft::ui::primitives::IconSpec;
use craft::ui::style::DataColor;
use craft::ui::text::TextField;
use pdfcraft_render::OutlineItem;

/// What the user asked to do with a bookmark (applied after the panel is drawn).
#[derive(Clone, Debug, PartialEq)]
pub enum BmAction {
    /// New "Untitled" bookmark for the current page, after the selected one (⌘B).
    New,
    StartRename(Vec<usize>),
    Rename(Vec<usize>, String),
    SetToCurrentPage(Vec<usize>),
    /// Make the title bold or italic or not (`None` keeps that one).
    SetStyle(Vec<usize>, Option<bool>, Option<bool>),
    /// Colour the title; black is the default.
    SetColor(Vec<usize>, [f64; 3]),
    Delete(Vec<usize>),
    MoveUp(Vec<usize>),
    MoveDown(Vec<usize>),
    /// Make it the last child of the bookmark above it.
    Indent(Vec<usize>),
    /// Move it out to follow its parent.
    Outdent(Vec<usize>),
    /// This fork (BOOKMARK.1): indent the selected bookmarks together.
    IndentSelected,
    /// This fork (BOOKMARK.1): outdent the selected bookmarks together.
    OutdentSelected,
    /// Copy the bookmark and everything under it to the bookmark clipboard.
    Copy(Vec<usize>),
    /// Copy it, then delete it (one undo step: only the delete changes the document).
    Cut(Vec<usize>),
    /// Paste the bookmark clipboard under `parent` at `index` (past the end appends).
    Paste {
        parent: Vec<usize>,
        index: usize,
    },
    /// This fork (BOOKMARK.DND.1): a drag was dropped. Move the bookmarks at `paths` together to
    /// child `index` of `parent` (counted in that list as it is; past the end appends), if the
    /// document is still the version (`stamp`) the drag began in.
    MoveTo {
        /// The document the drag began in: checked before anything else, so a drop never moves
        /// another document's bookmarks.
        doc: pdfcraft_engine::DocId,
        paths: Vec<Vec<usize>>,
        parent: Vec<usize>,
        index: usize,
        stamp: (u64, usize),
    },
    /// Bookmarks from the tagged headings, under a new first "Untitled" bookmark.
    FromStructure,
    /// Open New bookmarks from text styles, to choose a style per bookmark level (#1693).
    FromTextStyles,
}

/// This fork (BOOKMARK.1): the bookmarks selected in a view's Bookmarks panel, by path.
///
/// The list selects as lists do: a click selects one bookmark, Ctrl+Click (⌘ on macOS) adds or
/// removes one, and Shift+Click selects the rows shown from the anchor to the one clicked. Paths
/// name rows only while the document stays as it was: the selection carries the document version
/// it was made in ([`crate::content_version`]) and is dropped as soon as that changes (an edit,
/// undo or redo, a save, another tab's change, a reload). A row that stops being shown (its parent
/// folds, a search leaves it out) leaves the selection.
#[derive(Clone, Debug, Default)]
pub struct BookmarkSelection {
    selection: Selection<Vec<usize>>,
    /// The document version the selection was made in.
    seen: Option<(u64, usize)>,
    /// Bookmarks whose rows open on the next frame (the new parents after a group move).
    reveal: Vec<Vec<usize>>,
}

impl BookmarkSelection {
    /// The selected paths, in outline order (the order of paths is outline order).
    pub fn paths(&self) -> Vec<Vec<usize>> {
        let mut paths = self.selection.items.clone();
        paths.sort();
        paths.dedup();
        paths
    }

    pub fn len(&self) -> usize {
        self.paths().len()
    }

    pub fn is_empty(&self) -> bool {
        self.selection.items.is_empty()
    }

    pub(crate) fn contains(&self, path: &[usize]) -> bool {
        self.selection.items.iter().any(|p| p.as_slice() == path)
    }

    /// The document version the selection was made in.
    pub(crate) fn seen(&self) -> Option<(u64, usize)> {
        self.seen
    }

    /// What the list shows as selected.
    pub(crate) fn selection(&self) -> &Selection<Vec<usize>> {
        &self.selection
    }

    pub(crate) fn clear(&mut self) {
        self.selection = Selection::default();
        self.seen = None;
    }

    /// The list changed the selection, in document version `now`.
    pub(crate) fn set_selection(&mut self, selection: Selection<Vec<usize>>, now: (u64, usize)) {
        self.selection = selection;
        self.seen = (!self.selection.items.is_empty()).then_some(now);
    }

    /// Drop the selection when the document is no longer the version it was made in.
    pub(crate) fn expire(&mut self, now: (u64, usize)) {
        if self.seen.is_some_and(|seen| seen != now) {
            self.clear();
        }
    }

    /// After a group move: select the moved bookmarks at their new `paths`, and open their new
    /// parents on the next frame so they still show.
    pub(crate) fn select_moved(&mut self, paths: Vec<Vec<usize>>, now: (u64, usize)) {
        self.reveal = paths.iter().flat_map(|p| (1..p.len()).filter_map(|n| p.get(..n).map(<[usize]>::to_vec))).collect();
        let first = paths.first().cloned();
        self.selection = Selection::new(paths, first.clone(), first);
        self.seen = Some(now);
    }

    /// The parents to open on this frame.
    fn take_reveal(&mut self) -> Vec<Vec<usize>> {
        std::mem::take(&mut self.reveal)
    }

    /// The panel showed `shown`: what is not shown leaves the selection.
    fn finish_frame(&mut self, shown: impl Iterator<Item = Vec<usize>>) {
        if self.selection.items.is_empty() {
            return;
        }
        let visible: std::collections::HashSet<Vec<usize>> = shown.collect();
        self.selection.items.retain(|p| visible.contains(p));
        if self.selection.lead.as_ref().is_some_and(|p| !visible.contains(p)) {
            self.selection.lead = None;
        }
        if self.selection.anchor.as_ref().is_some_and(|p| !visible.contains(p)) {
            self.selection.anchor = None;
        }
        if self.selection.items.is_empty() {
            self.seen = None;
        }
    }
}

/// Why a group Indent or Outdent is not offered.
fn shift_refusal(e: &pdfcraft_engine::OutlineError) -> &'static str {
    use pdfcraft_engine::OutlineError as E;
    match e {
        E::CannotIndent(_) => tl!("The first bookmark at its level has nothing above it to go under"),
        E::CannotOutdent(_) => tl!("A top-level bookmark can't move out a level"),
        E::GroupTooDeep(_) => tl!("Too deeply nested to show in the panel"),
        _ => tl!("These bookmarks can't be moved together"),
    }
}

/// Outline nesting the panel lists; the engine bounds what it reads, this bounds what the panel walks.
const MAX_DEPTH: usize = 256;

/// The id of a document's bookmark list, so a new bookmark's rename can be requested from outside the panel.
pub(crate) fn list_id(doc: pdfcraft_engine::DocId) -> egui::Id {
    egui::Id::unique(("bookmark-list", doc.0))
}

/// This fork (BOOKMARK.DND.1): whether bookmarks of `doc`'s list are being dragged (tests and
/// automation).
pub(crate) fn dragging(ctx: &egui::Context, doc: pdfcraft_engine::DocId) -> bool {
    craft::ui::runtime::drag::active::<craft::ui::contract::ListDrag<Vec<usize>>>(ctx).is_some_and(|drag| drag.list == list_id(doc))
}

impl PdfCraftApp {
    /// This fork (BOOKMARK.DND.1): whether bookmarks of the active document are being dragged in
    /// its Bookmarks panel (tests and automation).
    pub fn bookmark_drag_active(&self, ctx: &egui::Context) -> bool {
        self.active_ids().is_some_and(|(_, id)| dragging(ctx, id))
    }

    /// This fork (BOOKMARK.DND.1): the line the active document's panel drew in its last pass for a
    /// drop after an open group's subtree, from its start to its end (`AfterOpen`; tests).
    pub fn bookmark_after_open_mark(&self, ctx: &egui::Context) -> Option<[egui::Pos2; 2]> {
        self.active_ids().and_then(|(_, id)| ctx.data(|d| d.get_temp(list_id(id).with("after-open-mark"))))
    }
}

/// Asks the bookmark list of `doc` to open the rename editor on the bookmark at `path`.
pub(crate) fn start_rename(ctx: &egui::Context, doc: pdfcraft_engine::DocId, path: &[usize]) {
    request_rename(ctx, list_id(doc), &path.to_vec());
}

/// The Bookmark options menu rows.
pub(super) fn options_menu(_app: &PdfCraftApp) -> Vec<PanelRow> {
    [
        "bookmark.from_structure",
        "bookmark.from_text_styles",
        "bookmark.paste",
        "bookmark.expand_all",
        "bookmark.collapse_all",
        "bookmark.expand_level",
    ]
    .into_iter()
    .map(|id| PanelRow::Command(CommandRef::new(id)))
    .collect()
}

/// The header's New bookmark button, shown while the document may be edited.
pub(super) fn header(app: &PdfCraftApp, ui: &mut egui::Ui) {
    let editable = app.active_ids().and_then(|(_, id)| app.session.get(id)).is_some_and(|d| d.allows_assembly() && d.read_only_reason.is_none());
    if editable {
        IconButton::command(IconSpec::svg(IconId::new("bookmark-plus")), CommandRef::new("bookmark.add")).show(ui);
    }
}

/// Opens the groups of `outline` shallower than `level` and closes the others: `usize::MAX` opens every group, `0`
/// closes every group.
pub(crate) fn expand_to(view: &mut crate::DocView, outline: &[OutlineItem], level: usize) {
    fn walk(items: &[OutlineItem], depth: usize, level: usize, path: &mut Vec<usize>, open: &mut OpenSet<Vec<usize>>) {
        if depth >= MAX_DEPTH {
            return;
        }
        for (i, item) in items.iter().enumerate() {
            path.push(i);
            if !item.children.is_empty() {
                open.set(path, depth < level);
                walk(&item.children, depth + 1, level, path, open);
            }
            path.pop();
        }
    }
    // PLAN: assumed `DocView::bookmarks_open: OpenSet<Vec<usize>>` (pdf-canvas-w8); the outline's open state lives
    // on the view, not in the document.
    walk(outline, 0, level, &mut Vec::new(), &mut view.bookmarks_open);
}

/// The groups of `outline` open as the file says: only a positive `/Count` opens one, at every level (ISO 32000-2
/// §12.3.3, Table 151). A view starts with them so; the reader's opening and closing changes them from there.
pub(crate) fn opened_as_filed(outline: &[OutlineItem]) -> OpenSet<Vec<usize>> {
    fn walk(items: &[OutlineItem], depth: usize, path: &mut Vec<usize>, open: &mut OpenSet<Vec<usize>>) {
        if depth >= MAX_DEPTH {
            return;
        }
        for (i, item) in items.iter().enumerate() {
            path.push(i);
            if !item.children.is_empty() {
                open.set(path, item.open);
                walk(&item.children, depth + 1, path, open);
            }
            path.pop();
        }
    }
    let mut open = OpenSet::default();
    walk(outline, 0, &mut Vec::new(), &mut open);
    open
}

/// How a bookmark's title is drawn: bold at depth 0 and where the file says, italic where it says, in its own colour
/// (ISO 32000-2 §12.3.3, Tables 151 and 152). The row keeps the colour readable.
fn title_style(item: &OutlineItem, depth: usize) -> (bool, bool, Option<DataColor>) {
    let color = item.color.map(|rgb| {
        // Each component is within 0–1, so the rounded value fits a byte.
        let [r, g, b] = rgb.map(|c| (c * 255.0).round() as u8);
        DataColor::new(egui::Color32::from_rgb(r, g, b))
    });
    (item.bold || depth == 0, item.italic, color)
}

fn item_at<'a>(outline: &'a [OutlineItem], path: &[usize]) -> Option<&'a OutlineItem> {
    let (&first, rest) = path.split_first()?;
    let mut item = outline.get(first)?;
    for &i in rest {
        item = item.children.get(i)?;
    }
    Some(item)
}

fn groups(items: &[OutlineItem], path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    if path.len() >= MAX_DEPTH {
        return;
    }
    for (i, item) in items.iter().enumerate() {
        path.push(i);
        if !item.children.is_empty() {
            out.push(path.clone());
            groups(&item.children, path, out);
        }
        path.pop();
    }
}

struct Row<'a> {
    path: Vec<usize>,
    item: &'a OutlineItem,
    open: bool,
}

/// The outline as a tree's display order: the rows under open groups. The flag is set while the
/// list's own drag is active (see `has_children`).
struct Rows<'a>(Vec<Row<'a>>, bool);

impl<'a> Rows<'a> {
    fn collect(items: &'a [OutlineItem], path: &mut Vec<usize>, open: &dyn Fn(&[usize]) -> bool, out: &mut Vec<Row<'a>>) {
        if path.len() >= MAX_DEPTH {
            return;
        }
        for (i, item) in items.iter().enumerate() {
            path.push(i);
            let shown = open(path);
            out.push(Row { path: path.clone(), item, open: shown });
            if shown {
                Self::collect(&item.children, path, open, out);
            }
            path.pop();
        }
    }
}

impl DisplayOrder<Vec<usize>> for Rows<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn key(&self, at: usize) -> Vec<usize> {
        self.0.get(at).map(|r| r.path.clone()).unwrap_or_default()
    }
    fn depth(&self, at: usize) -> usize {
        self.0.get(at).map_or(0, |r| r.path.len().saturating_sub(1))
    }
    /// This fork (BOOKMARK.DND.1): while the list's own drag is active every bookmark can take
    /// the dragged ones as children, so every row is a group to the drop (craft's tree takes a drop
    /// into a group over its middle). The rows still draw, announce and open as what they are: their
    /// disclosure comes from `ListRow::group`, set from the real children, and the flag is off as
    /// soon as no drag is held.
    fn has_children(&self, at: usize) -> bool {
        self.0.get(at).is_some_and(|r| self.1 || !r.item.children.is_empty())
    }
    fn open(&self, at: usize) -> bool {
        self.0.get(at).is_some_and(|r| r.open)
    }
    /// The title: what the rename field starts from and type-ahead matches.
    fn text(&self, at: usize) -> Option<std::borrow::Cow<'_, str>> {
        self.0.get(at).map(|r| std::borrow::Cow::Borrowed(r.item.title.as_str()))
    }
}

impl ItemSource<Vec<usize>> for Rows<'_> {}

/// The Bookmarks panel body: the search field, then the outline as a tree. Navigation goes in `nav`, the actions in
/// `bookmark`.
pub(super) fn body(app: &mut PdfCraftApp, ui: &mut egui::Ui) -> PanelResult {
    let mut result = PanelResult::default();
    let Some((index, id)) = app.active_ids() else { return result };
    let Some(doc) = app.session.get(id) else { return result };
    let editable = doc.allows_assembly() && doc.read_only_reason.is_none();
    let can_paste = app.bookmark_clipboard.is_some();
    let info = &doc.info;
    let outline = info.outline.as_slice();
    let partial = info.outline_more;
    // This fork (BOOKMARK.1): the version the selection is made in ([`crate::content_version`]).
    let stamp = crate::content_version(doc);
    let Some(view) = app.views.get_mut(index) else { return result };
    let current = view.current();
    view.bookmarks.expire(stamp);
    // A group move's new parents open, so the moved bookmarks still show.
    for parent in view.bookmarks.take_reveal() {
        view.bookmarks_open.set(&parent, true);
    }

    if outline.is_empty() {
        // Centred in the panel with a glyph above, as the old panel showed an empty list.
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            craft::ui::display::Icon::new(IconSpec::svg(IconId::new("bookmark-plus"))).show(ui);
            ui.add_space(8.0);
            craft::ui::display::Text::new(tl!("This document has no bookmarks.").to_string()).show(ui);
        });
        return result;
    }

    // The query is the search field's kept value, inside the document's id scope so each document keeps its own.
    let query = ui
        .push_id(view.id.0, |ui| {
            // A kept binding raises no event: the shown value after the pass is the query.
            match TextField::search(tl!("Search"), Bind::<String>::kept()).show(ui).shown {
                Some(Mixed::Same(text)) => text.as_str().to_owned(),
                _ => String::new(),
            }
        })
        .inner;
    let searching = !query.trim().is_empty();

    // While searching every group lists open without writing the outline's open state, so the filter sees every
    // bookmark.
    let open_set = &view.bookmarks_open;
    let open = |path: &[usize]| searching || open_set.is_open(&path.to_vec());
    let mut rows = Vec::new();
    Rows::collect(outline, &mut Vec::new(), &open, &mut rows);
    let list_id = list_id(id);
    let drag_on = dragging(ui.ctx(), id);
    let rows = Rows(rows, drag_on && editable && !searching && !partial);

    // This fork (BOOKMARK.DND.1): a drag belongs to the outline it began on. The version is kept
    // from its first pass; a change underneath (another tab, Undo, a script) ends the drag with
    // nothing moved, and a drop is stamped with the version it began in, so the engine refuses it
    // all the same if it comes.
    let drag_key = list_id.with("drag-began");
    let began: Option<(u64, usize)> = ui.data(|d| d.get_temp(drag_key));
    if drag_on {
        match began {
            None => {
                ui.data_mut(|d| d.insert_temp(drag_key, stamp));
            }
            Some(began) if began != stamp => {
                craft::ui::runtime::drag::cancel(ui.ctx(), craft::behavior::CancelReason::HostChanged);
            }
            Some(_) => {}
        }
    }
    let drag_stamp = began.unwrap_or(stamp);
    // This fork (BOOKMARK.1, BOOKMARK.DND.1): the view keeps a selection of several bookmarks,
    // which the context menu's Indent and Outdent act on and a drag moves together.
    let before = view.bookmarks.selection().clone();
    let mut held = before.clone();
    let row_key = |key: &Vec<usize>| item_at(outline, key).map(|i| vec![i.title.clone().into()]).unwrap_or_default();
    let list = List::<Vec<usize>>::new(tl!("Bookmarks"))
        .id(list_id)
        .tree(true)
        .select(SelectMode::Multi)
        .activate(ActivateOn::Click)
        .rename(editable)
        .selection(Bind::bound(&mut held))
        .empty(tl!("No matches."))
        .filter(&query, row_key);
    // This fork (BOOKMARK.DND.1): a drag moves the bookmarks, into a group too, while the outline
    // is shown whole (not while searching, and not while the panel leaves bookmarks out).
    let list = if editable && !searching && !partial { list.reorder(ReorderRule::new().keys(ReorderKeys::AltArrows).into_groups()) } else { list };

    // This fork (BOOKMARK.DND.1): the closed bookmark a drag rests on, found as the rows are shown.
    let dragged: Vec<Vec<usize>> = if drag_on {
        craft::ui::runtime::drag::active::<craft::ui::contract::ListDrag<Vec<usize>>>(ui.ctx()).map(|d| d.keys.clone()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut resting: Option<Vec<usize>> = None;
    // This fork (BOOKMARK.DND.1): the row whose middle the pointer is over while dragging, where
    // craft's tree shows a drop into the row; such a drop adds the last child (`drop_place`).
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let mut into: Option<Vec<usize>> = None;
    // This fork (BOOKMARK.DND.1): below an open group's middle the drop goes after everything
    // under it, at the group's level, where craft's tree would make it the first child. The rows'
    // places come from the pass before (the list tests a spot before it shows its rows); craft's
    // spot there is refused, so it shows no mark and takes no drop, and the panel draws and
    // takes this one instead (`AfterOpen`).
    let (after_open, rtl) = AfterOpen::under(ui, list_id, &rows, pointer, &dragged);
    let list = list.accepts(AfterOpen::refusal(after_open.as_ref()));
    let mut shown_places: Places = Vec::new();
    let mut shown_rtl = rtl;
    let out = list.show_items(ui, &rows, &mut |path, icx| {
        shown_places.push((path.clone(), icx.rect));
        shown_rtl = icx.env.direction().is_rtl();
        let Some(item) = item_at(outline, path) else { return ListRow::new("") };
        if drag_on && icx.row.pointer_over {
            if !item.children.is_empty() && !open(path) && !dragged.iter().any(|d| path.starts_with(d)) {
                resting = Some(path.clone());
            }
            if let Some(p) = pointer
                && icx.rect.height() > 0.0
            {
                let from_top = (p.y - icx.rect.min.y) / icx.rect.height();
                if (INTO_EDGE..1.0 - INTO_EDGE).contains(&from_top) {
                    into = Some(path.clone());
                }
            }
        }
        let depth = path.len().saturating_sub(1);
        let (strong, italic, color) = title_style(item, depth);
        let mut r = ListRow::new(item.title.clone()).state(icx.row.clone()).depth(depth).strong(strong).italic(italic);
        if !item.children.is_empty() {
            r = r.group(open(path));
        }
        if let Some(color) = color {
            r = r.hue(color, HueTarget::Label);
        }
        if let Some(page) = item.page.and_then(|p| info.pages.get(p)) {
            r = r.trailing(page.label.clone());
        }
        r
    });

    if held != before {
        view.bookmarks.set_selection(held, stamp);
    }
    AfterOpen::keep_places(ui, list_id, (editable && !searching && !partial).then_some((shown_places, shown_rtl)));
    result.bookmark = after_open_step(ui, list_id, after_open.as_ref(), |after| BmAction::MoveTo {
        doc: id,
        paths: dragged.clone(),
        parent: after.parent.clone(),
        index: after.index,
        stamp: drag_stamp,
    });
    // This fork (BOOKMARK.DND.1): a closed bookmark the drag rests on opens after a moment, in the
    // panel only (nothing is written to the document), so the drag can go under what it holds.
    // The wait starts again when the pointer moves to another row or off the rows, and ends with
    // the drag or when the panel skips a pass (another document became active).
    let hover_key = list_id.with("hover-open");
    let pass = ui.ctx().cumulative_pass_nr();
    let now = ui.input(|i| i.time);
    let prior: Option<(Vec<usize>, f64, u64)> = ui.data(|d| d.get_temp(hover_key));
    match resting {
        Some(path) => {
            let since = match prior {
                Some((held, since, last)) if held == path && last.saturating_add(1) >= pass => since,
                _ => now,
            };
            if now - since >= HOVER_OPENS_AFTER {
                view.bookmarks_open.set(&path, true);
                ui.data_mut(|d| d.remove::<(Vec<usize>, f64, u64)>(hover_key));
                ui.ctx().request_repaint();
            } else {
                ui.data_mut(|d| d.insert_temp(hover_key, (path, since, pass)));
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(HOVER_OPENS_AFTER - (now - since)));
            }
        }
        None => ui.data_mut(|d| d.remove::<(Vec<usize>, f64, u64)>(hover_key)),
    }
    // This fork (BOOKMARK.DND.1): a search hides the bookmarks between the ones it shows, so a
    // place among these rows isn't a place in the outline: nothing is dragged, and the list says why.
    if editable && searching && !partial {
        let rect = out.response.rect;
        let refused =
            ui.input(|i| i.pointer.primary_down() && i.pointer.is_decidedly_dragging() && i.pointer.press_origin().is_some_and(|p| rect.contains(p)));
        if refused {
            ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
            out.response.show_tooltip_text(tl!("Clear the search to rearrange bookmarks"));
        }
    }
    view.bookmarks.finish_frame(rows.0.iter().map(|r| r.path.clone()));

    let menu_id = list_id.with("target");
    let mut target: Option<Vec<usize>> = ui.data(|d| d.get_temp::<Option<Vec<usize>>>(menu_id)).flatten();
    for event in out.events {
        match event {
            // This fork (BOOKMARK.1): Ctrl+Click (⌘ on macOS) and Shift+Click only select; a plain
            // click (or Enter) goes to the bookmark.
            CollectionEvent::Activate(_) if ui.input(|i| i.modifiers.command || i.modifiers.shift) => {}
            CollectionEvent::Activate(path) => {
                if let Some(item) = item_at(outline, &path) {
                    result.nav = match (item.page, &item.action) {
                        (Some(p), _) => Some(Nav::Dest(p, item.view)),
                        // A web address, another PDF or a layer change, as a link runs it.
                        (None, Some(action)) => Some(Nav::Action(action.clone())),
                        (None, None) => None,
                    };
                }
            }
            CollectionEvent::Open(change) if !searching => {
                let mut all = Vec::new();
                groups(outline, &mut Vec::new(), &mut all);
                view.bookmarks_open.apply(&change.key, change.open, change.all, all.iter());
            }
            CollectionEvent::Rename(edit) => {
                let ended = matches!(edit.phase(), Some(GesturePhase::Commit) | None);
                if let (true, Some(rename)) = (ended, edit.value()) {
                    let title = rename.name.trim();
                    if !title.is_empty() && item_at(outline, &rename.key).is_some_and(|i| i.title != title) {
                        result.bookmark = Some(BmAction::Rename(rename.key.clone(), title.to_owned()));
                    }
                }
            }
            // This fork (BOOKMARK.DND.1): a drop moves the dragged bookmarks as they are.
            CollectionEvent::Reorder(EditEvent::Commit { after: moved, .. } | EditEvent::Set { after: moved, .. }) if editable && !searching => {
                if let Some((parent, index)) = drop_place(&rows.0, &moved, into.as_deref()) {
                    result.bookmark = Some(BmAction::MoveTo { doc: id, paths: moved.keys, parent, index, stamp: drag_stamp });
                }
            }
            CollectionEvent::ContextMenu(request) if editable => {
                // A right-click outside the selection makes that row the selection.
                if !view.bookmarks.contains(&request.key) {
                    view.bookmarks.set_selection(Selection::single(request.key.clone()), stamp);
                }
                target = Some(request.key);
            }
            _ => {}
        }
    }

    // The drag's version goes with the drag (its drop, if any, came this pass).
    if !dragging(ui.ctx(), id) {
        ui.data_mut(|d| d.remove::<(u64, usize)>(drag_key));
        ui.data_mut(|d| d.remove::<(Vec<usize>, f64, u64)>(hover_key));
    }
    let group = view.bookmarks.paths();
    if let Some(path) = target.clone() {
        let menu = Menu::context(tl!("Bookmark"), &out.response).show(ui, |ui, _| {
            // This fork (BOOKMARK.1): on one of several selected rows, the menu acts on them all.
            if group.len() >= 2 && group.contains(&path) {
                group_menu(ui, outline, &group, partial, current, &mut result);
                return;
            }
            let depth = path.len().saturating_sub(1);
            let i = path.last().copied().unwrap_or(0);
            let siblings = match path.split_last() {
                Some((_, parent)) if !parent.is_empty() => item_at(outline, parent).map_or(0, |p| p.children.len()),
                _ => outline.len(),
            };
            // Held apart from `result` so the style and colour submenus can set the choice too.
            let picked = std::cell::Cell::new(None);
            let pick = |ui: &mut egui::Ui, label: &'static str, enabled: bool, action: BmAction| {
                if MenuItem::new(label).enabled(enabled).show(ui).ran {
                    picked.set(Some(action));
                }
            };
            if MenuItem::new(tl!("Rename")).show(ui).ran {
                request_rename(ui.ctx(), list_id, &path);
            }
            let set_page = crate::i18n::fmt(tl!("Set to current page ({n})"), &[("n", &(current + 1).to_string())]);
            if MenuItem::new(set_page).show(ui).ran {
                picked.set(Some(BmAction::SetToCurrentPage(path.clone())));
            }
            if let Some(item) = item_at(outline, &path) {
                // The title's style and colour (ISO 32000-2 §12.3.3, Tables 151 and 152).
                let style = MenuItem::new(tl!("Style")).show(ui);
                let mut styled = None;
                Menu::submenu(tl!("Style"), &style.response).show(ui, |ui, _| {
                    let (mut bold, mut italic) = (item.bold, item.italic);
                    if Checkbox::new(Bind::bound(&mut bold)).label(tl!("Bold")).show(ui).value().is_some() {
                        styled = Some(BmAction::SetStyle(path.clone(), Some(bold), None));
                    }
                    if Checkbox::new(Bind::bound(&mut italic)).label(tl!("Italic")).show(ui).value().is_some() {
                        styled = Some(BmAction::SetStyle(path.clone(), None, Some(italic)));
                    }
                });
                let colour = MenuItem::new(tl!("Colour")).show(ui);
                Menu::submenu(tl!("Colour"), &colour.response).show(ui, |ui, _| {
                    let current = item.color.map(|c| c.map(f64::from));
                    if let Some(c) = crate::comments::colours::palette(ui, tl!("Colour"), current, "bookmark.colour", &app.recent_colours).picked {
                        styled = Some(BmAction::SetColor(path.clone(), c));
                    }
                });
                if styled.is_some() {
                    picked.set(styled);
                }
            }
            pick(ui, tl!("Move up"), i > 0, BmAction::MoveUp(path.clone()));
            pick(ui, tl!("Move down"), i + 1 < siblings, BmAction::MoveDown(path.clone()));
            pick(ui, tl!("Indent"), i > 0, BmAction::Indent(path.clone()));
            pick(ui, tl!("Outdent"), depth > 0, BmAction::Outdent(path.clone()));
            pick(ui, tl!("Cut"), true, BmAction::Cut(path.clone()));
            pick(ui, tl!("Copy"), true, BmAction::Copy(path.clone()));
            let parent = path.get(..depth).unwrap_or_default().to_vec();
            pick(ui, tl!("Paste"), can_paste, BmAction::Paste { parent, index: i.saturating_add(1) });
            pick(ui, tl!("Delete"), true, BmAction::Delete(path.clone()));
            if let Some(action) = picked.take() {
                result.bookmark = Some(action);
            }
        });
        if menu.output.closed.is_some() {
            target = None;
        }
    }
    // PLAN: the open menu's target is egui temp data; the panel's component memory would hold it (as `history.rs`
    // does) once pdf-chrome-w13 passes the body its `BodyCx`.
    ui.data_mut(|d| d.insert_temp(menu_id, target));

    if info.outline_more {
        Notice::new(
            craft::theme::variant::Tone::Neutral,
            tl!("Some bookmarks are not shown here: the panel lists a limited number, nested a limited depth."),
        )
        .show(ui);
    }
    result
}

/// This fork (BOOKMARK.1): the context menu on one of several selected bookmarks. Indent and
/// Outdent move them all; what acts on one bookmark is shown but not offered.
fn group_menu(ui: &mut egui::Ui, outline: &[OutlineItem], group: &[Vec<usize>], partial: bool, current: usize, result: &mut PanelResult) {
    for label in [tl!("Rename"), tl!("Style"), tl!("Colour")] {
        MenuItem::new(label).enabled(false).show(ui);
    }
    let set_page = crate::i18n::fmt(tl!("Set to current page ({n})"), &[("n", &(current + 1).to_string())]);
    MenuItem::new(set_page).enabled(false).show(ui);
    MenuItem::new(tl!("Move up")).enabled(false).show(ui);
    MenuItem::new(tl!("Move down")).enabled(false).show(ui);
    for (label, outdent, action) in [(tl!("Indent"), false, BmAction::IndentSelected), (tl!("Outdent"), true, BmAction::OutdentSelected)] {
        // A window that leaves bookmarks out can't tell where they would go: the document decides.
        let refusal = if partial { None } else { pdfcraft_engine::preview_shift(outline, group, outdent).err() };
        let mut item = MenuItem::new(label).enabled(refusal.is_none());
        if let Some(e) = &refusal {
            let why = shift_refusal(e);
            item = item.tooltip(TooltipSpec::new(why).disabled_text(why));
        }
        if item.show(ui).ran {
            result.bookmark = Some(action);
        }
    }
    // SYNC.16, SYNC.17 (D-A3): upstream's Cut, Copy and Paste take one bookmark and what is under
    // it; not offered for several.
    let one = tl!("Cut, Copy and Paste take one bookmark at a time");
    for label in [tl!("Cut"), tl!("Copy"), tl!("Paste")] {
        MenuItem::new(label).enabled(false).tooltip(TooltipSpec::new(one).disabled_text(one)).show(ui);
    }
    MenuItem::new(tl!("Delete")).enabled(false).show(ui);
}

/// This fork (BOOKMARK.DND.1): how long a drag rests on a closed bookmark before it opens, in
/// seconds.
const HOVER_OPENS_AFTER: f64 = 0.7;

/// This fork (BOOKMARK.DND.1): the share of a row's height at its top and bottom outside its
/// middle, where craft's tree takes a drop into a group (its `reorder::GROUP_EDGE`, which every row
/// is while dragging: see `Rows::has_children`).
const INTO_EDGE: f32 = 0.25;

/// This fork (BOOKMARK.DND.1): the drop after an open group's subtree (`after`, if the pointer is
/// there): on release the move `drop` makes of it; otherwise its mark, drawn as craft draws its own
/// (the drop-mark rule on the drag layer, over a band of the panel's colour), and kept for tests.
fn after_open_step(ui: &egui::Ui, list_id: egui::Id, after: Option<&AfterOpen>, drop: impl FnOnce(&AfterOpen) -> BmAction) -> Option<BmAction> {
    let mark_key = list_id.with("after-open-mark");
    ui.data_mut(|d| d.remove::<[egui::Pos2; 2]>(mark_key));
    let after = after?;
    if ui.input(|i| i.pointer.primary_released()) {
        return Some(drop(after));
    }
    let ppp = ui.ctx().pixels_per_point();
    let (line, halo, panel) = craft::ui::style::StyleCx::with_root(ui.ctx(), |s| {
        let look = s.rule(craft::ui::style::RuleKind::DropMark);
        let thin = s.rule(craft::ui::style::RuleKind::Divider).width.points(ppp);
        ((look.color, look.width.points(ppp)), thin, s.surface(craft::ui::style::SurfaceKind::Panel).fill)
    });
    ui.data_mut(|d| d.insert_temp(mark_key, [after.from, after.to]));
    let painter = craft::ui::contract::ghost::painter(ui.ctx());
    let band = |half: f32| egui::Rect::from_two_pos(after.from, after.to).expand(half);
    painter.rect_filled(band(line.1 / 2.0 + halo), egui::CornerRadius::ZERO, panel);
    painter.rect_filled(band(line.1 / 2.0), egui::CornerRadius::ZERO, line.0);
    ui.ctx().request_repaint();
    None
}

/// This fork (BOOKMARK.DND.1): a drag over the bottom of an open group whose bookmarks show:
/// the dragged bookmarks go after the group and everything under it, at the group's level, and
/// the mark is the line under the last row of that subtree, indented to the group's depth.
#[derive(Clone, Debug, PartialEq)]
struct AfterOpen {
    /// The open group, and its row in the display order.
    group: Vec<usize>,
    row: usize,
    /// Where the dragged bookmarks land: the group's parent, after the group.
    parent: Vec<usize>,
    index: usize,
    /// The mark, from its start to its end.
    from: egui::Pos2,
    to: egui::Pos2,
}

/// This fork (BOOKMARK.DND.1): where each row of the bookmark list was shown, in order.
type Places = Vec<(Vec<usize>, egui::Rect)>;

impl AfterOpen {
    /// The list's test of a spot for its own drag: craft's first-child spot of the open group
    /// `after` is over is refused, so craft shows no mark there and takes no drop.
    fn refusal(after: Option<&Self>) -> impl Fn(&craft::ui::contract::ListDrag<Vec<usize>>, Option<&Vec<usize>>, usize) -> bool + 'static {
        let refused = after.map(|a| (a.group.clone(), a.row));
        move |_, over, insert| !refused.as_ref().is_some_and(|(group, row)| over == Some(group) && insert == row.saturating_add(1))
    }

    /// The place under `pointer` while this list's own drag may move bookmarks (`rows.1`), from
    /// where the rows were shown the pass before (`keep_places`), and the layout's direction.
    fn under(ui: &egui::Ui, list_id: egui::Id, rows: &Rows<'_>, pointer: Option<egui::Pos2>, dragged: &[Vec<usize>]) -> (Option<Self>, bool) {
        let places: Places = ui.data(|d| d.get_temp(list_id.with("row-places"))).unwrap_or_default();
        let rtl: bool = ui.data(|d| d.get_temp(list_id.with("row-rtl"))).unwrap_or(false);
        if !rows.1 {
            return (None, rtl);
        }
        let step = craft::ui::style::StyleCx::with_root(ui.ctx(), |s| s.control().icon);
        (pointer.and_then(|p| Self::at(&rows.0, &places, p, dragged, (step, rtl))), rtl)
    }

    /// Keep where the rows were shown this pass, and the layout's direction, for the next pass's
    /// `under`; `None` (no drag can move bookmarks) forgets them.
    fn keep_places(ui: &egui::Ui, list_id: egui::Id, shown: Option<(Places, bool)>) {
        let (places, rtl) = (list_id.with("row-places"), list_id.with("row-rtl"));
        ui.data_mut(|d| match shown {
            Some((shown, shown_rtl)) => {
                d.insert_temp(places, shown);
                d.insert_temp(rtl, shown_rtl);
            }
            None => d.remove::<Places>(places),
        });
    }

    /// The place under `pointer`, from the rows and where each was shown (`places`), when it is
    /// the bottom of an open group whose bookmarks show and that isn't among the `dragged` ones
    /// (none: no drag) or inside one. `step` is the tree's indent per level, from the start of the row on the side
    /// the layout starts from (`rtl`: the right), as craft's tree indents its own mark.
    fn at(
        rows: &[Row<'_>],
        places: &[(Vec<usize>, egui::Rect)],
        pointer: egui::Pos2,
        dragged: &[Vec<usize>],
        (step, rtl): (f32, bool),
    ) -> Option<Self> {
        // The last place a row was shown at: the list lays its rows out before it shows them.
        let place = |path: &[usize]| places.iter().rev().find(|(p, _)| p.as_slice() == path).map(|(_, r)| *r);
        let (row, at) = rows.iter().enumerate().find_map(|(i, r)| place(&r.path).filter(|rect| rect.contains(pointer)).map(|rect| (i, rect)))?;
        let group = rows.get(row)?;
        let inside = |r: &Row<'_>| r.path.len() > group.path.len() && r.path.starts_with(&group.path);
        if group.item.children.is_empty() || !group.open || !rows.get(row + 1).is_some_and(inside) {
            return None;
        }
        if dragged.is_empty() || dragged.iter().any(|d| group.path.starts_with(d)) || at.height() <= 0.0 {
            return None;
        }
        if (pointer.y - at.min.y) / at.height() < 1.0 - INTO_EDGE {
            return None;
        }
        let last = rows.iter().skip(row + 1).take_while(|r| inside(r)).last()?;
        let end = place(&last.path)?;
        let (index, parent) = group.path.split_last()?;
        let reach = parent.len() as f32 * step;
        let (left, right) = if rtl { (at.min.x, at.max.x - reach) } else { (at.min.x + reach, at.max.x) };
        Some(AfterOpen {
            group: group.path.clone(),
            row,
            parent: parent.to_vec(),
            index: index.saturating_add(1),
            from: egui::pos2(left, end.max.y),
            to: egui::pos2(right, end.max.y),
        })
    }
}

/// This fork (BOOKMARK.DND.1): where a drop the list reports lands in the outline: the parent
/// and the place in its list as it is now (past the end appends). `rows` is the display order
/// the list was shown in; `moved.to` counts in it once `moved.keys` are taken out.
fn drop_place(rows: &[Row<'_>], moved: &ReorderMove<Vec<usize>>, into: Option<&[usize]>) -> Option<(Vec<usize>, usize)> {
    if moved.copy || moved.keys.is_empty() {
        return None;
    }
    let parent = moved.parent.clone().unwrap_or_default();
    // A drop into the middle of a row adds the last child, whether or not the row is open.
    if moved.parent.is_some() && into == Some(parent.as_slice()) {
        return Some((parent, usize::MAX));
    }
    let remaining = rows.iter().map(|r| r.path.as_slice()).filter(|p| !moved.keys.iter().any(|k| k.as_slice() == *p));
    // The row the bookmarks land before, past what is inside a moved bookmark (that moves too).
    let next = remaining.skip(moved.to).find(|p| !moved.keys.iter().any(|k| p.starts_with(k)));
    let index = match next {
        Some(path) if path.len() == parent.len() + 1 && path.starts_with(&parent) => path.last().copied().unwrap_or(0),
        // Past the last of the parent's children: after them all.
        _ => usize::MAX,
    };
    Some((parent, index))
}

#[cfg(test)]
mod drop_places {
    use super::{AfterOpen, Places, Row, drop_place};
    use craft::ui::contract::ReorderMove;
    use pdfcraft_render::OutlineItem;

    fn bookmark() -> OutlineItem {
        OutlineItem {
            title: String::new(),
            page: None,
            view: Default::default(),
            action: None,
            children: Vec::new(),
            open: false,
            color: None,
            italic: false,
            bold: false,
        }
    }

    fn rows<'a>(item: &'a OutlineItem, paths: &[&[usize]]) -> Vec<Row<'a>> {
        paths.iter().map(|p| Row { path: p.to_vec(), item, open: true }).collect()
    }

    fn mv(keys: &[&[usize]], to: usize, parent: Option<&[usize]>) -> ReorderMove<Vec<usize>> {
        let keys: Vec<Vec<usize>> = keys.iter().map(|k| k.to_vec()).collect();
        ReorderMove::new(keys[0].clone(), keys, to, false).in_group(parent.map(<[usize]>::to_vec))
    }

    #[test]
    fn a_drop_lands_before_the_row_that_follows_it_in_its_parents_list_as_it_is() {
        let item = bookmark();
        // [0] [0,0] [0,1] [1] [2]
        let shown = rows(&item, &[&[0], &[0, 0], &[0, 1], &[1], &[2]]);
        // [2] dragged between [0,0] and [0,1]: remaining [0] [0,0] [0,1] [1], to 2, inside [0].
        assert_eq!(drop_place(&shown, &mv(&[&[2]], 2, Some(&[0])), None), Some((vec![0], 1)));
        // [0,1] dragged to the top: before [0], at the top level.
        assert_eq!(drop_place(&shown, &mv(&[&[0, 1]], 0, None), None), Some((vec![], 0)));
    }

    #[test]
    fn a_drop_after_a_groups_last_child_appends_to_the_group() {
        let item = bookmark();
        let shown = rows(&item, &[&[0], &[0, 0], &[1], &[2]]);
        // [2] dropped after [0,0] inside [0]: the next row, [1], is not [0]'s child.
        assert_eq!(drop_place(&shown, &mv(&[&[2]], 2, Some(&[0])), None), Some((vec![0], usize::MAX)));
    }

    #[test]
    fn what_is_inside_a_moved_bookmark_moves_with_it_and_is_not_a_target() {
        let item = bookmark();
        let shown = rows(&item, &[&[0], &[1], &[1, 0], &[2]]);
        // [1] dragged up one level row: remaining [0] [1,0] [2]; to 1 means past [0] at the top
        // level, and [1,0] (inside the moved bookmark) is skipped: before [2].
        assert_eq!(drop_place(&shown, &mv(&[&[1]], 1, None), None), Some((vec![], 2)));
    }

    #[test]
    fn a_copy_is_not_a_move() {
        let item = bookmark();
        let shown = rows(&item, &[&[0], &[1]]);
        let mut copy = mv(&[&[1]], 0, None);
        copy.copy = true;
        assert_eq!(drop_place(&shown, &copy, None), None);
    }

    #[test]
    fn a_drop_into_the_middle_of_a_row_adds_its_last_child() {
        let item = bookmark();
        // [0] open with [0,0]; [1] a bookmark without children.
        let shown = rows(&item, &[&[0], &[0, 0], &[1], &[2]]);
        // [2] into [0]: craft reports it as before [0,0] inside [0]; the middle makes it the last.
        assert_eq!(drop_place(&shown, &mv(&[&[2]], 1, Some(&[0])), Some(&[0])), Some((vec![0], usize::MAX)));
        // The same place reached over [0]'s bottom edge (not its middle) stays the first child.
        assert_eq!(drop_place(&shown, &mv(&[&[2]], 1, Some(&[0])), None), Some((vec![0], 0)));
        // [2] into [1], which has no children yet.
        assert_eq!(drop_place(&shown, &mv(&[&[2]], 3, Some(&[1])), Some(&[1])), Some((vec![1], usize::MAX)));
        // A middle under the pointer that isn't the drop's parent changes nothing.
        assert_eq!(drop_place(&shown, &mv(&[&[2]], 1, Some(&[0])), Some(&[1])), Some((vec![0], 0)));
    }

    /// `[0] [0,0] [0,1] [1]`, every row 10 high from y = 0 and 100 wide, `[0]` a group.
    fn shown<'a>(group: &'a OutlineItem, leaf: &'a OutlineItem, open: bool) -> (Vec<Row<'a>>, Places) {
        let paths: Vec<Vec<usize>> = if open { vec![vec![0], vec![0, 0], vec![0, 1], vec![1]] } else { vec![vec![0], vec![1]] };
        let rows = paths.iter().map(|p| Row { path: p.clone(), item: if p == &[0] { group } else { leaf }, open: open && p == &[0] }).collect();
        let places = paths
            .iter()
            .enumerate()
            .map(|(i, p)| (p.clone(), egui::Rect::from_min_size(egui::pos2(0.0, i as f32 * 10.0), egui::vec2(100.0, 10.0))))
            .collect();
        (rows, places)
    }

    fn group() -> OutlineItem {
        OutlineItem { children: vec![bookmark(), bookmark()], ..bookmark() }
    }

    #[test]
    fn the_bottom_of_an_open_group_is_after_its_subtree_at_its_level() {
        let (g, b) = (group(), bookmark());
        let (rows, places) = shown(&g, &b, true);
        let after = AfterOpen::at(&rows, &places, egui::pos2(50.0, 9.0), &[vec![1]], (16.0, false)).unwrap();
        assert_eq!((after.group.clone(), after.row, after.parent.clone(), after.index), (vec![0], 0, vec![], 1));
        assert_eq!((after.from, after.to), (egui::pos2(0.0, 30.0), egui::pos2(100.0, 30.0)), "under [0,1]");
        let rtl = AfterOpen::at(&rows, &places, egui::pos2(50.0, 9.0), &[vec![1]], (16.0, true)).unwrap();
        assert_eq!((rtl.from, rtl.to), (after.from, after.to), "the top level has no indent either way");
        // Its middle and top, its children, a closed group, and a group dragged itself are not.
        for y in [5.0, 1.0, 15.0, 29.0, 35.0] {
            assert_eq!(AfterOpen::at(&rows, &places, egui::pos2(50.0, y), &[vec![1]], (16.0, false)), None, "{y}");
        }
        assert_eq!(AfterOpen::at(&rows, &places, egui::pos2(50.0, 9.0), &[vec![0]], (16.0, false)), None);
        let (closed, places) = shown(&g, &b, false);
        assert_eq!(AfterOpen::at(&closed, &places, egui::pos2(50.0, 9.0), &[vec![1]], (16.0, false)), None);
    }

    #[test]
    fn one_level_down_the_line_is_indented_from_the_side_the_layout_starts() {
        let (g, b, inner) = (group(), bookmark(), group());
        let (mut rows, mut places) = shown(&g, &b, true);
        // The group one level down: [0] [0,0]+ [0,0,0] [1].
        rows[1].item = &inner;
        rows[1].open = true;
        rows[2].path = vec![0, 0, 0];
        places[2].0 = vec![0, 0, 0];
        let ltr = AfterOpen::at(&rows, &places, egui::pos2(50.0, 19.0), &[vec![1]], (16.0, false)).unwrap();
        assert_eq!((ltr.parent.clone(), ltr.index), (vec![0], 1));
        assert_eq!((ltr.from, ltr.to), (egui::pos2(16.0, 30.0), egui::pos2(100.0, 30.0)));
        let rtl = AfterOpen::at(&rows, &places, egui::pos2(50.0, 19.0), &[vec![1]], (16.0, true)).unwrap();
        assert_eq!((rtl.from, rtl.to), (egui::pos2(0.0, 30.0), egui::pos2(84.0, 30.0)));
    }
}
