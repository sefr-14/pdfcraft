//! Not painting an immediate viewport's frame that would show what it already shows.
//!
//! An immediate viewport (a secondary window drawn from inside its parent's pass) runs a pass
//! every time its parent does, whether anything changed in it or not. Painting and presenting
//! such a frame is most of what an idle secondary window costs. [`IdleFrame`] decides, after the
//! pass and before tessellation, whether the frame can be left out: the window keeps showing the
//! last frame it presented, which is the same picture.
//!
//! Identical shapes alone are not enough. A frame is painted unless all of these hold:
//! - the last frame was presented (none is assumed after a surface error, or a failed swap);
//! - nothing asked for this window since: no redraw request from the system (an exposed or
//!   uncovered window), no repaint request for it from egui (input, an animation, an
//!   asynchronous update calling `request_repaint_of`), no resize or scale change event;
//! - the same physical size and the same pixels per point (a move to a monitor of another scale
//!   changes them);
//! - no texture changes of its own are waiting ([`TexturesDelta`] not empty);
//! - no texture the frame draws was set, updated or freed since it was presented, by any
//!   viewport (a shared texture can change in another window's pass): see [`TextureLog`];
//! - no paint callbacks (their output is not described by the shapes);
//! - the same shapes.
//!
//! Anything else paints, as before.

use egui::{TextureId, epaint::ClippedShape, epaint::Shape, epaint::textures::TexturesDelta};

/// What a viewport last presented, and whether something asked for it since.
#[derive(Default)]
pub struct IdleFrame {
    last: Option<LastFrame>,
    /// Something asked for this window since it last presented: paint the next frame.
    asked: bool,
}

struct LastFrame {
    pixels_per_point: f32,
    size_in_pixels: [u32; 2],
    shapes: Vec<ClippedShape>,
    /// The textures the shapes draw (the font texture always: untextured shapes use its white
    /// texel).
    textures: Vec<TextureId>,
    /// [`TextureLog::now`] when it was presented.
    texture_time: u64,
}

impl IdleFrame {
    /// Something asked for this window (a system redraw request, a repaint request for it,
    /// input, a resize or scale change, a lost frame): the next frame is painted.
    pub fn ask(&mut self) {
        self.asked = true;
    }

    /// Whether the frame of this pass shows what the window shows already, so painting it can be
    /// left out. `pending` is the viewport's texture changes still to be applied.
    pub fn unchanged(
        &self,
        pixels_per_point: f32,
        size_in_pixels: [u32; 2],
        shapes: &[ClippedShape],
        pending: &TexturesDelta,
        log: &TextureLog,
    ) -> bool {
        let Some(last) = &self.last else { return false };
        !self.asked
            && pending.is_empty()
            && last.pixels_per_point == pixels_per_point
            && last.size_in_pixels == size_in_pixels
            && !log.changed_since(&last.textures, last.texture_time)
            && last.shapes.as_slice() == shapes
    }

    /// The frame was painted. `presented` is false when it may not have reached the screen (a
    /// surface error, a failed swap): then the next frame is painted whatever it shows.
    pub fn painted(
        &mut self,
        pixels_per_point: f32,
        size_in_pixels: [u32; 2],
        shapes: Vec<ClippedShape>,
        presented: bool,
        log: &TextureLog,
    ) {
        let Some(textures) = textures_of(&shapes) else {
            // Paint callbacks: their output isn't described by the shapes, so never skip.
            self.last = None;
            self.asked = false;
            return;
        };
        self.last = presented.then(|| LastFrame {
            pixels_per_point,
            size_in_pixels,
            shapes,
            textures,
            texture_time: log.now(),
        });
        self.asked = false;
    }
}

/// The textures `shapes` draw, or `None` when one of them is a paint callback.
fn textures_of(shapes: &[ClippedShape]) -> Option<Vec<TextureId>> {
    fn walk(shape: &Shape, out: &mut Vec<TextureId>) -> bool {
        match shape {
            Shape::Callback(_) => false,
            Shape::Vec(shapes) => shapes.iter().all(|s| walk(s, out)),
            other => {
                let id = other.texture_id();
                if !out.contains(&id) {
                    out.push(id);
                }
                true
            }
        }
    }
    let mut out = vec![TextureId::default()];
    shapes
        .iter()
        .all(|s| walk(&s.shape, &mut out))
        .then_some(out)
}

