use crate::platform::{IconBitmap, QuickToolId, SystemAction};
use crate::theme::ColorRgba;
use std::f32::consts::PI;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

#[derive(Debug, Clone, Copy)]
pub enum VectorIcon {
    SpokeLogo,
    Settings,
    Wrench,
    Shelf,
    Plus,
    Window,
    Lock,
    Power,
    Display,
    Sound,
    Muted,
    Bluetooth,
    Wifi,
    Caffeine,
    Timer,
    Calculator,
    ColorPicker,
    Clipboard,
    QuickNote,
    Screenshot,
    Play,
    Pause,
    Prev,
    Next,
    Pin,
}

impl From<SystemAction> for VectorIcon {
    fn from(a: SystemAction) -> Self {
        match a {
            SystemAction::SystemSettings => VectorIcon::Settings,
            SystemAction::Lock => VectorIcon::Lock,
            SystemAction::PowerSleep => VectorIcon::Power,
            SystemAction::Display => VectorIcon::Display,
            SystemAction::Sound => VectorIcon::Sound,
            SystemAction::Bluetooth => VectorIcon::Bluetooth,
            SystemAction::Wifi => VectorIcon::Wifi,
        }
    }
}

impl From<QuickToolId> for VectorIcon {
    fn from(t: QuickToolId) -> Self {
        match t {
            QuickToolId::SpokeSettings => VectorIcon::Settings,
            QuickToolId::Caffeine => VectorIcon::Caffeine,
            QuickToolId::Timer => VectorIcon::Timer,
            QuickToolId::Calculator => VectorIcon::Calculator,
            QuickToolId::ColorPicker => VectorIcon::ColorPicker,
            QuickToolId::Clipboard => VectorIcon::Clipboard,
            QuickToolId::QuickNote => VectorIcon::QuickNote,
            QuickToolId::Screenshot => VectorIcon::Screenshot,
        }
    }
}

fn stroke_style(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

fn stroke_path(pixmap: &mut Pixmap, pb: PathBuilder, width: f32, color: ColorRgba) {
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke_style(width), Transform::identity(), None);
    }
}

