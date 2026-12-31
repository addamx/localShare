#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apierr;
mod auth;
mod clipboard;
mod capture;
mod desktop_files;
mod commands;
mod events;
mod file_transfer;
mod http_server;
mod migration;
mod network;
mod presence;
mod state;
mod store;
mod settings;

use tauri::{menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, Emitter, Manager, PhysicalPosition, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::watch;

/// Shared shutdown signal for tasks owned by the Tauri process.
/// A watch channel keeps the terminal value observable even when a task is
/// scheduled after the exit callback has fired.
#[derive(Clone)]
struct RuntimeControl {
    shutdown: watch::Sender<bool>,
}

impl RuntimeControl {
    fn new() -> Self {
        let (shutdown, _) = watch::channel(false);
        Self { shutdown }
    }

    fn subscribe(&self) -> watch::Receiver<bool> {
        self.shutdown.subscribe()
    }

    fn stop(&self) {
        let _ = self.shutdown.send(true);
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let settings = app.state::<state::AppState>().settings();
                        if settings.shortcut.parse().ok().as_ref() == Some(shortcut) {
                            toggle_main_window(app);
                        } else {
                            let app = app.clone();
                            tauri::async_runtime::spawn(async move {
                                if let Err(error) = capture::start_capture(app.clone()).await {
                                    let _ = app.emit("capture-error", error.message);
                                }
                            });
                        }
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                show_main_window(&window);
            }
        }))
        .manage(state::AppState::new())
        .manage(RuntimeControl::new())
        .manage(desktop_files::Preview::default())
        .setup(|app| {
            let state = app.state::<state::AppState>().inner().clone();
            let runtime_control = app.state::<RuntimeControl>().inner().clone();
            let settings = state.settings();
            if !settings.shortcut.is_empty() {
                if let Err(error) = app.global_shortcut().register(settings.shortcut.as_str()) {
                    state.set_runtime_status(format!("shortcut registration failed: {error}"), None);
                }
            }
            app.get_webview_window("preview").unwrap().set_ignore_cursor_events(true)?;
            if !app.global_shortcut().is_registered(settings.capture_shortcut.as_str()) {
                // 若系统组合已被占用，仍保留顶部入口，设置页显示实际注册状态。
                let _ = app.global_shortcut().register(settings.capture_shortcut.as_str());
            }
            let show_item = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出 localShare", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;
            TrayIconBuilder::new()
                .icon(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?)
                .tooltip("localShare")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window_centered(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main_window_centered(tray.app_handle());
                    }
                })
                .build(app)?;
            clipboard::start_monitor(app.handle().clone(), state.store.clone(), state.device_id.clone(), runtime_control.subscribe());
            if !settings.start_hidden {
                if let Some(window) = app.get_webview_window("main") {
                    window.set_always_on_top(settings.pinned)?;
                    let _ = window.show();
                }
            } else if let Some(window) = app.get_webview_window("main") {
                window.set_always_on_top(settings.pinned)?;
            }
            if let Some(window) = app.get_webview_window("main") {
                let hidden_window = window.clone();
                window.on_window_event(move |event| {
                    match event {
                        WindowEvent::CloseRequested { api, .. } => {
                            api.prevent_close();
                            let _ = hidden_window.hide();
                        }
                        WindowEvent::Focused(false) if !hidden_window.state::<state::AppState>().settings().pinned => {
                            // Windows 的事件来自 WebView；重新唤起时的内部焦点切换
                            // 也会触发失焦，只有前台窗口确实离开应用才隐藏。
                            #[cfg(windows)]
                            let inactive = hidden_window.hwnd().map(|hwnd| unsafe {
                                use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindow, GW_OWNER};
                                // 系统另存为对话框属于工作台，打开时保留主窗口。
                                let foreground = GetForegroundWindow();
                                foreground != hwnd.0 && GetWindow(foreground, GW_OWNER) != hwnd.0
                            });
                            #[cfg(not(windows))]
                            let inactive = hidden_window.is_focused().map(|focused| !focused);
                            if matches!(inactive, Ok(true)) {
                                let _ = hidden_window.hide();
                            }
                        }
                        _ => {}
                    }
                });
            }
            let presence = presence::Presence::new();
            presence.heartbeat(state.device_id.clone(), "localShare", "desktop", None);
            let heartbeat_presence = presence.clone();
            let heartbeat_device_id = state.device_id.clone();
            let mut heartbeat_shutdown = runtime_control.subscribe();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
                loop {
                    tokio::select! {
                        _ = interval.tick() => {
                            heartbeat_presence.heartbeat(heartbeat_device_id.clone(), "localShare", "desktop", None);
                        }
                        result = heartbeat_shutdown.changed() => {
                            if result.is_err() || *heartbeat_shutdown.borrow() {
                                break;
                            }
                        }
                    }
                }
            });
            let context = http_server::HttpContext {
                store: state.store.clone(),
                auth: std::sync::Arc::new(state.auth.clone()),
                broker: state.broker.clone(),
                presence,
                transfers: state.transfers.clone(),
                pair_requests: state.pair_requests.clone(),
                linked_devices: state.linked_devices.clone(),
                app: app.handle().clone(),
                shutdown: runtime_control.subscribe(),
            };
            let router = http_server::router(context);
            let runtime_app = app.handle().clone();
            let http_shutdown = runtime_control.subscribe();
            tauri::async_runtime::spawn(async move {
                let (listener, port) = match bind_http_listener().await {
                    Some(value) => value,
                    None => {
                        state.set_runtime_status("failed: no available port", None);
                        let _ = runtime_app.emit(events::RUNTIME_STATUS, events::RuntimeStatusPayload {
                            status: "failed: no available port".into(),
                            http_port: None,
                            http_host: None,
                        });
                        return;
                    }
                };
                state.set_runtime_status("running", Some(port));
                let _ = runtime_app.emit(events::RUNTIME_STATUS, events::RuntimeStatusPayload {
                    status: "running".into(),
                    http_port: Some(port),
                    http_host: Some(network::access_host()),
                });
                let shutdown = async move {
                    await_shutdown(http_shutdown).await;
                };
                if let Err(error) = axum::serve(listener, router).with_graceful_shutdown(shutdown).await {
                    let status = format!("failed: {error}");
                    state.set_runtime_status(status.clone(), Some(port));
                    let _ = runtime_app.emit(events::RUNTIME_STATUS, events::RuntimeStatusPayload {
                        status,
                        http_port: Some(port),
                        http_host: Some(network::access_host()),
                    });
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            desktop_files::preview_image,
            desktop_files::show_preview,
            desktop_files::save_clipboard_file,
            capture::start_capture,
            capture::capture_screen,
            capture::show_capture,
            capture::finish_capture,
            capture::cancel_capture,
            commands::get_bootstrap_context,
            commands::list_clipboard_items,
            commands::activate_clipboard_item,
            commands::share_clipboard_item,
            commands::update_clipboard_item_pin,
            commands::delete_clipboard_item,
            commands::clear_clipboard_history,
            commands::copy_text,
            commands::get_desktop_settings,
            commands::update_desktop_settings,
            commands::get_connectivity_report,
            commands::rotate_session_token,
            commands::list_linked_web_devices,
            commands::remove_linked_web_device,
            commands::list_pair_requests,
            commands::request_pairing,
            commands::approve_pair_request,
            commands::reject_pair_request,
        ])
        .build(tauri::generate_context!())
        .expect("error while building localShare")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<RuntimeControl>().stop();
            }
        });
}

