// Modified by the PdfCraft Overlay fork (sefr-14/pdfcraft); changes are recorded in its Git history.
use super::*;

impl PdfCraftApp {
    /// The keyboard of a window other than the first, at the start of its pass and from its own
    /// input (TAB.WINDOW.1): what the first window's `logic` does with its keys, in the same
    /// order. Shortcuts (Ctrl+W, Rotate, zoom, the page keys…) act on this window's tabs; a
    /// question shown here reads its keys here; a dialog open in another window holds this one
    /// (T-3, in [`Self::shortcuts`]). The first window's keys stay in `logic`.
    pub(crate) fn window_keys(&mut self, ctx: &egui::Context) {
        if !self.drawing_other_window() {
            return;
        }
        // Shortcuts deferred last pass of this window: its field has taken that typing since.
        let deferred = std::mem::take(&mut self.win.deferred_commands);
        // The input a click in this window's menu stands for, before anything reads its keys.
        self.release_menu_input(ctx);
        craft_menu::bar::leave_for_shortcut(ctx);
        self.win.hotbar.close_hidden_picker(ctx, self.hotbar_hidden());
        self.win.page_keys = page_keys::PageKeys::new(self.over_pages(ctx));
        self.shortcuts(ctx);
        let blocked = self.modal_open() || self.win.palette_open || !ctx.input(|i| i.focused);
        let tiled = self.tiled();
        for (index, view) in self.win.views.iter_mut().enumerate() {
            let shut = blocked || self.win.active != Some(index);
            view.objects.set_input_blocked(shut);
            if blocked || (self.win.active != Some(index) && !tiled) {
                view.auto_scroll.cancel();
                if matches!(self.win.quick_tool, QuickTool::EditText | QuickTool::AddText) {
                    view.cancel_edit_text_gestures();
                }
            }
        }
        if self.process_pending_edits() && self.close_request.is_none() {
            for (id, view) in deferred {
                if self.active_key() == view {
                    self.execute(id);
                }
            }
        }
    }

