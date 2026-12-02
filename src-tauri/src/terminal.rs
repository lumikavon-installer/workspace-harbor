use crate::model::{self, AppError, Result, Workspace};
use std::path::{Path, PathBuf};

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            };
            if let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(high * 16 + low);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn local_file_uri(target: &str) -> Option<PathBuf> {
    for prefix in ["vscode://file", "vscode-insiders://file"] {
        if let Some(rest) = target
            .strip_prefix(prefix)
            .filter(|rest| rest.starts_with('/'))
        {
            let path = percent_decode(rest);
            #[cfg(windows)]
            let path = path.trim_start_matches('/').to_owned();
            return Some(PathBuf::from(path));
        }
    }
    None
}

fn remote_parts(target: &str) -> Result<(String, String)> {
    let canonical = target
        .replacen("vscode://vscode-remote/", "vscode-remote://", 1)
        .replacen("vscode-insiders://vscode-remote/", "vscode-remote://", 1);
    let rest = canonical.strip_prefix("vscode-remote://").ok_or_else(|| {
        AppError::new(
            "terminal_unsupported",
            "Only SSH and WSL remote workspaces can open a terminal",
        )
    })?;
    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority.to_owned(), format!("/{path}")),
        None => (rest.to_owned(), String::new()),
    };
    Ok((authority, percent_decode(&path)))
}

fn local_cwd(path: &Path) -> PathBuf {
    if path.is_dir() {
        path.to_owned()
    } else {
        path.parent()
            .map(|p| p.to_owned())
            .unwrap_or_else(|| path.to_owned())
    }
}

fn decode_hex(input: &str) -> Option<Vec<u8>> {
    if !input.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(input.len() / 2);
    let value = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    for pair in input.as_bytes().chunks(2) {
        out.push(value(pair[0])? * 16 + value(pair[1])?);
    }
    Some(out)
}

fn is_encoded_dev_container(value: &str) -> bool {
    let decoded = percent_decode(value);
    if decoded.starts_with('{') {
        return true;
    }
    decode_hex(value).is_some_and(|bytes| bytes.starts_with(b"{"))
}

fn container_shell(path: &str) -> String {
    if path.is_empty() {
        "exec \"${SHELL:-sh}\" -l".to_owned()
    } else {
        format!("cd -- {} && exec \"${{SHELL:-sh}}\" -l", sh_quote(path))
    }
}

pub fn open(workspace: &Workspace) -> Result<()> {
    let target = &workspace.target;
    if model::is_web_target(target) {
        return Err(AppError::new(
            "terminal_unsupported",
            "Web workspaces have no terminal",
        ));
    }
    if let Some(path) = local_file_uri(target) {
        if !path.exists() {
            return Err(AppError::new(
                "path_unavailable",
                path.to_string_lossy().into_owned(),
            ));
        }
        return open_local(&local_cwd(&path));
    }
    if target.contains("://") {
        let (authority, path) = remote_parts(target)?;
        if let Some(host) = authority.strip_prefix("ssh-remote+") {
            return open_ssh(host, &path);
        }
        #[cfg(windows)]
        if let Some(distro) = authority.strip_prefix("wsl+") {
            return open_wsl(distro, &path);
        }
        if let Some(id) = authority.strip_prefix("attached-container+") {
            return open_container(id, &path);
        }
        if let Some(name) = authority.strip_prefix("dev-container+") {
            if !is_encoded_dev_container(name) {
                return open_container(name, &path);
            }
        }
        return Err(AppError::new(
            "terminal_unsupported",
            "Terminal opening is available for local, SSH, WSL and named container workspaces",
        ));
    }
    model::validate_target(target, true)?;
    open_local(&local_cwd(Path::new(target)))
}

#[cfg(windows)]
fn find_on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

#[cfg(windows)]
fn spawn_console(program: &str, args: &[std::ffi::OsString], cwd: Option<&Path>) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new(program);
    command.args(args).creation_flags(0x00000010);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| AppError::new("terminal_failed", format!("{program}: {e}")))
}

#[cfg(windows)]
fn open_local(cwd: &Path) -> Result<()> {
    if let Some(wt) = find_on_path("wt.exe") {
        if std::process::Command::new(wt)
            .arg("-d")
            .arg(cwd)
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }
    let script = format!(
        "Set-Location -LiteralPath '{}'",
        cwd.to_string_lossy().replace('\'', "''")
    );
    spawn_console(
        "powershell.exe",
        &[
            std::ffi::OsString::from("-NoExit"),
            std::ffi::OsString::from("-Command"),
            std::ffi::OsString::from(script),
        ],
        Some(cwd),
    )
}

#[cfg(windows)]
fn open_ssh(host: &str, path: &str) -> Result<()> {
    if host.is_empty() || host.starts_with('-') {
        return Err(AppError::new("invalid_uri", "Invalid SSH host"));
    }
    let command = container_shell(path);
    spawn_console(
        "ssh.exe",
        &[
            std::ffi::OsString::from("-t"),
            std::ffi::OsString::from(host),
            std::ffi::OsString::from(command),
        ],
        None,
    )
}