fn fill_path(pixmap: &mut Pixmap, pb: PathBuilder, color: ColorRgba) {
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

pub fn draw_icon(pixmap: &mut Pixmap, icon: VectorIcon, cx: f32, cy: f32, size: f32, color: ColorRgba) {
    let r = size * 0.5;
    let sw = (size * 0.11).clamp(1.4, 2.2);

    match icon {
        VectorIcon::SpokeLogo => {
            let mut pb = PathBuilder::new();
            let steps = 28;
            let start = -PI * 0.28;
            let end = PI * 1.48;
            for i in 0..=steps {
                let t = start + (end - start) * (i as f32 / steps as f32);
                let x = cx + r * 0.72 * t.cos();
                let y = cy + r * 0.72 * t.sin();
                if i == 0 {
                    pb.move_to(x, y);
                } else {
                    pb.line_to(x, y);
                }
            }
            stroke_path(pixmap, pb, (size * 0.22).clamp(3.0, 6.0), color);
        }
        VectorIcon::Settings => {
            if let Some(c) = PathBuilder::from_circle(cx, cy, r * 0.36) {
                let mut paint = Paint::default();
                paint.set_color(color.to_skia());
                paint.anti_alias = true;
                pixmap.stroke_path(&c, &paint, &stroke_style(sw), Transform::identity(), None);
            }
            let mut pb = PathBuilder::new();
            for i in 0..8 {
                let a = i as f32 * PI * 0.25;
                pb.move_to(cx + r * 0.56 * a.cos(), cy + r * 0.56 * a.sin());
                pb.line_to(cx + r * 0.86 * a.cos(), cy + r * 0.86 * a.sin());
            }
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Wrench => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.65, cy + r * 0.65);
            pb.line_to(cx + r * 0.32, cy - r * 0.32);
            pb.move_to(cx + r * 0.12, cy - r * 0.72);
            pb.line_to(cx + r * 0.68, cy - r * 0.16);
            stroke_path(pixmap, pb, sw * 1.15, color);
        }
        VectorIcon::Shelf => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.62, cy - r * 0.55);
            pb.line_to(cx - r * 0.62, cy + r * 0.55);
            pb.move_to(cx - r * 0.15, cy - r * 0.55);
            pb.line_to(cx - r * 0.15, cy + r * 0.55);
            pb.move_to(cx + r * 0.30, cy - r * 0.52);
            pb.line_to(cx + r * 0.66, cy + r * 0.55);
            stroke_path(pixmap, pb, sw * 1.4, color);
        }
        VectorIcon::Plus => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.6, cy);
            pb.line_to(cx + r * 0.6, cy);
            pb.move_to(cx, cy - r * 0.6);
            pb.line_to(cx, cy + r * 0.6);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Window => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.72, cy - r * 0.55);
            pb.line_to(cx + r * 0.72, cy - r * 0.55);
            pb.line_to(cx + r * 0.72, cy + r * 0.55);
            pb.line_to(cx - r * 0.72, cy + r * 0.55);
            pb.close();
            pb.move_to(cx - r * 0.72, cy - r * 0.20);
            pb.line_to(cx + r * 0.72, cy - r * 0.20);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Lock => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.52, cy - r * 0.05);
            pb.line_to(cx + r * 0.52, cy - r * 0.05);
            pb.line_to(cx + r * 0.52, cy + r * 0.72);
            pb.line_to(cx - r * 0.52, cy + r * 0.72);
            pb.close();
            pb.move_to(cx - r * 0.32, cy - r * 0.05);
            pb.line_to(cx - r * 0.32, cy - r * 0.45);
            pb.quad_to(cx, cy - r * 0.85, cx + r * 0.32, cy - r * 0.45);
            pb.line_to(cx + r * 0.32, cy - r * 0.05);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Power => {
            let mut pb = PathBuilder::new();
            let steps = 20;
            let start = -PI * 0.22;
            let end = PI * 1.22;
            for i in 0..=steps {
                let a = start + (end - start) * (i as f32 / steps as f32);
                let x = cx + r * 0.66 * a.cos();
                let y = cy + r * 0.66 * a.sin();
                if i == 0 {
                    pb.move_to(x, y);
                } else {
                    pb.line_to(x, y);
                }
            }
            pb.move_to(cx, cy - r * 0.82);
            pb.line_to(cx, cy - r * 0.12);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Display => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.76, cy - r * 0.54);
            pb.line_to(cx + r * 0.76, cy - r * 0.54);
            pb.line_to(cx + r * 0.76, cy + r * 0.36);
            pb.line_to(cx - r * 0.76, cy + r * 0.36);
            pb.close();
            pb.move_to(cx - r * 0.34, cy + r * 0.68);
            pb.line_to(cx + r * 0.34, cy + r * 0.68);
            pb.move_to(cx, cy + r * 0.36);
            pb.line_to(cx, cy + r * 0.68);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Sound | VectorIcon::Muted => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.68, cy - r * 0.24);
            pb.line_to(cx - r * 0.30, cy - r * 0.24);
            pb.line_to(cx + r * 0.08, cy - r * 0.58);
            pb.line_to(cx + r * 0.08, cy + r * 0.58);
            pb.line_to(cx - r * 0.30, cy + r * 0.24);
            pb.line_to(cx - r * 0.68, cy + r * 0.24);
            pb.close();
            if matches!(icon, VectorIcon::Sound) {
                pb.move_to(cx + r * 0.36, cy - r * 0.28);
                pb.quad_to(cx + r * 0.58, cy, cx + r * 0.36, cy + r * 0.28);
                pb.move_to(cx + r * 0.58, cy - r * 0.48);
                pb.quad_to(cx + r * 0.88, cy, cx + r * 0.58, cy + r * 0.48);
            } else {
                pb.move_to(cx + r * 0.32, cy - r * 0.28);
                pb.line_to(cx + r * 0.78, cy + r * 0.28);
                pb.move_to(cx + r * 0.78, cy - r * 0.28);
                pb.line_to(cx + r * 0.32, cy + r * 0.28);
            }
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Bluetooth => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.35, cy - r * 0.35);
            pb.line_to(cx + r * 0.38, cy + r * 0.35);
            pb.line_to(cx, cy + r * 0.72);
            pb.line_to(cx, cy - r * 0.72);
            pb.line_to(cx + r * 0.38, cy - r * 0.35);
            pb.line_to(cx - r * 0.35, cy + r * 0.35);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Wifi => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.76, cy - r * 0.16);
            pb.quad_to(cx, cy - r * 0.78, cx + r * 0.76, cy - r * 0.16);
            pb.move_to(cx - r * 0.48, cy + r * 0.14);
            pb.quad_to(cx, cy - r * 0.28, cx + r * 0.48, cy + r * 0.14);
            stroke_path(pixmap, pb, sw, color);
            crate::render::fill_circle(pixmap, cx, cy + r * 0.52, sw * 0.75, color);
        }
        VectorIcon::Caffeine => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx + r * 0.12, cy - r * 0.76);
            pb.line_to(cx - r * 0.44, cy + r * 0.08);
            pb.line_to(cx + r * 0.04, cy + r * 0.08);
            pb.line_to(cx - r * 0.14, cy + r * 0.76);
            pb.line_to(cx + r * 0.46, cy - r * 0.10);
            pb.line_to(cx - r * 0.02, cy - r * 0.10);
            pb.close();
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Timer => {
            crate::render::stroke_circle(pixmap, cx, cy + r * 0.12, r * 0.62, sw, color);
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.26, cy - r * 0.76);
            pb.line_to(cx + r * 0.26, cy - r * 0.76);
            pb.move_to(cx, cy + r * 0.12);
            pb.line_to(cx, cy - r * 0.24);
            pb.move_to(cx, cy + r * 0.12);
            pb.line_to(cx + r * 0.28, cy + r * 0.12);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Calculator => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.56, cy - r * 0.72);
            pb.line_to(cx + r * 0.56, cy - r * 0.72);
            pb.line_to(cx + r * 0.56, cy + r * 0.72);
            pb.line_to(cx - r * 0.56, cy + r * 0.72);
            pb.close();
            pb.move_to(cx - r * 0.34, cy - r * 0.36);
            pb.line_to(cx + r * 0.34, cy - r * 0.36);
            stroke_path(pixmap, pb, sw, color);
            for dy in [0.06_f32, 0.40] {
                for dx in [-0.26_f32, 0.26] {
                    crate::render::fill_circle(pixmap, cx + r * dx, cy + r * dy, sw * 0.65, color);
                }
            }
        }
        VectorIcon::ColorPicker => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.62, cy + r * 0.62);
            pb.line_to(cx + r * 0.26, cy - r * 0.26);
            pb.move_to(cx + r * 0.10, cy - r * 0.48);
            pb.line_to(cx + r * 0.52, cy - r * 0.06);
            pb.move_to(cx + r * 0.28, cy - r * 0.28);
            pb.line_to(cx + r * 0.62, cy - r * 0.62);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Clipboard => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.54, cy - r * 0.54);
            pb.line_to(cx + r * 0.54, cy - r * 0.54);
            pb.line_to(cx + r * 0.54, cy + r * 0.72);
            pb.line_to(cx - r * 0.54, cy + r * 0.72);
            pb.close();
            pb.move_to(cx - r * 0.24, cy - r * 0.72);
            pb.line_to(cx + r * 0.24, cy - r * 0.72);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::QuickNote => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.60, cy + r * 0.60);
            pb.line_to(cx - r * 0.42, cy + r * 0.08);
            pb.line_to(cx + r * 0.42, cy - r * 0.74);
            pb.line_to(cx + r * 0.72, cy - r * 0.44);
            pb.line_to(cx - r * 0.12, cy + r * 0.40);
            pb.close();
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Screenshot => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.74, cy - r * 0.42);
            pb.line_to(cx + r * 0.74, cy - r * 0.42);
            pb.line_to(cx + r * 0.74, cy + r * 0.56);
            pb.line_to(cx - r * 0.74, cy + r * 0.56);
            pb.close();
            stroke_path(pixmap, pb, sw, color);
            crate::render::stroke_circle(pixmap, cx, cy + r * 0.08, r * 0.26, sw, color);
        }
        VectorIcon::Play => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.34, cy - r * 0.52);
            pb.line_to(cx + r * 0.54, cy);
            pb.line_to(cx - r * 0.34, cy + r * 0.52);
            pb.close();
            fill_path(pixmap, pb, color);
        }
        VectorIcon::Pause => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.28, cy - r * 0.46);
            pb.line_to(cx - r * 0.28, cy + r * 0.46);
            pb.move_to(cx + r * 0.28, cy - r * 0.46);
            pb.line_to(cx + r * 0.28, cy + r * 0.46);
            stroke_path(pixmap, pb, (size * 0.18).clamp(2.0, 3.4), color);
        }
        VectorIcon::Prev => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.48, cy - r * 0.44);
            pb.line_to(cx - r * 0.48, cy + r * 0.44);
            pb.move_to(cx + r * 0.44, cy - r * 0.44);
            pb.line_to(cx - r * 0.22, cy);
            pb.line_to(cx + r * 0.44, cy + r * 0.44);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Next => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx + r * 0.48, cy - r * 0.44);
            pb.line_to(cx + r * 0.48, cy + r * 0.44);
            pb.move_to(cx - r * 0.44, cy - r * 0.44);
            pb.line_to(cx + r * 0.22, cy);
            pb.line_to(cx - r * 0.44, cy + r * 0.44);
            stroke_path(pixmap, pb, sw, color);
        }
        VectorIcon::Pin => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.36, cy - r * 0.56);
            pb.line_to(cx + r * 0.36, cy - r * 0.56);
            pb.move_to(cx, cy - r * 0.56);
            pb.line_to(cx, cy + r * 0.66);
            pb.move_to(cx - r * 0.46, cy + r * 0.04);
            pb.line_to(cx + r * 0.46, cy + r * 0.04);
            stroke_path(pixmap, pb, sw, color);
        }
    }
}

