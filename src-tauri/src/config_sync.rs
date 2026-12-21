use crate::{
    agent,
    model::{AppError, Config, Result},
    store::Store,
    AppState,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use tauri::{AppHandle, Manager};

#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(windows)]
use uds_windows::UnixStream;

pub(crate) const MAX_CONTENT: usize = 1024 * 1024;
const MAX_FRAME: usize = 2 * 1024 * 1024;
const MAX_HEADERS: usize = 16 * 1024;
const CALLBACK_PATH: &str = "/sync/config";
const ITEM_ID: &str = "app:workspace-harbor:config";

pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn manager_paths(home: &Path) -> agent::AgentPaths {
    let dir = home.join(".config").join("ai-config-manager");
    let mut socket = dir.join("agent.sock");
    if socket.to_string_lossy().len() > 100 {
        let temp = std::env::temp_dir();
        socket = temp
            .canonicalize()
            .unwrap_or(temp)
            .join(format!(
                "ai-config-manager-{}",
                &sha256(home.to_string_lossy().as_bytes())[..16]
            ))
            .join("agent.sock");
    }
    agent::AgentPaths {
        socket,
        token: dir.join("agent.token"),
    }
}

fn safe_path(path: &Path) -> Result<()> {
    for ancestor in path.ancestors() {
        let meta = fs::symlink_metadata(ancestor).map_err(|_| {
            AppError::new(
                "sync_manager_unavailable",
                "AI Config Manager is unavailable",
            )
        })?;
        #[cfg(windows)]
        let linked = {
            use std::os::windows::fs::MetadataExt;
            meta.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let linked = meta.file_type().is_symlink();
        if linked {
            return Err(AppError::new(
                "sync_manager_unavailable",
                "Unsafe manager socket or token path",
            ));
        }
    }
    Ok(())
}

fn manager_call(paths: &agent::AgentPaths, op: Value) -> Result<Value> {
    let unavailable = || {
        AppError::new(
            "sync_manager_unavailable",
            "AI Config Manager is unavailable",
        )
    };
    let protocol = || {
        AppError::new(
            "sync_manager_protocol",
            "AI Config Manager returned an invalid response",
        )
    };
    safe_path(&paths.token)?;
    safe_path(paths.socket.parent().ok_or_else(unavailable)?)?;
    // Windows AF_UNIX endpoints are reparse points, but are not symlinks.
    let meta = fs::symlink_metadata(&paths.socket).map_err(|_| unavailable())?;
    if meta.file_type().is_symlink() || meta.is_dir() {
        return Err(unavailable());
    }
    // Re-read for every call: the manager rotates its token on restart.
    let mut token = String::new();
    fs::File::open(&paths.token)
        .map_err(|_| unavailable())?
        .take(65)
        .read_to_string(&mut token)
        .map_err(|_| unavailable())?;
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(unavailable());
    }
    let mut stream = UnixStream::connect(&paths.socket).map_err(|_| unavailable())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(
            if op["op"] == "sync_run_application" {
                120
            } else {
                5
            },
        )))
        .map_err(|_| unavailable())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| unavailable())?;
    let request = json!({"version": 1, "token": token, "op": op});
    writeln!(stream, "{request}").map_err(|_| unavailable())?;
    let mut response = String::new();
    BufReader::new(stream)
        .take(MAX_FRAME as u64 + 1)
        .read_line(&mut response)
        .map_err(|_| unavailable())?;
    if response.len() > MAX_FRAME || !response.ends_with('\n') {
        return Err(protocol());
    }
    let response: Value = serde_json::from_str(&response).map_err(|_| protocol())?;
    if response["ok"] != true {
        // Do not propagate remote messages, configuration or credentials into logs.
        return Err(AppError::new(
            "sync_manager_failed",
            "AI Config Manager rejected the synchronization operation",
        ));
    }
    response.get("data").cloned().ok_or_else(protocol)
}

