use spoke_core::config::{ModifierChord, MouseTrigger};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT,
    VK_RWIN, VK_RIGHT, VK_SPACE, VK_UP, VK_LEFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
    WM_XBUTTONUP,
};

pub const WM_SPOKE_WHEEL_OPEN: u32 = WM_APP + 1;
pub const WM_SPOKE_WHEEL_COMMIT: u32 = WM_APP + 2;
pub const WM_SPOKE_WHEEL_CANCEL: u32 = WM_APP + 3;
pub const WM_SPOKE_WHEEL_MOVE: u32 = WM_APP + 4;
pub const WM_SPOKE_WHEEL_DIGIT: u32 = WM_APP + 5;
pub const WM_SPOKE_MEDIA_SPACE: u32 = WM_APP + 6;
pub const WM_SPOKE_MEDIA_PREV: u32 = WM_APP + 7;
pub const WM_SPOKE_MEDIA_NEXT: u32 = WM_APP + 8;
pub const WM_SPOKE_MEDIA_VOL: u32 = WM_APP + 9;
pub const WM_SPOKE_COLOR_CLICK: u32 = WM_APP + 10;
pub const WM_SPOKE_WHEEL_LUP: u32 = WM_APP + 11;

#[derive(Default)]
struct HookConfigState {
    chord: ModifierChord,
    mouse_trigger: MouseTrigger,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    opened_by_mouse: bool,
}

static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
static WHEEL_OPEN: AtomicBool = AtomicBool::new(false);
static COLOR_PICKING: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<HookConfigState> = Mutex::new(HookConfigState {
    chord: ModifierChord {
        ctrl: true,
        alt: true,
        shift: false,
        win: false,
    },
    mouse_trigger: MouseTrigger::ThumbBack,
    ctrl: false,
    alt: false,
    shift: false,
    win: false,
    opened_by_mouse: false,
});

/// Windows holds back every mouse and key event until the thread that installed the hook answers,
/// so the hooks run on their own thread where drawing and file access cannot delay them.
pub struct GlobalHooks {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl GlobalHooks {
    pub fn install(target_hwnd: HWND, chord: ModifierChord, mouse_trigger: MouseTrigger) -> Self {
        TARGET_HWND.store(target_hwnd.0 as isize, Ordering::SeqCst);
        {
            let mut st = STATE.lock();
            st.chord = chord;
            st.mouse_trigger = mouse_trigger;
        }
        let (ready, started) = mpsc::channel();
        let thread = std::thread::spawn(move || run_hooks(&ready));
        let thread_id = started.recv().expect("hook thread started");
        Self { thread_id, thread: Some(thread) }
    }

    pub fn update_triggers(chord: ModifierChord, mouse_trigger: MouseTrigger) {
        let mut st = STATE.lock();
        st.chord = chord;
        st.mouse_trigger = mouse_trigger;
    }

    pub fn set_wheel_open(open: bool) {
        WHEEL_OPEN.store(open, Ordering::SeqCst);
        if !open {
            STATE.lock().opened_by_mouse = false;
        }
    }

    pub fn set_color_picking(active: bool) {
        COLOR_PICKING.store(active, Ordering::SeqCst);
    }
}

impl Drop for GlobalHooks {
    fn drop(&mut self) {
        let asked = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let (Ok(()), Some(thread)) = (asked, self.thread.take()) {
            let _ = thread.join();
        }
    }
}

fn run_hooks(ready: &mpsc::Sender<u32>) {
    unsafe {
        let mut msg = MSG::default();
        // The first peek creates this thread's message queue, which the stop message needs.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);

        let hmod = GetModuleHandleW(None).ok().map(Into::into);
        let hooks = [
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), hmod, 0),
            SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0),
        ];
        let _ = ready.send(GetCurrentThreadId());

        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
        for hook in hooks.into_iter().flatten() {
            let _ = UnhookWindowsHookEx(hook);
        }
    }
}

fn post(msg: u32, wparam: usize, lparam: isize) {
    let raw = TARGET_HWND.load(Ordering::Relaxed);
    if raw != 0 {
        let hwnd = HWND(raw as *mut std::ffi::c_void);
        unsafe {
            let _ = PostMessageW(Some(hwnd), msg, WPARAM(wparam), LPARAM(lparam));
        }
    }
}

unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let vk = kb.vkCode as u16;
        let is_down = wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN;
        let is_up = wparam.0 as u32 == WM_KEYUP || wparam.0 as u32 == WM_SYSKEYUP;

        let mut st = STATE.lock();
        let mut mod_changed = false;
        if vk == VK_LCONTROL.0 || vk == VK_RCONTROL.0 {
            st.ctrl = is_down;
            mod_changed = true;
        } else if vk == VK_LMENU.0 || vk == VK_RMENU.0 {
            st.alt = is_down;
            mod_changed = true;
        } else if vk == VK_LSHIFT.0 || vk == VK_RSHIFT.0 {
            st.shift = is_down;
            mod_changed = true;
        } else if vk == VK_LWIN.0 || vk == VK_RWIN.0 {
            st.win = is_down;
            mod_changed = true;
        }

        let open = WHEEL_OPEN.load(Ordering::Relaxed);
        if mod_changed {
            if !open && is_down && st.chord.matches(st.ctrl, st.alt, st.shift, st.win) {
                st.opened_by_mouse = false;
                WHEEL_OPEN.store(true, Ordering::SeqCst);
                drop(st);
                post(WM_SPOKE_WHEEL_OPEN, 0, 0);
                return unsafe { CallNextHookEx(None, code, wparam, lparam) };
            } else if open && is_up && !st.opened_by_mouse && !st.chord.is_held(st.ctrl, st.alt, st.shift, st.win) {
                WHEEL_OPEN.store(false, Ordering::SeqCst);
                drop(st);
                post(WM_SPOKE_WHEEL_COMMIT, 0, 0);
                return unsafe { CallNextHookEx(None, code, wparam, lparam) };
            }
        }
        drop(st);

        if open && is_down {
            if (0x31..=0x39).contains(&vk) {
                let digit = (vk - 0x30) as usize;
                WHEEL_OPEN.store(false, Ordering::SeqCst);
                post(WM_SPOKE_WHEEL_DIGIT, digit, 0);
                return LRESULT(1);
            }
            if vk == VK_ESCAPE.0 {
                WHEEL_OPEN.store(false, Ordering::SeqCst);
                post(WM_SPOKE_WHEEL_CANCEL, 0, 0);
                return LRESULT(1);
            }
            if vk == VK_SPACE.0 {
                post(WM_SPOKE_MEDIA_SPACE, 0, 0);
                return LRESULT(1);
            }
            if vk == VK_LEFT.0 {
                post(WM_SPOKE_MEDIA_PREV, 0, 0);
                return LRESULT(1);
            }
            if vk == VK_RIGHT.0 {
                post(WM_SPOKE_MEDIA_NEXT, 0, 0);
                return LRESULT(1);
            }
            if vk == VK_UP.0 {
                post(WM_SPOKE_MEDIA_VOL, 1, 0);
                return LRESULT(1);
            }
            if vk == VK_DOWN.0 {
                post(WM_SPOKE_MEDIA_VOL, 0, 0);
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let ms = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let msg = wparam.0 as u32;

        if COLOR_PICKING.load(Ordering::Relaxed) && msg == WM_LBUTTONDOWN {
            COLOR_PICKING.store(false, Ordering::SeqCst);
            post(WM_SPOKE_COLOR_CLICK, 0, 0);
            return LRESULT(1);
        }

        if msg == WM_XBUTTONDOWN || msg == WM_XBUTTONUP {
            let xbutton = (ms.mouseData >> 16) as u16;
            let mut st = STATE.lock();
            let matches_btn = matches!(
                (st.mouse_trigger, xbutton),
                (MouseTrigger::ThumbBack, 1) | (MouseTrigger::ThumbForward, 2)
            );
            if matches_btn {
                if msg == WM_XBUTTONDOWN && !WHEEL_OPEN.load(Ordering::Relaxed) {
                    st.opened_by_mouse = true;
                    WHEEL_OPEN.store(true, Ordering::SeqCst);
                    drop(st);
                    post(WM_SPOKE_WHEEL_OPEN, 0, 0);
                    return LRESULT(1);
                } else if msg == WM_XBUTTONUP && WHEEL_OPEN.load(Ordering::Relaxed) && st.opened_by_mouse {
                    st.opened_by_mouse = false;
                    WHEEL_OPEN.store(false, Ordering::SeqCst);
                    drop(st);
                    post(WM_SPOKE_WHEEL_COMMIT, 0, 0);
                    return LRESULT(1);
                }
            }
        }

        if WHEEL_OPEN.load(Ordering::Relaxed) {
            match msg {
                WM_MOUSEMOVE => {
                    let packed = ((ms.pt.y as i16 as u16 as usize) << 16)
                        | (ms.pt.x as i16 as u16 as usize);
                    post(WM_SPOKE_WHEEL_MOVE, packed, 0);
                }
                WM_MOUSEWHEEL => {
                    let delta = (ms.mouseData >> 16) as i16;
                    post(WM_SPOKE_MEDIA_VOL, if delta > 0 { 1 } else { 0 }, 0);
                    return LRESULT(1);
                }
                WM_LBUTTONUP => {
                    post(WM_SPOKE_WHEEL_LUP, 0, 0);
                }
                _ => {}
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
