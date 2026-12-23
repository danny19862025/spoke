use crate::app::SpokeApp;
use std::cell::RefCell;
use std::collections::VecDeque;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::HDROP;

pub enum Event {
    Custom { msg: u32, wparam: usize, lparam: isize },
    TrayCommand(usize),
    Click { hwnd: HWND, x: f32, y: f32 },
    PointerMoved { hwnd: HWND, x: i32, y: i32, button_held: bool },
    ButtonReleased,
    Char { hwnd: HWND, ch: char },
    Deactivated(HWND),
    FilesDropped { hwnd: HWND, hdrop: HDROP },
    ClipboardChanged,
    SecondTick,
}

thread_local! {
    static APP: RefCell<Option<SpokeApp>> = const { RefCell::new(None) };
    static PENDING: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

pub fn install_app(app: SpokeApp) {
    APP.set(Some(app));
}

pub fn remove_app() {
    // `take` ends the borrow before the windows are destroyed, which sends more messages.
    drop(APP.take());
}

/// Windows calls `wnd_proc` again from inside calls such as `ShowWindow`, while the app is already
/// handling an event. Those nested events wait here until the current one is finished.
pub fn dispatch(event: Event) {
    PENDING.with_borrow_mut(|pending| pending.push_back(event));
    APP.with(|cell| {
        let Ok(mut app) = cell.try_borrow_mut() else {
            return;
        };
        while let Some(event) = PENDING.with_borrow_mut(VecDeque::pop_front) {
            if let Some(app) = app.as_mut() {
                handle(app, event);
            }
        }
    });
}

fn handle(app: &mut SpokeApp, event: Event) {
    match event {
        Event::Custom { msg, wparam, lparam } => app.handle_custom_msg(msg, wparam, lparam),
        Event::TrayCommand(cmd) => app.handle_tray_command(cmd),
        Event::Click { hwnd, x, y } => app.handle_panel_click(hwnd, x, y),
        Event::PointerMoved { hwnd, x, y, button_held } => {
            app.handle_pointer_move(hwnd, x, y, button_held);
        }
        Event::ButtonReleased => {
            app.wheel_state.dragging_volume = false;
            app.end_panel_drag();
        }
        Event::Char { hwnd, ch } => app.handle_char_input(hwnd, ch),
        Event::Deactivated(hwnd) => app.handle_window_deactivate(hwnd),
        Event::FilesDropped { hwnd, hdrop } => app.handle_drop_files(hwnd, hdrop),
        Event::ClipboardChanged => app.handle_clipboard_update(),
        Event::SecondTick => app.handle_second_tick(),
    }
}
