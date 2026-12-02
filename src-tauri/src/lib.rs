pub mod agent;
mod ai;
mod assistant;
mod browser;
mod config_sync;
mod model;
mod startup;
mod store;
mod terminal;
mod vscode;

pub use model::AppError;
use model::{Config, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

const WINDOW_STATE: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);

fn save_window_state(app: &tauri::AppHandle) {
    if let Err(error) = app.save_window_state(WINDOW_STATE) {
        log::warn!("Could not save window state: {error}");
    }
}

pub(crate) struct AppState {
    pub(crate) store: Mutex<store::Store>,
    opening: Mutex<HashSet<String>>,
    runtime_warnings: Mutex<Vec<AppError>>,
    pending_search: AtomicBool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    config: Config,
    warnings: Vec<AppError>,
    config_path: String,
    read_only: bool,
}
fn snapshot(state: &AppState) -> Result<Snapshot> {
    let s = state
        .store
        .lock()
        .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
    let mut warnings = s.warnings.clone();
    warnings.extend(
        state
            .runtime_warnings
            .lock()
            .map_err(|_| AppError::new("internal", "Warning lock unavailable"))?
            .clone(),
    );
    Ok(Snapshot {
        config: s.config.clone(),
        warnings,
        config_path: s.path.to_string_lossy().into_owned(),
        read_only: s.read_only,
    })
}

fn show(app: &tauri::AppHandle, search: bool) {
    if search {
        if let Some(state) = app.try_state::<AppState>() {
            state.pending_search.store(true, Ordering::SeqCst);
        }
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    let _ = app.emit("navigate", if search { "search" } else { "main" });
}

fn toggle_main(app: &tauri::AppHandle) -> Result<()> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::new("internal", "Window unavailable"))?;
    let visible = window
        .is_visible()
        .map_err(|e| AppError::new("internal", e))?;
    let minimized = window
        .is_minimized()
        .map_err(|e| AppError::new("internal", e))?;
    if visible && !minimized && app.tray_by_id("main").is_some() {
        save_window_state(app);
        window.hide().map_err(|e| AppError::new("internal", e))?;
    } else {
        window
            .show()
            .and_then(|_| window.unminimize())
            .and_then(|_| window.set_focus())
            .map_err(|e| AppError::new("internal", e))?;
    }
    Ok(())
}

fn menu(app: &tauri::AppHandle, zh: bool) -> tauri::Result<Menu<tauri::Wry>> {
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(
                app,
                "show",
                if zh {
                    "显示主窗口"
                } else {
                    "Show Workspace Harbor"
                },
                true,
                None::<&str>,
            )?,
            &MenuItem::with_id(
                app,
                "search",
                if zh {
                    "搜索工作区"
                } else {
                    "Search workspaces"
                },
                true,
                None::<&str>,
            )?,
            &MenuItem::with_id(
                app,
                "reload",
                if zh {
                    "重新加载配置"
                } else {
                    "Reload configuration"
                },
                true,
                None::<&str>,
            )?,
            &MenuItem::with_id(
                app,
                "quit",
                if zh { "退出" } else { "Quit" },
                true,
                None::<&str>,
            )?,
        ],
    )
}

fn shortcuts(app: &tauri::AppHandle, settings: &model::Settings) -> Vec<AppError> {
    let mut warnings = vec![];
    if let Err(e) = app.global_shortcut().unregister_all() {
        warnings.push(AppError::new("shortcut_failed", e));
    }
    let value = &settings.main_shortcut;
    if !value.is_empty() {
        match value.parse::<Shortcut>() {
            Ok(shortcut) => {
                let handle = app.clone();
                let pressed = AtomicBool::new(false);
                if let Err(e) = app
                    .global_shortcut()
                    .on_shortcut(shortcut, move |_, _, event| {
                        if event.state == ShortcutState::Released {
                            pressed.store(false, Ordering::SeqCst);
                        } else if !pressed.swap(true, Ordering::SeqCst) {
                            if let Err(e) = toggle_main(&handle) {
                                log::warn!("Toggle main window: {}", e.code);
                                let _ = handle.emit("operation-error", e);
                            }
                        }
                    })
                {
                    warnings.push(AppError::new("shortcut_failed", format!("{value}: {e}")));
                }
            }
            Err(e) => warnings.push(AppError::new("shortcut_failed", format!("{value}: {e}"))),
        }
    }
    warnings
}

