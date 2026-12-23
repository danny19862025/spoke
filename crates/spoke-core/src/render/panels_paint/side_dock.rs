use crate::dock::{DockCardKind, SideDockState};
use crate::render::font::FontEngine;
use crate::render::panels_paint::{HitList, UiAction};
use crate::render::{fill_rounded_rect, stroke_rounded_rect, Rect};
use crate::theme::Theme;
use tiny_skia::Pixmap;

pub fn render_side_dock(
    pixmap: &mut Pixmap,
    fonts: &mut FontEngine,
    dock: &SideDockState,
    theme: &Theme,
) -> HitList {
    let mut hits = Vec::new();
    let w = pixmap.width() as f32;
    let h = pixmap.height() as f32;
    pixmap.fill(tiny_skia::Color::TRANSPARENT);

    if !dock.is_rail_visible() {
        let lip = Rect::new(w - 14.0, h * 0.5 - 48.0, 14.0, 96.0);
        fill_rounded_rect(pixmap, lip, 7.0, theme.wheel_hub_bg);
        stroke_rounded_rect(pixmap, lip, 7.0, 1.0, theme.border_subtle);
        fill_rounded_rect(pixmap, Rect::new(lip.x + 5.0, lip.y + 34.0, 3.0, 28.0), 1.5, theme.accent);
        hits.push((lip, UiAction::DockToggleExpand));
        return hits;
    }

    let rail = Rect::new(0.0, 0.0, w, h);
    fill_rounded_rect(pixmap, rail, 14.0, theme.window_canvas.with_alpha(theme.window_canvas.a.min(238)));
    stroke_rounded_rect(pixmap, Rect::new(0.5, 0.5, w - 1.0, h - 1.0), 14.0, 1.0, theme.border_subtle);

    fonts.draw_text(pixmap, "Dock", 14.0, 26.0, 14.0, theme.text_primary, true);
    let park_btn = Rect::new(w - 92.0, 10.0, 56.0, 22.0);
    fill_rounded_rect(pixmap, park_btn, 6.0, theme.card_bg);
    fonts.draw_text_centered(pixmap, "+ Park", park_btn.x + 28.0, park_btn.y + 15.0, 10.5, theme.accent, true);
    hits.push((park_btn, UiAction::DockParkForeground));

    if !dock.always_show {
        let hide_r = Rect::new(w - 30.0, 10.0, 22.0, 22.0);
        fonts.draw_text_centered(pixmap, ">", hide_r.x + 11.0, hide_r.y + 15.0, 12.0, theme.text_secondary, true);
        hits.push((hide_r, UiAction::DockToggleExpand));
    }

    if dock.cards.is_empty() {
        fonts.draw_text_centered(pixmap, "Park windows or", w * 0.5, h * 0.48, 12.0, theme.text_secondary, false);
        fonts.draw_text_centered(pixmap, "pin notes here", w * 0.5, h * 0.48 + 18.0, 12.0, theme.text_secondary, false);
    } else {
        let mut y = 44.0;
        for card in dock.cards.iter().take(7) {
            let r = Rect::new(10.0, y, w - 20.0, 54.0);
            fill_rounded_rect(pixmap, r, 9.0, theme.panel_bg);
            stroke_rounded_rect(pixmap, r, 9.0, 1.0, theme.border_subtle);
            let (tag, body) = match &card.kind {
                DockCardKind::ParkedWindow { app_name, title, .. } => (app_name.as_str(), title.as_str()),
                DockCardKind::Note { preview } => ("Quick note", preview.as_str()),
                DockCardKind::Screenshot { label, .. } => ("Screenshot", label.as_str()),
            };
            fonts.draw_text(pixmap, &tag.chars().take(20).collect::<String>(), r.x + 10.0, r.y + 20.0, 11.5, theme.accent, true);
            fonts.draw_text(pixmap, &body.chars().take(24).collect::<String>(), r.x + 10.0, r.y + 39.0, 11.0, theme.text_primary, false);

            let del_r = Rect::new(r.x + r.w - 22.0, r.y + 6.0, 16.0, 16.0);
            fonts.draw_text_centered(pixmap, "x", del_r.x + 8.0, del_r.y + 12.0, 10.5, theme.text_secondary, false);
            hits.push((del_r, UiAction::DockRemoveCard(card.id)));
            hits.push((Rect::new(r.x, r.y, r.w - 24.0, r.h), UiAction::DockActivateCard(card.id)));
            y += 62.0;
        }
    }

    hits
}
