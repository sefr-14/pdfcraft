// Modified by the PdfCraft Overlay fork (sefr-14/pdfcraft); changes are recorded in its Git history.
//! Upstream draws the ArtCraft mark and wordmarks here. This fork (LIC.1) leaves them out: the
//! ArtCraft brand licence (docs/brand/LICENSE-brand.txt) requires a published modified version to
//! remove them, and allows saying in plain text that it is based on PdfCraft by the ArtCraft team.

/// The plain-text credit this fork shows where upstream draws the ArtCraft marks. Kept in English:
/// it is an attribution, not interface text.
pub const UPSTREAM_CREDIT: &str = "Based on PdfCraft by the ArtCraft team.";

/// Shown with [`UPSTREAM_CREDIT`], so nobody takes this build for ArtCraft's or asks ArtCraft about
/// the fork's features. Kept in English, like the credit.
pub const FORK_NOTICE: &str = "An unofficial fork that adds overlay comparison and drawing-review tools.";
