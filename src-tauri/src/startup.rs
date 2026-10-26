use crate::model::{AppError, Result};

#[cfg(windows)]
pub fn apply(_app: &tauri::AppHandle, enabled: bool) -> Result<()> {
    // The upstream auto-launch Windows implementation currently writes an
    // unquoted path. Explicitly quote it so installs in "Workspace Harbor" and
    // other paths containing spaces launch the correct executable at sign-in.
    use windows_registry::CURRENT_USER;
    let key = CURRENT_USER
        .create("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|e| AppError::new("autostart_failed", e))?;
    let name = "Workspace Harbor";
    if enabled {
        let exe = std::env::current_exe().map_err(|e| AppError::new("autostart_failed", e))?;
        let command = format!("\"{}\" --silent", exe.display());
        if key.get_string(name).ok().as_deref() != Some(&command) {
            key.set_string(name, command)
                .map_err(|e| AppError::new("autostart_failed", e))?;
        }
    } else if key.get_string(name).is_ok() {
        key.remove_value(name)
            .map_err(|e| AppError::new("autostart_failed", e))?;
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn apply(app: &tauri::AppHandle, enabled: bool) -> Result<()> {
    use tauri_plugin_autostart::ManagerExt;
    let manager = app.autolaunch();
    if manager.is_enabled().ok() == Some(enabled) {
        return Ok(());
    }
    (if enabled {
        manager.enable()
    } else {
        manager.disable()
    })
    .map_err(|e| AppError::new("autostart_failed", e))
}
