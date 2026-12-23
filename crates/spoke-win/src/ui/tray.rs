use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetSystemMetrics, LoadImageW,
    SetForegroundWindow, TrackPopupMenu, HICON, IMAGE_ICON, LR_SHARED, MF_SEPARATOR, MF_STRING, SM_CXSMICON, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    WM_APP,
};

pub const WM_SPOKE_TRAY: u32 = WM_APP + 50;
const APP_ICON_ID: usize = 1;
pub const TRAY_CMD_OPEN_WHEEL: usize = 1001;
pub const TRAY_CMD_DOCK: usize = 1003;
pub const TRAY_CMD_SETTINGS: usize = 1004;
pub const TRAY_CMD_QUIT: usize = 1005;

pub struct TrayIcon {
    hwnd: HWND,
    installed: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND, visible: bool) -> Self {
        let mut tray = Self {
            hwnd,
            installed: false,
        };
        if visible {
            tray.show();
        }
        tray
    }

    pub fn show(&mut self) {
        if self.installed {
            return;
        }
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_SPOKE_TRAY,
                hIcon: load_app_icon(),
                ..Default::default()
            };
            let tip: Vec<u16> = "Spoke — Radial Launcher\0".encode_utf16().collect();
            let copy_len = tip.len().min(nid.szTip.len());
            nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
            if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                self.installed = true;
            }
        }
    }

    pub fn hide(&mut self) {
        if !self.installed {
            return;
        }
        unsafe {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            self.installed = false;
        }
    }

    pub fn show_context_menu(&self) {
        show_context_menu(self.hwnd);
    }
}

pub fn show_context_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let add = |id: usize, text: &str| {
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(wide.as_ptr()));
        };
        add(TRAY_CMD_OPEN_WHEEL, "Open Wheel");
        add(TRAY_CMD_DOCK, "Toggle Side Dock");
        add(TRAY_CMD_SETTINGS, "Spoke Settings");
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        add(TRAY_CMD_QUIT, "Quit Spoke");

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
    }
}

/// Loads the icon that `build.rs` embeds, in the size the taskbar uses. The shared handle stays valid
/// for as long as Spoke runs.
fn load_app_icon() -> HICON {
    unsafe {
        let module = GetModuleHandleW(None).ok().map(Into::into);
        let size = GetSystemMetrics(SM_CXSMICON);
        LoadImageW(module, PCWSTR(APP_ICON_ID as *const u16), IMAGE_ICON, size, size, LR_SHARED)
            .map(|handle| HICON(handle.0))
            .unwrap_or_default()
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.hide();
    }
}
