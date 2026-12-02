use crate::assistant;
use crate::model::{AppError, Config, Result, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};

#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(windows)]
use uds_windows::{UnixListener, UnixStream};

const MAX_FRAME: u64 = 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug)]
pub struct AgentPaths {
    pub socket: PathBuf,
    pub token: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct AgentRequest {
    token: String,
    command: String,
    #[serde(default)]
    args: Value,
}

#[derive(Serialize, Deserialize)]
struct AgentResponse {
    ok: bool,
    #[serde(default)]
    data: Value,
    #[serde(default)]
    error: Option<AgentError>,
}

#[derive(Serialize, Deserialize)]
struct AgentError {
    code: String,
    detail: String,
}

pub struct Server {
    stop: Arc<AtomicBool>,
    join: Mutex<Option<JoinHandle<()>>>,
    registration: Mutex<Option<JoinHandle<()>>>,
    socket: PathBuf,
    token: PathBuf,
}

impl Server {
    pub fn start(app: AppHandle) -> Result<Self> {
        let paths = paths()?;
        if let Some(parent) = paths.socket.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| AppError::new("agent_failed", format!("{}: {e}", parent.display())))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
            }
        }
        let listener = bind_socket(&paths.socket)?;
        listener
            .set_nonblocking(true)
            .map_err(|e| AppError::new("agent_failed", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&paths.socket, fs::Permissions::from_mode(0o600));
        }
        let token = new_token();
        write_token(&paths.token, &token)?;
        let stop = Arc::new(AtomicBool::new(false));
        let registration =
            crate::config_sync::start_registration(paths.socket.clone(), stop.clone());
        let stop_flag = stop.clone();
        let socket = paths.socket.clone();
        let token = Arc::new(token);
        let join = thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if configure_stream(&stream).is_err() {
                            continue;
                        }
                        let app = app.clone();
                        let token = token.clone();
                        thread::spawn(move || {
                            let _ = handle_stream(stream, &app, &token);
                        });
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(100));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(200)),
                }
            }
            let _ = fs::remove_file(&socket);
        });
        Ok(Self {
            stop,
            join: Mutex::new(Some(join)),
            registration: Mutex::new(Some(registration)),
            socket: paths.socket,
            token: paths.token,
        })
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(mut registration) = self.registration.lock() {
            if let Some(registration) = registration.take() {
                registration.thread().unpark();
                let _ = registration.join();
            }
        }
        if let Ok(mut join) = self.join.lock() {
            if let Some(join) = join.take() {
                let _ = join.join();
            }
        }
        let _ = fs::remove_file(&self.socket);
        let _ = fs::remove_file(&self.token);
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

fn home() -> Result<PathBuf> {
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    home.map(PathBuf::from)
        .ok_or_else(|| AppError::new("agent_failed", "The home directory is unavailable"))
}

fn short_user_tag() -> String {
    let source = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .or_else(|_| std::env::var("USERPROFILE"))
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in source.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    format!("{hash:016x}")
}

pub fn paths() -> Result<AgentPaths> {
    let configured = home()?.join(".config").join("workspace-harbor");
    let mut socket = configured.join("agent.sock");
    if socket.to_string_lossy().len() > 100 {
        let temp = std::env::temp_dir();
        socket = temp
            .canonicalize()
            .unwrap_or(temp)
            .join(format!("workspace-harbor-{}", short_user_tag()))
            .join("agent.sock");
    }
    let token = socket.with_file_name("agent.token");
    Ok(AgentPaths { socket, token })
}

fn bind_socket(path: &Path) -> Result<UnixListener> {
    if path.exists() && UnixStream::connect(path).is_ok() {
        return Err(AppError::new(
            "agent_in_use",
            "Another Workspace Harbor agent is already listening",
        ));
    }
    let _ = fs::remove_file(path);
    UnixListener::bind(path).map_err(|e| AppError::new("agent_failed", e))
}

fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn write_token(path: &Path, token: &str) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut file = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| AppError::new("agent_failed", e))?;
        file.write_all(token.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| AppError::new("agent_failed", e))?;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        Ok(())
    }
    #[cfg(not(unix))]
    {
        fs::write(path, token).map_err(|e| AppError::new("agent_failed", e))
    }
}

fn read_token(path: &Path) -> Result<String> {
    let token = fs::read_to_string(path)
        .map_err(|e| {
            AppError::new(
                "agent_unavailable",
                format!(
                    "Workspace Harbor is not running (token unavailable at {}): {e}",
                    path.display()
                ),
            )
        })?
        .trim()
        .to_owned();
    if token.len() < 32 {
        return Err(AppError::new(
            "agent_unavailable",
            "The Workspace Harbor agent token is invalid",
        ));
    }
    Ok(token)
}

