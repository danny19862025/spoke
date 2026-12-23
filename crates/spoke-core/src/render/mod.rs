pub mod app_icon;
pub mod font;
pub mod icons;
pub mod link_icons;
pub mod panels_paint;
pub mod wheel_paint;

use crate::theme::ColorRgba;
use tiny_skia::{Color, FillRule, Mask, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

/// A drawing surface measured in layout units. `scale` is how many pixels each unit covers, so the
/// same drawing code stays sharp on scaled displays.
pub struct Canvas<'a> {
    pixmap: &'a mut Pixmap,
    scale: f32,
}

impl<'a> Canvas<'a> {
    pub fn new(pixmap: &'a mut Pixmap, scale: f32) -> Self {
        Self { pixmap, scale }
    }

    pub fn width(&self) -> f32 {
        self.pixmap.width() as f32 / self.scale
    }

    pub fn height(&self) -> f32 {
        self.pixmap.height() as f32 / self.scale
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The pixels themselves, for text and images that are placed without a path.
    pub fn pixels(&mut self) -> &mut Pixmap {
        self.pixmap
    }

    pub fn fill(&mut self, color: Color) {
        self.pixmap.fill(color);
    }

    pub fn fill_path(&mut self, path: &Path, paint: &Paint, rule: FillRule, transform: Transform, mask: Option<&Mask>) {
        self.pixmap.fill_path(path, paint, rule, transform.post_scale(self.scale, self.scale), mask);
    }

    pub fn stroke_path(&mut self, path: &Path, paint: &Paint, stroke: &Stroke, transform: Transform, mask: Option<&Mask>) {
        self.pixmap.stroke_path(path, paint, stroke, transform.post_scale(self.scale, self.scale), mask);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub fn rounded_rect_path(rect: Rect, radius: f32) -> Option<tiny_skia::Path> {
    let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
    let mut pb = PathBuilder::new();
    let x0 = rect.x;
    let y0 = rect.y;
    let x1 = rect.x + rect.w;
    let y1 = rect.y + rect.h;

    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    if r > 0.0 {
        pb.quad_to(x1, y0, x1, y0 + r);
    }
    pb.line_to(x1, y1 - r);
    if r > 0.0 {
        pb.quad_to(x1, y1, x1 - r, y1);
    }
    pb.line_to(x0 + r, y1);
    if r > 0.0 {
        pb.quad_to(x0, y1, x0, y1 - r);
    }
    pb.line_to(x0, y0 + r);
    if r > 0.0 {
        pb.quad_to(x0, y0, x0 + r, y0);
    }
    pb.close();
    pb.finish()
}

pub fn fill_rounded_rect(pixmap: &mut Canvas, rect: Rect, radius: f32, color: ColorRgba) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

pub fn stroke_rounded_rect(
    pixmap: &mut Canvas,
    rect: Rect,
    radius: f32,
    width: f32,
    color: ColorRgba,
) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

pub fn fill_circle(pixmap: &mut Canvas, cx: f32, cy: f32, r: f32, color: ColorRgba) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

pub fn stroke_circle(pixmap: &mut Canvas, cx: f32, cy: f32, r: f32, width: f32, color: ColorRgba) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

pub fn draw_toggle(
    pixmap: &mut Canvas,
    rect: Rect,
    checked: bool,
    accent: ColorRgba,
    track_off: ColorRgba,
) {
    let track = if checked { accent } else { track_off };
    fill_rounded_rect(pixmap, rect, rect.h * 0.5, track);
    let knob_r = rect.h * 0.38;
    let knob_x = if checked {
        rect.x + rect.w - rect.h * 0.5
    } else {
        rect.x + rect.h * 0.5
    };
    fill_circle(
        pixmap,
        knob_x,
        rect.y + rect.h * 0.5,
        knob_r,
        ColorRgba::rgb(255, 255, 255),
    );
}
