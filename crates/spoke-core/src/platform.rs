use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Opaque OS window handle (HWND on Windows, X11 Window / Wayland id on Linux, CGWindowID on macOS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WindowId(pub u64);

#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    pub app_name: String,
    pub executable: Option<PathBuf>,
    pub is_minimized: bool,
    pub is_foreground: bool,
}

#[derive(Debug, Clone)]
pub struct AppGroup {
    pub app_name: String,
    pub executable: Option<PathBuf>,
    pub windows: Vec<WindowInfo>,
    /// Optional 32x32 premultiplied RGBA icon extracted by the OS backend.
    pub icon_rgba: Option<IconBitmap>,
}

#[derive(Debug, Clone)]
pub struct IconBitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct MediaState {
    pub has_session: bool,
    pub title: String,
    pub artist: String,
    pub app_id: String,
    pub is_playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f32,
    pub is_muted: bool,
    pub album_art: Option<IconBitmap>,
}

impl MediaState {
    pub fn progress(&self) -> f32 {
        if self.duration_secs <= 0.01 {
            0.0
        } else {
            (self.position_secs / self.duration_secs).clamp(0.0, 1.0) as f32
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemAction {
    SystemSettings,
    Lock,
    PowerSleep,
    Display,
    Sound,
    Bluetooth,
    Wifi,
}

impl SystemAction {
    pub const ALL: [SystemAction; 7] = [
        SystemAction::SystemSettings,
        SystemAction::Lock,
        SystemAction::PowerSleep,
        SystemAction::Display,
        SystemAction::Sound,
        SystemAction::Bluetooth,
        SystemAction::Wifi,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SystemAction::SystemSettings => "System settings",
            SystemAction::Lock => "Lock",
            SystemAction::PowerSleep => "Power",
            SystemAction::Display => "Display",
            SystemAction::Sound => "Sound",
            SystemAction::Bluetooth => "Bluetooth",
            SystemAction::Wifi => "Wi-Fi",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickToolId {
    SpokeSettings,
    Caffeine,
    Timer,
    Calculator,
    ColorPicker,
    Clipboard,
    QuickNote,
    Screenshot,
}

impl QuickToolId {
    pub const ALL: [QuickToolId; 8] = [
        QuickToolId::SpokeSettings,
        QuickToolId::Caffeine,
        QuickToolId::Timer,
        QuickToolId::Calculator,
        QuickToolId::ColorPicker,
        QuickToolId::Clipboard,
        QuickToolId::QuickNote,
        QuickToolId::Screenshot,
    ];

    pub fn label(self) -> &'static str {
        match self {
            QuickToolId::SpokeSettings => "Spoke settings",
            QuickToolId::Caffeine => "Caffeine",
            QuickToolId::Timer => "Timer",
            QuickToolId::Calculator => "Calculator",
            QuickToolId::ColorPicker => "Color picker",
            QuickToolId::Clipboard => "Clipboard",
            QuickToolId::QuickNote => "Quick note",
            QuickToolId::Screenshot => "Screenshot",
        }
    }
}

/// Cross-platform window enumeration and activation backend.
pub trait WindowManager {
    fn list_open_app_groups(&mut self, max_groups: usize) -> Vec<AppGroup>;
    fn activate_window(&self, id: WindowId) -> bool;
    fn launch_new_window(&self, executable: &std::path::Path) -> bool;
}

/// Cross-platform media transport & master audio backend.
pub trait MediaAudioBackend {
    fn snapshot(&mut self) -> MediaState;
    fn toggle_play_pause(&self);
    fn next_track(&self);
    fn prev_track(&self);
    fn seek_fraction(&self, fraction: f32);
    fn set_volume(&self, volume: f32);
    fn adjust_volume(&self, delta: f32);
    fn toggle_mute(&self);
}

/// Cross-platform OS utility actions (system shortcuts, sleep inhibit, clipboard, startup).
pub trait SystemBackend {
    fn run_system_action(&self, action: SystemAction);
    fn set_caffeine(&self, enabled: bool);
    fn set_launch_on_startup(&self, enabled: bool);
    fn play_chime(&self);
    fn copy_text(&self, text: &str);
    fn read_clipboard_text(&self) -> Option<String>;
    fn sample_pixel_under_cursor(&self) -> Option<(u8, u8, u8)>;
}
