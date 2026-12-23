mod actions;
mod drag;
mod events;
mod wheel;

use crate::platform::hooks::GlobalHooks;
use crate::platform::media::WinMediaAudio;
use crate::platform::media_thread::MediaThread;
use crate::platform::system::WinSystemBackend;
use crate::platform::windows_mgr::WinWindowManager;
use crate::ui::layered::LayeredWindow;
use crate::ui::tray::TrayIcon;
use spoke_core::config::Config;
use spoke_core::dock::SideDockState;
use spoke_core::platform::{MediaAudioBackend, MediaState, QuickToolId, SystemBackend};
use spoke_core::render::font::FontEngine;
use spoke_core::render::panels_paint::{
    render_settings, render_shelf, render_side_dock, render_tool_popover, HitList, SettingsTab,
};
use spoke_core::shelf::ShelfState;
use spoke_core::tools::ToolsManager;
use spoke_core::wheel::WheelState;
use std::path::PathBuf;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::Shell::DragAcceptFiles;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SetTimer, SM_CXSCREEN, SM_CYSCREEN,
};

pub const TIMER_SECOND_ID: usize = 1;

pub struct SpokeApp {
    pub config_path: PathBuf,
    pub config: Config,
    pub fonts: FontEngine,
    pub win_mgr: WinWindowManager,
    pub media_backend: MediaThread,
    pub sys_backend: WinSystemBackend,
    pub media_state: MediaState,
    pub wheel_state: WheelState,
    pub tools: ToolsManager,
    pub shelf: ShelfState,
    pub dock: SideDockState,
    pub settings_tab: SettingsTab,

    pub wheel_win: LayeredWindow,
    pub settings_win: LayeredWindow,
    pub shelf_win: LayeredWindow,
    pub dock_win: LayeredWindow,
    pub tool_win: LayeredWindow,
    pub active_tool: Option<QuickToolId>,
    pub(crate) panel_drag: Option<drag::PanelDrag>,

    pub settings_hits: HitList,
    pub shelf_hits: HitList,
    pub dock_hits: HitList,
    pub tool_hits: HitList,

    pub tray: TrayIcon,
    pub _hooks: GlobalHooks,
}

impl SpokeApp {
    pub fn new(controller_hwnd: HWND, overlay_class: &[u16]) -> Option<Self> {
        let config_path = Config::default_path();
        let config = Config::load_or_default(&config_path);
        let title: Vec<u16> = "Spoke\0".encode_utf16().collect();

        let wheel_size = WheelState::new().geom.canvas_size as u32;
        let wheel_win = LayeredWindow::create(overlay_class, &title, wheel_size, wheel_size, true)?;
        let settings_win = LayeredWindow::create(overlay_class, &title, 680, 480, false)?;
        let shelf_win = LayeredWindow::create(overlay_class, &title, 440, 520, false)?;
        let dock_win = LayeredWindow::create(overlay_class, &title, 224, 520, true)?;
        let tool_win = LayeredWindow::create(overlay_class, &title, 292, 316, false)?;

        unsafe {
            DragAcceptFiles(shelf_win.hwnd, true);
            DragAcceptFiles(dock_win.hwnd, true);
            let _ = AddClipboardFormatListener(controller_hwnd);
            let _ = SetTimer(Some(controller_hwnd), TIMER_SECOND_ID, 1000, None);
        }

        let mut tools = ToolsManager::default();
        tools.note.text = config.quick_note_text.clone();

        let shelf = ShelfState::with_pins(config.shelf_days, config.pinned_shelf_paths.clone());
        let mut dock = SideDockState::default();
        dock.always_show = config.always_show_dock;

        let hooks = GlobalHooks::install(controller_hwnd, config.chord, config.mouse_trigger);
        let tray = TrayIcon::new(controller_hwnd, config.show_tray_icon);

        let mut app = Self {
            config_path,
            config,
            fonts: FontEngine::load_system(),
            win_mgr: WinWindowManager::new(),
            media_backend: MediaThread::new(WinMediaAudio::new),
            sys_backend: WinSystemBackend,
            media_state: MediaState::default(),
            wheel_state: WheelState::new(),
            tools,
            shelf,
            dock,
            settings_tab: SettingsTab::General,
            wheel_win,
            settings_win,
            shelf_win,
            dock_win,
            tool_win,
            active_tool: None,
            panel_drag: None,
            settings_hits: Vec::new(),
            shelf_hits: Vec::new(),
            dock_hits: Vec::new(),
            tool_hits: Vec::new(),
            tray,
            _hooks: hooks,
        };

        app.position_dock();
        app.redraw_dock();
        if app.config.show_tips_card {
            app.open_settings();
        }
        Some(app)
    }

    pub fn save_config(&self) {
        let _ = self.config.save(&self.config_path);
    }

