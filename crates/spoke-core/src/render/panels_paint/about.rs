use super::{HitList, UiAction};
use crate::render::font::FontEngine;
use crate::render::link_icons::{draw_link_icon, LinkIcon};
use crate::render::{fill_rounded_rect, stroke_rounded_rect, Canvas, Rect};
use crate::theme::Theme;
use crate::update::{Link, UpdateStatus, VERSION};

const IS_STORE: bool = cfg!(feature = "store");
const BUTTON_SIZE: f32 = 44.0;
const BUTTON_GAP: f32 = 12.0;
const LINKS: [(LinkIcon, Link); 4] = [
    (LinkIcon::GitHub, Link::GitHub),
    (LinkIcon::Code, Link::SourceCode),
    (LinkIcon::Globe, Link::Website),
    (LinkIcon::Coffee, Link::Coffee),
];

pub fn draw_about(pixmap: &mut Canvas, fonts: &mut FontEngine, hits: &mut HitList, area: Rect, update: &UpdateStatus, theme: &Theme) {
    let card = Rect::new(area.x, area.y, area.w, 76.0);
    fill_rounded_rect(pixmap, card, 10.0, theme.panel_bg);
    stroke_rounded_rect(pixmap, card, 10.0, 1.0, theme.border_subtle);
    fonts.draw_text(pixmap, &format!("Spoke {VERSION}"), card.x + 16.0, card.y + 34.0, 13.5, theme.text_primary, true);
    let status = if IS_STORE { "The Microsoft Store keeps Spoke up to date".into() } else { update.message() };
    fonts.draw_text(pixmap, &status, card.x + 16.0, card.y + 53.0, 11.5, theme.text_secondary, false);

    if !IS_STORE {
        draw_update_button(pixmap, hits, card, update, theme);
    }

    for (i, (icon, link)) in LINKS.into_iter().enumerate() {
        let button = Rect::new(area.x + i as f32 * (BUTTON_SIZE + BUTTON_GAP), card.y + card.h + 16.0, BUTTON_SIZE, BUTTON_SIZE);
        draw_button(pixmap, button, theme);
        draw_link_icon(pixmap, icon, button.x + BUTTON_SIZE * 0.5, button.y + BUTTON_SIZE * 0.5, 20.0, theme.text_primary);
        hits.push((button, UiAction::OpenLink(link)));
    }
}

fn draw_update_button(pixmap: &mut Canvas, hits: &mut HitList, card: Rect, update: &UpdateStatus, theme: &Theme) {
    let button = Rect::new(card.x + card.w - BUTTON_SIZE - 16.0, card.y + 16.0, BUTTON_SIZE, BUTTON_SIZE);
    let (icon, color, action) = match update {
        UpdateStatus::Checking => (LinkIcon::Refresh, theme.text_muted, None),
        UpdateStatus::Available(_) => (LinkIcon::Download, theme.accent, Some(UiAction::OpenLink(Link::Download))),
        _ => (LinkIcon::Refresh, theme.text_primary, Some(UiAction::CheckForUpdate)),
    };
    draw_button(pixmap, button, theme);
    draw_link_icon(pixmap, icon, button.x + BUTTON_SIZE * 0.5, button.y + BUTTON_SIZE * 0.5, 18.0, color);
    hits.extend(action.map(|action| (button, action)));
}

fn draw_button(pixmap: &mut Canvas, area: Rect, theme: &Theme) {
    fill_rounded_rect(pixmap, area, 10.0, theme.card_bg);
    stroke_rounded_rect(pixmap, area, 10.0, 1.0, theme.border_subtle);
}
