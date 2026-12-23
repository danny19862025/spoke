use crate::ui::tray::TRAY_CMD_SETTINGS;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW, WM_COMMAND,
};

const ATTEMPTS: u32 = 40;
const RETRY_DELAY: Duration = Duration::from_millis(50);

/// Whether this copy of Spoke should run. If another one is, it is asked to open Settings instead.
/// Keeps trying for a moment, because the other copy may still be starting or quitting.
pub fn claim_or_show_running(controller_class: PCWSTR) -> bool {
    for _ in 0..ATTEMPTS {
        if claim() {
            return true;
        }
        if show_running(controller_class) {
            return false;
        }
        std::thread::sleep(RETRY_DELAY);
    }
    false
}

/// Windows lets go of the name when Spoke exits, so a successful claim is never closed.
fn claim() -> bool {
    unsafe {
        let Ok(mutex) = CreateMutexW(None, false, w!("Local\\SpokeRadialLauncher")) else {
            return false;
        };
        let is_taken = GetLastError() == ERROR_ALREADY_EXISTS;
        if is_taken {
            let _ = CloseHandle(mutex);
        }
        !is_taken
    }
}

fn show_running(controller_class: PCWSTR) -> bool {
    unsafe {
        // Only the controller window has the class name as its title.
        let Ok(controller) = FindWindowW(controller_class, controller_class) else {
            return false;
        };
        let mut pid = 0;
        GetWindowThreadProcessId(controller, Some(&mut pid));
        // Without this, Windows keeps Settings behind the window in use.
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(controller), WM_COMMAND, WPARAM(TRAY_CMD_SETTINGS), LPARAM(0)).is_ok()
    }
}
