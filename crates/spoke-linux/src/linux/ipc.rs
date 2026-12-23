use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

pub const MAX_MESSAGE_BYTES: u64 = 64 * 1024;
pub const RECORD_CLIPBOARD: &str = "record-clipboard";
const READ_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Wheel,
    Commit,
    Settings,
    Dock,
    Quit,
    RecordClipboard(String),
}

impl Command {
    fn encode(&self) -> String {
        match self {
            Command::Wheel => "wheel".into(),
            Command::Commit => "commit".into(),
            Command::Settings => "settings".into(),
            Command::Dock => "dock".into(),
            Command::Quit => "quit".into(),
            Command::RecordClipboard(text) => format!("{RECORD_CLIPBOARD}\n{text}"),
        }
    }

    fn decode(message: &str) -> Option<Self> {
        match message {
            "wheel" => Some(Command::Wheel),
            "commit" => Some(Command::Commit),
            "settings" => Some(Command::Settings),
            "dock" => Some(Command::Dock),
            "quit" => Some(Command::Quit),
            _ => {
                let (name, text) = message.split_once('\n')?;
                (name == RECORD_CLIPBOARD).then(|| Command::RecordClipboard(text.to_string()))
            }
        }
    }
}

/// One socket per Wayland session, so a nested or second session gets its own Spoke.
fn socket_path() -> io::Result<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is not set. Start Spoke from your desktop session."))?;
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    Ok(PathBuf::from(dir).join(format!("spoke-{}.sock", display.replace('/', "-"))))
}

pub fn send(command: &Command) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket_path()?)?;
    stream.write_all(command.encode().as_bytes())?;
    stream.shutdown(Shutdown::Write)
}

/// Returns `None` when another Spoke already answers on the socket.
pub fn listen() -> io::Result<Option<UnixListener>> {
    let path = socket_path()?;
    match UnixStream::connect(&path) {
        Ok(_) => return Ok(None),
        Err(err) if err.kind() == ErrorKind::ConnectionRefused => std::fs::remove_file(&path)?,
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    Ok(Some(listener))
}

pub fn receive(stream: UnixStream) -> Option<Command> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(READ_TIMEOUT)).ok()?;
    let mut message = Vec::new();
    stream.take(MAX_MESSAGE_BYTES * 2).read_to_end(&mut message).ok()?;
    Command::decode(&String::from_utf8_lossy(&message))
}

pub fn remove_socket() {
    if let Ok(path) = socket_path() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_survive_the_socket() {
        let copied = Command::RecordClipboard("two\nlines".into());
        for command in [Command::Wheel, Command::Commit, Command::Settings, Command::Dock, Command::Quit, copied] {
            assert_eq!(Command::decode(&command.encode()), Some(command));
        }
        assert_eq!(Command::decode(""), None);
        assert_eq!(Command::decode("wheel\nextra"), None);
    }
}
