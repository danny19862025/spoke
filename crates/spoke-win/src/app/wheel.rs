use crate::app::SpokeApp;
use crate::platform::hooks::GlobalHooks;
use spoke_core::platform::{MediaAudioBackend, MediaState, SystemBackend, WindowManager};
use spoke_core::render::wheel_paint::render_wheel;
use spoke_core::render::Canvas;
use spoke_core::wheel::{HubControl, SliceKind, SubNodeKind, WheelHit};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
};

impl SpokeApp {
    pub fn open_wheel(&mut self) {
        let groups = self.win_mgr.list_open_app_groups(self.config.max_app_slices);
        self.wheel_state.caffeine_active = self.tools.caffeine_enabled;
        self.wheel_state.populate(groups, &self.config);
        self.media_state = if self.config.show_media_core {
            self.media_backend.snapshot()
        } else {
            MediaState::default()
        };

        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        let size = self.wheel_win.width as i32;
        let bounds = monitor_work_rect(pt);
        let x = (pt.x - size / 2).clamp(bounds.left, (bounds.right - size).max(bounds.left));
        let y = (pt.y - size / 2).clamp(bounds.top, (bounds.bottom - size).max(bounds.top));
        self.wheel_win.move_to(x, y);
        self.redraw_wheel();
    }

    pub fn close_wheel(&mut self) {
        self.wheel_state.dragging_volume = false;
        self.wheel_win.hide();
        self.trim_memory_if_idle();
    }

    pub fn redraw_wheel(&mut self) {
        let theme = self.config.active_theme();
        let pm = self.wheel_win.pixmap_mut();
        render_wheel(
            &mut Canvas::new(pm, 1.0),
            &mut self.fonts,
            &self.wheel_state,
            &self.media_state,
            self.config.show_media_core,
            &theme,
        );
        self.wheel_win.present();
    }

    pub fn handle_wheel_move(&mut self, screen_x: i32, screen_y: i32) {
        if !self.wheel_win.visible {
            return;
        }
        let lx = (screen_x - self.wheel_win.x) as f32;
        let ly = (screen_y - self.wheel_win.y) as f32;

        if self.wheel_state.dragging_volume {
            let vol = self.wheel_state.volume_for_point(lx, ly);
            self.media_backend.set_volume(vol);
            self.media_state.volume = vol;
            self.media_state.is_muted = false;
            self.redraw_wheel();
            return;
        }

        let prev_slice = self.wheel_state.hovered_slice;
        let prev_sub = self.wheel_state.hovered_subnode;
        let has_media = self.config.show_media_core && self.media_state.has_session;
        self.wheel_state.update_hover(lx, ly, has_media);
        if self.wheel_state.hovered_slice != prev_slice
            || self.wheel_state.hovered_subnode != prev_sub
        {
            self.redraw_wheel();
        }
    }

    pub fn handle_wheel_click(&mut self, lx: f32, ly: f32) {
        let has_media = self.config.show_media_core && self.media_state.has_session;
        match self.wheel_state.hit_test(lx, ly, has_media) {
            WheelHit::HubControl(HubControl::PlayPause) => {
                self.media_backend.toggle_play_pause();
                self.refresh_media_and_wheel();
            }
            WheelHit::HubControl(HubControl::PrevTrack) => {
                self.media_backend.prev_track();
                self.refresh_media_and_wheel();
            }
            WheelHit::HubControl(HubControl::NextTrack) => {
                self.media_backend.next_track();
                self.refresh_media_and_wheel();
            }
            WheelHit::HubControl(HubControl::Mute) => {
                self.media_backend.toggle_mute();
                self.refresh_media_and_wheel();
            }
            WheelHit::HubControl(HubControl::ScrubBar) => {
                let frac = self.wheel_state.scrub_fraction_for_x(lx);
                self.media_backend.seek_fraction(frac);
                self.refresh_media_and_wheel();
            }
            WheelHit::HubControl(HubControl::VolumeRing) => {
                self.wheel_state.dragging_volume = true;
                let vol = self.wheel_state.volume_for_point(lx, ly);
                self.media_backend.set_volume(vol);
                self.media_state.volume = vol;
                self.media_state.is_muted = false;
                self.redraw_wheel();
            }
            WheelHit::Slice(_) | WheelHit::SubNode(_) => {
                // Other ways of closing start in the hook, which has already cleared this. Clearing
                // it again there would cancel a wheel that was reopened in the meantime.
                GlobalHooks::set_wheel_open(false);
                self.commit_wheel_selection();
            }
            _ => {}
        }
    }

    pub fn commit_wheel_selection(&mut self) {
        let selected_sub = self
            .wheel_state
            .hovered_subnode
            .and_then(|i| self.wheel_state.subnodes.get(i))
            .cloned();
        let selected_slice = self
            .wheel_state
            .hovered_slice
            .and_then(|i| self.wheel_state.slices.get(i))
            .cloned();

        self.close_wheel();

        if let Some(sub) = selected_sub {
            self.activate_subnode(sub.kind);
            return;
        }
        if let Some(slice) = selected_slice {
            self.activate_slice(slice.kind);
        }
    }

    pub fn activate_digit(&mut self, digit: u8) {
        let maybe_slice = self
            .wheel_state
            .slice_for_digit(digit)
            .and_then(|i| self.wheel_state.slices.get(i))
            .cloned();
        self.close_wheel();
        if let Some(slice) = maybe_slice {
            self.activate_slice(slice.kind);
        }
    }

    fn activate_slice(&mut self, kind: SliceKind) {
        match kind {
            SliceKind::App(group) => {
                if let Some(win) = group.windows.first() {
                    self.win_mgr.activate_window(win.id);
                }
            }
            SliceKind::System => self
                .sys_backend
                .run_system_action(spoke_core::platform::SystemAction::SystemSettings),
            SliceKind::Tools => self.open_settings(),
        }
    }

    fn activate_subnode(&mut self, kind: SubNodeKind) {
        match kind {
            SubNodeKind::System(action) => self.sys_backend.run_system_action(action),
            SubNodeKind::AppWindow { id, .. } => {
                self.win_mgr.activate_window(id);
            }
            SubNodeKind::NewWindow { executable } => {
                if let Some(exe) = executable {
                    self.win_mgr.launch_new_window(&exe);
                }
            }
            SubNodeKind::Tool(tool) => self.open_tool(tool),
        }
    }
}

fn monitor_work_rect(pt: POINT) -> RECT {
    unsafe {
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            return info.rcWork;
        }
        RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN).max(800),
            bottom: GetSystemMetrics(SM_CYSCREEN).max(600),
        }
    }
}
