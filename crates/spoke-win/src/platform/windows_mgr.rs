use spoke_core::platform::{AppGroup, IconBitmap, WindowId, WindowInfo, WindowManager};
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, ShellExecuteW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetForegroundWindow, GetIconInfo, GetWindow, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER, HICON, ICONINFO,
    SW_RESTORE, SW_SHOW, WS_EX_TOOLWINDOW,
};

pub struct WinWindowManager {
    icon_cache: HashMap<PathBuf, IconBitmap>,
    own_pid: u32,
}

impl WinWindowManager {
    pub fn new() -> Self {
        Self {
            icon_cache: HashMap::with_capacity(24),
            own_pid: std::process::id(),
        }
    }

    pub fn foreground_window_info(&self) -> Option<WindowInfo> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return None;
            }
            inspect_window(hwnd, hwnd, self.own_pid)
        }
    }

    pub fn clear_icon_cache(&mut self) {
        self.icon_cache.clear();
        self.icon_cache.shrink_to(8);
    }
}

impl Default for WinWindowManager {
    fn default() -> Self {
        Self::new()
    }
}

struct EnumCtx {
    own_pid: u32,
    fg: HWND,
    results: Vec<WindowInfo>,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam.0 as *mut EnumCtx) };
    if let Some(info) = unsafe { inspect_window(hwnd, ctx.fg, ctx.own_pid) } {
        ctx.results.push(info);
    }
    BOOL(1)
}

unsafe fn inspect_window(hwnd: HWND, fg: HWND, own_pid: u32) -> Option<WindowInfo> {
    if unsafe { !IsWindowVisible(hwnd).as_bool() } {
        return None;
    }
    let owner = unsafe { GetWindow(hwnd, GW_OWNER).unwrap_or_default() };
    if !owner.0.is_null() {
        return None;
    }
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
        return None;
    }
    let mut cloaked: u32 = 0;
    let _ = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    if cloaked != 0 {
        return None;
    }

    let title_len = unsafe { GetWindowTextLengthW(hwnd) };
    if title_len <= 0 {
        return None;
    }

    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect).is_ok() } {
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w < 40 || h < 40 {
            return None;
        }
    }

    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 || pid == own_pid {
        return None;
    }

    let mut buf = vec![0u16; (title_len + 1) as usize];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
    let title = String::from_utf16_lossy(&buf[..copied as usize]);
    if title.trim().is_empty() {
        return None;
    }

    let executable = query_process_path(pid);
    let app_name = executable
        .as_ref()
        .and_then(|p| p.file_stem())
        .map(|s| friendly_app_name(&s.to_string_lossy()))
        .unwrap_or_else(|| title.clone());

    Some(WindowInfo {
        id: WindowId(hwnd.0 as usize as u64),
        title,
        app_name,
        executable,
        is_minimized: unsafe { IsIconic(hwnd).as_bool() },
        is_foreground: hwnd == fg,
    })
}

fn friendly_app_name(stem: &str) -> String {
    match stem.to_ascii_lowercase().as_str() {
        "msedge" => "Edge".to_string(),
        "chrome" => "Chrome".to_string(),
        "firefox" => "Firefox".to_string(),
        "explorer" => "File Explorer".to_string(),
        "windowsterminal" => "Terminal".to_string(),
        "code" => "VS Code".to_string(),
        "spotify" => "Spotify".to_string(),
        "discord" => "Discord".to_string(),
        _ => {
            let mut chars = stem.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => stem.to_string(),
            }
        }
    }
}

fn query_process_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

fn extract_icon_for_path(path: &Path) -> Option<IconBitmap> {
    unsafe {
        let wide: Vec<u16> = OsString::from(path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut sfi = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || sfi.hIcon.0.is_null() {
            return None;
        }
        let bmp = hicon_to_rgba(sfi.hIcon);
        let _ = DestroyIcon(sfi.hIcon);
        bmp
    }
}

unsafe fn hicon_to_rgba(hicon: HICON) -> Option<IconBitmap> {
    let mut info = ICONINFO::default();
    if unsafe { GetIconInfo(hicon, &mut info).is_err() } {
        return None;
    }

    let mut bm = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            info.hbmColor.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some((&mut bm as *mut BITMAP).cast()),
        )
    };
    let result = if got > 0 && bm.bmWidth > 0 && bm.bmHeight > 0 {
        let w = bm.bmWidth as u32;
        let h = bm.bmHeight as u32;
        let hdc = unsafe { CreateCompatibleDC(None) };
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let lines = unsafe {
            GetDIBits(
                hdc,
                info.hbmColor,
                0,
                h,
                Some(pixels.as_mut_ptr().cast()),
                &mut bi,
                DIB_RGB_COLORS,
            )
        };
        let _ = unsafe { DeleteDC(hdc) };
        if lines > 0 {
            // Convert BGRA -> RGBA
            for chunk in pixels.as_chunks_mut::<4>().0 {
                chunk.swap(0, 2);
            }
            Some(IconBitmap {
                width: w,
                height: h,
                pixels,
            })
        } else {
            None
        }
    } else {
        None
    };

    if !info.hbmColor.is_invalid() {
        let _ = unsafe { DeleteObject(info.hbmColor.into()) };
    }
    if !info.hbmMask.is_invalid() {
        let _ = unsafe { DeleteObject(info.hbmMask.into()) };
    }
    result
}

impl WindowManager for WinWindowManager {
    fn list_open_app_groups(&mut self, max_groups: usize) -> Vec<AppGroup> {
        let mut ctx = EnumCtx {
            own_pid: self.own_pid,
            fg: unsafe { GetForegroundWindow() },
            results: Vec::new(),
        };
        let _ = unsafe { EnumWindows(Some(enum_windows_cb), LPARAM(&mut ctx as *mut EnumCtx as isize)) };

        let mut groups: Vec<AppGroup> = Vec::new();
        for win in ctx.results {
            if let Some(existing) = groups.iter_mut().find(|g| g.app_name == win.app_name) {
                existing.windows.push(win);
            } else {
                let icon_rgba = win.executable.as_ref().and_then(|p| {
                    if let Some(cached) = self.icon_cache.get(p) {
                        return Some(cached.clone());
                    }
                    let extracted = extract_icon_for_path(p)?;
                    if self.icon_cache.len() < 24 {
                        self.icon_cache.insert(p.clone(), extracted.clone());
                    }
                    Some(extracted)
                });
                groups.push(AppGroup {
                    app_name: win.app_name.clone(),
                    executable: win.executable.clone(),
                    windows: vec![win],
                    icon_rgba,
                });
            }
        }
        groups.truncate(max_groups);
        groups
    }

    fn activate_window(&self, id: WindowId) -> bool {
        let hwnd = HWND(id.0 as usize as *mut std::ffi::c_void);
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            SetForegroundWindow(hwnd).as_bool()
        }
    }

    fn launch_new_window(&self, executable: &std::path::Path) -> bool {
        let wide_exe: Vec<u16> = OsString::from(executable)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let wide_open: Vec<u16> = "open\0".encode_utf16().collect();
        let res = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(wide_open.as_ptr()),
                PCWSTR(wide_exe.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOW,
            )
        };
        res.0 as usize > 32
    }
}
