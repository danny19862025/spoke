use serde::{Deserialize, Serialize};
use tiny_skia::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorRgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    fn faded(self, percent: u8) -> Self {
        let kept = 100 - u16::from(percent.min(100));
        self.with_alpha((u16::from(self.a) * kept / 100) as u8)
    }

    pub fn to_skia(self) -> Color {
        Color::from_rgba8(self.r, self.g, self.b, self.a)
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    #[default]
    ObsidianGlass,
    LinearCarbon,
    RaycastEmber,
    NordicSlate,
    DeepMoss,
    TerracottaDusk,
    WarmAlabaster,
    ArcticFrost,
}

impl ThemeId {
    pub const ALL: [ThemeId; 8] = [
        ThemeId::ObsidianGlass,
        ThemeId::LinearCarbon,
        ThemeId::RaycastEmber,
        ThemeId::NordicSlate,
        ThemeId::DeepMoss,
        ThemeId::TerracottaDusk,
        ThemeId::WarmAlabaster,
        ThemeId::ArcticFrost,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::ObsidianGlass => "Obsidian Glass",
            ThemeId::LinearCarbon => "Linear Carbon",
            ThemeId::RaycastEmber => "Raycast Ember",
            ThemeId::NordicSlate => "Nordic Slate",
            ThemeId::DeepMoss => "Deep Moss",
            ThemeId::TerracottaDusk => "Terracotta Dusk",
            ThemeId::WarmAlabaster => "Warm Alabaster",
            ThemeId::ArcticFrost => "Arctic Frost",
        }
    }

    pub fn theme(self) -> Theme {
        match self {
            ThemeId::ObsidianGlass => Theme {
                id: self,
                is_light: false,
                wheel_ring_bg: ColorRgba::new(34, 46, 66, 224),
                wheel_hub_bg: ColorRgba::new(28, 36, 50, 242),
                wheel_slice_hover: ColorRgba::new(112, 146, 194, 72),
                wheel_rim: ColorRgba::new(190, 212, 240, 62),
                wheel_divider: ColorRgba::new(205, 220, 240, 74),
                subnode_bg: ColorRgba::new(20, 26, 36, 236),
                subnode_hover_bg: ColorRgba::new(42, 56, 78, 245),
                accent: ColorRgba::rgb(138, 180, 248),
                active_dot: ColorRgba::rgb(74, 222, 128),
                window_canvas: ColorRgba::rgb(24, 26, 31),
                panel_bg: ColorRgba::rgb(31, 34, 40),
                card_bg: ColorRgba::rgb(38, 41, 48),
                border_subtle: ColorRgba::new(255, 255, 255, 24),
                text_primary: ColorRgba::rgb(244, 246, 250),
                text_secondary: ColorRgba::rgb(154, 162, 176),
                text_muted: ColorRgba::rgb(110, 118, 132),
            },
            ThemeId::LinearCarbon => Theme {
                id: self,
                is_light: false,
                wheel_ring_bg: ColorRgba::new(18, 19, 22, 236),
                wheel_hub_bg: ColorRgba::new(12, 13, 15, 246),
                wheel_slice_hover: ColorRgba::new(113, 112, 255, 56),
                wheel_rim: ColorRgba::new(255, 255, 255, 34),
                wheel_divider: ColorRgba::new(255, 255, 255, 42),
                subnode_bg: ColorRgba::new(15, 16, 18, 242),
                subnode_hover_bg: ColorRgba::new(34, 36, 44, 248),
                accent: ColorRgba::rgb(130, 143, 255),
                active_dot: ColorRgba::rgb(74, 222, 128),
                window_canvas: ColorRgba::rgb(10, 11, 13),
                panel_bg: ColorRgba::rgb(16, 17, 20),
                card_bg: ColorRgba::rgb(24, 25, 29),
                border_subtle: ColorRgba::new(255, 255, 255, 20),
                text_primary: ColorRgba::rgb(247, 248, 248),
                text_secondary: ColorRgba::rgb(142, 147, 156),
                text_muted: ColorRgba::rgb(98, 102, 109),
            },
            ThemeId::RaycastEmber => Theme {
                id: self,
                is_light: false,
                wheel_ring_bg: ColorRgba::new(20, 21, 24, 236),
                wheel_hub_bg: ColorRgba::new(13, 14, 16, 246),
                wheel_slice_hover: ColorRgba::new(255, 99, 99, 54),
                wheel_rim: ColorRgba::new(255, 255, 255, 36),
                wheel_divider: ColorRgba::new(255, 255, 255, 40),
                subnode_bg: ColorRgba::new(16, 17, 20, 242),
                subnode_hover_bg: ColorRgba::new(42, 28, 30, 248),
                accent: ColorRgba::rgb(255, 112, 112),
                active_dot: ColorRgba::rgb(74, 222, 128),
                window_canvas: ColorRgba::rgb(12, 13, 15),
                panel_bg: ColorRgba::rgb(18, 19, 22),
                card_bg: ColorRgba::rgb(26, 27, 31),
                border_subtle: ColorRgba::new(255, 255, 255, 22),
                text_primary: ColorRgba::rgb(250, 250, 251),
                text_secondary: ColorRgba::rgb(156, 156, 158),
                text_muted: ColorRgba::rgb(106, 107, 110),
            },
            ThemeId::NordicSlate => Theme {
                id: self,
                is_light: false,
                wheel_ring_bg: ColorRgba::new(42, 49, 64, 232),
                wheel_hub_bg: ColorRgba::new(33, 39, 51, 244),
                wheel_slice_hover: ColorRgba::new(136, 192, 208, 60),
                wheel_rim: ColorRgba::new(216, 222, 233, 46),
                wheel_divider: ColorRgba::new(216, 222, 233, 52),
                subnode_bg: ColorRgba::new(30, 35, 46, 240),
                subnode_hover_bg: ColorRgba::new(54, 64, 82, 248),
                accent: ColorRgba::rgb(136, 192, 208),
                active_dot: ColorRgba::rgb(163, 190, 140),
                window_canvas: ColorRgba::rgb(30, 34, 43),
                panel_bg: ColorRgba::rgb(38, 43, 54),
                card_bg: ColorRgba::rgb(46, 52, 64),
                border_subtle: ColorRgba::new(216, 222, 233, 24),
                text_primary: ColorRgba::rgb(236, 239, 244),
                text_secondary: ColorRgba::rgb(176, 186, 202),
                text_muted: ColorRgba::rgb(122, 134, 154),
            },
            ThemeId::DeepMoss => Theme {
                id: self,
                is_light: false,
                wheel_ring_bg: ColorRgba::new(24, 36, 32, 234),
                wheel_hub_bg: ColorRgba::new(18, 27, 24, 245),
                wheel_slice_hover: ColorRgba::new(110, 212, 162, 54),
                wheel_rim: ColorRgba::new(190, 224, 206, 44),
                wheel_divider: ColorRgba::new(190, 224, 206, 48),
                subnode_bg: ColorRgba::new(16, 24, 21, 240),
                subnode_hover_bg: ColorRgba::new(34, 52, 46, 248),
                accent: ColorRgba::rgb(110, 212, 162),
                active_dot: ColorRgba::rgb(134, 239, 172),
                window_canvas: ColorRgba::rgb(15, 22, 19),
                panel_bg: ColorRgba::rgb(21, 30, 26),
                card_bg: ColorRgba::rgb(28, 40, 35),
                border_subtle: ColorRgba::new(210, 240, 224, 22),
                text_primary: ColorRgba::rgb(238, 245, 241),
                text_secondary: ColorRgba::rgb(154, 176, 166),
                text_muted: ColorRgba::rgb(106, 126, 118),
            },
            ThemeId::TerracottaDusk => Theme {
                id: self,
                is_light: false,
                wheel_ring_bg: ColorRgba::new(38, 30, 28, 234),
                wheel_hub_bg: ColorRgba::new(28, 22, 20, 245),
                wheel_slice_hover: ColorRgba::new(224, 138, 102, 58),
                wheel_rim: ColorRgba::new(240, 216, 204, 46),
                wheel_divider: ColorRgba::new(240, 216, 204, 50),
                subnode_bg: ColorRgba::new(25, 20, 18, 240),
                subnode_hover_bg: ColorRgba::new(54, 40, 36, 248),
                accent: ColorRgba::rgb(232, 146, 110),
                active_dot: ColorRgba::rgb(134, 218, 148),
                window_canvas: ColorRgba::rgb(22, 18, 17),
                panel_bg: ColorRgba::rgb(31, 25, 23),
                card_bg: ColorRgba::rgb(41, 33, 30),
                border_subtle: ColorRgba::new(245, 225, 215, 24),
                text_primary: ColorRgba::rgb(248, 242, 238),
                text_secondary: ColorRgba::rgb(184, 164, 156),
                text_muted: ColorRgba::rgb(130, 114, 108),
            },
            ThemeId::WarmAlabaster => Theme {
                id: self,
                is_light: true,
                wheel_ring_bg: ColorRgba::new(244, 242, 236, 238),
                wheel_hub_bg: ColorRgba::new(232, 229, 221, 246),
                wheel_slice_hover: ColorRgba::new(37, 99, 235, 38),
                wheel_rim: ColorRgba::new(28, 32, 40, 42),
                wheel_divider: ColorRgba::new(28, 32, 40, 38),
                subnode_bg: ColorRgba::new(248, 247, 243, 244),
                subnode_hover_bg: ColorRgba::new(226, 232, 244, 248),
                accent: ColorRgba::rgb(37, 99, 235),
                active_dot: ColorRgba::rgb(22, 163, 74),
                window_canvas: ColorRgba::rgb(245, 244, 240),
                panel_bg: ColorRgba::rgb(236, 234, 228),
                card_bg: ColorRgba::rgb(252, 251, 248),
                border_subtle: ColorRgba::new(24, 26, 32, 26),
                text_primary: ColorRgba::rgb(24, 26, 32),
                text_secondary: ColorRgba::rgb(90, 96, 108),
                text_muted: ColorRgba::rgb(134, 140, 152),
            },
            ThemeId::ArcticFrost => Theme {
                id: self,
                is_light: true,
                wheel_ring_bg: ColorRgba::new(236, 242, 249, 238),
                wheel_hub_bg: ColorRgba::new(222, 231, 242, 246),
                wheel_slice_hover: ColorRgba::new(14, 116, 144, 42),
                wheel_rim: ColorRgba::new(15, 23, 42, 40),
                wheel_divider: ColorRgba::new(15, 23, 42, 36),
                subnode_bg: ColorRgba::new(244, 248, 252, 244),
                subnode_hover_bg: ColorRgba::new(216, 232, 244, 248),
                accent: ColorRgba::rgb(14, 116, 144),
                active_dot: ColorRgba::rgb(22, 163, 74),
                window_canvas: ColorRgba::rgb(238, 243, 248),
                panel_bg: ColorRgba::rgb(228, 235, 243),
                card_bg: ColorRgba::rgb(249, 251, 254),
                border_subtle: ColorRgba::new(15, 23, 42, 26),
                text_primary: ColorRgba::rgb(15, 23, 42),
                text_secondary: ColorRgba::rgb(71, 85, 105),
                text_muted: ColorRgba::rgb(116, 130, 148),
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub id: ThemeId,
    pub is_light: bool,
    pub wheel_ring_bg: ColorRgba,
    pub wheel_hub_bg: ColorRgba,
    pub wheel_slice_hover: ColorRgba,
    pub wheel_rim: ColorRgba,
    pub wheel_divider: ColorRgba,
    pub subnode_bg: ColorRgba,
    pub subnode_hover_bg: ColorRgba,
    pub accent: ColorRgba,
    pub active_dot: ColorRgba,
    pub window_canvas: ColorRgba,
    pub panel_bg: ColorRgba,
    pub card_bg: ColorRgba,
    pub border_subtle: ColorRgba,
    pub text_primary: ColorRgba,
    pub text_secondary: ColorRgba,
    pub text_muted: ColorRgba,
}

impl Theme {
    /// Fades the backgrounds only, so text, icons and highlights stay solid.
    pub fn with_transparency(mut self, percent: u8) -> Self {
        for background in [
            &mut self.wheel_ring_bg,
            &mut self.wheel_hub_bg,
            &mut self.subnode_bg,
            &mut self.subnode_hover_bg,
            &mut self.window_canvas,
            &mut self.panel_bg,
            &mut self.card_bg,
        ] {
            *background = background.faded(percent);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(c: ColorRgba) -> f64 {
        let to_lin = |v: u8| {
            let s = v as f64 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * to_lin(c.r) + 0.7152 * to_lin(c.g) + 0.0722 * to_lin(c.b)
    }

    fn contrast_ratio(a: ColorRgba, b: ColorRgba) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn transparency_fades_backgrounds_but_not_text() {
        let solid = ThemeId::LinearCarbon.theme();
        let faded = solid.with_transparency(40);
        assert_eq!(faded.window_canvas.a, 153);
        assert!(faded.wheel_ring_bg.a < solid.wheel_ring_bg.a);
        assert_eq!(faded.text_primary, solid.text_primary);
        assert_eq!(faded.accent, solid.accent);
        assert_eq!(solid.with_transparency(0).window_canvas, solid.window_canvas);
    }

    #[test]
    fn all_eight_themes_meet_wcag_aa_text_contrast() {
        assert_eq!(ThemeId::ALL.len(), 8);
        for id in ThemeId::ALL {
            let t = id.theme();
            let primary_vs_card = contrast_ratio(t.text_primary, t.card_bg);
            let accent_vs_card = contrast_ratio(t.accent, t.card_bg);
            assert!(
                primary_vs_card >= 7.0,
                "{:?} primary text contrast too low: {:.2}",
                id,
                primary_vs_card
            );
            assert!(
                accent_vs_card >= 4.5,
                "{:?} accent contrast too low: {:.2}",
                id,
                accent_vs_card
            );
        }
    }
}
