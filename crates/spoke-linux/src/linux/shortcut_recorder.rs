use super::app::App;
use super::hyprland::{self, Hyprland, Shortcut};
use super::keyboard::key;
use super::surface::SilentTag;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1;
use smithay_client_toolkit::reexports::protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1;
use spoke_core::render::panels_paint::DesktopSetup;

/// Asks the compositor to pass its own shortcuts on to us, so that a used one can be recognized.
pub struct ShortcutInhibitor {
    manager: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    active: Option<ZwpKeyboardShortcutsInhibitorV1>,
}

impl ShortcutInhibitor {
    pub fn bind(globals: &GlobalList, qh: &QueueHandle<App>) -> Self {
        Self { manager: globals.bind(qh, 1..=1, SilentTag).ok(), active: None }
    }

    fn start(&mut self, surface: &WlSurface, seat: &WlSeat, qh: &QueueHandle<App>) {
        self.stop();
        self.active = self.manager.as_ref().map(|manager| manager.inhibit_shortcuts(surface, seat, qh, SilentTag));
    }

    fn stop(&mut self) {
        if let Some(active) = self.active.take() {
            active.destroy();
        }
    }
}

impl App {
    /// Reads the shortcut again, because it can also be changed from a terminal.
    pub fn refresh_desktop_setup(&mut self) {
        self.hyprland = Hyprland::find();
        let current = self.hyprland.as_ref().and_then(Hyprland::current);
        self.desktop = DesktopSetup {
            is_supported: self.hyprland.is_some(),
            starts_at_login: current.as_ref().is_some_and(|setup| setup.starts_at_login),
            shortcut: current.map(|setup| setup.shortcut.to_string()),
            is_recording: false,
            message: std::mem::take(&mut self.desktop.message),
        };
    }

    pub fn toggle_recording(&mut self, surface: &WlSurface) {
        self.desktop.message.clear();
        if self.desktop.is_recording {
            self.stop_recording();
        } else if let Some(seat) = &self.seat {
            self.inhibitor.start(surface, seat, &self.qh);
            self.desktop.is_recording = true;
        }
    }

    pub fn stop_recording(&mut self) {
        self.inhibitor.stop();
        self.desktop.is_recording = false;
    }

    pub fn record_shortcut(&mut self, code: u32) {
        let modifiers = self.keyboard.held_modifiers();
        let symbol = self.keyboard.plain_symbol(code);
        if symbol.is_some_and(|symbol| symbol.is_modifier()) {
            return;
        }
        self.stop_recording();
        if code != key::ESCAPE || modifiers != 0 {
            let pressed = Shortcut::from_press(modifiers, symbol.unwrap_or_default(), code);
            let changed = pressed.and_then(|shortcut| match &self.hyprland {
                Some(config) => config.change_shortcut(shortcut, &hyprland::program()),
                None => Ok(()),
            });
            self.finish_setup_change(changed);
        }
        self.redraw_panels();
    }

    pub fn toggle_start_at_login(&mut self) {
        let wanted = !self.desktop.starts_at_login;
        if let Some(config) = &self.hyprland {
            let changed = config.set_start_at_login(wanted, &hyprland::program());
            self.finish_setup_change(changed);
        }
    }

    fn finish_setup_change(&mut self, changed: Result<(), String>) {
        self.desktop.message = changed.err().unwrap_or_default();
        self.refresh_desktop_setup();
    }
}