    pub fn open_tool(&mut self, tool: QuickToolId) {
        match tool {
            QuickToolId::SpokeSettings => self.open_settings(),
            QuickToolId::Caffeine => {
                self.tools.caffeine_enabled = !self.tools.caffeine_enabled;
                self.sys_backend.set_caffeine(self.tools.caffeine_enabled);
            }
            other => {
                self.active_tool = Some(other);
                let mut pt = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                }
                let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(400);
                let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(400);
                let x = (pt.x - 140).clamp(16, sw - self.tool_win.width as i32 - 16);
                let y = (pt.y - 120).clamp(16, sh - self.tool_win.height as i32 - 16);
                self.tool_win.move_to(x, y);
                if let Some(frame) = self.tools.popover_mut(other) {
                    frame.open = true;
                    frame.x = x;
                    frame.y = y;
                }
                let focus = match other {
                    QuickToolId::QuickNote => self.config.focus_note_on_open,
                    QuickToolId::Calculator | QuickToolId::Clipboard => true,
                    _ => false,
                };
                self.redraw_tool_with_focus(focus);
            }
        }
    }

    pub fn open_settings(&mut self) {
        let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
        let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(600);
        self.settings_win.move_to(
            (sw - self.settings_win.width as i32) / 2,
            (sh - self.settings_win.height as i32) / 2,
        );
        let theme = self.config.theme.theme();
        let pm = self.settings_win.pixmap_mut();
        self.settings_hits =
            render_settings(pm, &mut self.fonts, &self.config, self.settings_tab, &theme);
        self.settings_win.present_with_focus(true);
        self.settings_win.set_topmost(false);
    }

    pub fn toggle_shelf(&mut self) {
        if self.shelf_win.visible {
            self.shelf_win.hide();
            self.shelf.release_thumbnails();
            self.trim_memory_if_idle();
        } else {
            self.shelf.refresh();
            let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(600);
            let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(600);
            self.shelf_win.move_to(
                (sw - self.shelf_win.width as i32) / 2,
                (sh - self.shelf_win.height as i32) / 2,
            );
            self.redraw_shelf();
        }
    }

    pub fn redraw_settings(&mut self) {
        let theme = self.config.theme.theme();
        let pm = self.settings_win.pixmap_mut();
        self.settings_hits =
            render_settings(pm, &mut self.fonts, &self.config, self.settings_tab, &theme);
        self.settings_win.present();
    }

    pub fn redraw_shelf(&mut self) {
        let theme = self.config.theme.theme();
        let pm = self.shelf_win.pixmap_mut();
        self.shelf_hits = render_shelf(pm, &mut self.fonts, &self.shelf, &theme);
        self.shelf_win.present();
    }

    pub fn position_dock(&mut self) {
        let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(600);
        let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(600);
        let x = sw - self.dock_win.width as i32 - 8;
        let y = (sh - self.dock_win.height as i32) / 2;
        self.dock_win.move_to(x, y);
    }

    pub fn redraw_dock(&mut self) {
        let theme = self.config.theme.theme();
        let pm = self.dock_win.pixmap_mut();
        self.dock_hits = render_side_dock(pm, &mut self.fonts, &self.dock, &theme);
        self.dock_win.present();
    }

    pub fn redraw_tool(&mut self) {
        self.redraw_tool_with_focus(false);
    }

    pub fn redraw_tool_with_focus(&mut self, focus: bool) {
        let Some(tool) = self.active_tool else {
            return;
        };
        let pinned = self.tools.popover(tool).map(|p| p.pinned).unwrap_or(false);
        let theme = self.config.theme.theme();
        let pm = self.tool_win.pixmap_mut();
        self.tool_hits = render_tool_popover(pm, &mut self.fonts, tool, pinned, &self.tools, &theme);
        self.tool_win.present_with_focus(focus);
        self.tool_win.set_topmost(pinned || !focus);
    }

    pub fn redraw_all_visible(&mut self) {
        if self.wheel_win.visible {
            self.redraw_wheel();
        }
        if self.settings_win.visible {
            self.redraw_settings();
        }
        if self.shelf_win.visible {
            self.redraw_shelf();
        }
        if self.tool_win.visible {
            self.redraw_tool();
        }
        self.redraw_dock();
    }

    pub(crate) fn refresh_media_and_wheel(&mut self) {
        self.media_state = self.media_backend.snapshot();
        if self.wheel_win.visible {
            self.redraw_wheel();
        }
    }

    pub(crate) fn trim_memory_if_idle(&mut self) {
        if !self.wheel_win.visible
            && !self.settings_win.visible
            && !self.shelf_win.visible
            && !self.tool_win.visible
        {
            self.win_mgr.clear_icon_cache();
            self.fonts.clear_cache();
            unsafe {
                let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }
        }
    }
}
