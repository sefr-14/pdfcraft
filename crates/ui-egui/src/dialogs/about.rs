// Modified by the PdfCraft Overlay fork (sefr-14/pdfcraft); changes are recorded in its Git history.
//! Help ▸ About: the framework's hosted About dialog over the app's info and the baked credits.

use craft::behavior::IconId;
use craft::ui::patterns::form_dialogs::{AboutImage, AboutInfo, AboutLink, AboutTab, HostedAbout};

use crate::PdfCraftApp;

/// This fork (LIC.1, LIC.2): PDF Overlay's own app icon. The ArtCraft marks are left out: their
/// licence (docs/brand/LICENSE-brand.txt) requires a published modified version to remove them.
const MARK: &[u8] = include_bytes!("../../../../assets/app-icon/pdfcraft.svg");

/// What the About tab shows: PDF Overlay's name, blurb and version, the plain-text credit to
/// PdfCraft, and the fork's links.
fn info() -> AboutInfo {
    let blurb = format!(
        "{} {} {}",
        tl!("A clean-room, open-source PDF application written in Rust. MIT OR Apache-2.0."),
        crate::brand::UPSTREAM_CREDIT,
        crate::brand::FORK_NOTICE
    );
    let info = AboutInfo::new("PDF Overlay", blurb, pdfcraft_engine::build_info::version())
        .mark(AboutImage::svg("PDF Overlay", MARK))
        .built_with("Rendering: hayro (bootstrap) · UI: egui · Icons: Lucide (ISC) · Fonts: Inter, JetBrains Mono, Dancing Script (OFL)");
    info.links(pdfcraft_engine::links::LINKS.iter().map(|l| AboutLink::new(tl!(l.label).to_string(), l.url).icon(IconId::new(l.icon))))
}

impl PdfCraftApp {
    /// Opens the About window on `tab` (Help ▸ About, `help.about`).
    pub(crate) fn open_about(&mut self, tab: AboutTab) {
        crate::dialogs::host::open(self, HostedAbout::new(info(), crate::credits_data::credits()).tab(tab));
    }

    /// Opens the link the user activated in the About window, the way the `help.*` link commands do.
    pub(crate) fn about_pass(&mut self, _ctx: &egui::Context) {
        let Some(url) = self.dialogs.get_mut::<HostedAbout>().and_then(HostedAbout::take_link) else {
            return;
        };
        self.open_url(&url);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn about_community_links_keep_their_icons_and_destinations() {
        let info = super::info();
        assert_eq!(info.links.len(), pdfcraft_engine::links::LINKS.len());
        for (shown, expected) in info.links.iter().zip(pdfcraft_engine::links::LINKS) {
            assert_eq!(shown.url, expected.url);
            assert_eq!(shown.icon, Some(craft::behavior::IconId::new(expected.icon)));
        }
    }
}