/// When each texture last changed, for every viewport: a viewport's texture changes are applied
/// when that viewport paints, but the texture may be drawn by another one too.
#[derive(Default)]
pub struct TextureLog {
    now: u64,
    changed: std::collections::HashMap<TextureId, u64>,
    /// Changes up to this time are no longer logged: a frame presented before it is painted.
    forgot: u64,
}

/// Entries kept at most; past this the oldest half is forgotten, and every viewport paints once
/// (an entry missing for a texture changed since is never taken as "unchanged": see `forgot`).
const MAX_LOGGED: usize = 4096;

impl TextureLog {
    /// A pass produced `delta` (before it is applied by whichever viewport paints it).
    ///
    /// The font texture (`TextureId::default()`) grows by partial updates written into space no
    /// glyph used yet, which changes no pixel a frame already shows; a full replacement or a
    /// free of it counts. Every other texture counts for any update.
    pub fn note(&mut self, delta: &TexturesDelta) {
        if delta.is_empty() {
            return;
        }
        self.now += 1;
        let now = self.now;
        #[expect(clippy::iter_over_hash_type)] // Order doesn't matter here
        for (id, deltas) in &delta.set {
            let font_growth = *id == TextureId::default() && deltas.iter().all(|d| d.pos.is_some());
            if !font_growth {
                self.changed.insert(*id, now);
            }
        }
        #[expect(clippy::iter_over_hash_type)] // Order doesn't matter here
        for id in &delta.free {
            self.changed.insert(*id, now);
        }
        if self.changed.len() > MAX_LOGGED {
            let mut times: Vec<u64> = self.changed.values().copied().collect();
            times.sort_unstable();
            let cut = times.get(times.len() / 2).copied().unwrap_or(now);
            self.changed.retain(|_, t| *t >= cut);
            self.forgot = cut;
        }
    }

    fn now(&self) -> u64 {
        self.now
    }

    /// Whether any of `textures` changed after `time`.
    fn changed_since(&self, textures: &[TextureId], time: u64) -> bool {
        time < self.forgot
            || textures
                .iter()
                .any(|id| self.changed.get(id).is_some_and(|t| *t > time))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{
        Color32, ColorImage, Pos2, Rect, TextureOptions,
        epaint::{ImageDelta, RectShape, Shape},
    };

    fn shapes(color: Color32, texture: Option<TextureId>) -> Vec<ClippedShape> {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(10.0, 10.0));
        let shape = match texture {
            Some(id) => Shape::image(
                id,
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                color,
            ),
            None => Shape::Rect(RectShape::filled(rect, 0.0, color)),
        };
        vec![ClippedShape::new(Rect::EVERYTHING, shape)]
    }

    fn set(id: TextureId, partial: bool) -> TexturesDelta {
        let image = ImageDelta {
            image: ColorImage::filled([2, 2], Color32::RED).into(),
            options: TextureOptions::LINEAR,
            pos: partial.then_some([0, 0]),
        };
        let mut d = TexturesDelta::default();
        d.set.insert(id, core::iter::once(image).collect());
        d
    }

    const PPP: f32 = 1.5;
    const SIZE: [u32; 2] = [800, 600];

    /// A frame presented, then the same frame: left out. Anything that changes it is painted.
    #[test]
    fn only_the_same_frame_with_nothing_asked_is_left_out() {
        let log = TextureLog::default();
        let none = TexturesDelta::default();
        let a = shapes(Color32::WHITE, None);
        let mut f = IdleFrame::default();
        assert!(
            !f.unchanged(PPP, SIZE, &a, &none, &log),
            "nothing presented yet"
        );
        f.painted(PPP, SIZE, a.clone(), true, &log);
        assert!(f.unchanged(PPP, SIZE, &a, &none, &log));
        assert!(
            !f.unchanged(PPP, SIZE, &shapes(Color32::BLACK, None), &none, &log),
            "other shapes"
        );
        assert!(!f.unchanged(2.0, SIZE, &a, &none, &log), "another scale");
        assert!(
            !f.unchanged(PPP, [801, 600], &a, &none, &log),
            "another size"
        );
        let mut pending = set(TextureId::Managed(7), false);
        assert!(
            !f.unchanged(PPP, SIZE, &a, &pending, &log),
            "its own texture changes waiting"
        );
        pending.clear();
    }

