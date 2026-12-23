use crate::platform::MediaState;
use crate::render::font::FontEngine;
use crate::render::icons::{blit_icon_bitmap, draw_icon, VectorIcon};
use crate::render::{fill_circle, fill_rounded_rect, stroke_circle, Rect};
use crate::theme::{ColorRgba, Theme};
use crate::wheel::{SliceKind, SubNodeKind, WheelState};
use std::f32::consts::{PI, TAU};
use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub fn render_wheel(
    pixmap: &mut Pixmap,
    fonts: &mut FontEngine,
    wheel: &WheelState,
    media: &MediaState,
    show_media_core: bool,
    theme: &Theme,
) {
    pixmap.fill(tiny_skia::Color::TRANSPARENT);
    let g = wheel.geom;

    // Soft outer drop shadow around the wheel
    for step in (1..=4).rev() {
        let spread = step as f32 * 4.5;
        let alpha = (26 / step) as u8;
        fill_circle(
            pixmap,
            g.center_x,
            g.center_y + 4.0,
            g.outer_radius + spread,
            ColorRgba::new(0, 0, 0, alpha),
        );
    }

    // Main frosted ring body + 1px specular rim
    fill_circle(pixmap, g.center_x, g.center_y, g.outer_radius, theme.wheel_ring_bg);
    stroke_circle(pixmap, g.center_x, g.center_y, g.outer_radius - 0.75, 1.5, theme.wheel_rim);

    // Highlight hovered wedge + bright outer arc
    if let Some(h_idx) = wheel.hovered_slice {
        if h_idx < wheel.slices.len() {
            let (a0, a1) = wheel.slice_angle_range(h_idx);
            draw_annular_wedge(
                pixmap,
                g.center_x,
                g.center_y,
                g.inner_radius,
                g.outer_radius - 1.0,
                a0,
                a1,
                theme.wheel_slice_hover,
            );
            draw_arc(
                pixmap,
                g.center_x,
                g.center_y,
                g.outer_radius - 3.5,
                a0 + 0.04,
                a1 - 0.04,
                3.2,
                theme.accent,
            );
        }
    }

    // Subtle radial slice dividers
    let count = wheel.slices.len();
    if count > 1 {
        let mut pb = PathBuilder::new();
        for i in 0..count {
            let (a0, _) = wheel.slice_angle_range(i);
            let r0 = g.inner_radius + 14.0;
            let r1 = g.outer_radius - 14.0;
            pb.move_to(g.center_x + r0 * a0.cos(), g.center_y + r0 * a0.sin());
            pb.line_to(g.center_x + r1 * a0.cos(), g.center_y + r1 * a0.sin());
        }
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(theme.wheel_divider.to_skia());
            paint.anti_alias = true;
            let stroke = Stroke {
                width: 1.1,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    // Slice icons, active green dots, window counts, and 1-9 key hints
    let icon_orbit = (g.inner_radius + g.outer_radius) * 0.5;
    for slice in &wheel.slices {
        let mid = wheel.slice_mid_angle(slice.index);
        let ix = g.center_x + icon_orbit * mid.cos();
        let iy = g.center_y + icon_orbit * mid.sin();

        match &slice.kind {
            SliceKind::App(group) => {
                if let Some(bmp) = &group.icon_rgba {
                    blit_icon_bitmap(pixmap, bmp, ix, iy - 3.0, 28, false);
                } else {
                    fill_circle(
                        pixmap,
                        ix,
                        iy - 3.0,
                        15.0,
                        theme.card_bg.with_alpha(230),
                    );
                    let mono: String = group
                        .app_name
                        .chars()
                        .take(2)
                        .collect::<String>()
                        .to_uppercase();
                    fonts.draw_text_centered(
                        pixmap,
                        &mono,
                        ix,
                        iy + 2.0,
                        12.0,
                        theme.text_primary,
                        true,
                    );
                }
                // Green active indicator dot + multi-window count
                if !group.windows.is_empty() {
                    let dot_y = iy + 18.0;
                    if group.windows.len() > 1 {
                        fill_circle(pixmap, ix - 5.0, dot_y, 2.8, theme.active_dot);
                        let badge = format!("{}", group.windows.len());
                        fonts.draw_text(
                            pixmap,
                            &badge,
                            ix + 1.0,
                            dot_y + 3.5,
                            10.0,
                            theme.text_secondary,
                            true,
                        );
                    } else {
                        fill_circle(pixmap, ix, dot_y, 2.8, theme.active_dot);
                    }
                }
            }
            SliceKind::System => {
                draw_icon(pixmap, VectorIcon::Settings, ix, iy, 22.0, theme.text_primary);
            }
            SliceKind::Tools => {
                let icon_col = if wheel.caffeine_active {
                    theme.accent
                } else {
                    theme.text_primary
                };
                draw_icon(pixmap, VectorIcon::Wrench, ix, iy, 22.0, icon_col);
            }
            SliceKind::Shelf => {
                draw_icon(pixmap, VectorIcon::Shelf, ix, iy, 22.0, theme.text_primary);
            }
        }
    }

    // Center hub
    fill_circle(pixmap, g.center_x, g.center_y, g.hub_radius, theme.wheel_hub_bg);
    stroke_circle(
        pixmap,
        g.center_x,
        g.center_y,
        g.hub_radius,
        1.2,
        theme.border_subtle,
    );

    if show_media_core && media.has_session {
        render_media_hub(pixmap, fonts, wheel, media, theme);
    } else {
        draw_icon(
            pixmap,
            VectorIcon::SpokeLogo,
            g.center_x,
            g.center_y,
            34.0,
            theme.text_secondary,
        );
    }

    // Floating circular sub-nodes around hovered slice
    for node in &wheel.subnodes {
        let is_hovered = wheel.hovered_subnode == Some(node.index);
        fill_circle(
            pixmap,
            node.center_x,
            node.center_y + 3.0,
            node.radius + 3.0,
            ColorRgba::new(0, 0, 0, 52),
        );
        let bg = if is_hovered {
            theme.subnode_hover_bg
        } else {
            theme.subnode_bg
        };
        fill_circle(pixmap, node.center_x, node.center_y, node.radius, bg);
        let rim = if is_hovered {
            theme.accent
        } else {
            theme.border_subtle
        };
        stroke_circle(pixmap, node.center_x, node.center_y, node.radius - 0.6, 1.3, rim);

        let icon = match &node.kind {
            SubNodeKind::System(a) => VectorIcon::from(*a),
            SubNodeKind::Tool(t) => VectorIcon::from(*t),
            SubNodeKind::NewWindow { .. } => VectorIcon::Plus,
            SubNodeKind::AppWindow { .. } => VectorIcon::Window,
        };
        let icon_color = match &node.kind {
            SubNodeKind::Tool(crate::platform::QuickToolId::Caffeine) if wheel.caffeine_active => {
                theme.active_dot
            }
            _ => theme.text_primary,
        };
        draw_icon(
            pixmap,
            icon,
            node.center_x,
            node.center_y - 7.0,
            18.0,
            icon_color,
        );
        let short = truncate_label(&node.label, 12);
        fonts.draw_text_centered(
            pixmap,
            &short,
            node.center_x,
            node.center_y + 15.0,
            9.5,
            theme.text_primary,
            false,
        );
    }
}

fn render_media_hub(
    pixmap: &mut Pixmap,
    fonts: &mut FontEngine,
    wheel: &WheelState,
    media: &MediaState,
    theme: &Theme,
) {
    let g = wheel.geom;
    let cx = g.center_x;
    let cy = g.center_y;

    let has_art = media.album_art.is_some();
    if let Some(art) = &media.album_art {
        blit_icon_bitmap(pixmap, art, cx, cy, (g.hub_radius * 2.0) as u32, true);
        fill_circle(pixmap, cx, cy, g.hub_radius, ColorRgba::new(12, 16, 24, 178));
    }

    let fg_primary = if has_art {
        ColorRgba::rgb(255, 255, 255)
    } else {
        theme.text_primary
    };
    let fg_secondary = if has_art {
        ColorRgba::new(220, 226, 236, 215)
    } else {
        theme.text_secondary
    };
    let track_bg = if has_art {
        ColorRgba::new(255, 255, 255, 52)
    } else {
        theme.border_subtle
    };

    let vol_r = g.hub_radius + 3.0;
    stroke_circle(pixmap, cx, cy, vol_r, 3.0, track_bg);
    let vol = if media.is_muted { 0.0 } else { media.volume.clamp(0.0, 1.0) };
    if vol > 0.01 {
        let start = -PI * 0.5;
        let end = start + TAU * vol;
        draw_arc(pixmap, cx, cy, vol_r, start, end, 3.2, theme.accent);
        let kx = cx + vol_r * end.cos();
        let ky = cy + vol_r * end.sin();
        fill_circle(pixmap, kx, ky, 4.5, fg_primary);
    }

    let mute_y = cy - g.hub_radius + 6.0;
    fill_circle(pixmap, cx, mute_y, 11.5, theme.subnode_bg);
    stroke_circle(pixmap, cx, mute_y, 11.5, 1.0, theme.border_subtle);
    draw_icon(
        pixmap,
        if media.is_muted {
            VectorIcon::Muted
        } else {
            VectorIcon::Sound
        },
        cx,
        mute_y,
        12.0,
        if media.is_muted {
            theme.accent
        } else {
            theme.text_primary
        },
    );

    let title = truncate_label(&media.title, 14);
    let artist = truncate_label(&media.artist.to_uppercase(), 15);
    fonts.draw_text_centered(pixmap, &title, cx, cy - 18.0, 12.0, fg_primary, true);
    fonts.draw_text_centered(pixmap, &artist, cx, cy - 5.0, 9.0, fg_secondary, false);

    let ctrl_y = cy + 10.0;
    draw_icon(pixmap, VectorIcon::Prev, cx - 28.0, ctrl_y, 13.0, fg_primary);
    fill_circle(pixmap, cx, ctrl_y, 13.0, fg_primary);
    let play_fg = if has_art || !theme.is_light {
        ColorRgba::rgb(20, 24, 32)
    } else {
        ColorRgba::rgb(255, 255, 255)
    };
    draw_icon(
        pixmap,
        if media.is_playing {
            VectorIcon::Pause
        } else {
            VectorIcon::Play
        },
        cx,
        ctrl_y,
        13.0,
        play_fg,
    );
    draw_icon(pixmap, VectorIcon::Next, cx + 28.0, ctrl_y, 13.0, fg_primary);

    let bar_w = 68.0;
    let bar_x = cx - bar_w * 0.5;
    let bar_y = cy + 29.0;
    fill_rounded_rect(pixmap, Rect::new(bar_x, bar_y, bar_w, 3.0), 1.5, track_bg);
    let prog = media.progress();
    fill_rounded_rect(
        pixmap,
        Rect::new(bar_x, bar_y, (bar_w * prog).max(3.0), 3.0),
        1.5,
        fg_primary,
    );
    fill_circle(pixmap, bar_x + bar_w * prog, bar_y + 1.5, 3.8, fg_primary);
}

fn draw_annular_wedge(
    pixmap: &mut Pixmap,
    cx: f32,
    cy: f32,
    r_inner: f32,
    r_outer: f32,
    a0: f32,
    a1: f32,
    color: ColorRgba,
) {
    let steps = 20;
    let mut pb = PathBuilder::new();
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        let x = cx + r_outer * a.cos();
        let y = cy + r_outer * a.sin();
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    for i in (0..=steps).rev() {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        let x = cx + r_inner * a.cos();
        let y = cy + r_inner * a.sin();
        pb.line_to(x, y);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn draw_arc(
    pixmap: &mut Pixmap,
    cx: f32,
    cy: f32,
    r: f32,
    a0: f32,
    a1: f32,
    width: f32,
    color: ColorRgba,
) {
    let steps = 28;
    let mut pb = PathBuilder::new();
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        let x = cx + r * a.cos();
        let y = cy + r * a.sin();
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let prefix: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{prefix}…")
    }
}
