use super::icons::{draw_icon, VectorIcon};
use super::Canvas;
use crate::theme::ColorRgba;
use tiny_skia::Pixmap;

/// A middle gray, so the icon shows on both dark and light taskbars.
const GRAY: ColorRgba = ColorRgba::rgb(128, 134, 143);

/// The app icon: the logo in gray on a transparent background. `examples/make_icon.rs` turns it into
/// `assets/spoke.ico`.
pub fn app_icon(size: u32) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(size, size)?;
    let side = size as f32;
    // The spokes reach further up than down, so their hub sits below the middle to look centred.
    draw_icon(&mut Canvas::new(&mut pixmap, 1.0), VectorIcon::SpokeLogo, side * 0.5, side * 0.61, side * 1.17, GRAY);
    Some(pixmap)
}
