use super::app::{App, Outcome};
use super::keyboard::key;
use super::surface::ScaledSurface;
use super::system;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::shell::xdg::window::{Window, WindowDecorations};
use smithay_client_toolkit::shell::WaylandSurface;
use spoke_core::platform::QuickToolId;
use spoke_core::render::panels_paint::{
    render_settings, render_tool_popover, transparency_at, HitList, UiAction,
};
use spoke_core::update::{check, UpdateStatus};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const SETTINGS_SIZE: (u32, u32) = (680, 480);
const TOOL_SIZE: (u32, u32) = (292, 316);
const ONE_SECOND: Duration = Duration::from_secs(1);

pub struct Panel {
    // Dropped before the window, because it belongs to the window's surface.
    pub drawing: ScaledSurface,
    window: Window,
    hits: HitList,
    /// A window may only be drawn on after the compositor has answered its first commit.
    is_ready: bool,
}

impl App {
    fn create_panel(&self, title: &str, size: (u32, u32)) -> Panel {
        let surface = self.compositor.create_surface(&self.qh);
        let drawing = self.scaling.prepare(&surface, size, &self.qh);
        let window = self.xdg_shell.create_window(surface, WindowDecorations::RequestServer, &self.qh);
        window.set_title(title);
        window.set_app_id("spoke");
        // Tiling compositors float a window that cannot change size.
        window.set_min_size(Some(size));
        window.set_max_size(Some(size));
        window.commit();
        Panel { drawing, window, hits: Vec::new(), is_ready: false }
    }

    pub fn panel_ready(&mut self, window: &Window) {
        for panel in [&mut self.settings, &mut self.tool].into_iter().flatten() {
            if panel.window == *window {
                panel.is_ready = true;
            }
        }
        self.redraw_panels();
    }

    pub fn close_panel(&mut self, window: &Window) {
        if self.settings.as_ref().is_some_and(|panel| panel.window == *window) {
            // It belongs to the surface that is about to go.
            self.stop_recording();
            self.settings = None;
        }
        if self.tool.take_if(|panel| panel.window == *window).is_some() {
            self.active_tool = None;
        }
        self.release_memory_if_idle();
    }

    pub fn open_settings(&mut self) {
        if self.settings.is_none() {
            self.desktop.message.clear();
            self.refresh_desktop_setup();
            self.settings = Some(self.create_panel("Spoke Settings", SETTINGS_SIZE));
        }
    }

    pub fn open_tool(&mut self, tool: QuickToolId) {
        match tool {
            QuickToolId::SpokeSettings => self.open_settings(),
            QuickToolId::Caffeine => self.toggle_caffeine(),
            tool => {
                self.active_tool = Some(tool);
                // A new window appears on the current workspace, where the old one may not be.
                self.tool = Some(self.create_panel(tool.label(), TOOL_SIZE));
            }
        }
    }

    fn toggle_caffeine(&mut self) {
        if let Some(mut helper) = self.caffeine.take() {
            let _ = helper.kill();
            let _ = helper.wait();
            system::notify("Caffeine is off", "The screen can turn off again.");
            return;
        }
        self.caffeine = system::keep_awake();
        match self.caffeine {
            Some(_) => system::notify("Caffeine is on", "The screen will stay on."),
            None => system::notify("Could not turn Caffeine on", "It needs systemd-inhibit."),
        }
    }

    fn redraw_settings(&mut self) {
        let Some(panel) = self.settings.as_mut().filter(|panel| panel.is_ready) else {
            return;
        };
        let theme = self.config.active_theme();
        let drawn = panel.drawing.draw(&mut self.pool, &self.shm, |canvas| {
            render_settings(canvas, &mut self.fonts, &self.config, self.settings_tab, &self.desktop, &self.update, &theme)
        });
        panel.hits = drawn.unwrap_or_default();
        panel.window.commit();
    }

    fn redraw_tool(&mut self) {
        let (Some(panel), Some(tool)) = (self.tool.as_mut().filter(|panel| panel.is_ready), self.active_tool) else {
            return;
        };
        let theme = self.config.active_theme();
        let drawn = panel.drawing.draw(&mut self.pool, &self.shm, |canvas| {
            render_tool_popover(canvas, &mut self.fonts, tool, false, &self.tools, &theme)
        });
        panel.hits = drawn.unwrap_or_default();
        panel.window.commit();
    }

    pub fn redraw_panels(&mut self) {
        self.redraw_settings();
        self.redraw_tool();
    }