fn apply_runtime(
    app: &tauri::AppHandle,
    settings: &model::Settings,
    set_autostart: bool,
) -> Vec<AppError> {
    let mut warnings = shortcuts(app, settings);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(if settings.language == "zh" {
            "VS工作区"
        } else {
            "Workspace Harbor"
        });
    }
    if set_autostart {
        if let Err(e) = startup::apply(app, settings.autostart) {
            warnings.push(e);
        }
    }
    if let Some(tray) = app.tray_by_id("main") {
        if let Err(e) = tray.set_tooltip(Some(if settings.language == "zh" {
            "VS工作区"
        } else {
            "Workspace Harbor"
        })) {
            warnings.push(AppError::new("tray_failed", e));
        }
        match menu(app, settings.language == "zh") {
            Ok(m) => {
                if let Err(e) = tray.set_menu(Some(m)) {
                    warnings.push(AppError::new("tray_failed", e));
                }
            }
            Err(e) => warnings.push(AppError::new("tray_failed", e)),
        }
    }
    warnings
}

fn refresh_runtime(app: &tauri::AppHandle, notify: bool) -> Result<()> {
    let handle = app.clone();
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    // Serialize native settings on the main thread, always reading the latest
    // committed config. A delayed callback cannot reapply an older revision.
    app.run_on_main_thread(move || {
        let result = (|| {
            let state = handle.state::<AppState>();
            let config = state
                .store
                .lock()
                .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?
                .config
                .clone();
            let warnings = apply_runtime(&handle, &config.settings, true);
            *state
                .runtime_warnings
                .lock()
                .map_err(|_| AppError::new("internal", "Warning lock unavailable"))? = warnings;
            if notify {
                let _ = handle.emit("config-reloaded", config);
            }
            Ok(())
        })();
        let _ = sender.send(result);
    })
    .map_err(|e| AppError::new("internal", e))?;
    receiver.recv().map_err(|e| AppError::new("internal", e))?
}

#[tauri::command]
fn load_config(state: tauri::State<AppState>) -> Result<Snapshot> {
    snapshot(&state)
}

#[tauri::command]
async fn save_config(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    config: Config,
) -> Result<Snapshot> {
    {
        let mut store = state
            .store
            .lock()
            .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
        if !config.settings.code_path.is_empty() {
            vscode::find_code(&config.settings.code_path)?;
        }
        browser::validate_custom(&config.settings.browser_path)?;
        store.save(config)?;
    }
    refresh_runtime(&app, false)?;
    snapshot(&state)
}

fn reload(app: &tauri::AppHandle) -> Result<Snapshot> {
    let state = app.state::<AppState>();
    {
        let mut s = state
            .store
            .lock()
            .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
        *s = store::Store::load(s.path.clone());
    }
    refresh_runtime(app, true)?;
    snapshot(&state)
}
#[tauri::command]
fn reload_config(app: tauri::AppHandle) -> Result<Snapshot> {
    reload(&app)
}

