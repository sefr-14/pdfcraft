// Modified by the PdfCraft Overlay fork (sefr-14/pdfcraft); changes are recorded in its Git history.
//! This fork (SYNC.18b): the few design tokens and small egui widgets the fork's own panels draw
//! with (the Review Overlay wizard, the rulers' menu, Check for updates, Tile View). Upstream
//! rebuilt its interface on the craft framework (#8160) and removed its `theme` and `widgets`
//! modules; these are what remained of them that the fork uses, kept here so those panels look
//! and behave as they did. Upstream's own interface never uses them.

/// Colours and fonts.
pub(crate) mod theme {
    use egui::{Color32, CornerRadius, FontId, Rect, Response, Vec2};

    /// The palette of the light or the dark theme, picked by egui's visuals.
    #[derive(Clone, Copy, Debug)]
    pub struct Tokens {
        pub panel: Color32,
        /// Mode bar, panels and the rulers' strips.
        pub chrome: Color32,
        /// The document area behind the pages.
        pub pasteboard: Color32,
        pub card: Color32,
        pub border: Color32,
        pub divider: Color32,
        pub text: Color32,
        pub text_muted: Color32,
        pub text_faint: Color32,
        pub icon: Color32,
        pub hover: Color32,
        pub pressed: Color32,
        pub selected: Color32,
        pub accent: Color32,
        pub accent_text: Color32,
        pub accent_soft: Color32,
    }

    impl Tokens {
        /// The tokens of the theme `ctx` shows.
        pub fn get(ctx: &egui::Context) -> Self {
            if ctx.global_style().visuals.dark_mode { Self::DARK } else { Self::LIGHT }
        }

        const LIGHT: Self = Self {
            panel: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            chrome: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            pasteboard: Color32::from_rgb(0xF1, 0xF1, 0xF3),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            border: Color32::from_rgb(0xDA, 0xDA, 0xDE),
            divider: Color32::from_rgb(0xE8, 0xE8, 0xEB),
            text: Color32::from_rgb(0x22, 0x22, 0x26),
            text_muted: Color32::from_rgb(0x5E, 0x5E, 0x66),
            text_faint: Color32::from_rgb(0x6B, 0x6B, 0x73),
            icon: Color32::from_rgb(0x44, 0x44, 0x4B),
            hover: Color32::from_rgb(0xF0, 0xF0, 0xF3),
            pressed: Color32::from_rgb(0xE4, 0xE4, 0xE9),
            selected: Color32::from_rgb(0xE6, 0xEE, 0xFD),
            accent: Color32::from_rgb(0x1B, 0x63, 0xE0),
            accent_text: Color32::from_rgb(0x17, 0x55, 0xC4),
            accent_soft: Color32::from_rgb(0xE3, 0xEC, 0xFD),
        };

        const DARK: Self = Self {
            panel: Color32::from_rgb(0x26, 0x26, 0x2A),
            chrome: Color32::from_rgb(0x26, 0x26, 0x2A),
            pasteboard: Color32::from_rgb(0x19, 0x19, 0x1C),
            card: Color32::from_rgb(0x2E, 0x2E, 0x33),
            border: Color32::from_rgb(0x3C, 0x3C, 0x43),
            divider: Color32::from_rgb(0x33, 0x33, 0x39),
            text: Color32::from_rgb(0xEC, 0xEC, 0xEF),
            text_muted: Color32::from_rgb(0xAE, 0xAE, 0xB6),
            text_faint: Color32::from_rgb(0x97, 0x97, 0x9E),
            icon: Color32::from_rgb(0xD4, 0xD4, 0xDA),
            hover: Color32::from_rgb(0x34, 0x34, 0x3A),
            pressed: Color32::from_rgb(0x3E, 0x3E, 0x45),
            selected: Color32::from_rgb(0x23, 0x3A, 0x63),
            accent: Color32::from_rgb(0x4B, 0x8B, 0xF5),
            accent_text: Color32::from_rgb(0x8C, 0xB6, 0xFA),
            accent_soft: Color32::from_rgb(0x24, 0x36, 0x57),
        };
    }