/// Composite a straight-RGBA IconBitmap centered at (cx, cy) scaled to `target_size`, optionally clipped to a circle.
pub fn blit_icon_bitmap(
    pixmap: &mut Pixmap,
    bmp: &IconBitmap,
    cx: f32,
    cy: f32,
    target_size: u32,
    circular_clip: bool,
) {
    if bmp.width == 0 || bmp.height == 0 || target_size == 0 {
        return;
    }
    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let dst = pixmap.data_mut();
    let x0 = (cx - target_size as f32 * 0.5).round() as i32;
    let y0 = (cy - target_size as f32 * 0.5).round() as i32;
    let half = target_size as f32 * 0.5;
    let r2 = half * half;

    for ty in 0..target_size {
        let dy = y0 + ty as i32;
        if dy < 0 || dy >= ph {
            continue;
        }
        let sy = ((ty as u64 * bmp.height as u64) / target_size as u64)
            .min((bmp.height - 1) as u64) as u32;
        for tx in 0..target_size {
            let dx = x0 + tx as i32;
            if dx < 0 || dx >= pw {
                continue;
            }
            if circular_clip {
                let rx = tx as f32 + 0.5 - half;
                let ry = ty as f32 + 0.5 - half;
                if rx * rx + ry * ry > r2 {
                    continue;
                }
            }
            let sx = ((tx as u64 * bmp.width as u64) / target_size as u64)
                .min((bmp.width - 1) as u64) as u32;
            let s_idx = ((sy * bmp.width + sx) * 4) as usize;
            if s_idx + 3 >= bmp.pixels.len() {
                continue;
            }
            let sr = bmp.pixels[s_idx] as f32;
            let sg = bmp.pixels[s_idx + 1] as f32;
            let sb = bmp.pixels[s_idx + 2] as f32;
            let sa = bmp.pixels[s_idx + 3] as f32 / 255.0;
            if sa <= 0.001 {
                continue;
            }
            let inv = 1.0 - sa;
            let d_idx = ((dy * pw + dx) * 4) as usize;
            dst[d_idx] = (sr * sa + dst[d_idx] as f32 * inv).clamp(0.0, 255.0) as u8;
            dst[d_idx + 1] = (sg * sa + dst[d_idx + 1] as f32 * inv).clamp(0.0, 255.0) as u8;
            dst[d_idx + 2] = (sb * sa + dst[d_idx + 2] as f32 * inv).clamp(0.0, 255.0) as u8;
            dst[d_idx + 3] = (sa * 255.0 + dst[d_idx + 3] as f32 * inv).clamp(0.0, 255.0) as u8;
        }
    }
}