#[tauri::command]
async fn inspect_code(state: tauri::State<'_, AppState>) -> Result<vscode::Diagnostics> {
    let custom = state
        .store
        .lock()
        .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?
        .config
        .settings
        .code_path
        .clone();
    tauri::async_runtime::spawn_blocking(move || vscode::diagnostics(&custom))
        .await
        .map_err(|e| AppError::new("internal", e))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OpenResult {
    pub outcome: String,
    pub config: Config,
}

pub(crate) fn open_workspace_sync(app: &tauri::AppHandle, id: &str) -> Result<OpenResult> {
    let (workspace, custom, browser_path, same_names) = {
        let state = app.state::<AppState>();
        let s = state
            .store
            .lock()
            .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
        let w = s
            .config
            .workspaces
            .iter()
            .find(|w| w.id == id)
            .cloned()
            .ok_or_else(|| AppError::new("not_found", "Workspace was removed"))?;
        let stem = PathBuf::from(&w.target).file_stem().map(|s| s.to_owned());
        let count = s
            .config
            .workspaces
            .iter()
            .filter(|other| {
                PathBuf::from(&other.target)
                    .file_stem()
                    .map(|s| s.to_owned())
                    == stem
            })
            .count();
        let mut opening = state
            .opening
            .lock()
            .map_err(|_| AppError::new("internal", "Launch lock unavailable"))?;
        if !opening.insert(model::target_key(&w.target)) {
            return Err(AppError::new(
                "already_opening",
                "This workspace is already opening",
            ));
        }
        (
            w,
            s.config.settings.code_path.clone(),
            s.config.settings.browser_path.clone(),
            count,
        )
    };
    let key = model::target_key(&workspace.target);
    let result = if model::is_web_target(&workspace.target) {
        browser::open(&workspace.target, &browser_path)
    } else {
        vscode::open(&workspace, &custom, same_names)
    };
    // Brief cooldown also absorbs consecutive shortcut / double-click events.
    let cleanup = app.clone();
    let cleanup_key = key;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if let Ok(mut set) = cleanup.state::<AppState>().opening.lock() {
            set.remove(&cleanup_key);
        }
    });
    let outcome = result?;
    let state = app.state::<AppState>();
    let mut s = state
        .store
        .lock()
        .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
    let mut config = s.config.clone();
    if let Some(w) = config.workspaces.iter_mut().find(|w| w.id == id) {
        w.last_opened = Some(chrono::Utc::now().to_rfc3339());
        w.open_count = w.open_count.saturating_add(1);
    }
    let config = s.save(config)?;
    Ok(OpenResult { outcome, config })
}

#[tauri::command]
async fn open_workspace(app: tauri::AppHandle, id: String) -> Result<OpenResult> {
    tauri::async_runtime::spawn_blocking(move || open_workspace_sync(&app, &id))
        .await
        .map_err(|e| AppError::new("internal", e))?
}

#[tauri::command]
async fn open_terminal(app: tauri::AppHandle, id: String) -> Result<()> {
    let workspace = {
        let state = app.state::<AppState>();
        let s = state
            .store
            .lock()
            .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
        s.config
            .workspaces
            .iter()
            .find(|w| w.id == id)
            .cloned()
            .ok_or_else(|| AppError::new("not_found", "Workspace was removed"))?
    };
    tauri::async_runtime::spawn_blocking(move || terminal::open(&workspace))
        .await
        .map_err(|e| AppError::new("internal", e))?
}

#[tauri::command]
fn ai_status() -> ai::AiStatus {
    ai::status()
}

