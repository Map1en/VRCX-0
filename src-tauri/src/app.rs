use crate::bindings_export;
use crate::bootstrap;
use crate::commands;
#[cfg(target_os = "macos")]
use crate::macos_menu;
use crate::state::AppState;

use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::Emitter;
use tauri::Manager;
use tauri::WindowEvent;
use vrcx_0_application::profile::CommunityThemeConfigureInput;
use vrcx_0_application_core::{
    recommended_tokio_max_blocking_threads, recommended_tokio_worker_threads, BackendRuntimeMode,
    BackendRuntimePhase,
};
use vrcx_0_runtime_host_desktop::notification::NotificationDoNotDisturbMode;

fn stop_background_mode_and_show_window(app: &tauri::AppHandle, state: &AppState) {
    if let Err(error) = bootstrap::restore_foreground_window_from_background_mode(app, state) {
        tracing::warn!(
            error = %error,
            "failed to show main window after stopping background mode"
        );
    }
}

fn restore_or_ensure_main_window(app: &tauri::AppHandle, failure_message: &'static str) {
    let Some(state) = app.try_state::<AppState>() else {
        bootstrap::request_startup_foreground();
        return;
    };
    if let Err(error) = bootstrap::restore_foreground_window_from_background_mode(app, &state) {
        tracing::warn!(error = %error, "{failure_message}");
    }
}

fn hide_window_to_tray(window: &tauri::Window) {
    bootstrap::sidebar_auto_hide::park(window.app_handle(), true);
    let _ = window.hide();
    let _ = window.set_skip_taskbar(true);
}

fn hide_to_tray_with_background_policy(window: &tauri::Window, state: &AppState) {
    if auto_background_mode_on_tray_enabled(state) {
        if bootstrap::arm_background_delay(window.app_handle(), state) {
            hide_window_to_tray(window);
        } else {
            start_background_mode_from_shell(window.app_handle().clone());
        }
    } else {
        hide_window_to_tray(window);
    }
}

#[cfg(windows)]
pub(crate) fn toggle_main_window_from_shortcut(app: &tauri::AppHandle) {
    use vrcx_0_runtime_host_desktop::tray_shortcut::{
        tray_shortcut_window_action, TrayShortcutWindowAction, TrayShortcutWindowState,
    };
    let window = app.get_webview_window("main");
    let window_state = window.as_ref().map(|window| TrayShortcutWindowState {
        visible: window.is_visible().unwrap_or(false),
        minimized: window.is_minimized().unwrap_or(true),
        focused: window.is_focused().unwrap_or(false),
        edge_hidden: bootstrap::sidebar_auto_hide::is_edge_hidden(app),
    });
    match tray_shortcut_window_action(window_state) {
        TrayShortcutWindowAction::Show => restore_or_ensure_main_window(
            app,
            "failed to show main window from the global shortcut",
        ),
        TrayShortcutWindowAction::Hide => {
            if let (Some(window), Some(state)) = (window, app.try_state::<AppState>()) {
                hide_to_tray_with_background_policy(&window.as_ref().window(), &state);
            }
        }
    }
}

fn auto_background_mode_on_tray_enabled(state: &AppState) -> bool {
    state
        .runtime_host()
        .config_bool("backgroundModeEnabled", false)
}

fn is_background_running(mode: BackendRuntimeMode, phase: BackendRuntimePhase) -> bool {
    mode == BackendRuntimeMode::Background && phase == BackendRuntimePhase::Running
}

fn is_background_mode_hidden(app: &tauri::AppHandle, state: &AppState) -> bool {
    let snapshot = state.runtime_host().backend_runtime_snapshot();
    if !is_background_running(snapshot.mode, snapshot.phase) {
        return false;
    }
    match app.get_webview_window("main") {
        Some(window) => !window.is_visible().unwrap_or(true),
        None => true,
    }
}

fn disable_community_theme_from_tray(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        if let Err(error) = state
            .runtime_host()
            .configure_community_theme(CommunityThemeConfigureInput::Disable)
            .await
        {
            tracing::warn!(error = %error, "failed to disable community theme from tray");
            return;
        }
        if let Err(error) = app.emit("communityThemeDisableRequested", serde_json::json!({})) {
            tracing::warn!(error = %error, "failed to emit community theme disable request");
        }
        if let Err(error) = bootstrap::refresh_tray_menu(&app, &state) {
            tracing::warn!(error = %error, "failed to refresh tray menu after disabling community theme");
        }
    });
}

