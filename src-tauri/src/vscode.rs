use crate::model::{self, AppError, Result, Workspace};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use sysinfo::{ProcessesToUpdate, System};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub pid: u32,
    pub title: String,
    pub targets: Vec<String>,
    pub window_id: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub executable: Option<String>,
    pub instances: Vec<Instance>,
    pub platform: String,
    pub activation: String,
}

pub fn command(executable: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(executable);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c
}

fn valid_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if cfg!(windows) {
        matches!(name.as_str(), "code.exe" | "code - insiders.exe")
    } else {
        matches!(name.as_str(), "code" | "code-insiders" | "electron")
    }
}

pub fn find_code(custom: &str) -> Result<PathBuf> {
    if !custom.is_empty() {
        let path = PathBuf::from(custom);
        if !path.is_absolute() || !valid_executable(&path) {
            return Err(AppError::new("invalid_code_path", "Choose the VS Code executable (Code.exe on Windows); shell scripts on Windows are not accepted"));
        }
        return Ok(path);
    }
    let mut candidates = Vec::new();
    #[cfg(windows)]
    {
        for variable in ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(root) = std::env::var_os(variable) {
                let root = PathBuf::from(root);
                for product in ["Microsoft VS Code", "Microsoft VS Code Insiders"] {
                    let exe = if product.ends_with("Insiders") {
                        "Code - Insiders.exe"
                    } else {
                        "Code.exe"
                    };
                    candidates.push(root.join("Programs").join(product).join(exe));
                    candidates.push(root.join(product).join(exe));
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from(
            "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code",
        ));
        if let Some(home) = std::env::var_os("HOME") {
            candidates.push(
                PathBuf::from(home)
                    .join("Applications/Visual Studio Code.app/Contents/Resources/app/bin/code"),
            );
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for p in std::env::split_paths(&paths) {
            #[cfg(windows)]
            {
                candidates.push(p.join("Code.exe"));
                candidates.push(p.join("../Code.exe"));
                candidates.push(p.join("Code - Insiders.exe"));
            }
            #[cfg(not(windows))]
            {
                candidates.push(p.join("code"));
                candidates.push(p.join("code-insiders"));
            }
        }
    }
    #[cfg(target_os = "linux")]
    for p in ["/usr/bin/code", "/usr/local/bin/code", "/snap/bin/code"] {
        candidates.push(PathBuf::from(p));
    }
    candidates
        .into_iter()
        .find(|p| valid_executable(p))
        .ok_or_else(|| {
            AppError::new(
                "code_not_found",
                "Install VS Code or choose its executable in Settings",
            )
        })
}

pub fn instances() -> Vec<Instance> {
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    let mut list = Vec::new();
    for (pid, p) in system.processes() {
        let name = p.name().to_string_lossy().to_lowercase();
        if !["code", "code.exe", "code - insiders.exe", "code-insiders"].contains(&name.as_str()) {
            continue;
        }
        let args: Vec<_> = p
            .cmd()
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        if args
            .iter()
            .any(|s| s.starts_with("--type=") || s == "--ms-enable-electron-run-as-node")
        {
            continue;
        }
        let targets = args
            .iter()
            .filter(|s| {
                s.contains("://")
                    || Path::new(s).is_absolute() && !s.ends_with(".exe") && !s.contains("--")
            })
            .cloned()
            .collect();
        list.push(Instance {
            pid: pid.as_u32(),
            title: String::new(),
            targets,
            window_id: None,
        });
    }
    attach_windows(&mut list);
    // An Electron main process can own several windows. Its command line describes
    // startup, not every window; never copy that target onto multiple windows.
    let counts: std::collections::HashMap<u32, usize> = list
        .iter()
        .filter(|i| i.window_id.is_some())
        .fold(std::collections::HashMap::new(), |mut m, i| {
            *m.entry(i.pid).or_default() += 1;
            m
        });
    for i in &mut list {
        if counts.get(&i.pid).copied().unwrap_or(0) > 1 {
            i.targets.clear();
        }
    }
    let window_pids: std::collections::HashSet<_> = list
        .iter()
        .filter(|i| i.window_id.is_some())
        .map(|i| i.pid)
        .collect();
    list.retain(|i| i.window_id.is_some() || !window_pids.contains(&i.pid));
    list
}

#[cfg(windows)]
fn attach_windows(list: &mut Vec<Instance>) {
    use windows::{
        core::BOOL,
        Win32::{
            Foundation::{HWND, LPARAM},
            UI::WindowsAndMessaging::*,
        },
    };
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<Instance>);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if IsWindowVisible(hwnd).as_bool() && list.iter().any(|x| x.pid == pid) {
            let len = GetWindowTextLengthW(hwnd);
            if len > 0 {
                let mut buf = vec![0u16; len as usize + 1];
                let used = GetWindowTextW(hwnd, &mut buf);
                let title = String::from_utf16_lossy(&buf[..used as usize]);
                if title.contains("Visual Studio Code") {
                    let targets = list
                        .iter()
                        .find(|x| x.pid == pid)
                        .map(|x| x.targets.clone())
                        .unwrap_or_default();
                    list.push(Instance {
                        pid,
                        title,
                        targets,
                        window_id: Some((hwnd.0 as isize).to_string()),
                    });
                }
            }
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(list as *mut _ as isize));
    }
    list.retain(|x| x.window_id.is_some() || !x.targets.is_empty());
}
#[cfg(target_os = "linux")]
fn attach_windows(list: &mut Vec<Instance>) {
    if let Ok(out) = command("wmctrl")
        .args(["-lp"])
        .stdout(Stdio::piped())
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() >= 5 {
                if let Ok(pid) = fields[2].parse::<u32>() {
                    if let Some(instance) = list.iter().find(|x| x.pid == pid).cloned() {
                        list.push(Instance {
                            title: fields[4..].join(" "),
                            window_id: Some(fields[0].into()),
                            ..instance
                        });
                    }
                }
            }
        }
    }
}
#[cfg(target_os = "macos")]
fn attach_windows(list: &mut Vec<Instance>) {
    let processes = list.clone();
    for process in processes {
        let script = format!("tell application \"System Events\" to get name of every window of first process whose unix id is {}", process.pid);
        if let Ok(output) = command("osascript")
            .args(["-e", &script])
            .stdout(Stdio::piped())
            .output()
        {
            for title in String::from_utf8_lossy(&output.stdout)
                .trim()
                .split(", ")
                .filter(|s| !s.is_empty())
            {
                list.push(Instance {
                    title: title.to_owned(),
                    window_id: Some(process.pid.to_string()),
                    ..process.clone()
                });
            }
        }
    }
}

