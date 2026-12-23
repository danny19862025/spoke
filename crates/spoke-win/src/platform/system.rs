use chrono::Local;
use spoke_core::platform::{SystemAction, SystemBackend};
use spoke_core::update::{check, UpdateStatus};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GlobalFree, HGLOBAL, POINT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    GetPixel, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    SRCCOPY,
};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_SET_VALUE,
    REG_SZ,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW,
};

const CF_UNICODETEXT: u32 = 13;

pub struct WinSystemBackend;

impl WinSystemBackend {
    pub fn open_path(path: &Path) {
        let wide_path: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let wide_open: Vec<u16> = "open\0".encode_utf16().collect();
        unsafe {
            let _ = ShellExecuteW(
                None,
                PCWSTR(wide_open.as_ptr()),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOW,
            );
        }
    }

    /// Checks on its own thread, because GitHub can take seconds to answer.
    pub fn check_for_update() -> Receiver<UpdateStatus> {
        let (answer, result) = channel();
        std::thread::spawn(move || {
            // The full path, so that no other curl on this PC is started instead.
            let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
            let mut curl = Command::new(windows.join(r"System32\curl.exe"));
            curl.creation_flags(CREATE_NO_WINDOW.0);
            // Only fails when Spoke is already quitting.
            let _ = answer.send(check(curl));
        });
        result
    }

    pub fn open_uri(uri: &str) {
        let wide_uri: Vec<u16> = OsStr::new(uri)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let wide_open: Vec<u16> = "open\0".encode_utf16().collect();
        unsafe {
            let _ = ShellExecuteW(
                None,
                PCWSTR(wide_open.as_ptr()),
                PCWSTR(wide_uri.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOW,
            );
        }
    }

    pub fn capture_screen_png() -> Option<PathBuf> {
        unsafe {
            let w = GetSystemMetrics(SM_CXSCREEN);
            let h = GetSystemMetrics(SM_CYSCREEN);
            if w <= 0 || h <= 0 {
                return None;
            }
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let bmp = CreateCompatibleBitmap(screen_dc, w, h);
            let old = SelectObject(mem_dc, bmp.into());
            let _ = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), 0, 0, SRCCOPY);

            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
            let lines = GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(pixels.as_mut_ptr().cast()),
                &mut bi,
                DIB_RGB_COLORS,
            );
            SelectObject(mem_dc, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);

            if lines <= 0 {
                return None;
            }
            for px in pixels.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
                px[3] = 255;
            }

            let out_dir = dirs::picture_dir()
                .or_else(dirs::desktop_dir)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Spoke Screenshots");
            let _ = std::fs::create_dir_all(&out_dir);
            let filename = format!("spoke-{}.png", Local::now().format("%Y%m%d-%H%M%S"));
            let out_path = out_dir.join(filename);
            image::save_buffer(
                &out_path,
                &pixels,
                w as u32,
                h as u32,
                image::ColorType::Rgba8,
            )
            .ok()?;
            Some(out_path)
        }
    }
}

impl SystemBackend for WinSystemBackend {
    fn run_system_action(&self, action: SystemAction) {
        match action {
            SystemAction::SystemSettings => Self::open_uri("ms-settings:"),
            SystemAction::Lock => unsafe {
                let _ = LockWorkStation();
            },
            SystemAction::PowerSleep => {
                // Opens Windows power settings safely without abruptly suspending unsaved work.
                Self::open_uri("ms-settings:powersleep");
            }
            SystemAction::Display => Self::open_uri("ms-settings:display"),
            SystemAction::Sound => Self::open_uri("ms-settings:sound"),
            SystemAction::Bluetooth => Self::open_uri("ms-settings:bluetooth"),
            SystemAction::Wifi => Self::open_uri("ms-settings:network-wifi"),
        }
    }

    fn set_caffeine(&self, enabled: bool) {
        unsafe {
            if enabled {
                SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
            } else {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
        }
    }

    fn set_launch_on_startup(&self, enabled: bool) {
        let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
            .encode_utf16()
            .collect();
        let name: Vec<u16> = "Spoke\0".encode_utf16().collect();
        unsafe {
            let mut hkey = Default::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            )
            .is_ok()
            {
                if enabled {
                    if let Ok(exe) = std::env::current_exe() {
                        let val: Vec<u16> = format!("\"{}\"\0", exe.display())
                            .encode_utf16()
                            .collect();
                        let bytes = std::slice::from_raw_parts(
                            val.as_ptr().cast::<u8>(),
                            val.len() * 2,
                        );
                        let _ = RegSetValueExW(hkey, PCWSTR(name.as_ptr()), Some(0), REG_SZ, Some(bytes));
                    }
                } else {
                    let _ = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
                }
                let _ = RegCloseKey(hkey);
            }
        }
    }

    fn play_chime(&self) {
        // Synthesize a gentle 350ms dual-tone chime in memory (no audio file or extra deps).
        let wav = synthesize_chime_wav();
        std::thread::spawn(move || unsafe {
            let _ = PlaySoundW(
                PCWSTR(wav.as_ptr().cast::<u16>()),
                None,
                SND_MEMORY | SND_ASYNC,
            );
            std::thread::sleep(std::time::Duration::from_millis(450));
        });
    }

    fn copy_text(&self, text: &str) {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes_len = wide.len() * 2;
        unsafe {
            if OpenClipboard(None).is_err() {
                return;
            }
            let _ = EmptyClipboard();
            if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes_len) {
                let ptr = GlobalLock(hmem);
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr().cast::<u8>(), ptr.cast::<u8>(), bytes_len);
                    let _ = GlobalUnlock(hmem);
                    if SetClipboardData(
                        CF_UNICODETEXT,
                        Some(windows::Win32::Foundation::HANDLE(hmem.0)),
                    )
                    .is_err()
                    {
                        let _ = GlobalFree(Some(hmem));
                    }
                } else {
                    let _ = GlobalFree(Some(hmem));
                }
            }
            let _ = CloseClipboard();
        }
    }

    fn read_clipboard_text(&self) -> Option<String> {
        unsafe {
            if OpenClipboard(None).is_err() {
                return None;
            }
            let result = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
                let hglobal = HGLOBAL(handle.0);
                let ptr = GlobalLock(hglobal) as *const u16;
                if ptr.is_null() {
                    return None;
                }
                let mut len = 0usize;
                while len < 8192 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                let _ = GlobalUnlock(hglobal);
                Some(s)
            })();
            let _ = CloseClipboard();
            result
        }
    }

    fn sample_pixel_under_cursor(&self) -> Option<(u8, u8, u8)> {
        unsafe {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt).ok()?;
            let hdc = GetDC(None);
            let colorref = GetPixel(hdc, pt.x, pt.y);
            let _ = ReleaseDC(None, hdc);
            let raw = colorref.0;
            if raw == u32::MAX {
                return None;
            }
            Some(((raw & 0xFF) as u8, ((raw >> 8) & 0xFF) as u8, ((raw >> 16) & 0xFF) as u8))
        }
    }
}

fn synthesize_chime_wav() -> Vec<u8> {
    let sample_rate = 22050u32;
    let num_samples = (sample_rate * 35 / 100) as usize;
    let data_bytes = (num_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    let tau = std::f32::consts::TAU;
    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let env = (1.0 - t / 0.35).max(0.0).powf(2.0);
        let sample = ((tau * 659.25 * t).sin() * 0.5 + (tau * 880.0 * t).sin() * 0.5) * env * 0.25;
        let pcm = (sample * i16::MAX as f32) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    wav
}
