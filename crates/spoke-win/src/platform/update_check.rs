use spoke_core::update::{check, UpdateStatus};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// Checks on its own thread, because GitHub can take seconds to answer.
pub fn start() -> Receiver<UpdateStatus> {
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
