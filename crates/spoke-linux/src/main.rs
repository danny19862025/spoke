#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    linux::cli::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("spoke-linux only runs on Linux. On Windows, build spoke-win.");
}