    pub fn panel_pressed(&mut self, surface: &WlSurface, (x, y): (f32, f32), serial: u32) {
        let is_pressed = |panel: &&Panel| panel.window.wl_surface() == surface;
        let Some(panel) = [&self.settings, &self.tool].into_iter().flatten().find(is_pressed) else {
            return;
        };
        let window = panel.window.clone();
        let action = panel.hits.iter().find(|(area, _)| area.contains(x, y)).map(|(_, action)| action.clone());
        if let Some(action) = action {
            self.run_action(&window, action);
        } else if let Some(seat) = &self.seat {
            window.move_(seat, serial);
        }
    }

    pub fn panel_pointer_moved(&mut self, x: f32) {
        let Some(panel) = self.settings.as_ref().filter(|_| self.sliding_transparency) else {
            return;
        };
        if let Some(percent) = transparency_at(&panel.hits, x) {
            self.preview_transparency(percent);
        }
    }

    fn preview_transparency(&mut self, percent: u8) {
        if self.config.transparency != percent {
            self.config.transparency = percent;
            self.redraw_panels();
            self.redraw_dock();
        }
    }

    pub fn end_transparency_drag(&mut self) {
        if std::mem::take(&mut self.sliding_transparency) {
            self.save_config();
        }
    }

    fn change_setting(&mut self, change: impl FnOnce(&mut spoke_core::config::Config)) {
        change(&mut self.config);
        self.save_config();
        self.redraw_panels();
        self.redraw_dock();
    }

    fn run_action(&mut self, window: &Window, action: UiAction) {
        match action {
            UiAction::Close => {
                self.close_panel(window);
                return;
            }
            UiAction::SelectSettingsTab(tab) => {
                self.stop_recording();
                self.settings_tab = tab;
            }
            UiAction::RecordShortcut => self.toggle_recording(window.wl_surface()),
            UiAction::ToggleLaunchOnStartup => self.toggle_start_at_login(),
            UiAction::ToggleSoundEffects => return self.change_setting(|c| c.play_sound_effects = !c.play_sound_effects),
            UiAction::ToggleTrayIcon => {
                self.change_setting(|c| c.show_tray_icon = !c.show_tray_icon);
                return self.update_tray();
            }
            UiAction::ToggleAlwaysShowDock => {
                self.dock_state.always_show = !self.config.always_show_dock;
                return self.change_setting(|c| c.always_show_dock = !c.always_show_dock);
            }
            UiAction::ToggleMediaCore => return self.change_setting(|c| c.show_media_core = !c.show_media_core),
            UiAction::ToggleToolsSlice => return self.change_setting(|c| c.show_tools_slice = !c.show_tools_slice),
            UiAction::ToggleSystemSlice => return self.change_setting(|c| c.show_system_slice = !c.show_system_slice),
            UiAction::SelectTheme(theme) => return self.change_setting(|c| c.theme = theme),
            UiAction::SetTransparency(percent) => {
                self.sliding_transparency = true;
                return self.preview_transparency(percent);
            }
            UiAction::CopyWheelBinding(binding) => system::copy_text(binding),
            UiAction::CheckForUpdate => {
                self.update = UpdateStatus::Checking;
                self.wait_for_result(|| Outcome::Update(check(Command::new("curl"))));
            }
            UiAction::OpenLink(link) => system::open(link.url()),
            UiAction::TimerPreset(minutes) => {
                self.tools.timer.set_minutes(minutes);
                self.start_ticking();
            }
            UiAction::TimerToggle => {
                self.tools.timer.toggle_run();
                self.start_ticking();
            }
            UiAction::TimerReset => self.tools.timer.reset(),
            UiAction::CalcKey(ch) => self.tools.calculator.push_char(ch),
            UiAction::CalcBackspace => self.tools.calculator.backspace(),
            UiAction::CalcClear => self.tools.calculator.clear(),
            UiAction::CalcEquals => self.tools.calculator.commit(),
            UiAction::ColorPickStart => self.pick_color(),
            UiAction::ColorCopyHex => system::copy_text(&self.tools.color_picker.current.to_hex()),
            UiAction::ColorCopyRgb => {
                let color = self.tools.color_picker.current;
                system::copy_text(&format!("rgb({}, {}, {})", color.r, color.g, color.b));
            }
            UiAction::ClipboardSelect(index) => {
                if let Some(entry) = self.tools.clipboard.entries.get(index) {
                    system::copy_text(&entry.text);
                }
            }
            UiAction::ClipboardPin(index) => self.tools.clipboard.toggle_pin(index),
            UiAction::NotePinToDock => {
                self.dock_state.pin_note(&self.tools.note.text);
                self.dock_state.expanded = true;
                self.redraw_dock();
            }
            UiAction::ScreenshotCaptureRegion => {
                self.close_panel(window);
                return self.wait_for_result(|| Outcome::Screenshot(system::capture_area()));
            }
            // The rest are not drawn on Linux, or belong to the side dock.
            _ => {}
        }
        self.redraw_panels();
    }