fn control(manager: &agent::AgentPaths, action: &str, enabled: Option<bool>) -> Result<Value> {
    let op = match action {
        "status" => json!({"op": "sync_read"}),
        "now" => json!({"op": "sync_run_application", "app_id": "workspace-harbor"}),
        "enabled" | "automatic" => {
            let enabled = enabled.ok_or_else(|| {
                AppError::new("invalid_request", "Missing synchronization switch")
            })?;
            if action == "enabled" {
                json!({"op": "sync_set_item_enabled", "id": ITEM_ID, "enabled": enabled})
            } else {
                json!({"op": "sync_set_application_auto_sync", "app_id": "workspace-harbor", "enabled": enabled})
            }
        }
        _ => {
            return Err(AppError::new(
                "invalid_request",
                "Unknown synchronization operation",
            ))
        }
    };
    let view = manager_call(manager, op)?;
    let item = view["items"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["id"] == ITEM_ID));
    let deferred = view["deferred"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["id"] == ITEM_ID));
    Ok(json!({
        "registered": item.is_some(),
        "enabled": item.and_then(|item| item["enabled"].as_bool()).unwrap_or(false),
        "auto_sync": item.map(|item| item["auto_sync"].as_bool().unwrap_or(true)).unwrap_or(false),
        "manager_auto_sync": view["policy"]["auto_sync_enabled"].as_bool().unwrap_or(false),
        "last_synced_at": view["status"]["last_synced_at"],
        "running": view["running"].as_bool().unwrap_or(false),
        "error_code": if view["status"]["state"] == "error" { json!("SYNC_FAILED") } else if deferred { json!("SYNC_DEFERRED") } else { Value::Null },
    }))
}

#[tauri::command]
pub(crate) async fn config_sync(action: String, enabled: Option<bool>) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        let home = std::env::var_os("USERPROFILE");
        #[cfg(not(windows))]
        let home = std::env::var_os("HOME");
        let home = home.ok_or_else(|| {
            AppError::new(
                "sync_manager_unavailable",
                "AI Config Manager is unavailable",
            )
        })?;
        control(&manager_paths(&PathBuf::from(home)), &action, enabled)
    })
    .await
    .map_err(|_| AppError::new("internal", "Synchronization worker stopped"))?
}

fn ensure_registration(manager: &agent::AgentPaths, callback: &Path) -> Result<()> {
    let view = manager_call(manager, json!({"op": "sync_read"}))?;
    let items = view["items"].as_array().ok_or_else(|| {
        AppError::new(
            "sync_manager_protocol",
            "Missing manager synchronization items",
        )
    })?;
    let existing = items.iter().find(|item| item["id"] == ITEM_ID);
    let application = json!({
        "app_id": "workspace-harbor",
        "app_name": "Workspace Harbor",
        "config_id": "config",
        "sync_interface": {"socket_path": callback, "path": CALLBACK_PATH}
    });
    // Avoid rewriting registration on each poll, and retain the manager's switch.
    if existing.is_some_and(|item| item["application"] == application) {
        return Ok(());
    }
    let enabled = match existing {
        Some(item) => item["enabled"].as_bool().ok_or_else(|| {
            AppError::new(
                "sync_manager_protocol",
                "Invalid manager synchronization switch",
            )
        })?,
        None => true,
    };
    let mut request = application;
    request["label"] = existing
        .and_then(|item| item.get("label"))
        .cloned()
        .unwrap_or_else(|| json!("Workspace Harbor configuration"));
    request["enabled"] = json!(enabled);
    manager_call(
        manager,
        json!({"op": "sync_register_application", "request": request}),
    )?;
    Ok(())
}