#[cfg(windows)]
fn open_container(name: &str, path: &str) -> Result<()> {
    if name.is_empty() || name.starts_with('-') {
        return Err(AppError::new("invalid_uri", "Invalid container name"));
    }
    let command = container_shell(path);
    spawn_console(
        "docker.exe",
        &[
            std::ffi::OsString::from("exec"),
            std::ffi::OsString::from("-it"),
            std::ffi::OsString::from(name),
            std::ffi::OsString::from("sh"),
            std::ffi::OsString::from("-lc"),
            std::ffi::OsString::from(command),
        ],
        None,
    )
}

#[cfg(windows)]
fn open_wsl(distro: &str, path: &str) -> Result<()> {
    let mut args = Vec::new();
    if !distro.is_empty() {
        args.push(std::ffi::OsString::from("-d"));
        args.push(std::ffi::OsString::from(distro));
    }
    if !path.is_empty() {
        args.push(std::ffi::OsString::from("--cd"));
        args.push(std::ffi::OsString::from(path));
    }
    spawn_console("wsl.exe", &args, None)
}

#[cfg(not(windows))]
fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(windows)]
fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(not(windows))]
fn terminal_command(argv: Option<&[String]>, cwd: Option<&Path>) -> String {
    let mut command = String::new();
    if let Some(cwd) = cwd {
        command.push_str(&format!("cd {} && ", sh_quote(&cwd.to_string_lossy())));
    }
    match argv {
        Some(argv) if !argv.is_empty() => {
            let quoted: Vec<_> = argv.iter().map(|arg| sh_quote(arg)).collect();
            command.push_str(&quoted.join(" "));
        }
        _ => command.push_str("exec \"${SHELL:-bash}\" -l"),
    }
    command
}

#[cfg(not(windows))]
fn open_local(cwd: &Path) -> Result<()> {
    run_in_terminal(None, Some(cwd))
}

#[cfg(not(windows))]
fn open_ssh(host: &str, path: &str) -> Result<()> {
    if host.is_empty() || host.starts_with('-') {
        return Err(AppError::new("invalid_uri", "Invalid SSH host"));
    }
    let argv = vec![
        "ssh".to_owned(),
        "-t".to_owned(),
        host.to_owned(),
        container_shell(path),
    ];
    run_in_terminal(Some(&argv), None)
}

#[cfg(not(windows))]
fn open_container(name: &str, path: &str) -> Result<()> {
    if name.is_empty() || name.starts_with('-') {
        return Err(AppError::new("invalid_uri", "Invalid container name"));
    }
    let argv = vec![
        "docker".to_owned(),
        "exec".to_owned(),
        "-it".to_owned(),
        name.to_owned(),
        "sh".to_owned(),
        "-lc".to_owned(),
        container_shell(path),
    ];
    run_in_terminal(Some(&argv), None)
}

#[cfg(not(windows))]
fn run_in_terminal(argv: Option<&[String]>, cwd: Option<&Path>) -> Result<()> {
    let command = terminal_command(argv, cwd);
    #[cfg(target_os = "macos")]
    {
        let escaped = command.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "tell application \"Terminal\" to do script \"{escaped}\"\ntell application \"Terminal\" to activate"
        );
        let status = std::process::Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|e| AppError::new("terminal_failed", e))?;
        if !status.success() {
            return Err(AppError::new(
                "terminal_failed",
                "Terminal rejected the command",
            ));
        }
        return Ok(());
    }
    #[cfg(not(target_os = "macos"))]
    {
        let attempts: [(&str, &[&str]); 7] = [
            ("x-terminal-emulator", &["-e", "sh", "-lc"]),
            ("gnome-terminal", &["--", "sh", "-lc"]),
            ("konsole", &["-e", "sh", "-lc"]),
            ("xfce4-terminal", &["-x", "sh", "-lc"]),
            ("alacritty", &["-e", "sh", "-lc"]),
            ("kitty", &["sh", "-lc"]),
            ("xterm", &["-e", "sh", "-lc"]),
        ];
        for (program, prefix) in attempts {
            if std::process::Command::new(program)
                .args(prefix)
                .arg(&command)
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }
        Err(AppError::new(
            "terminal_failed",
            "Install a terminal emulator or configure one in your desktop",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_remote_paths_and_authorities() {
        let (authority, path) =
            remote_parts("vscode://vscode-remote/ssh-remote+MyHost/home/me/My%20App").unwrap();
        assert_eq!(authority, "ssh-remote+MyHost");
        assert_eq!(path, "/home/me/My App");
        let (authority, path) = remote_parts("vscode-remote://wsl+Ubuntu/home/me").unwrap();
        assert_eq!(authority, "wsl+Ubuntu");
        assert_eq!(path, "/home/me");
    }
    #[test]
    fn locates_local_file_uris() {
        #[cfg(windows)]
        assert_eq!(
            local_file_uri("vscode://file/C:/app"),
            Some(PathBuf::from("C:/app"))
        );
        #[cfg(not(windows))]
        assert_eq!(
            local_file_uri("vscode://file/home/me/app"),
            Some(PathBuf::from("/home/me/app"))
        );
    }
    #[test]
    fn distinguishes_named_and_encoded_dev_containers() {
        assert!(!is_encoded_dev_container("my-dev"));
        assert!(is_encoded_dev_container("%7B%22hostPath%22%3A%22%22%7D"));
        assert!(is_encoded_dev_container("7b22686f737450617468223a22227d"));
        assert_eq!(
            container_shell("/home/me/My App"),
            "cd -- '/home/me/My App' && exec \"${SHELL:-sh}\" -l"
        );
    }
}
