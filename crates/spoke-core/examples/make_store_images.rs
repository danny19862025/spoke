//! Writes the Microsoft Store package's images. installer/store/build.ps1 runs it.

use spoke_core::render::app_icon::app_icon;
use std::path::Path;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

/// Name, width, height and the size of the icon inside.
const IMAGES: [(&str, u32, u32, u32); 13] = [
    ("StoreLogo.scale-100", 50, 50, 50),
    ("StoreLogo.scale-200", 100, 100, 100),
    ("Square150x150Logo.scale-100", 150, 150, 80),
    ("Square150x150Logo.scale-200", 300, 300, 160),
    ("Wide310x150Logo.scale-100", 310, 150, 80),
    ("Wide310x150Logo.scale-200", 620, 300, 160),
    ("Square44x44Logo.scale-100", 44, 44, 44),
    ("Square44x44Logo.scale-200", 88, 88, 88),
    // Without these, the taskbar puts the icon on a coloured square.
    ("Square44x44Logo.targetsize-16_altform-unplated", 16, 16, 16),
    ("Square44x44Logo.targetsize-24_altform-unplated", 24, 24, 24),
    ("Square44x44Logo.targetsize-32_altform-unplated", 32, 32, 32),
    ("Square44x44Logo.targetsize-48_altform-unplated", 48, 48, 48),
    ("Square44x44Logo.targetsize-256_altform-unplated", 256, 256, 256),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("pass the folder to write to")?;
    for (name, width, height, icon_size) in IMAGES {
        let icon = app_icon(icon_size).ok_or("could not draw the icon")?;
        let mut image = Pixmap::new(width, height).ok_or("could not make the image")?;
        let (x, y) = ((width - icon_size) / 2, (height - icon_size) / 2);
        image.draw_pixmap(x as i32, y as i32, icon.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        image.save_png(Path::new(&folder).join(format!("{name}.png")))?;
    }
    Ok(())
}
