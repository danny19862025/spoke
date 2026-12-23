use super::commands;
use spoke_core::platform::SystemAction;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const GNOME_SETTINGS: &str = "gnome-control-center";
const PPM_DEPTH_FIELD: &str = "255\n";
const HELPER_START_TIME: Duration = Duration::from_millis(100);
const OVERLAY_FADE_TIME: Duration = Duration::from_millis(80);

/// The programs that can do each job, best first. Each is a command and its arguments.
fn candidates(action: SystemAction) -> &'static [&'static [&'static str]] {
    match action {
        SystemAction::SystemSettings => &[&[GNOME_SETTINGS], &["systemsettings"], &["cosmic-settings"], &["nwg-look"]],
        SystemAction::Lock => &[&["hyprlock"], &["swaylock"], &["loginctl", "lock-session"]],
        SystemAction::PowerSleep => &[&["wlogout"], &["nwg-bar"], &["wleave"]],
        SystemAction::Display => &[&["nwg-displays"], &["wdisplays"], &["hyprmon"]],
        SystemAction::Sound => &[&["pavucontrol"], &["pwvucontrol"], &["pavucontrol-qt"]],
        SystemAction::Bluetooth => &[&["blueman-manager"], &["overskride"], &["blueberry"]],
        SystemAction::Wifi => &[&["nm-connection-editor"], &["iwgtk"], &["networkmanager_dmenu"], &[GNOME_SETTINGS, "wifi"]],
    }
}

fn settings_command(command: &[&str]) -> Command {
    let mut process = Command::new(command[0]);
    process.args(&command[1..]);
    if command[0] == GNOME_SETTINGS {
        // It quits at once on any other desktop, although most of its pages work there.
        process.env("XDG_CURRENT_DESKTOP", "GNOME");
    }
    process
}

pub fn notify(title: &str, body: &str) {
    let args = [
        "--user", "--quiet", "call", "--", "org.freedesktop.Notifications", "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "Spoke", "0", "spoke", title, body, "0", "0", "-1",
    ];
    if commands::output("busctl", &args).is_none() {
        eprintln!("spoke: {title}: {body}");
    }
}

pub fn run_action(action: SystemAction) {
    let options = candidates(action);
    let installed = options.iter().find(|command| commands::find_program(command[0]).is_some());
    match installed {
        Some(command) => {
            commands::start(&mut settings_command(command));
        }
        None => {
            let names: Vec<&str> = options.iter().map(|command| command[0]).collect();
            notify(&format!("{} is not available", action.label()), &format!("Install one of: {}", names.join(", ")));
        }
    }
}

pub fn launch(shell_command: &str) {
    commands::start(Command::new("sh").args(["-c", shell_command]).process_group(0));
}

/// Opens a file or a web address in the app the user chose for it.
pub fn open(target: impl AsRef<std::ffi::OsStr>) {
    commands::start(Command::new("xdg-open").arg(target));
}

pub fn copy_text(text: &str) {
    if !commands::feed("wl-copy", text.as_bytes()) {
        notify("Could not copy", "Install wl-clipboard to use the clipboard.");
    }
}

/// A helper program that must not outlive Spoke.
fn start_helper(command: &mut Command) -> Option<Child> {
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: runs between fork and exec, and only makes one async-signal-safe system call.
    unsafe {
        command.pre_exec(|| {
            rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::TERM)).map_err(Into::into)
        });
    }
    command.spawn().ok()
}

pub fn watch_clipboard() -> Option<Child> {
    let spoke = std::env::current_exe().ok()?;
    start_helper(Command::new("wl-paste").args(["--type", "text", "--watch"]).arg(spoke).arg(super::ipc::RECORD_CLIPBOARD))
}

