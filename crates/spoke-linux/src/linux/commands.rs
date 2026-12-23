use std::ffi::OsStr;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub fn find_program(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths).map(|dir| dir.join(name)).find(|path| path.is_file())
}

/// Runs a program and returns what it printed, or `None` if it is missing or failed.
pub fn output<S: AsRef<OsStr>>(program: &str, args: &[S]) -> Option<Vec<u8>> {
    let output = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    output.status.success().then_some(output.stdout)
}

/// Starts a program that keeps running on its own.
pub fn start(command: &mut Command) -> bool {
    match command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(mut child) => {
            // Without a wait, every finished program would stay behind as a zombie.
            std::thread::spawn(move || child.wait());
            true
        }
        Err(err) => {
            eprintln!("spoke: could not start {:?}: {err}", command.get_program());
            false
        }
    }
}

/// Starts a program and hands it `input` on stdin.
pub fn feed(program: &str, input: &[u8]) -> bool {
    let Ok(mut child) = Command::new(program).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
    else {
        return false;
    };
    let written = child.stdin.take().is_some_and(|mut stdin| stdin.write_all(input).is_ok());
    std::thread::spawn(move || child.wait());
    written
}