pub(crate) fn configure_stream(stream: &UnixStream) -> std::io::Result<()> {
    // Winsock accept inherits the listener's nonblocking mode.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(CONNECT_TIMEOUT))?;
    stream.set_write_timeout(Some(CONNECT_TIMEOUT))
}

fn handle_stream(stream: UnixStream, app: &AppHandle, token: &str) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader
        .by_ref()
        .take(MAX_FRAME)
        .read_line(&mut line)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    if line.trim_end().ends_with(" HTTP/1.1") || line.trim_end().ends_with(" HTTP/1.0") {
        return crate::config_sync::handle_http(reader, stream, &line, |method, body| {
            crate::config_sync::dispatch(app, method, body)
        });
    }
    let response = match serde_json::from_str::<AgentRequest>(line.trim()) {
        Ok(request) if request.token == token => {
            match execute(app, &request.command, &request.args) {
                Ok(data) => AgentResponse {
                    ok: true,
                    data,
                    error: None,
                },
                Err(error) => AgentResponse {
                    ok: false,
                    data: Value::Null,
                    error: Some(AgentError {
                        code: error.code,
                        detail: error.detail,
                    }),
                },
            }
        }
        Ok(_) => AgentResponse {
            ok: false,
            data: Value::Null,
            error: Some(AgentError {
                code: "agent_unauthorized".into(),
                detail: "The agent token was rejected".into(),
            }),
        },
        Err(_) => AgentResponse {
            ok: false,
            data: Value::Null,
            error: Some(AgentError {
                code: "agent_protocol".into(),
                detail: "Expected a JSON request line".into(),
            }),
        },
    };
    let mut stream = stream;
    let encoded = serde_json::to_string(&response).unwrap_or_else(|_| {
        r#"{"ok":false,"error":{"code":"agent_protocol","detail":"encoding failed"}}"#.into()
    });
    writeln!(stream, "{encoded}")?;
    stream.flush()
}

pub fn call(command: &str, args: Value) -> Result<Value> {
    let paths = paths()?;
    let token = read_token(&paths.token)?;
    let mut stream = UnixStream::connect(&paths.socket).map_err(|e| {
        AppError::new(
            "agent_unavailable",
            format!(
                "Workspace Harbor is not running ({}): {e}",
                paths.socket.display()
            ),
        )
    })?;
    let _ = stream.set_read_timeout(Some(CONNECT_TIMEOUT));
    let _ = stream.set_write_timeout(Some(CONNECT_TIMEOUT));
    let request = AgentRequest {
        token,
        command: command.to_owned(),
        args,
    };
    let encoded =
        serde_json::to_string(&request).map_err(|e| AppError::new("agent_protocol", e))?;
    writeln!(stream, "{encoded}").map_err(|e| AppError::new("agent_protocol", e))?;
    stream
        .flush()
        .map_err(|e| AppError::new("agent_protocol", e))?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader
        .by_ref()
        .take(MAX_FRAME)
        .read_line(&mut line)
        .map_err(|e| AppError::new("agent_protocol", e))?;
    let response: AgentResponse =
        serde_json::from_str(line.trim()).map_err(|e| AppError::new("agent_protocol", e))?;
    if response.ok {
        Ok(response.data)
    } else {
        let error = response.error.unwrap_or(AgentError {
            code: "agent_error".into(),
            detail: "Unknown agent error".into(),
        });
        Err(AppError::new(&error.code, error.detail))
    }
}

fn tool_data(app: &AppHandle, name: &str, args: &Value) -> Result<Value> {
    let outcome = assistant::execute_tool(app, name, args, "en");
    if let Some(config) = &outcome.config {
        let _ = app.emit("config-reloaded", config);
    }
    let ok = outcome
        .result
        .get("ok")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if ok {
        Ok(outcome.result)
    } else {
        Err(AppError::new(
            "agent_operation",
            outcome
                .result
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("The operation failed"),
        ))
    }
}

fn read_config(app: &AppHandle) -> Result<Config> {
    let state = app.state::<crate::AppState>();
    let store = state
        .store
        .lock()
        .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
    Ok(store.config.clone())
}

