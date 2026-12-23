use crate::app::SpokeApp;
use crate::platform::hooks::GlobalHooks;
use crate::platform::system::WinSystemBackend;
use spoke_core::config::ModifierChord;
use spoke_core::dock::DockCardKind;
use spoke_core::platform::{QuickToolId, SystemBackend, WindowManager};
use spoke_core::render::panels_paint::UiAction;
use windows::Win32::Foundation::HWND;

impl SpokeApp {
    pub(crate) fn dispatch_ui_action(&mut self, hwnd: HWND, action: UiAction) {
        match action {
            UiAction::Close => {
                if hwnd == self.settings_win.hwnd {
                    self.settings_win.hide();
                } else if hwnd == self.shelf_win.hwnd {
                    self.shelf_win.hide();
                    self.shelf.release_thumbnails();
                } else if hwnd == self.tool_win.hwnd {
                    self.tool_win.hide();
                    self.active_tool = None;
                }
                self.trim_memory_if_idle();
            }
            UiAction::TogglePin => {
                if let Some(tool) = self.active_tool {
                    if let Some(frame) = self.tools.popover_mut(tool) {
                        frame.pinned = !frame.pinned;
                    }
                    self.redraw_tool();
                }
            }
            UiAction::SelectSettingsTab(tab) => {
                self.settings_tab = tab;
                self.redraw_settings();
            }
            UiAction::ToggleLaunchOnStartup => {
                self.config.launch_on_startup = !self.config.launch_on_startup;
                self.sys_backend
                    .set_launch_on_startup(self.config.launch_on_startup);
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleTrayIcon => {
                self.config.show_tray_icon = !self.config.show_tray_icon;
                if self.config.show_tray_icon {
                    self.tray.show();
                } else {
                    self.tray.hide();
                }
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleSoundEffects => {
                self.config.play_sound_effects = !self.config.play_sound_effects;
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleTipsCard => {
                self.config.show_tips_card = !self.config.show_tips_card;
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleAlwaysShowDock => {
                self.config.always_show_dock = !self.config.always_show_dock;
                self.dock.always_show = self.config.always_show_dock;
                self.save_config();
                self.redraw_settings();
                self.redraw_dock();
            }
            UiAction::ToggleFocusNoteOnOpen => {
                self.config.focus_note_on_open = !self.config.focus_note_on_open;
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleChordCtrl => self.toggle_chord_modifier(|c| &mut c.ctrl),
            UiAction::ToggleChordAlt => self.toggle_chord_modifier(|c| &mut c.alt),
            UiAction::ToggleChordShift => self.toggle_chord_modifier(|c| &mut c.shift),
            UiAction::ToggleChordWin => self.toggle_chord_modifier(|c| &mut c.win),
            UiAction::SelectMouseTrigger(mt) => {
                self.config.mouse_trigger = mt;
                GlobalHooks::update_triggers(self.config.chord, self.config.mouse_trigger);
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleMediaCore => {
                self.config.show_media_core = !self.config.show_media_core;
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleToolsSlice => {
                self.config.show_tools_slice = !self.config.show_tools_slice;
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleSystemSlice => {
                self.config.show_system_slice = !self.config.show_system_slice;
                self.save_config();
                self.redraw_settings();
            }
            UiAction::ToggleShelfSlice => {
                self.config.show_shelf_slice = !self.config.show_shelf_slice;
                self.save_config();
                self.redraw_settings();
            }
            UiAction::SelectTheme(tid) => {
                self.config.theme = tid;
                self.save_config();
                self.redraw_all_visible();
            }
            UiAction::TimerPreset(mins) => {
                self.tools.timer.set_minutes(mins);
                self.redraw_tool();
            }
            UiAction::TimerToggle => {
                self.tools.timer.toggle_run();
                self.redraw_tool();
            }
            UiAction::TimerReset => {
                self.tools.timer.reset();
                self.redraw_tool();
            }
            UiAction::CalcKey(ch) => {
                self.tools.calculator.push_char(ch);
                self.redraw_tool();
            }
            UiAction::CalcBackspace => {
                self.tools.calculator.backspace();
                self.redraw_tool();
            }
            UiAction::CalcClear => {
                self.tools.calculator.clear();
                self.redraw_tool();
            }
            UiAction::CalcEquals => {
                self.tools.calculator.commit();
                self.redraw_tool();
            }
            UiAction::ColorPickStart => {
                self.tools.color_picker.active_sampling = true;
                GlobalHooks::set_color_picking(true);
                self.redraw_tool();
            }
            UiAction::ColorCopyHex => {
                let hex = self.tools.color_picker.current.to_hex();
                self.sys_backend.copy_text(&hex);
            }
            UiAction::ColorCopyRgb => {
                let c = self.tools.color_picker.current;
                self.sys_backend
                    .copy_text(&format!("rgb({}, {}, {})", c.r, c.g, c.b));
            }
            UiAction::ClipboardSelect(idx) => {
                if let Some(entry) = self.tools.clipboard.entries.get(idx) {
                    let text = entry.text.clone();
                    self.sys_backend.copy_text(&text);
                }
            }
            UiAction::ClipboardPin(idx) => {
                self.tools.clipboard.toggle_pin(idx);
                self.redraw_tool();
            }
            UiAction::NotePinToDock => {
                self.dock.pin_note(&self.tools.note.text);
                self.dock.expanded = true;
                self.redraw_dock();
            }
            UiAction::ScreenshotCaptureRegion => {
                self.tool_win.hide();
                if let Some(path) = WinSystemBackend::capture_screen_png() {
                    let label = path
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Screenshot".to_string());
                    self.shelf.add_dropped_file(path.clone());
                    self.dock.add_screenshot(path, label);
                    self.dock.expanded = true;
                    self.redraw_dock();
                }
                self.active_tool = None;
                self.trim_memory_if_idle();
            }
            UiAction::ShelfOpenFile(idx) => {
                if let Some(path) = self.shelf.filtered().get(idx).map(|i| i.path.clone()) {
                    WinSystemBackend::open_path(&path);
                }
            }
            UiAction::ShelfPinFile(idx) => {
                if let Some(path) = self.shelf.filtered().get(idx).map(|i| i.path.clone()) {
                    self.shelf.toggle_pin(&path);
                    self.config.pinned_shelf_paths = self.shelf.pinned_list();
                    self.save_config();
                    self.redraw_shelf();
                }
            }
            UiAction::ShelfRefresh => {
                self.shelf.refresh();
                self.redraw_shelf();
            }
            UiAction::DockToggleExpand => {
                self.dock.expanded = !self.dock.expanded;
                self.redraw_dock();
            }
            UiAction::DockParkForeground => {
                if let Some(fg) = self.win_mgr.foreground_window_info() {
                    self.dock.park_window(fg.id, fg.app_name, fg.title);
                    self.redraw_dock();
                }
            }
            UiAction::DockActivateCard(card_id) => {
                let maybe_card = self.dock.cards.iter().find(|c| c.id == card_id).cloned();
                if let Some(card) = maybe_card {
                    match card.kind {
                        DockCardKind::ParkedWindow { id, .. } => {
                            self.win_mgr.activate_window(id);
                        }
                        DockCardKind::Note { .. } => self.open_tool(QuickToolId::QuickNote),
                        DockCardKind::Screenshot { path, .. } => {
                            WinSystemBackend::open_path(&path);
                        }
                    }
                }
            }
            UiAction::DockRemoveCard(card_id) => {
                self.dock.remove(card_id);
                self.redraw_dock();
            }
        }
    }

    fn toggle_chord_modifier(&mut self, field: fn(&mut ModifierChord) -> &mut bool) {
        let f = field(&mut self.config.chord);
        *f = !*f;
        if !self.config.chord.is_valid() {
            *field(&mut self.config.chord) = true;
        }
        GlobalHooks::update_triggers(self.config.chord, self.config.mouse_trigger);
        self.save_config();
        self.redraw_settings();
    }
}
