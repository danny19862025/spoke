use crate::app::SpokeApp;
use crate::platform::hooks::{
    GlobalHooks, WM_SPOKE_COLOR_CLICK, WM_SPOKE_MEDIA_NEXT, WM_SPOKE_MEDIA_PREV,
    WM_SPOKE_MEDIA_SPACE, WM_SPOKE_MEDIA_VOL, WM_SPOKE_WHEEL_CANCEL, WM_SPOKE_WHEEL_COMMIT,
    WM_SPOKE_WHEEL_DIGIT, WM_SPOKE_WHEEL_LUP, WM_SPOKE_WHEEL_MOVE, WM_SPOKE_WHEEL_OPEN,
};
use crate::ui::tray::{
    TRAY_CMD_DOCK, TRAY_CMD_OPEN_WHEEL, TRAY_CMD_QUIT, TRAY_CMD_SETTINGS,
    WM_SPOKE_TRAY,
};
use spoke_core::platform::{MediaAudioBackend, QuickToolId, SystemBackend};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{PostQuitMessage, WM_LBUTTONUP, WM_RBUTTONUP};

impl SpokeApp {
    pub fn handle_custom_msg(&mut self, msg: u32, wparam: usize, lparam: isize) {
        match msg {
            WM_SPOKE_WHEEL_OPEN => self.open_wheel(),
            WM_SPOKE_WHEEL_COMMIT => self.commit_wheel_selection(),
            WM_SPOKE_WHEEL_CANCEL => self.close_wheel(),
            WM_SPOKE_WHEEL_MOVE => {
                let x = (wparam & 0xFFFF) as u16 as i16 as i32;
                let y = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
                self.handle_wheel_move(x, y);
            }
            WM_SPOKE_WHEEL_DIGIT => self.activate_digit(wparam as u8),
            WM_SPOKE_WHEEL_LUP => {
                self.wheel_state.dragging_volume = false;
            }
            WM_SPOKE_MEDIA_SPACE => {
                self.media_backend.toggle_play_pause();
                self.refresh_media_and_wheel();
            }
            WM_SPOKE_MEDIA_PREV => {
                self.media_backend.prev_track();
                self.refresh_media_and_wheel();
            }
            WM_SPOKE_MEDIA_NEXT => {
                self.media_backend.next_track();
                self.refresh_media_and_wheel();
            }
            WM_SPOKE_MEDIA_VOL => {
                let delta = if wparam > 0 { 0.05 } else { -0.05 };
                self.media_backend.adjust_volume(delta);
                self.refresh_media_and_wheel();
            }
            WM_SPOKE_COLOR_CLICK => {
                if let Some((r, g, b)) = self.sys_backend.sample_pixel_under_cursor() {
                    self.tools.color_picker.pick(r, g, b);
                    let hex = self.tools.color_picker.current.to_hex();
                    self.sys_backend.copy_text(&hex);
                    self.redraw_tool();
                }
            }
            WM_SPOKE_TRAY => {
                let ev = lparam as u32;
                if ev == WM_RBUTTONUP {
                    self.tray.show_context_menu();
                } else if ev == WM_LBUTTONUP {
                    self.open_settings();
                }
            }
            _ => {}
        }
    }

    pub fn handle_tray_command(&mut self, cmd: usize) {
        match cmd {
            TRAY_CMD_OPEN_WHEEL => {
                GlobalHooks::set_wheel_open(true);
                self.open_wheel();
            }
            TRAY_CMD_DOCK => {
                self.dock.toggle();
                self.redraw_dock();
            }
            TRAY_CMD_SETTINGS => self.open_settings(),
            TRAY_CMD_QUIT => unsafe {
                PostQuitMessage(0);
            },
            _ => {}
        }
    }

    pub fn handle_panel_click(&mut self, hwnd: HWND, lx: f32, ly: f32) {
        if hwnd == self.wheel_win.hwnd {
            self.handle_wheel_click(lx, ly);
            return;
        }
        let action = if hwnd == self.settings_win.hwnd {
            self.settings_hits
                .iter()
                .find(|(r, _)| r.contains(lx, ly))
                .map(|(_, a)| a.clone())
        } else if hwnd == self.dock_win.hwnd {
            self.dock_hits
                .iter()
                .find(|(r, _)| r.contains(lx, ly))
                .map(|(_, a)| a.clone())
        } else if hwnd == self.tool_win.hwnd {
            self.tool_hits
                .iter()
                .find(|(r, _)| r.contains(lx, ly))
                .map(|(_, a)| a.clone())
        } else {
            None
        };

        match action {
            Some(act) => self.dispatch_ui_action(hwnd, act),
            None => self.start_panel_drag(hwnd, lx, ly),
        }
    }

    pub fn handle_char_input(&mut self, hwnd: HWND, ch: char) {
        if hwnd == self.tool_win.hwnd {
            match self.active_tool {
                Some(QuickToolId::QuickNote) => {
                    if ch == '\u{8}' {
                        self.tools.note.text.pop();
                    } else if ch == '\r' {
                        self.tools.note.text.push('\n');
                    } else if !ch.is_control() {
                        self.tools.note.text.push(ch);
                    }
                    self.config.quick_note_text = self.tools.note.text.clone();
                    self.save_config();
                    self.redraw_tool();
                }
                Some(QuickToolId::Calculator) => {
                    if ch == '\u{8}' {
                        self.tools.calculator.backspace();
                    } else if ch == '\r' || ch == '=' {
                        self.tools.calculator.commit();
                    } else if "0123456789+-*/.%^()".contains(ch) {
                        self.tools.calculator.push_char(ch);
                    }
                    self.redraw_tool();
                }
                Some(QuickToolId::Clipboard) => {
                    if ch == '\u{8}' {
                        self.tools.clipboard.search_query.pop();
                    } else if !ch.is_control() {
                        self.tools.clipboard.search_query.push(ch);
                    }
                    self.redraw_tool();
                }
                _ => {}
            }
        }
    }

    pub fn handle_window_deactivate(&mut self, hwnd: HWND) {
        if hwnd == self.tool_win.hwnd
            && let Some(tool) = self.active_tool
        {
            let pinned = self.tools.popover(tool).map(|p| p.pinned).unwrap_or(false);
            if !pinned && !self.tools.color_picker.active_sampling {
                self.tool_win.hide();
                self.active_tool = None;
                self.trim_memory_if_idle();
            }
        }
    }

    pub fn handle_clipboard_update(&mut self) {
        if let Some(text) = self.sys_backend.read_clipboard_text() {
            self.tools.clipboard.record(text);
            if self.tool_win.visible && self.active_tool == Some(QuickToolId::Clipboard) {
                self.redraw_tool();
            }
        }
    }

    pub fn handle_second_tick(&mut self) {
        if self.tools.timer.tick_one_second() && self.config.play_sound_effects {
            self.sys_backend.play_chime();
        }
        if self.tool_win.visible && self.active_tool == Some(QuickToolId::Timer) {
            self.redraw_tool();
        }
        self.show_update_result();
    }

    fn show_update_result(&mut self) {
        let Some(status) = self.update_check.as_ref().and_then(|check| check.try_recv().ok()) else {
            return;
        };
        self.update = status;
        self.update_check = None;
        if self.settings_win.visible {
            self.redraw_settings();
        }
    }
}