fn resolve_workspace(app: &AppHandle, query: &str) -> Result<Workspace> {
    let query = query.trim();
    if query.is_empty() {
        return Err(AppError::new(
            "invalid_args",
            "A workspace query is required",
        ));
    }
    let config = read_config(app)?;
    if let Some(workspace) = config.workspaces.iter().find(|w| w.id == query) {
        return Ok(workspace.clone());
    }
    if let Some(workspace) = config.workspaces.iter().find(|w| w.target == query) {
        return Ok(workspace.clone());
    }
    let lower = query.to_lowercase();
    let exact: Vec<&Workspace> = config
        .workspaces
        .iter()
        .filter(|w| w.name.to_lowercase() == lower)
        .collect();
    if exact.len() == 1 {
        return Ok(exact[0].clone());
    }
    if exact.len() > 1 {
        return Err(AppError::new(
            "ambiguous",
            format!(
                "Multiple workspaces are named “{query}”: {}",
                exact
                    .iter()
                    .take(8)
                    .map(|w| w.target.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    let partial: Vec<&Workspace> = config
        .workspaces
        .iter()
        .filter(|w| {
            w.name.to_lowercase().contains(&lower) || w.target.to_lowercase().contains(&lower)
        })
        .collect();
    match partial.as_slice() {
        [workspace] => Ok((*workspace).clone()),
        [] => Err(AppError::new(
            "not_found",
            format!("No workspace matches “{query}”"),
        )),
        _ => Err(AppError::new(
            "ambiguous",
            format!(
                "“{query}” matches {} workspaces: {}",
                partial.len(),
                partial
                    .iter()
                    .take(8)
                    .map(|w| w.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        )),
    }
}

fn resolve_group(app: &AppHandle, query: &str) -> Result<Option<String>> {
    let query = query.trim();
    if query.is_empty() || query == "-" || query.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    let config = read_config(app)?;
    if let Some(group) = config.groups.iter().find(|g| g.id == query) {
        return Ok(Some(group.id.clone()));
    }
    let lower = query.to_lowercase();
    let matches: Vec<_> = config
        .groups
        .iter()
        .filter(|g| g.name.to_lowercase() == lower)
        .collect();
    match matches.as_slice() {
        [group] => Ok(Some(group.id.clone())),
        [] => Err(AppError::new(
            "not_found",
            format!("No group matches “{query}”"),
        )),
        _ => Err(AppError::new(
            "ambiguous",
            format!("Multiple groups are named “{query}”"),
        )),
    }
}

fn resolve_tags(app: &AppHandle, tags: &[String]) -> Result<Vec<String>> {
    if tags.is_empty() {
        return Ok(Vec::new());
    }
    let config = read_config(app)?;
    let mut ids = Vec::new();
    for query in tags {
        let query = query.trim();
        if query.is_empty() {
            continue;
        }
        let lower = query.to_lowercase();
        let found = config
            .tags
            .iter()
            .find(|tag| tag.id == query)
            .or_else(|| {
                config
                    .tags
                    .iter()
                    .find(|tag| tag.name.to_lowercase() == lower)
            })
            .ok_or_else(|| AppError::new("not_found", format!("No tag matches “{query}”")))?;
        if !ids.contains(&found.id) {
            ids.push(found.id.clone());
        }
    }
    Ok(ids)
}

fn tags_from_args(args: &Value) -> Option<Vec<String>> {
    match args.get("tags") {
        Some(Value::Array(values)) => Some(
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        ),
        Some(Value::String(value)) => Some(
            value
                .split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect(),
        ),
        _ => None,
    }
}

fn execute_open(app: &AppHandle, args: &Value) -> Result<Value> {
    let query = args
        .get("workspace")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "workspace is required"))?;
    let workspace = resolve_workspace(app, query)?;
    let result = crate::open_workspace_sync(app, &workspace.id)?;
    let _ = app.emit("config-reloaded", &result.config);
    Ok(json!({
        "workspace": workspace.name,
        "id": workspace.id,
        "outcome": result.outcome,
        "openCount": result
            .config
            .workspaces
            .iter()
            .find(|w| w.id == workspace.id)
            .map(|w| w.open_count)
            .unwrap_or_default(),
    }))
}

fn execute_terminal(app: &AppHandle, args: &Value) -> Result<Value> {
    let query = args
        .get("workspace")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "workspace is required"))?;
    let workspace = resolve_workspace(app, query)?;
    crate::terminal::open(&workspace)?;
    Ok(json!({ "workspace": workspace.name, "id": workspace.id, "terminal": true }))
}

fn execute_create(app: &AppHandle, args: &Value) -> Result<Value> {
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "--name is required"))?;
    let target = args
        .get("target")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "--target is required"))?;
    let group = args.get("group").and_then(Value::as_str).unwrap_or("");
    let group_id = resolve_group(app, group)?;
    let tag_ids = match tags_from_args(args) {
        Some(tags) => resolve_tags(app, &tags)?,
        None => Vec::new(),
    };
    let mut tool_args = json!({
        "name": name,
        "target": target,
        "groupId": group_id,
        "tagIds": tag_ids,
    });
    if let Some(notes) = args.get("notes").and_then(Value::as_str) {
        tool_args["notes"] = json!(notes);
    }
    if let Some(status) = args.get("status").and_then(Value::as_str) {
        tool_args["status"] = json!(status);
    }
    if let Some(favorite) = args.get("favorite").and_then(Value::as_bool) {
        tool_args["favorite"] = json!(favorite);
    }
    tool_data(app, "create_workspace", &tool_args)
}

