use crate::render::Canvas;
use crate::theme::ColorRgba;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::Format;
use swash::{tag_from_bytes, CacheKey, FontRef, NormalizedCoord};

/// Holds every weight in one file.
const MAC_SYSTEM_FONT: &str = "/System/Library/Fonts/SFNS.ttf";
const SEMIBOLD_WEIGHT: f32 = 600.0;

struct CachedGlyph {
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    advance: f32,
    alpha: Vec<u8>,
}

pub struct FontEngine {
    regular_bytes: Arc<Vec<u8>>,
    semibold_bytes: Arc<Vec<u8>>,
    regular_offset: u32,
    semibold_offset: u32,
    regular_key: CacheKey,
    semibold_key: CacheKey,
    /// Where the semibold weight sits in a variable font. Empty for a font with one weight.
    semibold_coords: Vec<NormalizedCoord>,
    scale_ctx: ScaleContext,
    glyph_cache: HashMap<(u16, u16, bool), CachedGlyph>,
}

impl FontEngine {
    /// Loads the first font found in the usual places. Linux finds its fonts through fontconfig and
    /// calls `from_faces` instead.
    pub fn load_system() -> Self {
        if let Some(bytes) = load_first_existing(&[MAC_SYSTEM_FONT]) {
            return Self::from_variable_face(bytes, SEMIBOLD_WEIGHT);
        }

        let regular_bytes = load_first_existing(&[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
        ])
        .unwrap_or_default();

        let semibold_bytes = load_first_existing(&[
            r"C:\Windows\Fonts\seguisb.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ])
        .unwrap_or_else(|| regular_bytes.clone());

        Self::from_faces((regular_bytes, 0), (semibold_bytes, 0))
    }

    /// Each face is a font file and the index of the face inside it.
    pub fn from_faces(
        (regular_bytes, regular_index): (Vec<u8>, usize),
        (semibold_bytes, semibold_index): (Vec<u8>, usize),
    ) -> Self {
        Self::from_shared_faces((Arc::new(regular_bytes), regular_index), (Arc::new(semibold_bytes), semibold_index))
    }

    /// One font file that can draw any weight.
    pub fn from_variable_face(bytes: Vec<u8>, semibold_weight: f32) -> Self {
        let bytes = Arc::new(bytes);
        let mut fonts = Self::from_shared_faces((bytes.clone(), 0), (bytes, 0));
        let coords = fonts.font_ref(true).map(|font| {
            font.variations().normalized_coords([(tag_from_bytes(b"wght"), semibold_weight)]).collect()
        });
        fonts.semibold_coords = coords.unwrap_or_default();
        fonts
    }

    fn from_shared_faces(
        (regular_bytes, regular_index): (Arc<Vec<u8>>, usize),
        (semibold_bytes, semibold_index): (Arc<Vec<u8>>, usize),
    ) -> Self {
        let (regular_offset, regular_key) = FontRef::from_index(&regular_bytes, regular_index)
            .map(|f| (f.offset, f.key))
            .unwrap_or((0, CacheKey::new()));
        let (semibold_offset, semibold_key) = FontRef::from_index(&semibold_bytes, semibold_index)
            .map(|f| (f.offset, f.key))
            .unwrap_or((regular_offset, regular_key));

        Self {
            regular_bytes,
            semibold_bytes,
            regular_offset,
            semibold_offset,
            regular_key,
            semibold_key,
            semibold_coords: Vec::new(),
            scale_ctx: ScaleContext::new(),
            glyph_cache: HashMap::with_capacity(128),
        }
    }

    pub fn clear_cache(&mut self) {
        self.glyph_cache.clear();
        self.glyph_cache.shrink_to(64);
    }

    fn font_ref(&self, bold: bool) -> Option<FontRef<'_>> {
        let (bytes, offset, key) = if bold {
            (&self.semibold_bytes, self.semibold_offset, self.semibold_key)
        } else {
            (&self.regular_bytes, self.regular_offset, self.regular_key)
        };
        if bytes.is_empty() {
            return None;
        }
        Some(FontRef {
            data: bytes,
            offset,
            key,
        })
    }

    /// The width in layout units of text drawn at the given display scale.
    pub fn measure_width(&mut self, text: &str, size_px: f32, bold: bool, scale: f32) -> f32 {
        let mut width = 0.0;
        let size_key = ((size_px * scale).round() as u16).max(6);
        for ch in text.chars() {
            if let Some(g) = self.get_or_rasterize(ch, size_key, bold) {
                width += g.advance;
            }
        }
        width / scale
    }

    pub fn draw_text(
        &mut self,
        pixmap: &mut Canvas,
        text: &str,
        x: f32,
        baseline_y: f32,
        size_px: f32,
        color: ColorRgba,
        bold: bool,
    ) {
        let scale = pixmap.scale();
        let size_key = ((size_px * scale).round() as u16).max(6);
        let mut pen_x = x * scale;
        for ch in text.chars() {
            if let Some(g) = self.get_or_rasterize(ch, size_key, bold) {
                let gx = (pen_x.round() as i32) + g.left;
                let gy = ((baseline_y * scale).round() as i32) - g.top;
                let advance = g.advance;
                let w = g.width;
                let h = g.height;
                let alpha_buf = g.alpha.clone();
                blit_alpha_mask(pixmap, gx, gy, w, h, &alpha_buf, color);
                pen_x += advance;
            }
        }
    }

    pub fn draw_text_centered(
        &mut self,
        pixmap: &mut Canvas,
        text: &str,
        center_x: f32,
        baseline_y: f32,
        size_px: f32,
        color: ColorRgba,
        bold: bool,
    ) {
        let w = self.measure_width(text, size_px, bold, pixmap.scale());
        self.draw_text(pixmap, text, center_x - w * 0.5, baseline_y, size_px, color, bold);
    }

    fn get_or_rasterize(&mut self, ch: char, size_key: u16, bold: bool) -> Option<&CachedGlyph> {
        let font = self.font_ref(bold)?;
        let glyph_id = font.charmap().map(ch);
        let key = (glyph_id, size_key, bold);
        if self.glyph_cache.contains_key(&key) {
            return self.glyph_cache.get(&key);
        }

        // Keep glyph cache bounded to protect RAM budget.
        if self.glyph_cache.len() >= 512 {
            self.glyph_cache.clear();
        }

        let (bytes, offset, key_ref) = if bold {
            (&self.semibold_bytes, self.semibold_offset, self.semibold_key)
        } else {
            (&self.regular_bytes, self.regular_offset, self.regular_key)
        };
        if bytes.is_empty() {
            return None;
        }
        let font = FontRef {
            data: bytes,
            offset,
            key: key_ref,
        };
        let coords: &[NormalizedCoord] = if bold { &self.semibold_coords } else { &[] };
        let advance = font
            .glyph_metrics(coords)
            .scale(size_key as f32)
            .advance_width(glyph_id);

        let mut scaler = self
            .scale_ctx
            .builder(font)
            .size(size_key as f32)
            .hint(true)
            .normalized_coords(coords)
            .build();

        let rendered = Render::new(&[
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Outline,
        ])
        .format(Format::Alpha)
        .render(&mut scaler, glyph_id);

        let cached = if let Some(img) = rendered {
            CachedGlyph {
                width: img.placement.width,
                height: img.placement.height,
                left: img.placement.left,
                top: img.placement.top,
                advance,
                alpha: img.data,
            }
        } else {
            CachedGlyph {
                width: 0,
                height: 0,
                left: 0,
                top: 0,
                advance,
                alpha: Vec::new(),
            }
        };

        self.glyph_cache.insert(key, cached);
        self.glyph_cache.get(&key)
    }
}

fn load_first_existing(paths: &[&str]) -> Option<Vec<u8>> {
    for p in paths {
        let pb = PathBuf::from(p);
        if pb.is_file()
            && let Ok(bytes) = fs::read(&pb)
        {
            return Some(bytes);
        }
    }
    None
}

fn blit_alpha_mask(
    pixmap: &mut Canvas,
    x0: i32,
    y0: i32,
    w: u32,
    h: u32,
    mask: &[u8],
    color: ColorRgba,
) {
    if w == 0 || h == 0 || mask.len() < (w * h) as usize {
        return;
    }
    let pixmap = pixmap.pixels();
    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let data = pixmap.data_mut();
    let src_a_base = color.a as f32 / 255.0;

    for row in 0..h as i32 {
        let dy = y0 + row;
        if dy < 0 || dy >= ph {
            continue;
        }
        for col in 0..w as i32 {
            let dx = x0 + col;
            if dx < 0 || dx >= pw {
                continue;
            }
            let cov = mask[(row as u32 * w + col as u32) as usize];
            if cov == 0 {
                continue;
            }
            let sa = (cov as f32 / 255.0) * src_a_base;
            let inv_sa = 1.0 - sa;
            let idx = ((dy * pw + dx) * 4) as usize;

            // tiny-skia Pixmap stores premultiplied RGBA
            let dr = data[idx] as f32;
            let dg = data[idx + 1] as f32;
            let db = data[idx + 2] as f32;
            let da = data[idx + 3] as f32;

            let sr = color.r as f32 * sa;
            let sg = color.g as f32 * sa;
            let sb = color.b as f32 * sa;
            let sa255 = sa * 255.0;

            data[idx] = (sr + dr * inv_sa).clamp(0.0, 255.0) as u8;
            data[idx + 1] = (sg + dg * inv_sa).clamp(0.0, 255.0) as u8;
            data[idx + 2] = (sb + db * inv_sa).clamp(0.0, 255.0) as u8;
            data[idx + 3] = (sa255 + da * inv_sa).clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VARIABLE_FONTS: [&str; 2] = ["/System/Library/Fonts/SFNS.ttf", r"C:\Windows\Fonts\SegUIVar.ttf"];

    #[test]
    fn bold_text_in_a_variable_font_is_wider() {
        // Other systems may have no such font.
        let Some(bytes) = load_first_existing(&VARIABLE_FONTS) else {
            return;
        };
        let mut fonts = FontEngine::from_variable_face(bytes, 600.0);
        let regular = fonts.measure_width("Settings", 40.0, false, 1.0);
        let bold = fonts.measure_width("Settings", 40.0, true, 1.0);
        assert!(regular > 0.0);
        assert!(bold > regular, "bold {bold}, regular {regular}");
    }
}
