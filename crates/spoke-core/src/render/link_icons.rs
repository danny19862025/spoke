use super::icons::{fill_path, stroke_path};
use super::Canvas;
use crate::theme::ColorRgba;
use std::f32::consts::PI;
use tiny_skia::{PathBuilder, Rect};

/// The icons on the About page.
#[derive(Debug, Clone, Copy)]
pub enum LinkIcon {
    GitHub,
    Code,
    Globe,
    Coffee,
    Refresh,
    Download,
}

/// GitHub's mark on a 16 by 16 grid: curves that start at the top middle, each with two control
/// points and an end. From https://primer.style/octicons (MIT).
const GITHUB_MARK: [[f32; 6]; 25] = [
    [12.42, 0.0, 16.0, 3.58, 16.0, 8.0],
    [16.0, 11.44, 13.81, 14.49, 10.55, 15.59],
    [10.15, 15.67, 10.0, 15.42, 10.0, 15.21],
    [10.0, 14.94, 10.01, 14.08, 10.01, 13.01],
    [10.01, 12.26, 9.76, 11.78, 9.47, 11.53],
    [11.25, 11.33, 13.12, 10.65, 13.12, 7.58],
    [13.12, 6.7, 12.81, 5.99, 12.3, 5.43],
    [12.38, 5.23, 12.66, 4.41, 12.22, 3.31],
    [12.22, 3.31, 11.55, 3.09, 10.02, 4.13],
    [9.38, 3.95, 8.7, 3.86, 8.02, 3.86],
    [7.34, 3.86, 6.66, 3.95, 6.02, 4.13],
    [4.49, 3.1, 3.82, 3.31, 3.82, 3.31],
    [3.38, 4.41, 3.66, 5.23, 3.74, 5.43],
    [3.23, 5.99, 2.92, 6.71, 2.92, 7.58],
    [2.92, 10.64, 4.78, 11.33, 6.56, 11.53],
    [6.33, 11.73, 6.12, 12.08, 6.05, 12.6],
    [5.59, 12.81, 4.44, 13.15, 3.72, 11.94],
    [3.57, 11.7, 3.12, 11.11, 2.49, 11.12],
    [1.82, 11.13, 2.22, 11.5, 2.5, 11.65],
    [2.84, 11.84, 3.23, 12.55, 3.32, 12.78],
    [3.48, 13.23, 4.0, 14.09, 6.01, 13.72],
    [6.01, 14.39, 6.02, 15.02, 6.02, 15.21],
    [6.02, 15.42, 5.87, 15.66, 5.47, 15.59],
    [2.2, 14.5, 0.0, 11.44, 0.0, 8.0],
    [0.0, 3.58, 3.58, 0.0, 8.0, 0.0],
];

pub fn draw_link_icon(pixmap: &mut Canvas, icon: LinkIcon, cx: f32, cy: f32, size: f32, color: ColorRgba) {
    let r = size * 0.5;
    let mut pb = PathBuilder::new();
    match icon {
        LinkIcon::GitHub => {
            let x = |v: f32| cx + (v - 8.0) * size / 16.0;
            let y = |v: f32| cy + (v - 8.0) * size / 16.0;
            pb.move_to(x(8.0), y(0.0));
            for [x1, y1, x2, y2, x3, y3] in GITHUB_MARK {
                pb.cubic_to(x(x1), y(y1), x(x2), y(y2), x(x3), y(y3));
            }
            pb.close();
            fill_path(pixmap, pb, color);
            return;
        }
        LinkIcon::Code => {
            for side in [-1.0, 1.0] {
                pb.move_to(cx + side * r * 0.5, cy - r * 0.5);
                pb.line_to(cx + side * r, cy);
                pb.line_to(cx + side * r * 0.5, cy + r * 0.5);
            }
            pb.move_to(cx + r * 0.2, cy - r * 0.7);
            pb.line_to(cx - r * 0.2, cy + r * 0.7);
        }
        LinkIcon::Globe => {
            pb.push_circle(cx, cy, r * 0.9);
            if let Some(meridian) = Rect::from_xywh(cx - r * 0.4, cy - r * 0.9, r * 0.8, r * 1.8) {
                pb.push_oval(meridian);
            }
            pb.move_to(cx - r * 0.9, cy);
            pb.line_to(cx + r * 0.9, cy);
        }
        LinkIcon::Coffee => {
            // A mug with a handle, and two lines of steam.
            pb.move_to(cx - r * 0.8, cy - r * 0.2);
            pb.line_to(cx + r * 0.4, cy - r * 0.2);
            pb.line_to(cx + r * 0.4, cy + r * 0.4);
            pb.quad_to(cx + r * 0.4, cy + r * 0.85, cx - r * 0.05, cy + r * 0.85);
            pb.line_to(cx - r * 0.35, cy + r * 0.85);
            pb.quad_to(cx - r * 0.8, cy + r * 0.85, cx - r * 0.8, cy + r * 0.4);
            pb.close();
            pb.move_to(cx + r * 0.4, cy - r * 0.05);
            pb.cubic_to(cx + r * 1.05, cy - r * 0.05, cx + r * 1.05, cy + r * 0.5, cx + r * 0.4, cy + r * 0.5);
            for x in [-0.45, 0.05] {
                pb.move_to(cx + r * x, cy - r * 0.85);
                pb.line_to(cx + r * x, cy - r * 0.55);
            }
        }
        LinkIcon::Refresh => {
            // Most of a circle, open at the upper right where the arrow head sits.
            let radius = r * 0.8;
            pb.move_to(cx + radius, cy);
            for step in 1..=28 {
                let (sin, cos) = (step as f32 / 28.0 * PI * 1.75).sin_cos();
                pb.line_to(cx + radius * cos, cy + radius * sin);
            }
            let (tip_x, tip_y) = (cx + radius * (PI * 0.25).cos(), cy - radius * (PI * 0.25).sin());
            pb.move_to(tip_x, tip_y - r * 0.5);
            pb.line_to(tip_x, tip_y);
            pb.line_to(tip_x - r * 0.5, tip_y);
        }
        LinkIcon::Download => {
            pb.move_to(cx, cy - r * 0.85);
            pb.line_to(cx, cy + r * 0.3);
            pb.move_to(cx - r * 0.45, cy - r * 0.15);
            pb.line_to(cx, cy + r * 0.3);
            pb.line_to(cx + r * 0.45, cy - r * 0.15);
            pb.move_to(cx - r * 0.8, cy + r * 0.8);
            pb.line_to(cx + r * 0.8, cy + r * 0.8);
        }
    }
    stroke_path(pixmap, pb, 1.75, color);
}
