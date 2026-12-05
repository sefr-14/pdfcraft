// Modified by the PdfCraft Overlay fork (sefr-14/pdfcraft); changes are recorded in its Git history.
//! Escape takes one step back per press (this fork, OV11; SYNC.18b: on upstream's Cancel intent).
//!
//! The framework fires Cancel only when no dialog, prompt, menu, popup or text field has the key,
//! so those keep their own Escape. Escape in a pending calibration's known-distance field cancels
//! the calibration (the Measure panel, [`crate::measure_ui`]). Then, one step per press:
//!
//! 1. The first key of a tool-key pair waiting for its second (KEY.1). Else a guide being pulled
//!    out of a ruler or moved (it goes back), else the selected guide.
//! 2. With a measuring tool: the points of a measurement in progress, else a calibration waiting
//!    for its known distance (fields back as they were), else the selected measurement or comment.
//! 3. Upstream's own steps: the find bar, then full screen ([`PdfCraftApp::escape`]).
//! 4. A measuring tool with nothing left to cancel gives way to Select.
//!
//! Only the active view takes part: an inactive tile's measurement is left as it is.

use crate::{PdfCraftApp, QuickTool};

impl PdfCraftApp {
    /// Escape's fork steps (see the module docs), before upstream's own. Returns whether one was
    /// taken, so the press does nothing else.
    pub(crate) fn escape_step(&mut self, ctx: &egui::Context) -> bool {
        // The update dialog (UPD.1) is dismissed: an offer is postponed, as its own Escape did.
        if self.updates.open {
            self.updates.escape = true;
            ctx.request_repaint();
            return true;
        }
        // The Overlay wizard under the pointer keeps the press for itself.
        let wizard = ctx.pointer_hover_pos().and_then(|p| ctx.layer_id_at(p)).is_some_and(|l| l.id == crate::overlay_ui::wizard_id());
        if wizard || self.combine_tab.preview.is_some() {
            return true;
        }
        // A field that had the keyboard let go of it: that is this press's step. In the known
        // distance of a calibration, it also cancels the calibration waiting for it.
        if let Some(field) = self.field_had_keyboard {
            if let Some(view) = self.active.and_then(|i| self.views.get_mut(i))
                && view.session.measure.known_field == Some(field)
            {
                view.session.measure.cancel_calibration();
            }
            // The field lets go of the keyboard (a craft field keeps it when it passes Escape on).
            // The field's focus may sit on its text part, a widget of its own: both let go.
            ctx.memory_mut(|mem| {
                if let Some(focused) = mem.focused() {
                    mem.surrender_focus(focused);
                }
                mem.surrender_focus(field);
            });
            return true;
        }
        // A tool-key pair half typed (D, R) is dropped, and that is all this press does (KEY.1).
        if self.pending_keys.take().is_some() {
            return true;
        }
        let measuring = matches!(self.quick_tool, QuickTool::Measure(_));
        let Some(i) = self.active.filter(|&i| i < self.views.len()) else { return false };
        let view = &mut self.views[i];
        // A guide held by the pointer goes back; else the selected guide is let go of.
        let id = view.id;
        if crate::guides::cancel_drag(view, &mut self.doc_prefs, id) || view.guides.selected.take().is_some() {
            return true;
        }
        if !measuring {
            return false;
        }
        let m = &mut view.session.measure;
        if !m.points.is_empty() {
            m.cancel();
            return true;
        }
        if m.cancel_calibration() {
            return true;
        }
        if !view.session.comments.selection().is_empty() {
            // A measurement picked in the panel's list: its reading goes with it.
            view.session.comments.clear_selection();
            view.session.measure.reading = None;
            view.session.measure.scale = None;
            return true;
        }
        // The find bar closes first (upstream's step); then the tool gives way to Select.
        if view.escape_closes_find() {
            return false;
        }
        view.session.measure.cancel();
        self.quick_tool = QuickTool::Select;
        true
    }
}
