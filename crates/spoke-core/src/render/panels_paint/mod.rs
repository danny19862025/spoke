mod about;
pub mod side_dock;
pub mod tools_paint;

pub use side_dock::render_side_dock;
pub use tools_paint::render_tool_popover;

use crate::config::{Config, MouseTrigger, MAX_TRANSPARENCY};
use crate::render::font::FontEngine;
use crate::render::icons::{draw_icon, VectorIcon};
use crate::render::{draw_toggle, fill_circle, fill_rounded_rect, Canvas, stroke_rounded_rect, Rect};
use crate::theme::{ColorRgba, Theme, ThemeId};
use crate::update::{Link, UpdateStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Controls,
    Contents,
    Appearance,
    Media,
    About,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 6] = [
        SettingsTab::General,
        SettingsTab::Controls,
        SettingsTab::Contents,
        SettingsTab::Appearance,
        SettingsTab::Media,
        SettingsTab::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::General => "General",
            SettingsTab::Controls => "Controls",
            SettingsTab::Contents => "Contents",
            SettingsTab::Appearance => "Appearance",
            SettingsTab::Media => "Media",
            SettingsTab::About => "About",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    Close,
    TogglePin,
    SelectSettingsTab(SettingsTab),
    ToggleLaunchOnStartup,
    ToggleTrayIcon,
    ToggleSoundEffects,
    ToggleTipsCard,
    ToggleAlwaysShowDock,
    ToggleFocusNoteOnOpen,
    ToggleChordCtrl,
    ToggleChordAlt,
    ToggleChordShift,
    ToggleChordWin,
    SelectMouseTrigger(MouseTrigger),
    ToggleMediaCore,
    ToggleToolsSlice,
    ToggleSystemSlice,
    SelectTheme(ThemeId),
    SetTransparency(u8),
    CopyWheelBinding(&'static str),
    RecordShortcut,
    CheckForUpdate,
    OpenLink(Link),
    TimerPreset(u64),
    TimerToggle,
    TimerReset,
    CalcKey(char),
    CalcBackspace,
    CalcClear,
    CalcEquals,
    ColorPickStart,
    ColorCopyHex,
    ColorCopyRgb,
    ClipboardSelect(usize),
    ClipboardPin(usize),
    NotePinToDock,
    ScreenshotCaptureRegion,
    DockToggleExpand,
    DockActivateCard(u64),
    DockRemoveCard(u64),
    DockParkForeground,
}

/// On Linux, shortcuts are set in the compositor and the tools are ordinary windows.
const IS_LINUX: bool = cfg!(target_os = "linux");
const SWAY_BINDING: &str = "bindsym Mod4+Tab exec spoke wheel";

/// What Spoke has set up in the Linux desktop's own config.
#[derive(Debug, Clone, Default)]
pub struct DesktopSetup {
    /// Whether Spoke can change that config itself.
    pub is_supported: bool,
    pub shortcut: Option<String>,
    pub starts_at_login: bool,
    /// The next key press becomes the shortcut.
    pub is_recording: bool,
    /// How the last change went.
    pub message: String,
}

pub type HitList = Vec<(Rect, UiAction)>;

pub fn accent_fg(theme: &Theme) -> ColorRgba {
    if theme.is_light {
        ColorRgba::rgb(255, 255, 255)
    } else {
        ColorRgba::rgb(16, 18, 22)
    }
}

fn draw_toggle_card(
    pixmap: &mut Canvas,
    fonts: &mut FontEngine,
    hits: &mut HitList,
    cx: f32,
    y: f32,
    cw: f32,
    rows: &[(&str, &str, bool, UiAction)],
    theme: &Theme,
) {
    let card = Rect::new(cx, y, cw, rows.len() as f32 * 56.0);
    fill_rounded_rect(pixmap, card, 10.0, theme.panel_bg);
    stroke_rounded_rect(pixmap, card, 10.0, 1.0, theme.border_subtle);
    for (i, (title, sub, checked, action)) in rows.iter().enumerate() {
        let ry = card.y + i as f32 * 56.0;
        fonts.draw_text(pixmap, title, cx + 16.0, ry + 24.0, 13.5, theme.text_primary, true);
        fonts.draw_text(pixmap, sub, cx + 16.0, ry + 42.0, 11.0, theme.text_secondary, false);
        let tog = Rect::new(cx + cw - 56.0, ry + 17.0, 40.0, 22.0);
        draw_toggle(pixmap, tog, *checked, theme.accent, theme.card_bg);
        hits.push((Rect::new(cx, ry, cw, 56.0), action.clone()));
    }
}

fn draw_shortcut(pixmap: &mut Canvas, fonts: &mut FontEngine, hits: &mut HitList, area: Rect, desktop: &DesktopSetup, theme: &Theme) {
    let (hint, value, button, action) = match (desktop.is_supported, &desktop.shortcut) {
        (false, _) => ("Add this line to your Sway config:", SWAY_BINDING, "Copy", UiAction::CopyWheelBinding(SWAY_BINDING)),
        (true, _) if desktop.is_recording => ("Press the new shortcut, or Escape to cancel.", "Waiting for keys", "Cancel", UiAction::RecordShortcut),
        (true, Some(keys)) => ("Hold this shortcut to open the wheel.", keys.as_str(), "Change", UiAction::RecordShortcut),
        (true, None) => ("Choose a shortcut that opens the wheel.", "Not set", "Set", UiAction::RecordShortcut),
    };
    fonts.draw_text(pixmap, "Shortcut", area.x, area.y + 18.0, 13.5, theme.text_primary, true);
    fonts.draw_text(pixmap, hint, area.x, area.y + 38.0, 11.5, theme.text_secondary, false);
    let field = Rect::new(area.x, area.y + 50.0, area.w - 96.0, 34.0);
    fill_rounded_rect(pixmap, field, 8.0, theme.panel_bg);
    let border = if desktop.is_recording { theme.accent } else { theme.border_subtle };
    stroke_rounded_rect(pixmap, field, 8.0, 1.0, border);
    fonts.draw_text(pixmap, value, field.x + 12.0, field.y + 22.0, 12.5, theme.text_primary, false);
    let press = Rect::new(area.x + area.w - 86.0, field.y, 86.0, 34.0);
    fill_rounded_rect(pixmap, press, 8.0, theme.accent);
    fonts.draw_text_centered(pixmap, button, press.x + press.w * 0.5, press.y + 22.0, 13.0, accent_fg(theme), true);
    hits.push((press, action));
    fonts.draw_text(pixmap, &desktop.message, area.x, area.y + 106.0, 11.5, theme.text_primary, false);
}

fn draw_tips(pixmap: &mut Canvas, fonts: &mut FontEngine, x: f32, y: f32, tips: &[&str], theme: &Theme) {
    for (i, tip) in tips.iter().enumerate() {
        fonts.draw_text(pixmap, tip, x, y + i as f32 * 22.0, 11.5, theme.text_secondary, false);
    }
}

const TRANSPARENCY_STEP: u8 = 5;

/// Each step of the slider gets its own hit area, so a click works like any other control.
fn draw_transparency_slider(
    pixmap: &mut Canvas,
    fonts: &mut FontEngine,
    hits: &mut HitList,
    row: Rect,
    percent: u8,
    theme: &Theme,
) {
    let middle = row.y + row.h * 0.5;
    fonts.draw_text(pixmap, "Transparency", row.x, middle + 5.0, 13.0, theme.text_primary, true);
    fonts.draw_text(pixmap, &format!("{percent}%"), row.x + row.w - 34.0, middle + 5.0, 13.0, theme.text_secondary, false);

    let track = Rect::new(row.x + 112.0, middle - 2.0, row.w - 168.0, 4.0);
    let filled = track.w * f32::from(percent) / f32::from(MAX_TRANSPARENCY);
    fill_rounded_rect(pixmap, track, 2.0, theme.text_muted);
    fill_rounded_rect(pixmap, Rect::new(track.x, track.y, filled.max(4.0), track.h), 2.0, theme.accent);
    fill_circle(pixmap, track.x + filled, middle, 8.0, theme.accent);

    let steps = MAX_TRANSPARENCY / TRANSPARENCY_STEP;
    let step_w = track.w / f32::from(steps);
    for step in 0..=steps {
        let x = track.x + (f32::from(step) - 0.5) * step_w;
        hits.push((Rect::new(x, row.y, step_w, row.h), UiAction::SetTransparency(step * TRANSPARENCY_STEP)));
    }
}

/// The slider value nearest to `x`, for a drag that has left the slider itself.
pub fn transparency_at(hits: &HitList, x: f32) -> Option<u8> {
    hits.iter()
        .filter_map(|(area, action)| match action {
            UiAction::SetTransparency(percent) => Some(((area.x + area.w * 0.5 - x).abs(), *percent)),
            _ => None,
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, percent)| percent)
}

pub fn render_settings(
    pixmap: &mut Canvas,
    fonts: &mut FontEngine,
    config: &Config,
    active_tab: SettingsTab,
    desktop: &DesktopSetup,
    update: &UpdateStatus,
    theme: &Theme,
) -> HitList {
    let mut hits = Vec::new();
    let w = pixmap.width();
    let h = pixmap.height();
    pixmap.fill(tiny_skia::Color::TRANSPARENT);

    let frame = Rect::new(0.0, 0.0, w, h);
    fill_rounded_rect(pixmap, frame, 14.0, theme.window_canvas);
    stroke_rounded_rect(pixmap, Rect::new(0.5, 0.5, w - 1.0, h - 1.0), 14.0, 1.0, theme.border_subtle);

    draw_icon(pixmap, VectorIcon::SpokeLogo, 28.0, 26.0, 18.0, theme.text_primary);
    fonts.draw_text(pixmap, "Settings", 46.0, 31.0, 14.0, theme.text_primary, true);
    let close_r = Rect::new(w - 38.0, 12.0, 26.0, 26.0);
    fonts.draw_text_centered(pixmap, "x", close_r.x + 13.0, close_r.y + 18.0, 14.0, theme.text_secondary, false);
    hits.push((close_r, UiAction::Close));

    let sidebar_w = 176.0;
    for (i, tab) in SettingsTab::ALL.iter().enumerate() {
        let y = 58.0 + i as f32 * 38.0;
        let r = Rect::new(14.0, y, sidebar_w - 24.0, 32.0);
        if *tab == active_tab {
            fill_rounded_rect(pixmap, r, 8.0, theme.card_bg);
        }
        fonts.draw_text(
            pixmap,
            tab.label(),
            r.x + 14.0,
            r.y + 21.0,
            13.0,
            if *tab == active_tab { theme.text_primary } else { theme.text_secondary },
            *tab == active_tab,
        );
        hits.push((r, UiAction::SelectSettingsTab(*tab)));
    }

    let cx = sidebar_w + 16.0;
    let cw = w - cx - 24.0;
    fonts.draw_text(pixmap, active_tab.label(), cx, 84.0, 22.0, theme.text_primary, true);

    match active_tab {
        SettingsTab::General if IS_LINUX => {
            let mut rows = vec![
                ("Show tray icon", "Needs a bar with a tray, such as Waybar", config.show_tray_icon, UiAction::ToggleTrayIcon),
                ("Tell me when a timer ends", "Shows a desktop notification", config.play_sound_effects, UiAction::ToggleSoundEffects),
                ("Always show the dock", "Off keeps the right-edge rail collapsed to a slim lip", config.always_show_dock, UiAction::ToggleAlwaysShowDock),
            ];
            if desktop.is_supported && desktop.shortcut.is_some() {
                rows.insert(0, ("Start at login", "Open Spoke together with your desktop", desktop.starts_at_login, UiAction::ToggleLaunchOnStartup));
            }
            draw_toggle_card(pixmap, fonts, &mut hits, cx, 102.0, cw, &rows, theme);
        }
        SettingsTab::General => {
            let rows = [
                ("Launch on startup", "Start Spoke when Windows starts", config.launch_on_startup, UiAction::ToggleLaunchOnStartup),
                ("Show tray icon", "Keep Spoke in the system tray for quick access to Settings", config.show_tray_icon, UiAction::ToggleTrayIcon),
                ("Play sound effects", "A soft chime when a timer finishes", config.play_sound_effects, UiAction::ToggleSoundEffects),
                ("Show tips card", "Open Settings on launch as a quick reminder", config.show_tips_card, UiAction::ToggleTipsCard),
                ("Always show the dock", "Off keeps the right-edge rail collapsed to a slim lip", config.always_show_dock, UiAction::ToggleAlwaysShowDock),
                ("Focus the note when it opens", "Start typing immediately when Quick note pops open", config.focus_note_on_open, UiAction::ToggleFocusNoteOnOpen),
            ];
            draw_toggle_card(pixmap, fonts, &mut hits, cx, 102.0, cw, &rows, theme);
        }
        SettingsTab::Controls if IS_LINUX => {
            draw_shortcut(pixmap, fonts, &mut hits, Rect::new(cx, 104.0, cw, 100.0), desktop, theme);
            let tips = [
                "Hold the shortcut, move to a slice, and let go to choose it.",
                "Press 1 to 9 to pick a slice, or Escape to close the wheel.",
                "Space plays or pauses. The arrow keys skip tracks and change the volume.",
            ];
            draw_tips(pixmap, fonts, cx, 246.0, &tips, theme);
        }
        SettingsTab::Controls => {
            fonts.draw_text(pixmap, &format!("Hold chord: {}", config.chord.label()), cx, 118.0, 13.5, theme.text_primary, true);
            let mods = [
                ("Ctrl", config.chord.ctrl, UiAction::ToggleChordCtrl),
                ("Alt", config.chord.alt, UiAction::ToggleChordAlt),
                ("Shift", config.chord.shift, UiAction::ToggleChordShift),
                ("Win", config.chord.win, UiAction::ToggleChordWin),
            ];
            for (i, (label, on, act)) in mods.into_iter().enumerate() {
                let r = Rect::new(cx + i as f32 * 96.0, 134.0, 86.0, 34.0);
                fill_rounded_rect(pixmap, r, 8.0, if on { theme.accent } else { theme.card_bg });
                let text_col = if on { accent_fg(theme) } else { theme.text_primary };
                fonts.draw_text_centered(pixmap, label, r.x + r.w * 0.5, r.y + 22.0, 13.0, text_col, true);
                hits.push((r, act));
            }

            fonts.draw_text(pixmap, "Mouse thumb trigger", cx, 204.0, 13.5, theme.text_primary, true);
            for (i, opt) in [MouseTrigger::ThumbBack, MouseTrigger::ThumbForward, MouseTrigger::None].into_iter().enumerate() {
                let r = Rect::new(cx, 220.0 + i as f32 * 44.0, cw, 36.0);
                let active = config.mouse_trigger == opt;
                fill_rounded_rect(pixmap, r, 8.0, if active { theme.card_bg } else { theme.panel_bg });
                stroke_rounded_rect(pixmap, r, 8.0, 1.0, if active { theme.accent } else { theme.border_subtle });
                fonts.draw_text(pixmap, opt.label(), r.x + 14.0, r.y + 23.0, 13.0, theme.text_primary, active);
                hits.push((r, UiAction::SelectMouseTrigger(opt)));
            }
            fonts.draw_text(pixmap, "While wheel is open: 1-9 picks slices, Space play/pause, Arrows skip/volume.", cx, 376.0, 11.5, theme.text_secondary, false);
        }
        SettingsTab::Contents => {
            let rows = [
                ("Media core in hub", "Show active playback controls and volume ring", config.show_media_core, UiAction::ToggleMediaCore),
                ("Quick tools slice", "Timer, calculator, color picker, clipboard, notes, screenshot, caffeine", config.show_tools_slice, UiAction::ToggleToolsSlice),
                ("System controls slice", "Lock, Power, Display, Sound, Bluetooth, Wi-Fi, System settings", config.show_system_slice, UiAction::ToggleSystemSlice),
            ];
            draw_toggle_card(pixmap, fonts, &mut hits, cx, 102.0, cw, &rows, theme);
        }
        SettingsTab::Appearance => {
            fonts.draw_text(pixmap, "Built-in themes (8)", cx, 112.0, 13.0, theme.text_secondary, false);
            let gap = 12.0;
            let tile_w = (cw - gap) * 0.5;
            let tile_h = 62.0;
            for (i, tid) in ThemeId::ALL.iter().enumerate() {
                let r = Rect::new(
                    cx + (i % 2) as f32 * (tile_w + gap),
                    128.0 + (i / 2) as f32 * (tile_h + gap),
                    tile_w,
                    tile_h,
                );
                let sample = tid.theme();
                let selected = config.theme == *tid;
                fill_rounded_rect(pixmap, r, 10.0, sample.panel_bg);
                stroke_rounded_rect(
                    pixmap,
                    r,
                    10.0,
                    if selected { 2.0 } else { 1.0 },
                    if selected { theme.accent } else { sample.border_subtle },
                );
                fill_circle(pixmap, r.x + 26.0, r.y + tile_h * 0.5, 12.0, sample.wheel_ring_bg);
                fill_circle(pixmap, r.x + 26.0, r.y + tile_h * 0.5, 5.0, sample.accent);
                fonts.draw_text(pixmap, tid.label(), r.x + 48.0, r.y + 36.0, 13.0, sample.text_primary, selected);
                hits.push((r, UiAction::SelectTheme(*tid)));
            }
            let row = Rect::new(cx, 424.0, cw, 36.0);
            draw_transparency_slider(pixmap, fonts, &mut hits, row, config.transparency.min(MAX_TRANSPARENCY), theme);
        }
        SettingsTab::Media => {
            let rows = [
                ("Media controls in the wheel", "Show what is playing in the middle of the wheel", config.show_media_core, UiAction::ToggleMediaCore),
            ];
            draw_toggle_card(pixmap, fonts, &mut hits, cx, 102.0, cw, &rows, theme);
            let tips = [
                if IS_LINUX { "Works with Spotify, browsers and other MPRIS players." } else { "Works with Spotify, browsers and most Windows players." },
                "Scroll, or drag the ring around the middle, to change the volume.",
                "While the wheel is open, Space plays or pauses. Left and Right skip tracks.",
            ];
            draw_tips(pixmap, fonts, cx, 188.0, &tips, theme);
        }
        SettingsTab::About => about::draw_about(pixmap, fonts, &mut hits, Rect::new(cx, 102.0, cw, h - 102.0), update, theme),
    }

    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    #[test]
    fn every_settings_page_has_something_to_click() {
        let config = Config::default();
        let mut fonts = FontEngine::load_system();
        for tab in SettingsTab::ALL {
            let mut pixmap = Pixmap::new(680, 480).expect("pixmap");
            let hits = render_settings(&mut Canvas::new(&mut pixmap, 1.0), &mut fonts, &config, tab, &DesktopSetup::default(), &UpdateStatus::Unchecked, &config.active_theme());
            let controls = hits
                .iter()
                .filter(|(_, action)| !matches!(action, UiAction::Close | UiAction::SelectSettingsTab(_)))
                .count();
            assert!(controls > 0, "{tab:?} has no controls");
        }
    }

    #[cfg(feature = "store")]
    #[test]
    fn the_store_version_has_no_update_check() {
        let config = Config::default();
        let mut fonts = FontEngine::load_system();
        for status in [UpdateStatus::Unchecked, UpdateStatus::Available("9.0.0".into())] {
            let mut pixmap = Pixmap::new(680, 480).expect("pixmap");
            let hits = render_settings(&mut Canvas::new(&mut pixmap, 1.0), &mut fonts, &config, SettingsTab::About, &DesktopSetup::default(), &status, &config.active_theme());
            let offers = |action: UiAction| hits.iter().any(|(_, offered)| *offered == action);
            assert!(!offers(UiAction::CheckForUpdate) && !offers(UiAction::OpenLink(Link::Download)));
            assert!(offers(UiAction::OpenLink(Link::Coffee)));
        }
    }

    #[cfg(not(feature = "store"))]
    #[test]
    fn the_about_page_offers_the_download_once_there_is_an_update() {
        let config = Config::default();
        let mut fonts = FontEngine::load_system();
        let mut offers = |status: UpdateStatus, action: UiAction| {
            let mut pixmap = Pixmap::new(680, 480).expect("pixmap");
            let hits = render_settings(&mut Canvas::new(&mut pixmap, 1.0), &mut fonts, &config, SettingsTab::About, &DesktopSetup::default(), &status, &config.active_theme());
            hits.iter().any(|(_, offered)| *offered == action)
        };
        assert!(offers(UpdateStatus::Unchecked, UiAction::CheckForUpdate));
        assert!(offers(UpdateStatus::Failed, UiAction::CheckForUpdate));
        assert!(!offers(UpdateStatus::Checking, UiAction::CheckForUpdate));
        let found = UpdateStatus::Available("9.0.0".into());
        assert!(offers(found.clone(), UiAction::OpenLink(Link::Download)));
        for link in [Link::GitHub, Link::SourceCode, Link::Website, Link::Coffee] {
            assert!(offers(found.clone(), UiAction::OpenLink(link)));
        }
    }

    #[test]
    fn the_transparency_slider_covers_its_range_and_follows_a_drag_past_its_ends() {
        let config = Config::default();
        let mut pixmap = Pixmap::new(680, 480).expect("pixmap");
        let mut fonts = FontEngine::load_system();
        let hits = render_settings(&mut Canvas::new(&mut pixmap, 1.0), &mut fonts, &config, SettingsTab::Appearance, &DesktopSetup::default(), &UpdateStatus::Unchecked, &config.active_theme());

        let steps: Vec<&Rect> = hits
            .iter()
            .filter(|(_, action)| matches!(action, UiAction::SetTransparency(_)))
            .map(|(area, _)| area)
            .collect();
        let (first, last) = (steps[0], steps[steps.len() - 1]);
        assert_eq!(transparency_at(&hits, first.x - 500.0), Some(0));
        assert_eq!(transparency_at(&hits, last.x + 500.0), Some(MAX_TRANSPARENCY));
        assert!(last.x + last.w < 680.0 && last.y + last.h < 480.0);
        assert_eq!(transparency_at(&Vec::new(), 10.0), None);
    }
}