    /// For work that waits for the user or the internet, which would freeze Spoke on this thread.
    fn wait_for_result(&self, work: impl FnOnce() -> Outcome + Send + 'static) {
        let outcomes = self.outcomes.clone();
        std::thread::spawn(move || {
            // Only fails when Spoke is already quitting.
            let _ = outcomes.send(work());
        });
    }

    fn pick_color(&mut self) {
        if !self.tools.color_picker.active_sampling {
            self.tools.color_picker.active_sampling = true;
            let corners = self.output_state.outputs().filter_map(|output| self.output_state.info(&output)?.logical_position);
            let origin = corners.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))).unwrap_or_default();
            self.wait_for_result(move || Outcome::Color(system::pick_color(origin)));
        }
    }

    pub fn color_picked(&mut self, color: Option<(u8, u8, u8)>) {
        self.tools.color_picker.active_sampling = false;
        if let Some((r, g, b)) = color {
            self.tools.color_picker.pick(r, g, b);
            system::copy_text(&self.tools.color_picker.current.to_hex());
        }
        self.redraw_tool();
    }

    pub fn screenshot_taken(&mut self, path: Option<PathBuf>) {
        let Some(path) = path else {
            return;
        };
        let text = path.to_string_lossy();
        system::copy_text(&text);
        system::notify("Screenshot saved", &text);
        let label = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        self.dock_state.add_screenshot(path, label);
        self.dock_state.expanded = true;
        self.redraw_dock();
    }

    pub fn record_clipboard(&mut self, text: String) {
        self.tools.clipboard.record(text);
        if self.active_tool == Some(QuickToolId::Clipboard) {
            self.redraw_tool();
        }
    }

    pub fn update_checked(&mut self, status: UpdateStatus) {
        self.update = status;
        self.redraw_settings();
    }

    fn start_ticking(&mut self) {
        if self.is_timer_ticking || !self.tools.timer.running {
            return;
        }
        let ticking = self.loop_handle.insert_source(Timer::from_duration(ONE_SECOND), |_, _, app| app.tick());
        match ticking {
            Ok(_) => self.is_timer_ticking = true,
            Err(err) => eprintln!("spoke: could not start the timer: {err}"),
        }
    }

    fn tick(&mut self) -> TimeoutAction {
        if self.tools.timer.tick_one_second() && self.config.play_sound_effects {
            system::notify("Timer finished", "Your time is up.");
        }
        if self.active_tool == Some(QuickToolId::Timer) {
            self.redraw_tool();
        }
        self.is_timer_ticking = self.tools.timer.running;
        if self.is_timer_ticking { TimeoutAction::ToDuration(ONE_SECOND) } else { TimeoutAction::Drop }
    }

    pub fn panel_key(&mut self, code: u32, typed: Option<char>) {
        let focus = self.keyboard.focus.clone();
        let has_focus = |panel: &&Panel| Some(panel.window.wl_surface()) == focus.as_ref();
        let Some(window) = [&self.settings, &self.tool].into_iter().flatten().find(has_focus).map(|p| p.window.clone()) else {
            return;
        };
        if self.desktop.is_recording {
            self.record_shortcut(code);
            return;
        }
        if code == key::ESCAPE {
            self.close_panel(&window);
            return;
        }
        let is_tool = self.tool.as_ref().is_some_and(|panel| panel.window == window);
        let (Some(tool), Some(ch)) = (self.active_tool.filter(|_| is_tool), typed) else {
            return;
        };
        self.type_into_tool(tool, ch);
        self.redraw_tool();
    }

    fn type_into_tool(&mut self, tool: QuickToolId, ch: char) {
        let is_backspace = ch == '\u{8}';
        let is_enter = matches!(ch, '\r' | '\n');
        match tool {
            QuickToolId::QuickNote => {
                let text = &mut self.tools.note.text;
                match ch {
                    _ if is_backspace => drop(text.pop()),
                    _ if is_enter => text.push('\n'),
                    _ if ch.is_control() => return,
                    _ => text.push(ch),
                }
                self.config.quick_note_text = text.clone();
                self.save_config();
            }
            QuickToolId::Calculator => match ch {
                _ if is_backspace => self.tools.calculator.backspace(),
                _ if is_enter || ch == '=' => self.tools.calculator.commit(),
                _ if "0123456789+-*/.%^()".contains(ch) => self.tools.calculator.push_char(ch),
                _ => {}
            },
            QuickToolId::Clipboard => {
                let query = &mut self.tools.clipboard.search_query;
                match ch {
                    _ if is_backspace => drop(query.pop()),
                    _ if ch.is_control() => {}
                    _ => query.push(ch),
                }
            }
            _ => {}
        }
    }
}