fn activate(instance: &Instance) -> Result<()> {
    #[cfg(windows)]
    {
        use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
        let id = instance
            .window_id
            .as_ref()
            .and_then(|s| s.parse::<isize>().ok())
            .ok_or_else(|| AppError::new("activation_failed", "No matching native window"))?;
        unsafe {
            let hwnd = HWND(id as *mut _);
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            if !SetForegroundWindow(hwnd).as_bool() {
                return Err(AppError::new(
                    "activation_failed",
                    "Windows denied foreground activation",
                ));
            }
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let id = instance.window_id.as_deref().ok_or_else(|| {
            AppError::new(
                "activation_failed",
                "Window ID unavailable (Wayland may restrict activation)",
            )
        })?;
        let status = command("wmctrl")
            .args(["-ia", id])
            .status()
            .map_err(|e| AppError::new("activation_failed", e))?;
        if status.success() {
            Ok(())
        } else {
            Err(AppError::new(
                "activation_failed",
                "wmctrl could not activate window",
            ))
        }
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!("tell application \"System Events\" to set frontmost of first process whose unix id is {} to true", instance.pid);
        let status = command("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|e| AppError::new("activation_failed", e))?;
        if status.success() {
            Ok(())
        } else {
            Err(AppError::new(
                "activation_failed",
                "Allow Automation/Accessibility access in System Settings",
            ))
        }
    }
}

pub fn diagnostics(custom: &str) -> Diagnostics {
    Diagnostics {
        executable: find_code(custom)
            .ok()
            .map(|p| p.to_string_lossy().into_owned()),
        instances: instances(),
        platform: std::env::consts::OS.into(),
        activation: if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        }
        .into(),
    }
}

#[cfg(windows)]
fn cli_script(executable: &Path) -> Result<PathBuf> {
    let root = executable
        .parent()
        .ok_or_else(|| AppError::new("invalid_code_path", "Missing executable parent"))?;
    let direct = root.join("resources/app/out/cli.js");
    if direct.is_file() {
        return Ok(direct);
    }
    // Recent Windows Code installers keep resources under a version-hash
    // directory. Read the launcher only to extract that relative resource path;
    // never execute or interpolate the batch script.
    if let Ok(launcher) = std::fs::read_to_string(root.join("bin/code.cmd")) {
        for part in launcher.split('"') {
            if let Some(relative) = part.strip_prefix("%~dp0..\\") {
                if relative.ends_with("resources\\app\\out\\cli.js")
                    && !relative.contains(['%', '\r', '\n'])
                    && !relative.split('\\').any(|p| p == ".." || p.contains(':'))
                {
                    let candidate = root.join(relative);
                    if candidate.is_file() {
                        return Ok(candidate);
                    }
                }
            }
        }
    }
    Err(AppError::new(
        "invalid_code_path",
        "VS Code CLI resources are missing; repair the installation",
    ))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn resolves_versioned_windows_install_without_executing_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::create_dir_all(root.join("abc123/resources/app/out")).unwrap();
        std::fs::write(root.join("abc123/resources/app/out/cli.js"), "").unwrap();
        std::fs::write(
            root.join("bin/code.cmd"),
            "\"%~dp0..\\Code.exe\" \"%~dp0..\\abc123\\resources\\app\\out\\cli.js\" %*",
        )
        .unwrap();
        assert_eq!(
            cli_script(&root.join("Code.exe")).unwrap(),
            root.join("abc123/resources/app/out/cli.js")
        );
        std::fs::write(
            root.join("bin/code.cmd"),
            "\"%~dp0..\\..\\outside\\resources\\app\\out\\cli.js\"",
        )
        .unwrap();
        assert!(cli_script(&root.join("Code.exe")).is_err());
    }
}

