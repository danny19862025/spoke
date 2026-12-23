use super::app::App;
use kbvm::lookup::LookupTable;
use kbvm::xkb::diagnostic::Diagnostic;
use kbvm::xkb::Context;
use kbvm::{GroupIndex, Keycode, ModifierMask};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::client::protocol::wl_keyboard::{Event, KeyState, KeymapFormat, WlKeyboard};
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle, WEnum};
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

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

#[derive(Default)]
pub struct Keyboard {
    layout: Option<LookupTable>,
    modifiers: ModifierMask,
    group: GroupIndex,
    pub focus: Option<WlSurface>,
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

    fn typed_char(&self, code: u32) -> Option<char> {
        let lookup = self.layout.as_ref()?.lookup(self.group, self.modifiers, Keycode::from_evdev(code));
        lookup.into_iter().find_map(|symbol| symbol.char())
    }
}

impl Dispatch2<WlKeyboard, App> for KeyboardTag {
    fn event(&self, app: &mut App, _: &WlKeyboard, event: Event, _: &Connection, _: &QueueHandle<App>) {
        match event {
            Event::Keymap { format: WEnum::Value(KeymapFormat::XkbV1), fd, size } => app.keyboard.load_layout(fd, size),
            Event::Enter { surface, .. } => app.keyboard.focus = Some(surface),
            Event::Leave { .. } => app.keyboard.focus = None,
            Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                app.keyboard.modifiers = ModifierMask(mods_depressed | mods_latched | mods_locked);
                app.keyboard.group = GroupIndex(group);
                app.wheel_modifiers_changed(mods_depressed != 0);
            }
            Event::Key { key, state: WEnum::Value(KeyState::Pressed), .. } => {
                if app.wheel.is_some() {
                    app.wheel_key(key);
                } else {
                    let typed = app.keyboard.typed_char(key);
                    app.panel_key(key, typed);
                }
            }
            _ => {}
        }
    }
}
