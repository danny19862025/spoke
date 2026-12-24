use windows::core::h;
use windows::ApplicationModel::StartupTask;

/// Starts Spoke with Windows, or stops doing so. Windows hides the registry changes of Store apps
/// from itself, so they ask through the task declared in the package.
pub fn set(enabled: bool) {
    // Waiting for the answer on the window thread would freeze it.
    std::thread::spawn(move || {
        if let Err(err) = change(enabled) {
            eprintln!("spoke: could not change the start with Windows: {err}");
        }
    });
}

fn change(enabled: bool) -> windows::core::Result<()> {
    let task = StartupTask::GetAsync(h!("SpokeStartup"))?.join()?;
    if enabled {
        task.RequestEnableAsync()?.join()?;
        Ok(())
    } else {
        task.Disable()
    }
}