pub(crate) fn start_registration(callback: PathBuf, stop: Arc<AtomicBool>) -> JoinHandle<()> {
    thread::spawn(move || {
        #[cfg(windows)]
        let home = std::env::var_os("USERPROFILE");
        #[cfg(not(windows))]
        let home = std::env::var_os("HOME");
        let Some(home) = home else { return };
        let manager = manager_paths(&PathBuf::from(home));
        let mut previous_error = None;
        while !stop.load(Ordering::Relaxed) {
            let error = ensure_registration(&manager, &callback)
                .err()
                .map(|e| e.code);
            if error != previous_error {
                match &error {
                    Some(code) => log::info!("Configuration sync registration pending: {code}"),
                    None => log::info!("Configuration sync application registered"),
                }
                previous_error = error;
            }
            thread::park_timeout(Duration::from_secs(30));
        }
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncWrite {
    content: String,
    updated_at: String,
    expected_sha256: String,
}

fn exchange(store: &mut Store, method: &str, body: &[u8]) -> Result<(Value, Option<Config>)> {
    if method == "GET" {
        let (content, updated_at) = store.sync_snapshot()?;
        return Ok((
            json!({"content": STANDARD.encode(content), "updated_at": updated_at}),
            None,
        ));
    }
    let request: SyncWrite = serde_json::from_slice(body)
        .map_err(|_| AppError::new("invalid_config", "Invalid synchronization payload"))?;
    if request.content.len() > MAX_CONTENT.div_ceil(3) * 4 {
        return Err(AppError::new(
            "limit",
            "Synchronized configuration exceeds 1 MiB",
        ));
    }
    let content = STANDARD
        .decode(request.content)
        .map_err(|_| AppError::new("invalid_config", "Invalid synchronization content"))?;
    let config = store.apply_sync(&content, &request.updated_at, &request.expected_sha256)?;
    Ok((Value::Null, Some(config)))
}

pub(crate) fn dispatch(app: &AppHandle, method: &str, body: &[u8]) -> Result<Value> {
    let state = app.state::<AppState>();
    let (response, config) = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
        exchange(&mut store, method, body)?
    };
    if config.is_some() {
        crate::refresh_runtime(app, true)?;
    }
    Ok(response)
}

fn read_http(
    reader: &mut impl BufRead,
    first: &str,
) -> std::result::Result<(String, Vec<u8>), u16> {
    let fields: Vec<_> = first.split_whitespace().collect();
    if fields.len() != 3 || !matches!(fields[2], "HTTP/1.0" | "HTTP/1.1") {
        return Err(400);
    }
    if fields[1] != CALLBACK_PATH {
        return Err(404);
    }
    if !matches!(fields[0], "GET" | "PUT") {
        return Err(405);
    }
    let mut size = first.len();
    let mut length = None;
    loop {
        if size >= MAX_HEADERS {
            return Err(431);
        }
        let mut line = String::new();
        reader
            .by_ref()
            .take((MAX_HEADERS - size + 1) as u64)
            .read_line(&mut line)
            .map_err(|_| 400u16)?;
        size += line.len();
        if size > MAX_HEADERS {
            return Err(431);
        }
        if !line.ends_with("\r\n") {
            return Err(400);
        }
        if line == "\r\n" {
            break;
        }
        let (name, value) = line.trim_end().split_once(':').ok_or(400u16)?;
        if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(400);
        }
        if name.eq_ignore_ascii_case("content-length") {
            if length.is_some() {
                return Err(400);
            }
            length = Some(value.trim().parse::<usize>().map_err(|_| 400u16)?);
        }
    }
    let length = match (fields[0], length) {
        ("PUT", None) => return Err(411),
        ("GET", Some(n)) if n != 0 => return Err(400),
        (_, length) => length.unwrap_or(0),
    };
    if length > MAX_FRAME {
        return Err(413);
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).map_err(|_| 400u16)?;
    Ok((fields[0].to_owned(), body))
}

// The manager deliberately sends no bearer token to application callbacks.
// Only this configuration route is public on the current user's private socket.
pub(crate) fn handle_http(
    mut reader: impl BufRead,
    mut writer: impl Write,
    first: &str,
    callback: impl FnOnce(&str, &[u8]) -> Result<Value>,
) -> io::Result<()> {
    let (status, value) = match read_http(&mut reader, first) {
        Ok((method, body)) => match callback(&method, &body) {
            Ok(value) => (if method == "PUT" { 204 } else { 200 }, value),
            Err(error) => {
                let status = match error.code.as_str() {
                    "revision_conflict" => 409,
                    "limit" => 413,
                    "read_only" => 503,
                    "read_failed" | "write_failed" | "internal" => 500,
                    _ => 400,
                };
                (status, json!({"error": {"code": error.code}}))
            }
        },
        Err(status) => (status, json!({"error": {"code": "invalid_request"}})),
    };
    let body = if status == 204 {
        Vec::new()
    } else {
        serde_json::to_vec(&value)?
    };
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    };
    write!(writer, "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Group, Workspace, WorkspaceStatus};
    use std::io::Cursor;
    #[cfg(unix)]
    use std::os::unix::net::UnixListener;
    #[cfg(windows)]
    use uds_windows::UnixListener;

    fn manager_tempdir() -> tempfile::TempDir {
        let root = std::env::temp_dir();
        #[cfg(unix)]
        let root = root.canonicalize().unwrap();
        tempfile::tempdir_in(root).unwrap()
    }

    fn http(store: &mut Store, method: &str, body: &[u8]) -> (u16, Value) {
        let first = format!("{method} {CALLBACK_PATH} HTTP/1.1\r\n");
        let mut request =
            format!("Host: localhost\r\nContent-Length: {}\r\n\r\n", body.len()).into_bytes();
        request.extend(body);
        let mut response = Vec::new();
        handle_http(
            Cursor::new(request),
            &mut response,
            &first,
            |method, body| exchange(store, method, body).map(|(value, _)| value),
        )
        .unwrap();
        let response = String::from_utf8(response).unwrap();
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
        assert!(headers.contains("Cache-Control: no-store"));
        assert!(headers.contains(&format!("Content-Length: {}", body.len())));
        (
            status,
            if body.is_empty() {
                Value::Null
            } else {
                serde_json::from_str(body).unwrap()
            },
        )
    }

    #[test]
    fn callback_round_trip_preserves_remote_time_and_uses_local_revision() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut store = Store::load(path.clone());
        store.save(store.config.clone()).unwrap();
        let before = fs::read(&path).unwrap();
        let (status, snapshot) = http(&mut store, "GET", &[]);
        assert_eq!(status, 200);
        let content = STANDARD
            .decode(snapshot["content"].as_str().unwrap())
            .unwrap();
        let mut remote: Config = serde_json::from_slice(&content).unwrap();
        assert_eq!(remote.revision, 0);
        assert!(remote.updated_at.is_none());
        remote.groups.push(Group {
            id: uuid::Uuid::new_v4().to_string(),
            name: "Synced group".into(),
            parent_id: None,
        });
        remote.workspaces.push(Workspace {
            id: uuid::Uuid::new_v4().to_string(),
            name: "Offline remote".into(),
            target: "vscode-remote://ssh-remote+offline/project".into(),
            group_id: Some(remote.groups[0].id.clone()),
            tag_ids: vec![],
            notes: "Notes".into(),
            last_opened: None,
            favorite: true,
            status: WorkspaceStatus::Maintenance,
            open_count: 12,
        });
        remote.settings.theme = "dark".into();
        let remote_content = serde_json::to_vec(&remote).unwrap();
        let timestamp = "2026-01-02T03:04:05+00:00";
        let request = json!({"content": STANDARD.encode(&remote_content), "updated_at": timestamp, "expected_sha256": sha256(&content)});
        let body = serde_json::to_vec(&request).unwrap();
        assert_eq!(http(&mut store, "PUT", &body).0, 204);
        assert_eq!(store.config.revision, 2);
        assert_eq!(fs::read(path.with_extension("json.bak")).unwrap(), before);
        let (applied, time) = store.sync_snapshot().unwrap();
        assert_eq!(applied, remote_content);
        assert_eq!(time, timestamp);
        let mut reloaded = Store::load(path);
        assert_eq!(reloaded.sync_snapshot().unwrap(), (applied, time));
        assert_eq!(reloaded.config.workspaces[0].open_count, 12);
        reloaded.save(reloaded.config.clone()).unwrap();
        assert_ne!(reloaded.config.updated_at.as_deref(), Some(timestamp));
    }

    #[test]
    fn untouched_new_device_has_oldest_time_until_its_first_edit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let store = Store::load(path.clone());
        assert_eq!(store.sync_snapshot().unwrap().1, "1970-01-01T00:00:00Z");
        let mut reloaded = Store::load(path);
        assert_eq!(reloaded.sync_snapshot().unwrap().1, "1970-01-01T00:00:00Z");
        let mut config = reloaded.config.clone();
        config.settings.theme = "dark".into();
        reloaded.save(config).unwrap();
        assert!(
            chrono::DateTime::parse_from_rfc3339(&reloaded.sync_snapshot().unwrap().1)
                .unwrap()
                .timestamp()
                > 0
        );
    }

    #[test]
    fn nonblocking_listener_accepts_fragmented_native_http_callback() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("callback.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut client = UnixStream::connect(&socket).unwrap();
        let (stream, _) = listener.accept().unwrap();
        agent::configure_stream(&stream).unwrap();
        let mut store = Store::load(dir.path().join("config.json"));
        let (content, time) = store.sync_snapshot().unwrap();
        let mut config: Config = serde_json::from_slice(&content).unwrap();
        config.settings.theme = "dark".into();
        let body = serde_json::to_vec(&json!({
            "content": STANDARD.encode(serde_json::to_vec(&config).unwrap()),
            "updated_at": time, "expected_sha256": sha256(&content)
        }))
        .unwrap();
        let (started, ready) = std::sync::mpsc::channel();
        let server = thread::spawn(move || {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            started.send(()).unwrap();
            handle_http(reader, stream, &first, |method, body| {
                exchange(&mut store, method, body).map(|(value, _)| value)
            })
            .unwrap();
            assert_eq!(store.config.settings.theme, "dark");
        });
        write!(
            client,
            "PUT {CALLBACK_PATH} HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .unwrap();
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        // Deliberately leave the accepted connection waiting for the request body.
        thread::sleep(Duration::from_millis(20));
        for fragment in body.chunks(7) {
            client.write_all(fragment).unwrap();
        }
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 204 No Content\r\n"));
        server.join().unwrap();
    }

    #[test]
    fn callback_rejects_stale_writes_invalid_content_and_protected_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut store = Store::load(path.clone());
        let (content, time) = store.sync_snapshot().unwrap();
        let mut edited = store.config.clone();
        edited.settings.theme = "dark".into();
        store.save(edited).unwrap();
        let before = fs::read(&path).unwrap();
        let mut request = json!({"content": STANDARD.encode(&content), "updated_at": time, "expected_sha256": sha256(&content)});
        assert_eq!(
            http(&mut store, "PUT", &serde_json::to_vec(&request).unwrap()).0,
            409
        );
        request["expected_sha256"] = json!(sha256(&store.sync_snapshot().unwrap().0));
        for invalid in [
            json!({"schemaVersion":999}),
            json!({"schemaVersion":3, "settings":{"theme":"invalid"}}),
        ] {
            request["content"] = json!(STANDARD.encode(serde_json::to_vec(&invalid).unwrap()));
            assert_eq!(
                http(&mut store, "PUT", &serde_json::to_vec(&request).unwrap()).0,
                400
            );
        }
        request["content"] = json!(STANDARD.encode(&content));
        request["updated_at"] = json!("not-a-timestamp");
        assert_eq!(
            http(&mut store, "PUT", &serde_json::to_vec(&request).unwrap()).0,
            400
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        store.read_only = true;
        request["updated_at"] = json!(time);
        assert_eq!(
            http(&mut store, "PUT", &serde_json::to_vec(&request).unwrap()).0,
            503
        );
        assert_eq!(http(&mut store, "GET", &[]).0, 503);
        assert_eq!(fs::read(path).unwrap(), before);
    }

    #[test]
    fn callback_bounds_frames_and_only_exposes_the_configuration_route() {
        for (first, headers, status) in [
            (
                "GET /sync/config HTTP/1.1\r\n",
                "Content-Length: 0\r\nContent-Length: 0\r\n\r\n",
                400,
            ),
            (
                "PUT /sync/config HTTP/1.1\r\n",
                "Transfer-Encoding: chunked\r\n\r\n",
                400,
            ),
            ("PUT /sync/config HTTP/1.1\r\n", "\r\n", 411),
            (
                "PUT /sync/config HTTP/1.1\r\n",
                "Content-Length: 2097153\r\n\r\n",
                413,
            ),
            ("POST /sync/config HTTP/1.1\r\n", "\r\n", 405),
            ("GET /workspaces HTTP/1.1\r\n", "\r\n", 404),
        ] {
            let mut response = Vec::new();
            handle_http(Cursor::new(headers), &mut response, first, |_, _| {
                panic!("must not dispatch")
            })
            .unwrap();
            assert!(String::from_utf8(response)
                .unwrap()
                .starts_with(&format!("HTTP/1.1 {status} ")));
        }
        let mut reader = Cursor::new(format!("X-Large: {}\r\n\r\n", "a".repeat(MAX_HEADERS)));
        assert_eq!(
            read_http(&mut reader, "GET /sync/config HTTP/1.1\r\n").unwrap_err(),
            431
        );
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::load(dir.path().join("config.json"));
        let request = json!({"content": STANDARD.encode(vec![0; MAX_CONTENT + 1]), "updated_at":"2026-01-01T00:00:00Z", "expected_sha256":"unused"});
        assert_eq!(
            http(&mut store, "PUT", &serde_json::to_vec(&request).unwrap()).0,
            413
        );
    }

    #[test]
    fn registration_uses_manager_protocol_preserves_disabled_and_refreshes_token() {
        let dir = manager_tempdir();
        let manager = agent::AgentPaths {
            socket: dir.path().join("agent.sock"),
            token: dir.path().join("agent.token"),
        };
        let callback = dir.path().join("callback.sock");
        let listener = UnixListener::bind(&manager.socket).unwrap();
        fs::write(&manager.token, "a".repeat(64)).unwrap();
        let token_path = manager.token.clone();
        let callback_path = callback.clone();
        let server = thread::spawn(move || {
            let mut application = json!({"app_id":"workspace-harbor", "app_name":"Workspace Harbor", "config_id":"config", "sync_interface":{"socket_path":callback_path, "path":CALLBACK_PATH}});
            for index in 0..3 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut line = String::new();
                BufReader::new(stream.try_clone().unwrap())
                    .read_line(&mut line)
                    .unwrap();
                let request: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(request["version"], 1);
                assert_eq!(
                    request["token"],
                    if index < 2 {
                        "a".repeat(64)
                    } else {
                        "b".repeat(64)
                    }
                );
                let data = if index == 1 {
                    assert_eq!(request["op"]["op"], "sync_register_application");
                    assert_eq!(request["op"]["request"]["enabled"], false);
                    assert_eq!(
                        request["op"]["request"]["sync_interface"]["socket_path"],
                        json!(callback_path)
                    );
                    fs::write(&token_path, "b".repeat(64)).unwrap();
                    json!({})
                } else {
                    assert_eq!(request["op"]["op"], "sync_read");
                    let mut item = json!({"id":ITEM_ID,"label":"Workspace Harbor configuration","enabled":false,"application":application});
                    if index == 0 {
                        item["application"]["sync_interface"]["path"] = json!("/old/config");
                    }
                    json!({"items":[item]})
                };
                writeln!(stream, "{}", json!({"ok":true,"data":data})).unwrap();
                // Ensure a matching registration is read on the final call.
                application["sync_interface"]["path"] = json!(CALLBACK_PATH);
            }
        });
        ensure_registration(&manager, &callback).unwrap();
        // Exactly one read here: a matching registration must not be written again.
        ensure_registration(&manager, &callback).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn manager_long_socket_path_matches_sdk_without_moving_token() {
        let home = std::env::temp_dir().join("x".repeat(100));
        let paths = manager_paths(&home);
        let temp = std::env::temp_dir();
        assert_eq!(
            paths.socket,
            temp.canonicalize()
                .unwrap_or(temp)
                .join(format!(
                    "ai-config-manager-{}",
                    &sha256(home.to_string_lossy().as_bytes())[..16]
                ))
                .join("agent.sock")
        );
        assert_eq!(
            paths.token,
            home.join(".config/ai-config-manager/agent.token")
        );
    }

    #[test]
    fn controls_scope_manual_and_automatic_operations_to_this_application() {
        let dir = manager_tempdir();
        let manager = agent::AgentPaths {
            socket: dir.path().join("manager.sock"),
            token: dir.path().join("manager.token"),
        };
        fs::write(&manager.token, "a".repeat(64)).unwrap();
        let listener = UnixListener::bind(&manager.socket).unwrap();
        let server = thread::spawn(move || {
            for expected in [
                json!({"op":"sync_set_application_auto_sync","app_id":"workspace-harbor","enabled":false}),
                json!({"op":"sync_run_application","app_id":"workspace-harbor"}),
                json!({"op":"sync_set_item_enabled","id":ITEM_ID,"enabled":false}),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(stream.try_clone().unwrap())
                    .read_line(&mut line)
                    .unwrap();
                assert_eq!(
                    serde_json::from_str::<Value>(&line).unwrap()["op"],
                    expected
                );
                writeln!(stream, "{}", json!({"ok":true,"data":{"items":[{"id":ITEM_ID,"enabled":false,"auto_sync":false}],"policy":{"auto_sync_enabled":true},"status":{"last_synced_at":"2026-01-01T00:00:00Z"}}})).unwrap();
            }
        });
        for (action, enabled) in [
            ("automatic", Some(false)),
            ("now", None),
            ("enabled", Some(false)),
        ] {
            let status = control(&manager, action, enabled).unwrap();
            assert_eq!(status["registered"], true);
            assert_eq!(status["enabled"], false);
            assert_eq!(status["auto_sync"], false);
            assert_eq!(status["manager_auto_sync"], true);
        }
        server.join().unwrap();
    }
}
