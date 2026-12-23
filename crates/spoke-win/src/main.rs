#![windows_subsystem = "windows"]

mod app;
mod events;
mod platform;
mod ui;

use crate::app::{SpokeApp, TIMER_SECOND_ID};
use crate::events::{dispatch, install_app, remove_app, Event};
use crate::ui::tray::{show_context_menu, WM_SPOKE_TRAY};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::SystemServices::MK_LBUTTON;
use windows::Win32::UI::Shell::HDROP;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, LoadCursorW, RegisterClassW,
    TranslateMessage, IDC_ARROW, MSG, WA_INACTIVE, WINDOW_EX_STYLE, WM_ACTIVATE, WM_APP, WM_CHAR,
    WM_CLIPBOARDUPDATE, WM_COMMAND, WM_DROPFILES, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_POPUP,
};

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let class_name: Vec<u16> = "SpokeOverlayClass\0".encode_utf16().collect();
    unsafe {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
    }

    let controller_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )
        .expect("create controller window")
    };

    let Some(app) = SpokeApp::new(controller_hwnd, &class_name) else {
        unsafe { CoUninitialize() };
        return;
    };
    install_app(app);

    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        remove_app();
        CoUninitialize();
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let event = match msg {
        // The menu runs its own message loop, so it must open while the app is not in use.
        WM_SPOKE_TRAY if lparam.0 as u32 == WM_RBUTTONUP => {
            show_context_menu(hwnd);
            return LRESULT(0);
        }
        m if m >= WM_APP => Event::Custom { msg: m, wparam: wparam.0, lparam: lparam.0 },
        WM_COMMAND => Event::TrayCommand(wparam.0 & 0xFFFF),
        WM_LBUTTONDOWN => Event::Click {
            hwnd,
            x: (lparam.0 & 0xFFFF) as u16 as i16 as f32,
            y: ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as f32,
        },
        WM_MOUSEMOVE => Event::PointerMoved {
            hwnd,
            x: (lparam.0 & 0xFFFF) as u16 as i16 as i32,
            y: ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32,
            button_held: wparam.0 as u32 & MK_LBUTTON.0 != 0,
        },
        WM_LBUTTONUP => Event::ButtonReleased,
        WM_CHAR => match char::from_u32(wparam.0 as u32) {
            Some(ch) => Event::Char { hwnd, ch },
            None => return LRESULT(0),
        },
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => Event::Deactivated(hwnd),
        WM_ACTIVATE => return LRESULT(0),
        WM_DROPFILES => Event::FilesDropped {
            hwnd,
            hdrop: HDROP(wparam.0 as *mut std::ffi::c_void),
        },
        WM_CLIPBOARDUPDATE => Event::ClipboardChanged,
        WM_TIMER if wparam.0 == TIMER_SECOND_ID => Event::SecondTick,
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    };
    dispatch(event);
    LRESULT(0)
}
