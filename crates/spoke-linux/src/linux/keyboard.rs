use super::app::App;
use kbvm::lookup::LookupTable;
use kbvm::xkb::diagnostic::Diagnostic;
use kbvm::xkb::Context;
use kbvm::{GroupIndex, Keycode, Keysym, ModifierMask};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::RegistrationToken;
use smithay_client_toolkit::reexports::client::protocol::wl_keyboard::{Event, KeyState, KeymapFormat, WlKeyboard};
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle, WEnum};
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;
use std::time::Duration;

pub struct KeyboardTag;

/// Physical keys, so the wheel's shortcuts work the same on every keyboard layout.
pub mod key {
    pub const ESCAPE: u32 = 1;
    pub const DIGIT_1: u32 = 2;
    pub const DIGIT_9: u32 = 10;
    pub const SPACE: u32 = 57;
    pub const UP: u32 = 103;
    pub const LEFT: u32 = 105;
    pub const RIGHT: u32 = 106;
    pub const DOWN: u32 = 108;
}

/// Holding these changes the volume. Repeating the others would skip track after track.
const REPEATING_IN_WHEEL: [u32; 2] = [key::UP, key::DOWN];

#[derive(Default)]
pub struct Keyboard {
    layout: Option<LookupTable>,
    modifiers: ModifierMask,
    /// Only the modifier keys that are down now, without locks such as Caps Lock.
    depressed: u32,
    group: GroupIndex,
    pub focus: Option<WlSurface>,
    repeat_delay: Duration,
    /// Zero when the compositor has turned key repeat off.
    repeat_interval: Duration,
    held: Option<(u32, RegistrationToken)>,
}

impl Keyboard {
    fn load_layout(&mut self, fd: OwnedFd, size: u32) {
        let mut text = vec![0; size as usize];
        if let Err(err) = File::from(fd).read_exact_at(&mut text, 0) {
            eprintln!("spoke: could not read the keyboard layout: {err}");
            return;
        }
        // The compositor sends a C string.
        text.truncate(text.iter().position(|byte| *byte == 0).unwrap_or(text.len()));
        match Context::builder().build().keymap_from_bytes(&mut Vec::<Diagnostic>::new(), None, &text) {
            Ok(keymap) => self.layout = Some(keymap.to_builder().build_lookup_table()),
            Err(err) => eprintln!("spoke: could not use the keyboard layout: {err}"),
        }
    }

    pub fn held_modifiers(&self) -> u32 {
        self.depressed
    }

    /// What a key means on its own, whatever is held with it.
    pub fn plain_symbol(&self, code: u32) -> Option<Keysym> {
        let lookup = self.layout.as_ref()?.lookup(self.group, ModifierMask::default(), Keycode::from_evdev(code));
        lookup.into_iter().next().map(|symbol| symbol.keysym())
    }

    fn typed_char(&self, code: u32) -> Option<char> {
        let lookup = self.layout.as_ref()?.lookup(self.group, self.modifiers, Keycode::from_evdev(code));
        lookup.into_iter().find_map(|symbol| symbol.char())
    }
}

impl App {
    fn key_pressed(&mut self, code: u32) {
        if self.wheel.is_some() {
            self.wheel_key(code);
        } else {
            let typed = self.keyboard.typed_char(code);
            self.panel_key(code, typed);
        }
    }

    fn stop_repeating(&mut self) {
        if let Some((_, timer)) = self.keyboard.held.take() {
            self.loop_handle.remove(timer);
        }
    }

    fn start_repeating(&mut self, code: u32) {
        self.stop_repeating();
        let can_repeat = self.keyboard.layout.as_ref().is_some_and(|layout| layout.repeats(Keycode::from_evdev(code)));
        if self.keyboard.repeat_interval.is_zero() || !can_repeat || !REPEATING_IN_WHEEL.contains(&code) && self.wheel.is_some() {
            return;
        }
        let timer = Timer::from_duration(self.keyboard.repeat_delay);
        let started = self.loop_handle.insert_source(timer, move |_, _, app| {
            app.key_pressed(code);
            TimeoutAction::ToDuration(app.keyboard.repeat_interval)
        });
        match started {
            Ok(timer) => self.keyboard.held = Some((code, timer)),
            Err(err) => eprintln!("spoke: could not repeat a key: {err}"),
        }
    }
}

impl Dispatch2<WlKeyboard, App> for KeyboardTag {
    fn event(&self, app: &mut App, _: &WlKeyboard, event: Event, _: &Connection, _: &QueueHandle<App>) {
        match event {
            Event::Keymap { format: WEnum::Value(KeymapFormat::XkbV1), fd, size } => app.keyboard.load_layout(fd, size),
            Event::Enter { surface, .. } => app.keyboard.focus = Some(surface),
            Event::Leave { .. } => {
                app.keyboard.focus = None;
                app.stop_repeating();
                if app.desktop.is_recording {
                    app.stop_recording();
                    app.redraw_panels();
                }
            }
            Event::RepeatInfo { rate, delay } => {
                app.keyboard.repeat_delay = Duration::from_millis(delay.max(0) as u64);
                app.keyboard.repeat_interval = if rate > 0 { Duration::from_secs(1) / rate as u32 } else { Duration::ZERO };
            }
            Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                app.keyboard.modifiers = ModifierMask(mods_depressed | mods_latched | mods_locked);
                app.keyboard.depressed = mods_depressed;
                app.keyboard.group = GroupIndex(group);
                app.wheel_modifiers_changed(mods_depressed != 0);
            }
            Event::Key { key, state: WEnum::Value(KeyState::Pressed), .. } => {
                app.key_pressed(key);
                app.start_repeating(key);
            }
            Event::Key { key, state: WEnum::Value(KeyState::Released), .. }
                if app.keyboard.held.as_ref().is_some_and(|(held, _)| *held == key) =>
            {
                app.stop_repeating();
            }
            _ => {}
        }
    }
}
