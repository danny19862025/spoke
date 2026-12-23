//! Drives the real executable through window messages. Ignored by default because panels appear on
//! screen for a few seconds. Quit Spoke first, then run:
//! cargo test -p spoke-win --test panels -- --ignored --test-threads=1

use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_NOGPFAULTERRORBOX};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread,
    THREAD_SUSPEND_RESUME,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, SendInput, SetActiveWindow, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE,
    KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOUSEEVENTF_MOVE, MOUSEINPUT, VIRTUAL_KEY,
    VK_LCONTROL, VK_LMENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsWindowVisible, PostMessageW, GWL_EXSTYLE, WM_APP, WM_CANCELMODE, WM_COMMAND, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WS_EX_TOPMOST,
};

const TRAY_MESSAGE: u32 = WM_APP + 50;
const CMD_SETTINGS: usize = 1004;
const CMD_QUIT: usize = 1005;
const CONTROLLER: (i32, i32) = (1, 1);
const SETTINGS: (i32, i32) = (680, 480);
const WHEEL: (i32, i32) = (560, 560);
const TAB_IN_SETTINGS: (i32, i32) = (60, 112);

fn send(input: INPUT) {
    let sent = unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
    assert_eq!(sent, 1, "input was blocked");
}

fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) {
    let ki = KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() };
    send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
}

/// Holds the default Ctrl+Alt shortcut and lets go even if the test fails.
struct HeldShortcut;

impl HeldShortcut {
    fn press() -> Self {
        let held = Self;
        key(VK_LCONTROL, KEYBD_EVENT_FLAGS(0));
        key(VK_LMENU, KEYBD_EVENT_FLAGS(0));
        held
    }
}

impl Drop for HeldShortcut {
    fn drop(&mut self) {
        key(VK_LMENU, KEYEVENTF_KEYUP);
        key(VK_LCONTROL, KEYEVENTF_KEYUP);
    }
}

struct Spoke {
    child: Child,
}

impl Drop for Spoke {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            self.child.kill().expect("stop spoke");
        }
        self.child.wait().expect("wait for spoke");
    }
}

impl Spoke {
    fn start() -> Self {
        unsafe { SetErrorMode(SEM_NOGPFAULTERRORBOX) };
        let child = Command::new(env!("CARGO_BIN_EXE_spoke"))
            .stderr(Stdio::inherit())
            .spawn()
            .expect("start spoke");
        let mut spoke = Self { child };
        spoke.wait_for("the controller window", |s| s.window(CONTROLLER).is_some());
        spoke
    }

    fn assert_running(&mut self, during: &str) {
        let status = self.child.try_wait().expect("query spoke");
        assert!(status.is_none(), "spoke crashed while {during}: {status:?}");
    }

    fn wait_for(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(self) {
            self.assert_running(&format!("waiting for {what}"));
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            sleep(Duration::from_millis(20));
        }
    }