#[tauri::command]
async fn ai_chat(
    app: tauri::AppHandle,
    messages: Vec<ai::ChatMessage>,
    page_title: String,
    language: String,
) -> Result<ai::AiReply> {
    ai::chat(&app, messages, &page_title, &language).await
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum WindowAction {
    Minimize,
    ToggleMaximize,
    Close,
    StartDragging,
    IsMaximized,
}

#[tauri::command]
fn window_control(window: tauri::WebviewWindow, action: WindowAction) -> Result<bool> {
    let result = match action {
        WindowAction::Minimize => window.minimize(),
        WindowAction::ToggleMaximize => window.is_maximized().and_then(|maximized| {
            if maximized {
                window.unmaximize()
            } else {
                window.maximize()
            }
        }),
        WindowAction::Close => window.close(),
        WindowAction::StartDragging => window.start_dragging(),
        WindowAction::IsMaximized => Ok(()),
    };
    result.map_err(|e| AppError::new("internal", e))?;
    if matches!(
        action,
        WindowAction::Close | WindowAction::Minimize | WindowAction::StartDragging
    ) {
        return Ok(false);
    }
    window
        .is_maximized()
        .map_err(|e| AppError::new("internal", e))
}

#[tauri::command]
fn export_config(state: tauri::State<AppState>, path: String) -> Result<()> {
    let path = PathBuf::from(path);
    if !path.is_absolute() || path.extension().is_none_or(|x| x != "json") {
        return Err(AppError::new(
            "invalid_path",
            "Choose an absolute .json export path",
        ));
    }
    let s = state
        .store
        .lock()
        .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?;
    if path == s.path {
        return Err(AppError::new(
            "invalid_path",
            "Choose a different file from the live configuration",
        ));
    }
    store::atomic_write(&path, &s.config, false)
}
#[tauri::command]
fn import_config(app: tauri::AppHandle, path: String) -> Result<Snapshot> {
    let state = app.state::<AppState>();
    let path = PathBuf::from(path);
    if !path.is_absolute() {
        return Err(AppError::new(
            "invalid_path",
            "Choose an absolute JSON path",
        ));
    }
    state
        .store
        .lock()
        .map_err(|_| AppError::new("internal", "Configuration lock unavailable"))?
        .import(&path)?;
    refresh_runtime(&app, false)?;
    snapshot(&state)
}
#[tauri::command]
fn hide_window(app: tauri::AppHandle) -> Result<()> {
    if app.tray_by_id("main").is_none() {
        return Err(AppError::new(
            "tray_failed",
            "Cannot hide without a system tray",
        ));
    }
    save_window_state(&app);
    app.get_webview_window("main")
        .ok_or_else(|| AppError::new("internal", "Window unavailable"))?
        .hide()
        .map_err(|e| AppError::new("internal", e))
}

#[tauri::command]
fn consume_search_request(state: tauri::State<AppState>) -> bool {
    state.pending_search.swap(false, Ordering::SeqCst)
}

pub fn run() {
    let autostart = tauri_plugin_autostart::Builder::new().args(["--silent"]);
    #[cfg(target_os = "macos")]
    let autostart = autostart.macos_launcher(tauri_plugin_autostart::MacosLauncher::LaunchAgent);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|x| x == "--silent") {
                show(app, args.iter().any(|x| x == "--search"));
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(WINDOW_STATE)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(autostart.build())
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(1_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(3))
                .build(),
        )
        .setup(|app| {
            let store = store::Store::load(app.path().app_config_dir()?.join("config.json"));
            let settings = store.config.settings.clone();
            app.manage(AppState {
                store: Mutex::new(store),
                opening: Mutex::new(HashSet::new()),
                runtime_warnings: Mutex::new(vec![]),
                pending_search: AtomicBool::new(false),
            });
            let agent_error = match agent::Server::start(app.handle().clone()) {
                Ok(server) => {
                    app.manage(server);
                    None
                }
                Err(error) => {
                    log::warn!("Agent socket: {}", error.detail);
                    Some(AppError::new("agent_failed", error.detail))
                }
            };
            let mut tray = TrayIconBuilder::with_id("main")
                .tooltip("Workspace Harbor")
                .menu(&menu(app.handle(), settings.language == "zh")?)
                .show_menu_on_left_click(false);
            tray = tray.icon(tauri::include_image!("icons/32x32.png"));
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_icon(tauri::include_image!("icons/32x32.png"));
            }
            let tray_result = tray
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show(app, false),
                    "search" => show(app, true),
                    "reload" => {
                        if let Err(e) = reload(app) {
                            log::error!("Reload: {}", e.code);
                            let _ = app.emit("operation-error", e);
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show(tray.app_handle(), false);
                    }
                })
                .build(app);
            let mut warnings = apply_runtime(app.handle(), &settings, true);
            if let Err(e) = tray_result {
                warnings.push(AppError::new("tray_failed", e));
            }
            if let Some(error) = agent_error {
                warnings.push(error);
            }
            let no_tray = warnings.iter().any(|w| w.code == "tray_failed");
            *app.state::<AppState>().runtime_warnings.lock().unwrap() = warnings;
            if !std::env::args().any(|x| x == "--silent") || no_tray {
                show(app.handle(), std::env::args().any(|x| x == "--search"));
            }
            log::info!("Workspace Harbor started");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                save_window_state(window.app_handle());
                let state = window.state::<AppState>();
                let hide = state
                    .store
                    .lock()
                    .map(|s| s.config.settings.close_to_tray)
                    .unwrap_or(false);
                if hide && window.app_handle().tray_by_id("main").is_some() {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            config_sync::config_sync,
            load_config,
            save_config,
            reload_config,
            inspect_code,
            open_workspace,
            open_terminal,
            ai_status,
            ai_chat,
            window_control,
            export_config,
            import_config,
            hide_window,
            consume_search_request
        ])
        .build(tauri::generate_context!())
        .expect("Workspace Harbor could not initialize its desktop runtime")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Some(server) = app.try_state::<agent::Server>() {
                    server.stop();
                }
            }
        });
}