    /// The interface font at `size`. The framework installs one proportional family; the weights
    /// the fork's panels once named all use it.
    pub fn regular(size: f32) -> FontId {
        FontId::proportional(size)
    }

    pub fn medium(size: f32) -> FontId {
        FontId::proportional(size)
    }

    pub fn semibold(size: f32) -> FontId {
        FontId::proportional(size)
    }

    /// Hover and press amounts for a control: the wash eases in, and a press darkens it and drops
    /// the content one pixel.
    #[derive(Clone, Copy, Debug)]
    pub struct Press {
        pub hover: f32,
        pub down: f32,
    }

    impl Press {
        pub fn track(ui: &egui::Ui, resp: &Response) -> Self {
            let hot = resp.hovered() || resp.is_pointer_button_down_on();
            let ease = egui::emath::easing::quadratic_out;
            // With animation effects off the wash and the press are simply there.
            let animated = ui.ctx().global_style().animation_time > 0.0;
            let (hover, down) = if animated { (0.12, 0.06) } else { (0.0, 0.0) };
            Self {
                hover: ui.ctx().animate_bool_with_time_and_easing(resp.id.with("chrome-hover"), hot, hover, ease),
                down: ui.ctx().animate_bool_with_time_and_easing(resp.id.with("chrome-down"), resp.is_pointer_button_down_on(), down, ease),
            }
        }

        pub fn fill(self, rest: Color32, hover: Color32, pressed: Color32) -> Color32 {
            rest.lerp_to_gamma(hover, self.hover).lerp_to_gamma(pressed, self.down)
        }

        /// One pixel down at a full press.
        pub fn offset(self) -> Vec2 {
            Vec2::new(0.0, self.down)
        }

        /// Soft wash behind a control.
        pub fn wash(self, ui: &egui::Ui, rect: Rect, radius: impl Into<CornerRadius>) {
            let t = Tokens::get(ui.ctx());
            let fill = self.fill(Color32::TRANSPARENT, t.hover, t.pressed);
            if fill.a() > 0 {
                ui.painter().rect_filled(rect, radius, fill);
            }
        }
    }