    pub(crate) fn shortcuts(&mut self, ctx: &egui::Context) {
        // This frame's Escape is free until something owns it (this fork, OV11: `escape`).
        self.escape_reserved = false;
        // A dialog or question open in another window holds this one (T-3): its keys answer
        // nothing and run nothing here. The window showing it reads them (`dialog_keys`).
        if self.blocked_by_dialog() {
            self.escape_reserved = true;
            return;
        }
        // "Save changes?" is modal: its keys are its own (⌘D is Don't save there, not Document
        // properties; Escape cancels it rather than clearing a selection), and nothing may run
        // underneath it. They are read here, before the canvas can consume them.
        if self.close_request.is_some() {
            self.escape_reserved = true;
            // These dialogs are drawn after the save prompt and own the keyboard while open.
            // Don't let Escape or Return resolve unsaved work underneath one.
            #[cfg(not(target_arch = "wasm32"))]
            if self.script_pending.as_ref().is_some_and(|pending| pending.has_prompt()) {
                return;
            }
            let covered = self.pending_link.is_some()
                || self.pending_remote_link.is_some()
                || self.pending_full_screen.is_some()
                || self.updates.open
                || self.dialog.is_some()
                || self.unlock_prompt.is_some();
            if !covered && let Some(choice) = dialogs::save_prompt_key(ctx, &mut self.save_prompt_button) {
                self.resolve_close(ctx, choice);
            }
            return;
        }
        // The other dialogs and prompts are modal too (⌘W closed the file behind Preferences,
        // #870).
        // (A window other than the first reads only these, while the dialog shows in it:
        // `dialog_keys`.)
        if self.modal_open() {
            self.escape_reserved = true;
            return;
        }
        // Escape ends a middle-button gesture: the active view's, or in Tile View any tile's.
        let (tiled, active) = (self.tiled(), self.win.active);
        if self.win.views.iter_mut().enumerate().any(|(i, v)| (tiled || active == Some(i)) && v.auto_scroll.escape(ctx)) {
            return;
        }
        // The in-window menu bar holds the keys while one of its menus is open or it has the
        // keyboard (Alt, F10); a command shortcut has left it already (`logic`) and runs. The
        // chords wait meanwhile: the registered commands', Select all and the view's.
        let chords = !craft_menu::bar::is_open(ctx) && !craft_menu::bar::is_focused(ctx);
        // The pages' own chords (Select all, the view's) don't reach pages something covers: the
        // full-screen and update prompts, or the OCR Verify screen in their place (a dialog has
        // returned above, and the palette holds the keyboard).
        let page_chords = !self.covers_pages();
        if chords {
            self.registry_shortcuts(ctx);
            // One step back per press; leaving full screen is the last one (`escape_late`).
            self.escape_step(ctx);
        } else {
            // Escape closes the open menu (or leaves the bar): nothing underneath reacts.
            self.escape_reserved = true;
        }
        // Leaving full screen is Escape's last step (`escape_late`, this fork's OV11 chain); upstream's
        // "Esc leaves full screen" preference (#5302) is honoured there.
        if let Some(i) = self.win.active {
            if page_chords && chords {
                self.select_all_keys(i, ctx);
            }
            self.tool_keys(i, ctx);
            let keys = self.win.page_keys;
            if self.win.quick_tool == QuickTool::EditText
                && let Some(doc) = self.session.get(self.win.views[i].id).filter(|d| d.allows_modification())
            {
                object_ui::nudge_keys(ctx, keys, &mut self.win.views[i], doc);
                object_ui::delete_keys(ctx, keys, &mut self.win.views[i]);
            } else if let Some(doc) = self.session.get(self.win.views[i].id).filter(|d| d.allows_annotation()) {
                comments::nudge_keys(ctx, keys, &mut self.win.views[i], &doc.info);
            }
            // A selected field moves with the arrows too (Prepare a form, #2608), before the view
            // turns the page with them.
            if self.is_preparing()
                && let Some(doc) = self.session.get(self.win.views[i].id).filter(|d| d.allows_modification())
            {
                prepare::nudge_keys(ctx, keys, &mut self.win.views[i], doc);
            }
            canvas::shortcuts(&mut self.win.views[i], ctx, keys, chords && page_chords, self.scroll_speed);
            self.clipboard_keys(i, ctx);
            self.image_pick_keys(i, ctx);
        }
    }
}

impl PdfCraftApp {
    /// ⌘A selects all of the document or the page grid, unless a text field or overlay owns the
    /// keyboard.
    fn select_all_keys(&mut self, i: usize, ctx: &egui::Context) {
        use egui::Key;
        let pages_owns_keyboard =
            self.win.right == Some(RightPanel::Pages) && self.win.views[i].pages_focus_id.is_some_and(|id| ctx.memory(|m| m.has_focus(id)));
        if self.dialog.is_none()
            && !self.win.palette_open
            && (pages_owns_keyboard || !ctx.egui_wants_keyboard_input())
            && ctx.input_mut(|input| input.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::A)))
        {
            let view = &self.win.views[i];
            // A paragraph or text box open for typing keeps ⌘A for its own text.
            let edit_objects = self.win.quick_tool == QuickTool::EditText && view.line_editor.is_none() && view.content.draft.is_none();
            if pages_owns_keyboard {
                self.win.views[i].select_all_pages();
            } else if let Some(doc) = self.session.get(view.id).filter(|d| edit_objects && d.allows_modification()) {
                object_ui::select_all(&mut self.win.views[i], doc);
            } else if self.is_preparing() {
                if let Some(doc) = self.session.get(self.win.views[i].id) {
                    prepare::select_all(&mut self.win.views[i], &doc.form);
                }
            } else {
                self.win.views[i].select_all();
            }
        }
    }
}