    fn window(&self, size: (i32, i32)) -> Option<HWND> {
        struct Search {
            pid: u32,
            size: (i32, i32),
            found: Option<HWND>,
        }
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let search = unsafe { &mut *(lparam.0 as *mut Search) };
            let mut pid = 0;
            let mut rect = RECT::default();
            let mut class = [0u16; 64];
            unsafe {
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                let _ = GetWindowRect(hwnd, &mut rect);
                GetClassNameW(hwnd, &mut class);
            }
            let is_spoke = String::from_utf16_lossy(&class).starts_with("SpokeOverlayClass");
            if pid == search.pid && is_spoke && (rect.right - rect.left, rect.bottom - rect.top) == search.size {
                search.found = Some(hwnd);
            }
            BOOL(1)
        }
        let mut search = Search { pid: self.child.id(), size, found: None };
        unsafe {
            EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize)).expect("list windows");
        }
        search.found
    }

    fn is_visible(&self, size: (i32, i32)) -> bool {
        self.window(size).is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd) }.as_bool())
    }

    fn post(&self, size: (i32, i32), msg: u32, wparam: usize, lparam: isize) {
        let hwnd = self.window(size).expect("spoke window");
        unsafe { PostMessageW(Some(hwnd), msg, WPARAM(wparam), LPARAM(lparam)) }.expect("post message");
    }

    fn ui_thread(&self) -> u32 {
        unsafe { GetWindowThreadProcessId(self.window(CONTROLLER).expect("controller"), None) }
    }

    fn while_window_is_busy<T>(&self, action: impl FnOnce() -> T) -> T {
        unsafe {
            let thread = OpenThread(THREAD_SUSPEND_RESUME, false, self.ui_thread()).expect("open UI thread");
            assert_ne!(SuspendThread(thread), u32::MAX);
            let result = action();
            ResumeThread(thread);
            let _ = CloseHandle(thread);
            result
        }
    }

    /// Focus a panel the way a click would, without moving the user's pointer.
    fn focus(&self, size: (i32, i32)) {
        let hwnd = self.window(size).expect("panel");
        unsafe {
            let own = GetCurrentThreadId();
            assert!(AttachThreadInput(own, self.ui_thread(), true).as_bool());
            // Returns the previously active window, which is reported as an error when there was none.
            let _ = SetActiveWindow(hwnd);
            assert_eq!(GetActiveWindow(), hwnd, "panel did not take focus");
            assert!(AttachThreadInput(own, self.ui_thread(), false).as_bool());
        }
    }

    fn click_close(&self, size: (i32, i32)) {
        self.mouse(size, WM_LBUTTONDOWN, true, (size.0 - 24, 24));
    }

    fn mouse(&self, size: (i32, i32), msg: u32, held: bool, (x, y): (i32, i32)) {
        self.post(size, msg, held as usize, ((y << 16) | x) as isize);
    }

    fn position(&self, size: (i32, i32)) -> (i32, i32) {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(self.window(size).expect("panel"), &mut rect) }.expect("panel position");
        (rect.left, rect.top)
    }

    fn is_topmost(&self, size: (i32, i32)) -> bool {
        let style = unsafe { GetWindowLongPtrW(self.window(size).expect("panel"), GWL_EXSTYLE) };
        style as u32 & WS_EX_TOPMOST.0 != 0
    }

    fn quit(mut self) {
        self.post(CONTROLLER, WM_COMMAND, CMD_QUIT, 0);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = self.child.try_wait().expect("query spoke") {
                assert!(status.success(), "spoke did not exit cleanly: {status:?}");
                return;
            }
            assert!(Instant::now() < deadline, "spoke did not quit");
            sleep(Duration::from_millis(20));
        }
    }
}

#[test]
#[ignore = "shows windows on screen"]
fn a_focused_panel_can_be_closed_repeatedly() {
    let mut spoke = Spoke::start();
    for round in 0..10 {
        if !spoke.is_visible(SETTINGS) {
            spoke.post(CONTROLLER, WM_COMMAND, CMD_SETTINGS, 0);
            spoke.wait_for("settings", |s| s.is_visible(SETTINGS));
        }
        spoke.focus(SETTINGS);
        spoke.click_close(SETTINGS);
        spoke.wait_for(&format!("settings to close in round {round}"), |s| !s.is_visible(SETTINGS));
    }
    spoke.quit();
}

#[test]
#[ignore = "shows windows on screen"]
fn messages_arriving_while_the_tray_menu_is_open_are_safe() {
    let mut spoke = Spoke::start();
    spoke.post(CONTROLLER, TRAY_MESSAGE, 0, WM_RBUTTONUP as isize);
    // Long enough for Spoke's one-second timer to fire inside the menu's own message loop.
    sleep(Duration::from_millis(2500));
    spoke.assert_running("the tray menu was open");
    spoke.post(CONTROLLER, WM_CANCELMODE, 0, 0);
    spoke.quit();
}