    /// Pointing hand, the cursor for a control that clicks.
    pub fn hand(resp: Response) -> Response {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

/// Small widgets on the tokens.
pub(crate) mod widgets {
    use super::theme::{self, Tokens};
    use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, vec2};

    /// Padding inside a modal.
    const DIALOG_PAD_X: i8 = 20;
    const DIALOG_PAD_Y: i8 = 16;

    /// A modal with the card fill, a 10-point corner and room around its contents.
    pub fn show_modal<R>(ctx: &egui::Context, id: &str, content: impl FnOnce(&mut egui::Ui) -> R) -> egui::ModalResponse<R> {
        let t = Tokens::get(ctx);
        let frame = egui::Frame::new()
            .fill(t.card)
            .stroke(Stroke::new(1.0, t.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(DIALOG_PAD_X, DIALOG_PAD_Y))
            .shadow(ctx.global_style().visuals.window_shadow);
        egui::Modal::new(egui::Id::unique(id)).frame(frame).show(ctx, content)
    }

    /// Rounded pill button; `primary` fills with the accent.
    pub fn pill_button(ui: &mut egui::Ui, label: &str, primary: bool) -> Response {
        let t = Tokens::get(ui.ctx());
        let font = theme::medium(12.5);
        let text_color = if primary { Color32::WHITE } else { t.text };
        let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_color);
        let w = galley.size().x;
        let (rect, resp) = ui.allocate_exact_size(vec2(w + 26.0, 28.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
        let press = theme::Press::track(ui, &resp);
        let (fill, stroke) = if primary {
            (press.fill(t.accent, t.accent_text, t.accent.lerp_to_gamma(Color32::BLACK, 0.22)), Stroke::NONE)
        } else {
            (press.fill(t.card, t.hover, t.pressed), Stroke::new(1.0, t.border))
        };
        ui.painter().rect(rect, CornerRadius::same(14), fill, stroke, egui::StrokeKind::Inside);
        let body = rect.translate(press.offset());
        ui.painter().galley(body.center() - galley.size() / 2.0, galley, text_color);
        theme::hand(resp)
    }

    /// Icon and label, transparent until hovered.
    pub fn ghost_button(ui: &mut egui::Ui, icon: &'static str, label: &str) -> Response {
        let height = 30.0;
        let t = Tokens::get(ui.ctx());
        let galley = ui.painter().layout_no_wrap(label.to_owned(), theme::medium(13.0), t.text);
        let w = galley.size().x;
        let (rect, resp) = ui.allocate_exact_size(vec2(w + 38.0, height), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
        let press = theme::Press::track(ui, &resp);
        press.wash(ui, rect, 6);
        let body = rect.translate(press.offset());
        let icon_rect = Rect::from_min_size(body.min + vec2(6.0, (height - 18.0) / 2.0), vec2(18.0, 18.0));
        paint_icon(ui, icon_rect, icon, t.icon);
        ui.painter().galley(body.left_center() + vec2(30.0, -galley.size().y / 2.0), galley, t.text);
        theme::hand(resp)
    }

    /// The Lucide icon `name` drawn in `rect`, tinted `tint`, through the framework's icon set.
    pub fn paint_icon(ui: &mut egui::Ui, rect: Rect, name: &'static str, tint: Color32) {
        let spec = craft::ui::primitives::IconSpec::svg(craft::behavior::IconId::new(name));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        child.visuals_mut().override_text_color = Some(tint);
        craft::ui::contract::Show::show(craft::ui::display::Icon::new(spec), &mut child);
    }

    /// Corner radius of a checkbox's box, so it is never taken for a radio button.
    const CHECKBOX_RADIUS: u8 = 3;

    /// A checkbox whose box is an outlined rounded square.
    pub fn checkbox<'a>(checked: &'a mut bool, atoms: impl egui::IntoAtoms<'a>) -> impl egui::Widget + 'a {
        #[expect(clippy::disallowed_methods, reason = "the one place that styles the box for the fork's panels")]
        let widget = egui::Checkbox::new(checked, atoms);
        toggle(widget, Some(CHECKBOX_RADIUS))
    }

    /// A radio button with an outline and a fill, like [`checkbox`].
    pub fn radio<'a>(selected: bool, atoms: impl egui::IntoAtoms<'a>) -> impl egui::Widget + 'a {
        #[expect(clippy::disallowed_methods, reason = "the one place that styles the circle for the fork's panels")]
        let widget = egui::RadioButton::new(selected, atoms);
        toggle(widget, None)
    }

    /// [`radio`] selected while `*current == alternative`; a click selects it.
    pub fn radio_value<'a, V: PartialEq>(ui: &mut egui::Ui, current: &mut V, alternative: V, atoms: impl egui::IntoAtoms<'a>) -> Response {
        let mut response = ui.add(radio(*current == alternative, atoms));
        if response.clicked() && *current != alternative {
            *current = alternative;
            response.mark_changed();
        }
        response
    }

    /// A drop-down list. egui's combo box can't grow back while open (egui#5225); the fork's
    /// lists hold a fixed set of entries, so it never needs to.
    #[expect(clippy::disallowed_types, reason = "the fork's panels' fixed lists (see the doc comment)")]
    pub fn combo_box(id_salt: impl std::hash::Hash + std::fmt::Debug) -> egui::ComboBox<'static> {
        egui::ComboBox::from_id_salt(id_salt)
    }

    fn toggle<'a>(widget: impl egui::Widget + 'a, radius: Option<u8>) -> impl egui::Widget + 'a {
        move |ui: &mut egui::Ui| {
            ui.scope(|ui| {
                let t = Tokens::get(ui.ctx());
                let w = &mut ui.visuals_mut().widgets;
                if let Some(radius) = radius {
                    for v in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                        v.corner_radius = CornerRadius::same(radius);
                    }
                }
                if w.inactive.bg_stroke.is_empty() {
                    w.inactive.bg_stroke = Stroke::new(1.0, t.border);
                }
                if w.hovered.bg_stroke.is_empty() {
                    w.hovered.bg_stroke = Stroke::new(1.0, t.text_muted);
                }
                ui.add(widget)
            })
            .inner
        }
    }
}