    /// Asked for (a system redraw request, a repaint request, input, resize, scale), the next
    /// frame is painted even if it is the same; after that it can be left out again.
    #[test]
    fn a_window_asked_for_paints_its_next_frame() {
        let log = TextureLog::default();
        let none = TexturesDelta::default();
        let a = shapes(Color32::WHITE, None);
        let mut f = IdleFrame::default();
        f.painted(PPP, SIZE, a.clone(), true, &log);
        f.ask();
        assert!(!f.unchanged(PPP, SIZE, &a, &none, &log));
        f.painted(PPP, SIZE, a.clone(), true, &log);
        assert!(f.unchanged(PPP, SIZE, &a, &none, &log));
    }

    /// A frame that may not have reached the screen (surface error, failed swap) is not taken
    /// as shown.
    #[test]
    fn a_frame_not_presented_is_painted_again() {
        let log = TextureLog::default();
        let none = TexturesDelta::default();
        let a = shapes(Color32::WHITE, None);
        let mut f = IdleFrame::default();
        f.painted(PPP, SIZE, a.clone(), false, &log);
        assert!(!f.unchanged(PPP, SIZE, &a, &none, &log));
    }

    /// A texture the frame draws, changed or freed in any viewport's pass, paints it; a change
    /// to a texture it doesn't draw doesn't; the font texture's growth doesn't, its replacement does.
    #[test]
    fn texture_changes_anywhere_paint_the_frames_that_draw_them() {
        let mut log = TextureLog::default();
        let none = TexturesDelta::default();
        let tex = TextureId::Managed(3);
        let a = shapes(Color32::WHITE, Some(tex));
        let mut f = IdleFrame::default();
        f.painted(PPP, SIZE, a.clone(), true, &log);
        let mut other = set(TextureId::Managed(9), false);
        log.note(&other);
        other.clear();
        assert!(f.unchanged(PPP, SIZE, &a, &none, &log), "another texture");
        let mut grow = set(TextureId::default(), true);
        log.note(&grow);
        grow.clear();
        assert!(
            f.unchanged(PPP, SIZE, &a, &none, &log),
            "the font texture grew"
        );
        for mut change in [set(tex, true), set(tex, false)] {
            log.note(&change);
            change.clear();
            assert!(
                !f.unchanged(PPP, SIZE, &a, &none, &log),
                "its texture updated"
            );
            f.painted(PPP, SIZE, a.clone(), true, &log);
        }
        let mut freed = TexturesDelta::default();
        freed.free.insert(tex);
        log.note(&freed);
        freed.clear();
        assert!(
            !f.unchanged(PPP, SIZE, &a, &none, &log),
            "its texture freed"
        );
        let mut font = set(TextureId::default(), false);
        f.painted(PPP, SIZE, a.clone(), true, &log);
        log.note(&font);
        font.clear();
        assert!(
            !f.unchanged(PPP, SIZE, &a, &none, &log),
            "the font texture replaced"
        );
    }

    /// A frame with a paint callback is always painted.
    #[test]
    fn paint_callbacks_are_always_painted() {
        let log = TextureLog::default();
        let none = TexturesDelta::default();
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(10.0, 10.0));
        let cb = vec![ClippedShape::new(
            Rect::EVERYTHING,
            Shape::Callback(egui::epaint::PaintCallback {
                rect,
                callback: std::sync::Arc::new(()),
            }),
        )];
        let mut f = IdleFrame::default();
        f.painted(PPP, SIZE, cb.clone(), true, &log);
        assert!(!f.unchanged(PPP, SIZE, &cb, &none, &log));
    }

    /// The log stays bounded; frames presented before what it forgot are painted.
    #[test]
    fn the_texture_log_is_bounded_and_forgetting_paints() {
        let mut log = TextureLog::default();
        let none = TexturesDelta::default();
        let a = shapes(Color32::WHITE, None);
        let mut f = IdleFrame::default();
        f.painted(PPP, SIZE, a.clone(), true, &log);
        for i in 0..(3 * MAX_LOGGED as u64) {
            let mut d = set(TextureId::Managed(1000 + i), false);
            log.note(&d);
            d.clear();
            assert!(log.changed.len() <= MAX_LOGGED + 1);
        }
        assert!(
            !f.unchanged(PPP, SIZE, &a, &none, &log),
            "presented before what the log forgot"
        );
        f.painted(PPP, SIZE, a.clone(), true, &log);
        assert!(f.unchanged(PPP, SIZE, &a, &none, &log));
    }
}