fn engage_privacy_lock_from_tray(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if state.runtime_host().privacy_lock().snapshot().has_password {
        if let Err(error) = commands::application::privacy_lock::engage_privacy_lock(app, &state) {
            tracing::warn!(error = %error, "failed to engage privacy lock from tray");
        }
        return;
    }
    restore_or_ensure_main_window(app, "failed to show main window for privacy lock setup");
    commands::application::privacy_lock::request_privacy_lock_setup(app, &state);
}

fn toggle_sidebar_mode_from_tray(app: &tauri::AppHandle) {
    restore_or_ensure_main_window(
        app,
        "failed to show main window before toggling sidebar mode",
    );
    if let Err(error) = app.emit("sidebarModeToggleRequested", serde_json::json!({})) {
        tracing::warn!(error = %error, "failed to emit sidebar mode toggle request");
    }
}

fn start_background_mode_from_shell(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        if let Err(error) = bootstrap::start_background_mode_for_current_session(&app, &state).await
        {
            tracing::warn!(error = %error, "failed to start background mode from tray");
        }
    });
}

fn update_desktop_widget_from_tray(
    app: &tauri::AppHandle,
    update: impl FnOnce(
            &vrcx_0_runtime_host_desktop::desktop_widget::DesktopWidget,
        ) -> vrcx_0_application_core::Result<
            vrcx_0_runtime_host_desktop::desktop_widget::DesktopWidgetSnapshot,
        > + Send
        + 'static,
) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        if let Err(error) = update(&state.runtime_host().desktop_widget()) {
            tracing::warn!(error = %error, "failed to update the activity window from tray");
        }
    });
}

fn toggle_game_isolation_from_tray(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if state.runtime_host().game_isolation_snapshot().enabled {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let Some(state) = app.try_state::<AppState>() else {
                return;
            };
            if let Err(error) = state.runtime_host().set_game_isolation_enabled(false) {
                tracing::warn!(error = %error, "failed to turn off game isolation from tray");
            }
            refresh_tray_menu_after_game_isolation_update(&app, &state);
        });
        return;
    }
    restore_or_ensure_main_window(app, "failed to show main window for game isolation");
    if let Err(error) = app.emit("gameIsolationConfirmRequested", serde_json::json!({})) {
        tracing::warn!(error = %error, "failed to emit game isolation confirm request");
    }
    refresh_tray_menu_after_game_isolation_update(app, &state);
}

fn refresh_tray_menu_after_game_isolation_update(app: &tauri::AppHandle, state: &AppState) {
    if let Err(error) = bootstrap::refresh_tray_menu(app, state) {
        tracing::warn!(error = %error, "failed to refresh tray menu after game isolation update");
    }
}

fn set_do_not_disturb_from_tray(app: &tauri::AppHandle, mode: NotificationDoNotDisturbMode) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if let Err(error) = state
        .runtime_host()
        .set_notification_do_not_disturb_mode(mode)
    {
        tracing::warn!(error = %error, "failed to update do not disturb mode from tray");
        return;
    }
    if let Err(error) = bootstrap::refresh_tray_menu(app, &state) {
        tracing::warn!(error = %error, "failed to refresh tray menu after do not disturb update");
    }
}

fn install_adaptive_tauri_async_runtime() -> tokio::runtime::Runtime {
    let worker_threads = recommended_tokio_worker_threads();
    let max_blocking_threads = recommended_tokio_max_blocking_threads();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(worker_threads)
        .max_blocking_threads(max_blocking_threads)
        .thread_name("vrcx-0-async")
        .enable_all()
        .build()
        .expect("failed to build tauri async runtime");
    tauri::async_runtime::set(runtime.handle().clone());
    runtime
}