fn execute_update(app: &AppHandle, args: &Value) -> Result<Value> {
    let query = args
        .get("workspace")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "workspace is required"))?;
    let workspace = resolve_workspace(app, query)?;
    let mut update = json!({ "id": workspace.id });
    let mut changed = false;
    for key in ["name", "target", "notes", "status"] {
        if let Some(value) = args.get(key) {
            if !value.is_null() {
                update[key] = value.clone();
                changed = true;
            }
        }
    }
    if let Some(group) = args.get("group").and_then(Value::as_str) {
        update["groupId"] = match resolve_group(app, group)? {
            Some(id) => json!(id),
            None => Value::Null,
        };
        changed = true;
    }
    if let Some(tags) = tags_from_args(args) {
        update["tagIds"] = json!(resolve_tags(app, &tags)?);
        changed = true;
    }
    if let Some(favorite) = args.get("favorite").and_then(Value::as_bool) {
        update["favorite"] = json!(favorite);
        changed = true;
    }
    if !changed {
        return Err(AppError::new(
            "invalid_args",
            "No workspace fields were provided",
        ));
    }
    tool_data(app, "update_workspace", &update)
}

fn execute_delete(app: &AppHandle, args: &Value) -> Result<Value> {
    let query = args
        .get("workspace")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "workspace is required"))?;
    let workspace = resolve_workspace(app, query)?;
    tool_data(app, "delete_workspaces", &json!({ "ids": [workspace.id] }))
}

fn execute_favorite(app: &AppHandle, args: &Value) -> Result<Value> {
    let query = args
        .get("workspace")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "workspace is required"))?;
    let workspace = resolve_workspace(app, query)?;
    let value = args
        .get("value")
        .and_then(Value::as_bool)
        .unwrap_or(!workspace.favorite);
    tool_data(
        app,
        "update_workspace",
        &json!({ "id": workspace.id, "favorite": value }),
    )
}

fn execute_status(app: &AppHandle, args: &Value) -> Result<Value> {
    let query = args
        .get("workspace")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "workspace is required"))?;
    let status = args
        .get("status")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::new("invalid_args", "--status is required"))?;
    let workspace = resolve_workspace(app, query)?;
    tool_data(
        app,
        "update_workspace",
        &json!({ "id": workspace.id, "status": status }),
    )
}

fn execute(app: &AppHandle, command: &str, args: &Value) -> Result<Value> {
    match command {
        "ping" => {
            let paths = paths()?;
            Ok(json!({
                "version": env!("CARGO_PKG_VERSION"),
                "socket": paths.socket.to_string_lossy(),
            }))
        }
        "list" => tool_data(app, "get_library", args),
        "groups" => {
            let data = tool_data(app, "get_library", &json!({}))?;
            Ok(data.get("groups").cloned().unwrap_or_else(|| json!([])))
        }
        "tags" => {
            let data = tool_data(app, "get_library", &json!({}))?;
            Ok(data.get("tags").cloned().unwrap_or_else(|| json!([])))
        }
        "open" => execute_open(app, args),
        "terminal" => execute_terminal(app, args),
        "create" => execute_create(app, args),
        "update" => execute_update(app, args),
        "delete" => execute_delete(app, args),
        "favorite" => execute_favorite(app, args),
        "status" => execute_status(app, args),
        _ => Err(AppError::new(
            "invalid_args",
            format!("Unknown agent command: {command}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_stable_and_short() {
        let paths = paths().unwrap();
        assert!(paths.socket.to_string_lossy().ends_with("agent.sock"));
        assert!(paths.token.to_string_lossy().ends_with("agent.token"));
        assert_eq!(paths.socket.with_file_name("agent.token"), paths.token);
    }
}
