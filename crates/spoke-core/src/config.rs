use crate::theme::{Theme, ThemeId};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// What the keyboard calls the ctrl, alt, shift and win keys.
pub const MODIFIER_NAMES: [&str; 4] = if cfg!(target_os = "macos") {
    ["Control", "Option", "Shift", "Command"]
} else {
    ["Ctrl", "Alt", "Shift", "Win"]
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModifierChord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Default for ModifierChord {
    fn default() -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: false,
            win: false,
        }
    }
}

impl ModifierChord {
    pub fn is_valid(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }

    pub fn matches(&self, ctrl: bool, alt: bool, shift: bool, win: bool) -> bool {
        self.is_valid()
            && ctrl == self.ctrl
            && alt == self.alt
            && shift == self.shift
            && win == self.win
    }

    pub fn is_held(&self, ctrl: bool, alt: bool, shift: bool, win: bool) -> bool {
        if !self.is_valid() {
            return false;
        }
        (!self.ctrl || ctrl) && (!self.alt || alt) && (!self.shift || shift) && (!self.win || win)
    }

    pub fn label(&self) -> String {
        let held = [self.ctrl, self.alt, self.shift, self.win];
        let parts: Vec<&str> = MODIFIER_NAMES.into_iter().zip(held).filter(|(_, held)| *held).map(|(name, _)| name).collect();
        if parts.is_empty() {
            "None".to_string()
        } else {
            parts.join("+")
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MouseTrigger {
    None,
    #[default]
    ThumbBack,
    ThumbForward,
}

impl MouseTrigger {
    pub fn label(self) -> &'static str {
        match self {
            MouseTrigger::None => "Disabled",
            MouseTrigger::ThumbBack => "Mouse Thumb 1 (Back)",
            MouseTrigger::ThumbForward => "Mouse Thumb 2 (Forward)",
        }
    }
}

/// The most see-through the backgrounds can get, in percent, before text becomes hard to read.
pub const MAX_TRANSPARENCY: u8 = 50;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub launch_on_startup: bool,
    pub show_tray_icon: bool,
    pub play_sound_effects: bool,
    pub show_tips_card: bool,
    pub always_show_dock: bool,
    pub focus_note_on_open: bool,
    pub chord: ModifierChord,
    pub mouse_trigger: MouseTrigger,
    pub theme: ThemeId,
    pub transparency: u8,
    pub show_media_core: bool,
    pub show_tools_slice: bool,
    pub show_system_slice: bool,
    pub max_app_slices: usize,
    pub quick_note_text: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            launch_on_startup: false,
            show_tray_icon: true,
            play_sound_effects: true,
            show_tips_card: true,
            always_show_dock: false,
            focus_note_on_open: true,
            chord: ModifierChord::default(),
            mouse_trigger: MouseTrigger::ThumbBack,
            theme: ThemeId::ObsidianGlass,
            transparency: 0,
            show_media_core: true,
            show_tools_slice: true,
            show_system_slice: true,
            max_app_slices: 6,
            quick_note_text: String::new(),
        }
    }
}

impl Config {
    /// The chosen theme with the chosen background transparency.
    pub fn active_theme(&self) -> Theme {
        self.theme.theme().with_transparency(self.transparency.min(MAX_TRANSPARENCY))
    }

    pub fn default_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("spoke")
            .join("config.json")
    }

    pub fn load_or_default(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(|err| {
                // The next save replaces the file, and with it the user's note.
                let backup = path.with_extension("unreadable.json");
                match fs::copy(path, &backup) {
                    Ok(_) => eprintln!("spoke: could not read the settings ({err}). A copy is in {}", backup.display()),
                    Err(copy_err) => eprintln!("spoke: could not read the settings ({err}) or copy them: {copy_err}"),
                }
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_matching_works_for_any_modifier_combination() {
        let default_chord = ModifierChord::default();
        #[cfg(not(target_os = "macos"))]
        assert_eq!(default_chord.label(), "Ctrl+Alt");
        assert!(default_chord.matches(true, true, false, false));
        assert!(!default_chord.matches(true, false, false, false));
        assert!(!default_chord.matches(true, true, true, false));

        let custom = ModifierChord {
            ctrl: false,
            alt: true,
            shift: true,
            win: true,
        };
        #[cfg(not(target_os = "macos"))]
        assert_eq!(custom.label(), "Alt+Shift+Win");
        assert!(custom.matches(false, true, true, true));
        assert!(custom.is_held(true, true, true, true));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn shortcuts_use_the_names_on_a_mac_keyboard() {
        assert_eq!(ModifierChord::default().label(), "Control+Option");
    }

    #[test]
    fn config_round_trips_through_json() {
        let cfg = Config {
            theme: ThemeId::LinearCarbon,
            always_show_dock: true,
            quick_note_text: "Ship v1".to_string(),
            ..Config::default()
        };
        let json = serde_json::to_string(&cfg).expect("serialize");
        let parsed: Config = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.theme, ThemeId::LinearCarbon);
        assert!(parsed.always_show_dock);
        assert_eq!(parsed.quick_note_text, "Ship v1");
    }

    #[test]
    fn settings_saved_by_an_older_version_are_kept() {
        let parsed: Config = serde_json::from_str(r#"{ "theme": "deep-moss", "shelf_days": 7, "quick_note_text": "Ship v1" }"#)
            .expect("deserialize");
        assert_eq!(parsed.theme, ThemeId::DeepMoss);
        assert_eq!(parsed.quick_note_text, "Ship v1");
        assert_eq!(parsed.max_app_slices, Config::default().max_app_slices);
    }

    #[test]
    fn settings_that_cannot_be_read_are_kept_in_a_backup() {
        let dir = std::env::temp_dir().join(format!("spoke-config-test-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("folder");
        let path = dir.join("config.json");
        let damaged = r#"{ "theme": "from-a-newer-version", "quick_note_text": "Ship v1" }"#;
        fs::write(&path, damaged).expect("write");

        Config::load_or_default(&path).save(&path).expect("save");
        let backup = fs::read_to_string(dir.join("config.unreadable.json"));
        fs::remove_dir_all(&dir).expect("clean up");
        assert_eq!(backup.expect("backup"), damaged);
    }
}
