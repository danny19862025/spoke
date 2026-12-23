use tiny_skia::Pixmap;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SetForegroundWindow, SetWindowPos, ShowWindow,
    UpdateLayeredWindow, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, ULW_ALPHA, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// Ultra-lightweight per-pixel-alpha Win32 layered window.
/// Releases its backing Pixmap whenever hidden to keep idle RAM minimal.
pub struct LayeredWindow {
    pub hwnd: HWND,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
    pixmap: Option<Pixmap>,
}

impl LayeredWindow {
    pub fn create(
        class_name: &[u16],
        title: &[u16],
        width: u32,
        height: u32,
        no_activate: bool,
    ) -> Option<Self> {
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        if no_activate {
            ex |= WS_EX_NOACTIVATE;
        }
        let hwnd = unsafe {
            CreateWindowExW(
                ex,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                0,
                0,
                width as i32,
                height as i32,
                None,
                None,
                None,
                None,
            )
            .ok()?
        };
        Some(Self {
            hwnd,
            x: 0,
            y: 0,
            width,
            height,
            visible: false,
            pixmap: None,
        })
    }

    pub fn pixmap_mut(&mut self) -> &mut Pixmap {
        let w = self.width;
        let h = self.height;
        self.pixmap
            .get_or_insert_with(|| Pixmap::new(w, h).expect("allocate pixmap"))
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    /// Moves a panel that is already on screen without redrawing it.
    pub fn shift_by(&mut self, dx: i32, dy: i32) {
        self.move_to(self.x + dx, self.y + dy);
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                self.x,
                self.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    pub fn present(&mut self) {
        self.present_with_focus(false);
    }

    pub fn set_topmost(&self, topmost: bool) {
        unsafe {
            let z = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let _ = SetWindowPos(
                self.hwnd,
                Some(z),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn present_with_focus(&mut self, activate: bool) {
        let Some(pm) = self.pixmap.as_ref() else {
            return;
        };
        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: self.width as i32,
                    biHeight: -(self.height as i32), // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            if let Ok(dib) = CreateDIBSection(Some(mem_dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                if !bits.is_null() {
                    let src = pm.data();
                    let dst = std::slice::from_raw_parts_mut(bits.cast::<u8>(), src.len());
                    // tiny-skia uses premultiplied RGBA; Win32 UpdateLayeredWindow expects premultiplied BGRA.
                    for (s, d) in src.as_chunks::<4>().0.iter().zip(dst.as_chunks_mut::<4>().0) {
                        d[0] = s[2];
                        d[1] = s[1];
                        d[2] = s[0];
                        d[3] = s[3];
                    }
                    let old = SelectObject(mem_dc, dib.into());
                    let pt_dst = POINT { x: self.x, y: self.y };
                    let size = SIZE {
                        cx: self.width as i32,
                        cy: self.height as i32,
                    };
                    let pt_src = POINT { x: 0, y: 0 };
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    let _ = UpdateLayeredWindow(
                        self.hwnd,
                        Some(screen_dc),
                        Some(&pt_dst),
                        Some(&size),
                        Some(mem_dc),
                        Some(&pt_src),
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    );
                    SelectObject(mem_dc, old);
                }
                let _ = DeleteObject(dib.into());
            }
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);

            if !self.visible {
                if activate {
                    let _ = ShowWindow(self.hwnd, SW_SHOW);
                    let _ = SetForegroundWindow(self.hwnd);
                } else {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                self.visible = true;
            } else if activate {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
        }
        // Drop backing pixel buffer immediately to save RAM while idle.
        self.pixmap = None;
    }
}

impl Drop for LayeredWindow {
    fn drop(&mut self) {
        self.pixmap = None;
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
