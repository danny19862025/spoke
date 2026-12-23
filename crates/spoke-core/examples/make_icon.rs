//! Writes the Windows icon: cargo run -p spoke-core --example make_icon -- assets/spoke.ico

use spoke_core::render::app_icon::app_icon;
use tiny_skia::Pixmap;

const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const HEADER_LEN: usize = 6;
const ENTRY_LEN: usize = 16;
const BITMAP_HEADER_LEN: u32 = 40;

/// An icon bitmap is stored bottom-up in BGRA, declares double its height, and ends with a mask.
fn encode_bitmap(pixmap: &Pixmap) -> Vec<u8> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let mut out = Vec::new();
    for value in [BITMAP_HEADER_LEN, width, height * 2] {
        out.extend(value.to_le_bytes());
    }
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0u8; 24]);
    for row in pixmap.pixels().chunks(width as usize).rev() {
        for pixel in row {
            let c = pixel.demultiply();
            out.extend([c.blue(), c.green(), c.red(), c.alpha()]);
        }
    }
    let mask_row_len = width.div_ceil(32) * 4;
    out.extend(vec![0u8; (mask_row_len * height) as usize]);
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("pass the path of the .ico file to write")?;
    let mut images = Vec::new();
    for size in SIZES {
        let pixmap = app_icon(size).ok_or("could not draw the icon")?;
        images.push(if size == 256 { pixmap.encode_png()? } else { encode_bitmap(&pixmap) });
    }

    let mut ico = Vec::new();
    for value in [0u16, 1, SIZES.len() as u16] {
        ico.extend(value.to_le_bytes());
    }
    let mut offset = HEADER_LEN + ENTRY_LEN * SIZES.len();
    for (size, image) in SIZES.iter().zip(&images) {
        let side = (size % 256) as u8;
        ico.extend([side, side, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((image.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    ico.extend(images.concat());
    std::fs::write(path, ico)?;
    Ok(())
}
