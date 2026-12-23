use crate::app::SpokeApp;
use crate::ui::layered::LayeredWindow;
use spoke_core::render::panels_paint::transparency_at;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

/// A panel being moved, and the point inside it that the pointer took hold of.
pub struct PanelDrag {
    hwnd: HWND,
    grab_x: i32,
    grab_y: i32,
}

impl SpokeApp {
    fn movable_panel(&mut self, hwnd: HWND) -> Option<&mut LayeredWindow> {
        [&mut self.settings_win, &mut self.tool_win]
            .into_iter()
            .find(|panel| panel.hwnd == hwnd)
    }

    pub(crate) fn start_panel_drag(&mut self, hwnd: HWND, lx: f32, ly: f32) {
        if self.movable_panel(hwnd).is_none() {
            return;
        }
        self.panel_drag = Some(PanelDrag { hwnd, grab_x: lx as i32, grab_y: ly as i32 });
        // Keeps the moves coming when a quick drag takes the pointer outside the panel.
        unsafe { SetCapture(hwnd) };
    }

    pub fn handle_pointer_move(&mut self, hwnd: HWND, lx: i32, ly: i32, button_held: bool) {
        if self.sliding_transparency {
            match transparency_at(&self.settings_hits, lx as f32) {
                Some(percent) if button_held => self.preview_transparency(percent),
                _ => self.end_transparency_drag(),
            }
            return;
        }
        let Some(drag) = self.panel_drag.as_ref().filter(|drag| drag.hwnd == hwnd) else {
            return;
        };
        if !button_held {
            self.end_panel_drag();
            return;
        }
        let (dx, dy) = (lx - drag.grab_x, ly - drag.grab_y);
        if let Some(panel) = self.movable_panel(hwnd) {
            panel.shift_by(dx, dy);
        }
    }

    pub(crate) fn start_transparency_drag(&mut self, hwnd: HWND) {
        self.sliding_transparency = true;
        unsafe { SetCapture(hwnd) };
    }

    pub(crate) fn preview_transparency(&mut self, percent: u8) {
        if self.config.transparency != percent {
            self.config.transparency = percent;
            self.redraw_all_visible();
        }
    }

    /// Saves once at the end instead of writing the file for every step of the drag.
    pub fn end_transparency_drag(&mut self) {
        if std::mem::take(&mut self.sliding_transparency) {
            let _ = unsafe { ReleaseCapture() };
            self.save_config();
        }
    }

    pub fn end_panel_drag(&mut self) {
        if self.panel_drag.take().is_some() {
            let _ = unsafe { ReleaseCapture() };
        }
    }
}
