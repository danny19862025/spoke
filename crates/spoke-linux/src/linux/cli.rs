use super::app;
use super::ipc::{self, Command};
use std::io::{ErrorKind, Read};
use std::process::ExitCode;

const HELP: &str = "\
Spoke, a radial launcher for the windows you have open.

Usage: spoke [command]

  (none)     Run in the background
  wheel      Open the wheel, starting Spoke first if needed
  commit     Choose the highlighted slice, for a release binding
  settings   Open Settings
  dock       Expand or collapse the side dock
  quit       Stop Spoke
";

pub fn run() -> ExitCode {
    let argument = std::env::args().nth(1);
    let result = match argument.as_deref() {
        None => app::run(None),
        Some("wheel") => send_or_start(Command::Wheel),
        Some("settings") => send_or_start(Command::Settings),
        Some("dock") => send_if_running(Command::Dock),
        Some("commit") => send_if_running(Command::Commit),
        Some("quit") => send_if_running(Command::Quit),
        Some(ipc::RECORD_CLIPBOARD) => record_clipboard(),
        Some("--version" | "-V") => {
            println!("spoke {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--help" | "-h") => {
            print!("{HELP}");
            Ok(())
        }
        Some(other) => {
            eprintln!("spoke: unknown command \"{other}\"\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("spoke: {err}");
            ExitCode::FAILURE
        }
    }
}

fn is_not_running(err: &std::io::Error) -> bool {
    matches!(err.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused)
}

fn send_or_start(command: Command) -> app::Result {
    match ipc::send(&command) {
        Err(err) if is_not_running(&err) => app::run(Some(command)),
        sent => Ok(sent?),
    }
}

fn send_if_running(command: Command) -> app::Result {
    match ipc::send(&command) {
        Err(err) if is_not_running(&err) => Ok(()),
        sent => Ok(sent?),
    }
}

/// `wl-paste --watch` runs this for every copy, with the copied text on stdin.
fn record_clipboard() -> app::Result {
    if std::env::var("CLIPBOARD_STATE").is_ok_and(|state| state != "data") {
        // Password managers mark what they copy as sensitive.
        return Ok(());
    }
    let mut bytes = Vec::new();
    std::io::stdin().take(ipc::MAX_MESSAGE_BYTES).read_to_end(&mut bytes)?;
    send_if_running(Command::RecordClipboard(String::from_utf8_lossy(&bytes).into_owned()))
}
