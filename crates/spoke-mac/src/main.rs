#[cfg(any(test, target_os = "macos"))]
mod logic;

fn main() {
    eprintln!("spoke-mac only runs on a Mac.");
}