#[test]
#[ignore = "shows windows on screen"]
fn a_busy_window_does_not_hold_up_the_mouse() {
    let mut spoke = Spoke::start();
    spoke.wait_for("startup", |s| s.window(SETTINGS).is_some());
    sleep(Duration::from_millis(500));

    let mi = MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, ..Default::default() };
    let elapsed = spoke.while_window_is_busy(|| {
        let start = Instant::now();
        send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } });
        start.elapsed()
    });
    assert!(elapsed < Duration::from_millis(100), "a mouse event was held up for {elapsed:?}");
    spoke.quit();
}

#[test]
#[ignore = "shows windows on screen"]
fn a_quick_double_press_does_not_leave_the_wheel_open() {
    let mut spoke = Spoke::start();
    sleep(Duration::from_millis(500));

    let shortcut = spoke.while_window_is_busy(|| {
        drop(HeldShortcut::press());
        HeldShortcut::press()
    });
    spoke.wait_for("the wheel to open", |s| s.is_visible(WHEEL));
    sleep(Duration::from_millis(500));
    drop(shortcut);
    spoke.wait_for("the wheel to close", |s| !s.is_visible(WHEEL));
    spoke.quit();
}

#[test]
#[ignore = "shows windows on screen"]
fn settings_can_be_dragged_and_other_windows_can_cover_it() {
    let mut spoke = Spoke::start();
    if !spoke.is_visible(SETTINGS) {
        spoke.post(CONTROLLER, WM_COMMAND, CMD_SETTINGS, 0);
        spoke.wait_for("settings", |s| s.is_visible(SETTINGS));
    }
    sleep(Duration::from_millis(300));
    assert!(!spoke.is_topmost(SETTINGS), "settings stays above every other window");

    let (left, top) = spoke.position(SETTINGS);
    let moved = (left + 60, top + 30);
    spoke.mouse(SETTINGS, WM_LBUTTONDOWN, true, (300, 20));
    spoke.mouse(SETTINGS, WM_MOUSEMOVE, true, (360, 50));
    spoke.mouse(SETTINGS, WM_LBUTTONUP, false, (300, 20));
    spoke.wait_for("settings to move", |s| s.position(SETTINGS) == moved);

    // Moving the pointer after letting go, and redrawing on a tab click, must not move it again.
    spoke.mouse(SETTINGS, WM_MOUSEMOVE, false, (400, 90));
    spoke.mouse(SETTINGS, WM_LBUTTONDOWN, true, TAB_IN_SETTINGS);
    spoke.mouse(SETTINGS, WM_LBUTTONUP, false, TAB_IN_SETTINGS);
    sleep(Duration::from_millis(300));
    assert_eq!(spoke.position(SETTINGS), moved);

    spoke.click_close(SETTINGS);
    spoke.wait_for("settings to close", |s| !s.is_visible(SETTINGS));
    spoke.quit();
}

#[test]
#[ignore = "shows windows on screen"]
fn opening_spoke_again_shows_the_copy_that_is_running() {
    let mut spoke = Spoke::start();
    spoke.wait_for("startup", |s| s.window(SETTINGS).is_some());
    sleep(Duration::from_millis(500));
    if spoke.is_visible(SETTINGS) {
        spoke.click_close(SETTINGS);
        spoke.wait_for("settings to close", |s| !s.is_visible(SETTINGS));
    }

    let second = Command::new(env!("CARGO_BIN_EXE_spoke")).spawn().expect("start spoke again");
    let mut second = Spoke { child: second };
    let deadline = Instant::now() + Duration::from_secs(5);
    while second.child.try_wait().expect("query the second copy").is_none() {
        assert!(Instant::now() < deadline, "a second copy kept running");
        sleep(Duration::from_millis(20));
    }
    spoke.wait_for("settings", |s| s.is_visible(SETTINGS));
    spoke.quit();
}
