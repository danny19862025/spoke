use crate::platform::QuickToolId;
use crate::render::font::FontEngine;
use crate::render::icons::{draw_icon, VectorIcon};
use crate::render::panels_paint::{accent_fg, HitList, UiAction, IS_LINUX, IS_MAC};
use crate::render::{fill_rounded_rect, Canvas, stroke_rounded_rect, Rect};
use crate::theme::Theme;
use crate::tools::ToolsManager;

const NOTE_TEXT_SIZE: f32 = 12.5;
const NOTE_LINE_HEIGHT: f32 = 18.0;

/// Breaks text into lines no wider than `width`, between words where possible.
fn wrap_text(text: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_inclusive(' ') {
            let longer = format!("{line}{word}");
            if measure(longer.trim_end()) <= width {
                line = longer;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            for ch in word.chars() {
                line.push(ch);
                if measure(line.trim_end()) > width && line.chars().count() > 1 {
                    line.pop();
                    lines.push(std::mem::replace(&mut line, ch.to_string()));
                }
            }
        }
        lines.push(line);
    }
    lines
}

pub fn render_tool_popover(
    pixmap: &mut Canvas,
    fonts: &mut FontEngine,
    tool: QuickToolId,
    pinned: bool,
    tools: &ToolsManager,
    theme: &Theme,
) -> HitList {
    let mut hits = Vec::new();
    let w = pixmap.width();
    let h = pixmap.height();
    pixmap.fill(tiny_skia::Color::TRANSPARENT);

    fill_rounded_rect(pixmap, Rect::new(0.0, 0.0, w, h), 14.0, theme.window_canvas);
    stroke_rounded_rect(pixmap, Rect::new(0.5, 0.5, w - 1.0, h - 1.0), 14.0, 1.0, theme.border_subtle);

    draw_icon(pixmap, VectorIcon::from(tool), 22.0, 22.0, 15.0, theme.accent);
    fonts.draw_text(pixmap, tool.label(), 38.0, 27.0, 13.5, theme.text_primary, true);

    // On Linux the tools are ordinary windows that stay open, so there is nothing to pin.
    if !IS_LINUX {
        let pin_r = Rect::new(w - 58.0, 9.0, 24.0, 24.0);
        let color = if pinned { theme.accent } else { theme.text_secondary };
        draw_icon(pixmap, VectorIcon::Pin, pin_r.x + 12.0, pin_r.y + 12.0, 13.0, color);
        hits.push((pin_r, UiAction::TogglePin));
    }

    let close_r = Rect::new(w - 30.0, 9.0, 24.0, 24.0);
    fonts.draw_text_centered(pixmap, "x", close_r.x + 12.0, close_r.y + 16.0, 13.0, theme.text_secondary, false);
    hits.push((close_r, UiAction::Close));

    match tool {
        QuickToolId::Timer => {
            fonts.draw_text_centered(pixmap, &tools.timer.formatted(), w * 0.5, 96.0, 34.0, theme.text_primary, true);
            for (i, (mins, label)) in [(1, "1m"), (5, "5m"), (15, "15m"), (25, "25m")].into_iter().enumerate() {
                let r = Rect::new(16.0 + i as f32 * 64.0, 118.0, 56.0, 28.0);
                fill_rounded_rect(pixmap, r, 7.0, theme.panel_bg);
                stroke_rounded_rect(pixmap, r, 7.0, 1.0, theme.border_subtle);
                fonts.draw_text_centered(pixmap, label, r.x + 28.0, r.y + 18.0, 12.0, theme.text_primary, false);
                hits.push((r, UiAction::TimerPreset(mins)));
            }
            let start_r = Rect::new(16.0, 158.0, (w - 40.0) * 0.62, 34.0);
            fill_rounded_rect(pixmap, start_r, 8.0, theme.accent);
            fonts.draw_text_centered(
                pixmap,
                if tools.timer.running { "Pause" } else { "Start" },
                start_r.x + start_r.w * 0.5,
                start_r.y + 22.0,
                13.0,
                accent_fg(theme),
                true,
            );
            hits.push((start_r, UiAction::TimerToggle));

            let reset_r = Rect::new(start_r.x + start_r.w + 8.0, 158.0, (w - 40.0) * 0.38, 34.0);
            fill_rounded_rect(pixmap, reset_r, 8.0, theme.card_bg);
            fonts.draw_text_centered(pixmap, "Reset", reset_r.x + reset_r.w * 0.5, reset_r.y + 22.0, 12.5, theme.text_primary, false);
            hits.push((reset_r, UiAction::TimerReset));
        }
        QuickToolId::Calculator => {
            let disp = Rect::new(14.0, 44.0, w - 28.0, 58.0);
            fill_rounded_rect(pixmap, disp, 8.0, theme.panel_bg);
            let expr = if tools.calculator.expression.is_empty() {
                "0"
            } else {
                tools.calculator.expression.as_str()
            };
            fonts.draw_text(pixmap, expr, disp.x + 12.0, disp.y + 24.0, 14.0, theme.text_secondary, false);
            fonts.draw_text(pixmap, &tools.calculator.result, disp.x + 12.0, disp.y + 48.0, 19.0, theme.text_primary, true);

            let keys = [
                ['7', '8', '9', '/'],
                ['4', '5', '6', '*'],
                ['1', '2', '3', '-'],
                ['C', '0', '.', '+'],
            ];
            let kw = (w - 28.0 - 18.0) / 4.0;
            for (row_i, row) in keys.iter().enumerate() {
                for (col_i, &ch) in row.iter().enumerate() {
                    let r = Rect::new(14.0 + col_i as f32 * (kw + 6.0), 112.0 + row_i as f32 * 38.0, kw, 32.0);
                    fill_rounded_rect(pixmap, r, 7.0, theme.card_bg);
                    fonts.draw_text_centered(pixmap, &ch.to_string(), r.x + kw * 0.5, r.y + 21.0, 14.0, theme.text_primary, true);
                    let act = if ch == 'C' { UiAction::CalcClear } else { UiAction::CalcKey(ch) };
                    hits.push((r, act));
                }
            }
            let eq_r = Rect::new(14.0, 266.0, w - 28.0, 32.0);
            fill_rounded_rect(pixmap, eq_r, 8.0, theme.accent);
            fonts.draw_text_centered(pixmap, "=", eq_r.x + eq_r.w * 0.5, eq_r.y + 21.0, 16.0, accent_fg(theme), true);
            hits.push((eq_r, UiAction::CalcEquals));
        }
        QuickToolId::ColorPicker => {
            let c = tools.color_picker.current;
            let swatch = Rect::new(16.0, 48.0, w - 32.0, 64.0);
            fill_rounded_rect(pixmap, swatch, 10.0, c);
            stroke_rounded_rect(pixmap, swatch, 10.0, 1.0, theme.border_subtle);

            fonts.draw_text(pixmap, &c.to_hex(), 16.0, 134.0, 16.0, theme.text_primary, true);
            fonts.draw_text(pixmap, &format!("RGB({}, {}, {})", c.r, c.g, c.b), 16.0, 154.0, 12.0, theme.text_secondary, false);

            let pick_r = Rect::new(16.0, 170.0, w - 32.0, 32.0);
            fill_rounded_rect(pixmap, pick_r, 8.0, theme.accent);
            fonts.draw_text_centered(
                pixmap,
                if tools.color_picker.active_sampling { "Click screen..." } else { "Pick from screen" },
                pick_r.x + pick_r.w * 0.5,
                pick_r.y + 21.0,
                12.0,
                accent_fg(theme),
                true,
            );
            hits.push((pick_r, UiAction::ColorPickStart));

            let half_w = (w - 40.0) * 0.5;
            let copy_hex = Rect::new(16.0, 210.0, half_w, 30.0);
            fill_rounded_rect(pixmap, copy_hex, 8.0, theme.card_bg);
            fonts.draw_text_centered(pixmap, "Copy HEX", copy_hex.x + half_w * 0.5, copy_hex.y + 19.0, 12.0, theme.text_primary, false);
            hits.push((copy_hex, UiAction::ColorCopyHex));

            let copy_rgb = Rect::new(24.0 + half_w, 210.0, half_w, 30.0);
            fill_rounded_rect(pixmap, copy_rgb, 8.0, theme.card_bg);
            fonts.draw_text_centered(pixmap, "Copy RGB", copy_rgb.x + half_w * 0.5, copy_rgb.y + 19.0, 12.0, theme.text_primary, false);
            hits.push((copy_rgb, UiAction::ColorCopyRgb));
        }
        QuickToolId::Clipboard => {
            let search_r = Rect::new(14.0, 42.0, w - 28.0, 26.0);
            fill_rounded_rect(pixmap, search_r, 7.0, theme.panel_bg);
            stroke_rounded_rect(pixmap, search_r, 7.0, 1.0, theme.border_subtle);
            let q = if tools.clipboard.search_query.is_empty() {
                "Type to filter clipboard..."
            } else {
                tools.clipboard.search_query.as_str()
            };
            fonts.draw_text(
                pixmap,
                q,
                search_r.x + 8.0,
                search_r.y + 17.0,
                11.0,
                if tools.clipboard.search_query.is_empty() { theme.text_secondary } else { theme.text_primary },
                false,
            );
            let items = tools.clipboard.filtered();
            if items.is_empty() {
                fonts.draw_text_centered(pixmap, "Copy anything to populate history", w * 0.5, h * 0.56, 12.0, theme.text_secondary, false);
            } else {
                let mut y = 76.0;
                for (orig_idx, entry) in items.into_iter().take(5) {
                    let r = Rect::new(14.0, y, w - 28.0, 36.0);
                    fill_rounded_rect(pixmap, r, 8.0, theme.panel_bg);
                    let snippet: String = entry.text.replace('\n', " ").chars().take(28).collect();
                    fonts.draw_text(pixmap, &snippet, r.x + 10.0, r.y + 23.0, 12.0, theme.text_primary, false);
                    let pin_r = Rect::new(r.x + r.w - 28.0, r.y + 4.0, 24.0, 28.0);
                    draw_icon(
                        pixmap,
                        VectorIcon::Pin,
                        pin_r.x + 12.0,
                        pin_r.y + 14.0,
                        12.0,
                        if entry.pinned { theme.accent } else { theme.text_secondary },
                    );
                    hits.push((pin_r, UiAction::ClipboardPin(orig_idx)));
                    hits.push((Rect::new(r.x, r.y, r.w - 30.0, r.h), UiAction::ClipboardSelect(orig_idx)));
                    y += 42.0;
                }
            }
        }
        QuickToolId::QuickNote => {
            let area = Rect::new(14.0, 46.0, w - 28.0, h - 98.0);
            fill_rounded_rect(pixmap, area, 9.0, theme.panel_bg);
            stroke_rounded_rect(pixmap, area, 9.0, 1.0, theme.border_subtle);
            if tools.note.text.is_empty() {
                fonts.draw_text(pixmap, "Type your note here...", area.x + 10.0, area.y + 22.0, 12.5, theme.text_secondary, false);
            } else {
                let scale = pixmap.scale();
                let lines = wrap_text(&tools.note.text, area.w - 20.0, |line| fonts.measure_width(line, NOTE_TEXT_SIZE, false, scale));
                // Typing happens at the end, so that is the part to keep in view.
                let visible = ((area.h - 22.0) / NOTE_LINE_HEIGHT) as usize;
                for (i, line) in lines[lines.len().saturating_sub(visible)..].iter().enumerate() {
                    let baseline = area.y + 22.0 + i as f32 * NOTE_LINE_HEIGHT;
                    fonts.draw_text(pixmap, line, area.x + 10.0, baseline, NOTE_TEXT_SIZE, theme.text_primary, false);
                }
            }
            let dock_btn = Rect::new(14.0, h - 42.0, w - 28.0, 30.0);
            fill_rounded_rect(pixmap, dock_btn, 8.0, theme.card_bg);
            fonts.draw_text_centered(pixmap, "Pin note to Side Dock", dock_btn.x + dock_btn.w * 0.5, dock_btn.y + 20.0, 12.0, theme.accent, true);
            hits.push((dock_btn, UiAction::NotePinToDock));
        }
        QuickToolId::Screenshot => {
            let (what, button) = if IS_LINUX || IS_MAC {
                ("Drag over an area of the screen", "Select an area")
            } else {
                ("Capture desktop snapshot to PNG", "Capture Screen Now")
            };
            fonts.draw_text(pixmap, what, 16.0, 68.0, 12.5, theme.text_primary, false);
            fonts.draw_text(pixmap, "Saves to Pictures and pins to the side dock.", 16.0, 88.0, 11.5, theme.text_secondary, false);
            let cap_r = Rect::new(16.0, 114.0, w - 32.0, 36.0);
            fill_rounded_rect(pixmap, cap_r, 8.0, theme.accent);
            fonts.draw_text_centered(pixmap, button, cap_r.x + cap_r.w * 0.5, cap_r.y + 23.0, 13.0, accent_fg(theme), true);
            hits.push((cap_r, UiAction::ScreenshotCaptureRegion));
        }
        _ => {}
    }

    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_notes_wrap_without_losing_text() {
        let wrap = |text: &str| wrap_text(text, 10.0, |line| line.chars().count() as f32);
        assert_eq!(wrap("short"), ["short"]);
        assert_eq!(wrap("one two three four"), ["one two ", "three four"]);
        assert_eq!(wrap("abcdefghijklmno"), ["abcdefghij", "klmno"]);
        assert_eq!(wrap("a\n\nb\n"), ["a", "", "b", ""]);
        assert_eq!(wrap("ééééééééééé"), ["éééééééééé", "é"]);
    }
}
