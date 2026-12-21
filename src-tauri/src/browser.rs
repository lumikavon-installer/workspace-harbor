use crate::model::{AppError, Result};
use std::path::PathBuf;

pub fn validate_custom(custom: &str) -> Result<()> {
    if custom.is_empty() {
        return Ok(());
    }
    let path = PathBuf::from(custom);
    if !path.is_absolute() || !path.is_file() {
        return Err(AppError::new(
            "invalid_browser_path",
            "Choose an absolute browser executable path",
        ));
    }
    Ok(())
}

#[cfg(any(windows, target_os = "linux"))]
fn find_on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn detect() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    #[cfg(windows)]
    {
        for variable in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Some(root) = std::env::var_os(variable) {
                candidates.push(
                    PathBuf::from(root)
                        .join("Google")
                        .join("Chrome")
                        .join("Application")
                        .join("chrome.exe"),
                );
            }
        }
        for name in ["chrome.exe", "chromium.exe"] {
            if let Some(path) = find_on_path(name) {
                candidates.push(path);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from(
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        ));
        if let Some(home) = std::env::var_os("HOME") {
            candidates.push(
                PathBuf::from(home)
                    .join("Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
            );
        }
    }
    #[cfg(target_os = "linux")]
    {
        for name in [
            "google-chrome",
            "google-chrome-stable",
            "chromium",
            "chromium-browser",
        ] {
            if let Some(path) = find_on_path(name) {
                candidates.push(path);
            }
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn default_open(url: &str) -> Result<()> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::{
            core::PCWSTR,
            Win32::{
                Foundation::HWND, UI::Shell::ShellExecuteW, UI::WindowsAndMessaging::SW_SHOWNORMAL,
            },
        };
        let wide: Vec<u16> = OsStr::new(url).encode_wide().chain(Some(0)).collect();
        let result = unsafe {
            ShellExecuteW(
                Some(HWND::default()),
                PCWSTR::null(),
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if result.0 as isize <= 32 {
            return Err(AppError::new(
                "browser_failed",
                "The system did not accept the browser request",
            ));
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        crate::vscode::command("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| AppError::new("browser_failed", e))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        crate::vscode::command("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| AppError::new("browser_failed", e))
    }
}

pub fn open(url: &str, custom: &str) -> Result<String> {
    validate_custom(custom)?;
    let browser = if custom.is_empty() {
        detect()
    } else {
        Some(PathBuf::from(custom))
    };
    if let Some(executable) = browser {
        match crate::vscode::command(&executable).arg(url).spawn() {
            Ok(_) => return Ok("browser_opened".into()),
            Err(e) if custom.is_empty() => {
                log::warn!("Chrome launch failed, using default browser: {e}");
            }
            Err(e) => {
                return Err(AppError::new(
                    "browser_failed",
                    format!("{}: {e}", executable.display()),
                ))
            }
        }
    }
    default_open(url)?;
    Ok("browser_opened".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    #[test]
    fn rejects_relative_custom_paths() {
        assert!(validate_custom("chrome.exe").is_err());
        assert!(validate_custom("").is_ok());
    }
    #[test]
    fn a_missing_custom_path_is_not_silently_ignored() {
        let dir = tempfile::tempdir().unwrap();
        assert!(validate_custom(&dir.path().join("missing.exe").to_string_lossy()).is_err());
    }
    #[test]
    fn absolute_file_is_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("browser.exe");
        std::fs::write(&file, b"").unwrap();
        assert!(validate_custom(&file.to_string_lossy()).is_ok());
        assert!(Path::new(&file).is_file());
    }
}