pub fn run() {
    bootstrap::configure_webview2_environment();

    let Some(_single_instance_guard) =
        crate::single_instance_gate::try_acquire_or_notify_existing()
    else {
        return;
    };

    let app_data_dir = match vrcx_0_platform::app_paths::resolve_app_data_dir() {
        Ok(resolution) => {
            bootstrap::init_error_logging(Some(resolution.current_dir.clone()));
            resolution
        }
        Err(error) => {
            bootstrap::init_error_logging(None);
            panic!("failed to resolve app data directory: {error}");
        }
    };

    bootstrap::init_tls_crypto_provider();
    let _async_runtime = install_adaptive_tauri_async_runtime();
    bootstrap::linux_rendering::apply_webkit_workaround();

    let setup_app_data_dir = app_data_dir.clone();
    let builder = tauri::Builder::default()
        .manage(bootstrap::linux_rendering::LinuxRenderingState::default())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Spawn onto a worker thread so run_on_main_thread actually defers the window
            // rebuild; running it inline here would block the second instance and leave two
            // instances alive.
            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                let inner_handle = app_handle.clone();
                let _ = app_handle.run_on_main_thread(move || {
                    restore_or_ensure_main_window(
                        &inner_handle,
                        "failed to show main window from single instance",
                    );
                });
            });
        }))
        .plugin(tauri_plugin_deep_link::init())
        .register_asynchronous_uri_scheme_protocol("vrcx-0-img", move |ctx, request, responder| {
            let app_handle = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let response = match app_handle.try_state::<AppState>() {
                    Some(state) => bootstrap::screenshot_protocol_response(request, &state),
                    None => tauri::http::Response::builder()
                        .status(tauri::http::StatusCode::SERVICE_UNAVAILABLE)
                        .body(Vec::new().into())
                        .unwrap(),
                };
                responder.respond(response);
            });
        })
        .register_asynchronous_uri_scheme_protocol(
            "vrcx-0-thumb",
            move |ctx, request, responder| {
                let app_handle = ctx.app_handle().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let response = match app_handle.try_state::<AppState>() {
                        Some(state) => {
                            bootstrap::screenshot_thumbnail_protocol_response(request, &state)
                        }
                        None => tauri::http::Response::builder()
                            .status(tauri::http::StatusCode::SERVICE_UNAVAILABLE)
                            .body(Vec::new().into())
                            .unwrap(),
                    };
                    responder.respond(response);
                });
            },
        )
        .register_asynchronous_uri_scheme_protocol(
            "vrcx-0-bg-img",
            move |ctx, request, responder| {
                let app_handle = ctx.app_handle().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let response = match app_handle.try_state::<AppState>() {
                        Some(state) => {
                            bootstrap::background_image_protocol_response(request, &state)
                        }
                        None => tauri::http::Response::builder()
                            .status(tauri::http::StatusCode::SERVICE_UNAVAILABLE)
                            .body(Vec::new().into())
                            .unwrap(),
                    };
                    responder.respond(response);
                });
            },
        )
        .register_asynchronous_uri_scheme_protocol(
            "vrcx-0-recap-audio",
            move |ctx, request, responder| {
                let app_handle = ctx.app_handle().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let response = match app_handle
                        .try_state::<vrcx_0_runtime_host_desktop::RecapAudioRuntime>()
                    {
                        Some(recap_audio) => {
                            bootstrap::recap_audio_protocol_response(&request, &recap_audio)
                        }
                        None => tauri::http::Response::builder()
                            .status(tauri::http::StatusCode::SERVICE_UNAVAILABLE)
                            .body(Vec::new().into())
                            .unwrap(),
                    };
                    responder.respond(response);
                });
            },
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_updater::Builder::new()
                // A keyless build keeps a placeholder key so it trusts no update.
                .pubkey(
                    bootstrap::updater_public_key()
                        .unwrap_or("TAURI_UPDATER_PUBLIC_KEY_NOT_CONFIGURED"),
                )
                .build(),
        )
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(bootstrap::MAIN_WINDOW_STATE_FLAGS)
                .skip_initial_state("main")
                .build(),
        );

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        Some(vec!["--autostart"]),
    ));

    builder
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }

            if matches!(event, WindowEvent::Focused(false) | WindowEvent::Destroyed) {
                if let Err(error) = bootstrap::tray_shortcut::stop_recording(window.app_handle()) {
                    tracing::warn!(%error, "failed to stop global shortcut recording");
                }
            }

            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            if matches!(event, WindowEvent::Destroyed) {
                use webkit2gtk::glib;
                glib::idle_add_once(|| {
                    // SAFETY: `malloc_trim(0)` is a thread-safe glibc extension that releases free
                    // heap memory back to the OS after GTK/WebKit widgets have been destroyed.
                    // It takes a numeric pad argument and does not dereference any raw pointers.
                    unsafe {
                        libc::malloc_trim(0);
                    }
                });
            }

            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let snapshot = state.runtime_host().backend_runtime_snapshot();
                if is_background_running(snapshot.mode, snapshot.phase) {
                    return;
                }

                if state
                    .runtime_host()
                    .storage_get("VRCX_CloseToTray")
                    .as_deref()
                    == Some("true")
                {
                    api.prevent_close();
                    hide_to_tray_with_background_policy(window, &state);
                } else {
                    api.prevent_close();
                    commands::host::window::request_application_exit(window.app_handle());
                }
            }
        })
        .on_tray_icon_event(|app, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                restore_or_ensure_main_window(app, "failed to show main window from tray");
            }
            _ => {}
        })
        .setup(move |app| bootstrap::setup_app_with_data_dir(app, setup_app_data_dir.clone()))
        .on_menu_event(|app, event| match event.id().0.as_str() {
            "tray-open" => {
                restore_or_ensure_main_window(app, "failed to open main window from tray menu");
            }
            "tray-toggle-background-mode" | "tray-stop-background-mode" => {
                if let Some(state) = app.try_state::<AppState>() {
                    if is_background_mode_hidden(app, &state) {
                        stop_background_mode_and_show_window(app, &state);
                    } else {
                        start_background_mode_from_shell(app.clone());
                    }
                }
            }
            "tray-privacy-lock" => {
                engage_privacy_lock_from_tray(app);
            }
            "tray-toggle-sidebar-mode" => {
                toggle_sidebar_mode_from_tray(app);
            }
            "tray-disable-theme" => {
                disable_community_theme_from_tray(app);
            }
            "tray-dnd-one-hour" => {
                set_do_not_disturb_from_tray(app, NotificationDoNotDisturbMode::OneHour);
            }
            "tray-dnd-three-hours" => {
                set_do_not_disturb_from_tray(app, NotificationDoNotDisturbMode::ThreeHours);
            }
            "tray-dnd-until-stopped" => {
                set_do_not_disturb_from_tray(app, NotificationDoNotDisturbMode::UntilStopped);
            }
            "tray-dnd-turn-off" => {
                set_do_not_disturb_from_tray(app, NotificationDoNotDisturbMode::Off);
            }
            "tray-game-isolation" => {
                toggle_game_isolation_from_tray(app);
            }
            "tray-desktop-widget-on" => {
                update_desktop_widget_from_tray(app, |widget| widget.set_enabled(true));
            }
            "tray-desktop-widget-show" => {
                update_desktop_widget_from_tray(app, |widget| {
                    widget.bring_to_front();
                    Ok(widget.snapshot())
                });
            }
            "tray-desktop-widget-pin" => {
                update_desktop_widget_from_tray(app, |widget| widget.toggle_pinned());
            }
            "tray-desktop-widget-click-through" => {
                update_desktop_widget_from_tray(app, |widget| widget.toggle_click_through());
            }
            "tray-desktop-widget-close" => {
                update_desktop_widget_from_tray(app, |widget| widget.set_enabled(false));
            }
            "tray-rebuild-ui" => {
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = bootstrap::rebuild_main_window(&app_handle).await {
                        tracing::warn!(error = %error, "failed to rebuild main window from tray");
                    }
                });
            }
            "tray-exit" => {
                commands::host::window::request_application_exit(app);
            }
            id if id.starts_with("mac-menu-") => {
                #[cfg(target_os = "macos")]
                if let Err(error) = macos_menu::emit_menu_action(app, id) {
                    tracing::warn!(error = %error, id, "failed to emit macOS menu action");
                }
            }
            _ => {}
        })
        .invoke_handler(bindings_export::builder().invoke_handler())
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } = event
            {
                if !has_visible_windows {
                    restore_or_ensure_main_window(
                        app,
                        "failed to show main window from macOS Dock",
                    );
                }
                return;
            }

            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_some() {
                    return;
                }
                let Some(state) = app.try_state::<AppState>() else {
                    return;
                };
                if state.is_main_window_rebuild_in_progress() {
                    api.prevent_exit();
                    return;
                }
                api.prevent_exit();
                let snapshot = state.runtime_host().backend_runtime_snapshot();
                if !is_background_running(snapshot.mode, snapshot.phase) {
                    commands::host::window::request_application_exit(app);
                }
            }
        });
}