pub fn open(workspace: &Workspace, custom: &str, _same_name_count: usize) -> Result<String> {
    model::validate_target(&workspace.target, true)?;
    let existing = instances();
    let exact = existing.iter().find(|i| {
        i.targets
            .iter()
            .any(|t| model::target_key(t) == model::target_key(&workspace.target))
            && i.window_id.is_some()
    });
    // A basename-only title cannot establish path identity. Let Code resolve
    // those cases, using its own canonical workspace identifiers.
    if let Some(instance) = exact {
        if activate(instance).is_ok() {
            return Ok("activated".into());
        }
    }
    let executable = match find_code(custom) {
        Ok(p) => p,
        Err(e) if custom.is_empty() => {
            // A successful protocol launcher means the OS accepted it, not that a remote connection succeeded.
            protocol_open(&workspace.target).map_err(|p| {
                AppError::new("code_not_found", format!("{}; {}", e.detail, p.detail))
            })?;
            return Ok("protocol_requested".into());
        }
        Err(e) => return Err(e),
    };
    let mut cmd;
    #[cfg(windows)]
    {
        let cli = cli_script(&executable)?;
        cmd = command(&executable);
        cmd.env("ELECTRON_RUN_AS_NODE", "1").arg(cli);
    }
    #[cfg(not(windows))]
    {
        cmd = command(&executable);
    }
    // Never use --new-window: Code can recognize and focus an already opened URI.
    if workspace.target.contains("://") {
        let target = if workspace.target.starts_with("vscode-remote://") {
            workspace.target.clone()
        } else if workspace.target.starts_with("vscode://file/")
            || workspace.target.starts_with("vscode-insiders://file/")
        {
            let u =
                url::Url::parse(&workspace.target).map_err(|e| AppError::new("invalid_uri", e))?;
            format!("file://{}", u.path())
        } else {
            workspace
                .target
                .replacen("vscode://vscode-remote/", "vscode-remote://", 1)
                .replacen("vscode-insiders://vscode-remote/", "vscode-remote://", 1)
        };
        cmd.arg(if target.to_lowercase().ends_with(".code-workspace") {
            "--file-uri"
        } else {
            "--folder-uri"
        })
        .arg(target);
    } else {
        cmd.arg("--").arg(&workspace.target);
    }
    let mut child = cmd
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| AppError::new("launch_failed", e))?;
    let start = std::time::Instant::now();
    loop {
        match child
            .try_wait()
            .map_err(|e| AppError::new("launch_failed", e))?
        {
            Some(status) => {
                if !status.success() {
                    let output = child
                        .wait_with_output()
                        .map_err(|e| AppError::new("launch_failed", e))?;
                    return Err(AppError::new(
                        "launch_failed",
                        String::from_utf8_lossy(&output.stderr)
                            .chars()
                            .take(2000)
                            .collect::<String>(),
                    ));
                }
                break;
            }
            None if start.elapsed() > std::time::Duration::from_secs(20) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(AppError::new(
                    "launch_failed",
                    "VS Code CLI did not acknowledge the request within 20 seconds",
                ));
            }
            None => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
    Ok("opened".into())
}

fn protocol_open(target: &str) -> Result<()> {
    let uri = if target.contains("://") {
        if target.starts_with("vscode-remote://") {
            target.replacen("vscode-remote://", "vscode://vscode-remote/", 1)
        } else {
            target.to_owned()
        }
    } else {
        let file = url::Url::from_file_path(target)
            .map_err(|_| AppError::new("invalid_path", "Cannot encode target as URI"))?;
        format!("vscode://file{}", file.path())
    };
    #[cfg(windows)]
    {
        // ShellExecute uses the registered URL handler, without cmd.exe or shell interpolation.
        use windows::{
            core::PCWSTR,
            Win32::{
                Foundation::HWND, UI::Shell::ShellExecuteW, UI::WindowsAndMessaging::SW_SHOWNORMAL,
            },
        };
        let wide: Vec<u16> = uri.encode_utf16().chain(Some(0)).collect();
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
                "protocol_failed",
                "No working vscode:// protocol handler",
            ));
        }
    }
    #[cfg(not(windows))]
    {
        let program = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let status = command(program)
            .arg(&uri)
            .status()
            .map_err(|e| AppError::new("protocol_failed", e))?;
        if !status.success() {
            return Err(AppError::new(
                "protocol_failed",
                "Protocol launcher rejected URL",
            ));
        }
    }
    Ok(())
}