fn toggle_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            show_main_window_at_cursor(&window);
        }
    }
}

fn show_main_window_centered(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            return;
        }
        let _ = window.center();
        show_main_window(&window);
    }
}

fn show_main_window_at_cursor(window: &tauri::WebviewWindow) {
    if let (Ok(cursor), Ok(size)) = (window.cursor_position(), window.outer_size()) {
        let mut x = cursor.x as i32 - size.width as i32 / 2;
        // 保持水平居中，并将窗口相对鼠标位置上移约 120px。
        let mut y = cursor.y as i32 - 112;
        if let Ok(Some(monitor)) = window.monitor_from_point(cursor.x, cursor.y) {
            let area = monitor.work_area();
            let max_x = area.position.x + area.size.width as i32 - size.width as i32;
            let max_y = area.position.y + area.size.height as i32 - size.height as i32;
            x = x.clamp(area.position.x, max_x);
            y = y.clamp(area.position.y, max_y);
        }
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    show_main_window(window);
}

fn show_main_window(window: &tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit(events::WINDOW_SHOWN, ());
}

async fn bind_http_listener() -> Option<(tokio::net::TcpListener, u16)> {
    for port in 8765..=8785 {
        if let Ok(listener) = tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            return Some((listener, port));
        }
    }
    None
}

async fn await_shutdown(mut shutdown: watch::Receiver<bool>) {
    if *shutdown.borrow() {
        return;
    }
    while shutdown.changed().await.is_ok() {
        if *shutdown.borrow() {
            return;
        }
    }
}