/// Keeps the screen on and the computer awake until the returned process is stopped.
pub fn keep_awake() -> Option<Child> {
    let what = ["--what=idle:sleep", "--who=Spoke", "--why=Caffeine is on", "sleep", "infinity"];
    let mut helper = start_helper(Command::new("systemd-inhibit").args(what))?;
    // It exits straight away when the session has no login manager to ask.
    std::thread::sleep(HELPER_START_TIME);
    matches!(helper.try_wait(), Ok(None)).then_some(helper)
}

fn select_with_slurp(args: &[&str]) -> Option<String> {
    let area = commands::output("slurp", args)?;
    // Its outline can still be on screen for a moment after it exits.
    std::thread::sleep(OVERLAY_FADE_TIME);
    Some(String::from_utf8_lossy(&area).trim().to_string())
}

fn missing_capture_tools() -> bool {
    let missing = commands::find_program("grim").is_none() || commands::find_program("slurp").is_none();
    if missing {
        notify("Could not capture the screen", "Install grim and slurp.");
    }
    missing
}

/// Splits a binary PPM image into its width and its RGB bytes.
fn parse_ppm(image: &[u8]) -> Option<(usize, &[u8])> {
    let mut fields = image.splitn(4, |byte| byte.is_ascii_whitespace());
    let is_ppm = fields.next()? == b"P6";
    let width = std::str::from_utf8(fields.next()?).ok()?.parse().ok()?;
    let _height = fields.next()?;
    let (_depth, pixels) = fields.next()?.split_at_checked(PPM_DEPTH_FIELD.len())?;
    is_ppm.then_some((width, pixels))
}

/// Lets the user click a point and returns its color. Blocks until they do. The screen is captured
/// first, because the pointer and the selection would otherwise cover the point. `origin` is the top
/// left corner of all the screens together.
pub fn pick_color(origin: (i32, i32)) -> Option<(u8, u8, u8)> {
    if missing_capture_tools() {
        return None;
    }
    let image = commands::output("grim", &["-s", "1", "-t", "ppm", "-"])?;
    let point = select_with_slurp(&["-p", "-b", "00000000"])?;
    let (x, y) = point.split_whitespace().next()?.split_once(',')?;
    let column = usize::try_from(x.parse::<i32>().ok()? - origin.0).ok()?;
    let row = usize::try_from(y.parse::<i32>().ok()? - origin.1).ok()?;
    let (width, pixels) = parse_ppm(&image)?;
    match pixels.get((row * width + column) * 3..)? {
        [r, g, b, ..] => Some((*r, *g, *b)),
        _ => None,
    }
}

/// Lets the user drag over an area and saves it. Blocks until they do.
pub fn capture_area() -> Option<PathBuf> {
    if missing_capture_tools() {
        return None;
    }
    let area = select_with_slurp(&[])?;
    let folder = dirs::picture_dir().or_else(|| Some(dirs::home_dir()?.join("Pictures")))?.join("Spoke Screenshots");
    std::fs::create_dir_all(&folder).ok()?;
    let path = folder.join(format!("spoke-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    commands::output("grim", &["-g".as_ref(), area.as_ref(), path.as_os_str()])?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnome_settings_is_told_it_runs_on_gnome() {
        let desktop = |command: &[&str]| {
            let process = settings_command(command);
            process.get_envs().find(|(name, _)| *name == "XDG_CURRENT_DESKTOP").and_then(|(_, value)| value.map(|v| v.to_owned()))
        };
        assert_eq!(desktop(&["gnome-control-center", "wifi"]), Some("GNOME".into()));
        assert_eq!(desktop(&["systemsettings"]), None);
    }

    #[test]
    fn reads_a_ppm_even_when_a_pixel_looks_like_whitespace() {
        let image = b"P6\n2 1\n255\n\x0a\x20\x09\x01\x02\x03";
        assert_eq!(parse_ppm(image), Some((2, &b"\x0a\x20\x09\x01\x02\x03"[..])));
        assert_eq!(parse_ppm(b"P5\n2 1\n255\nabc"), None);
        assert_eq!(parse_ppm(b""), None);
    }
}
