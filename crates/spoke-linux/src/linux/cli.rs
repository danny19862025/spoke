use super::app;
use super::hyprland::{self, Hyprland, Installed, Shortcut};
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
  shortcut   Show the shortcut, or change it: spoke shortcut \"SUPER + grave\"
  setup      Add the shortcut and the start at login to Hyprland,
             or take them out again: spoke setup --remove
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
        Some("setup") => set_up(std::env::args().nth(2).as_deref()),
        Some("shortcut") => shortcut(&std::env::args().skip(2).collect::<Vec<_>>().join(" ")),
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

fn hyprland() -> std::result::Result<Hyprland, &'static str> {
    Hyprland::find().ok_or("no Hyprland config found. For other desktops, see https://github.com/danny19862025/spoke#set-a-shortcut")
}

fn set_up(option: Option<&str>) -> app::Result {
    match option {
        None => {}
        Some("--remove") => return Ok(hyprland()?.uninstall()?),
        Some(other) => return Err(format!("unknown option \"{other}\"").into()),
    }
    match hyprland()?.install(&hyprland::program())? {
        Installed::Ready(setup) => {
            println!("Open the wheel with {}. Change it in Spoke's settings, or with: spoke shortcut \"SUPER + grave\"", setup.shortcut);
        }
        Installed::ByHand(file) => println!("Kept your own shortcut in {}", file.display()),
    }
    Ok(())
}

fn shortcut(keys: &str) -> app::Result {
    let config = hyprland()?;
    if keys.is_empty() {
        println!("{}", config.current().ok_or("no shortcut is set. Add one with: spoke setup")?.shortcut);
        return Ok(());
    }
    let shortcut = Shortcut::parse(keys)?;
    config.change_shortcut(shortcut.clone(), &hyprland::program())?;
    println!("Open the wheel with {shortcut}.");
    Ok(())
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
