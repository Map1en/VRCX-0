use std::collections::HashMap;
use std::time::Duration;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindowBuilder};
use tauri_plugin_window_state::{AppHandleExt, StateFlags, WindowExt};

use crate::error::AppError;
use crate::state::{AppState, BACKGROUND_MODE_RESUME_ROUTE_STORAGE_KEY};
use vrcx_0_application_core::{
    BackendRuntimeMode, BackendRuntimePhase, BackendRuntimeSnapshot, GuiRuntimeMode,
};
use vrcx_0_runtime_host_desktop::notification::NotificationDoNotDisturbMode;

use super::adapters::start_host_services;
use super::notification::{is_background_mode_active, is_community_theme_enabled, tray_labels};
use super::{
    cancel_background_delay, show_auth_failure_notification_after_backend_start_error,
    show_background_mode_started_notification,
};

const MAIN_WINDOW_REBUILD_DESTROY_TIMEOUT: Duration = Duration::from_secs(2);
const MAIN_WINDOW_REBUILD_DESTROY_POLL_INTERVAL: Duration = Duration::from_millis(50);

pub(crate) const MAIN_WINDOW_STATE_FLAGS: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED)
    .union(StateFlags::FULLSCREEN);

#[derive(serde::Deserialize)]
struct SavedWindowSize {
    width: u32,
    height: u32,
}

#[cfg(target_os = "windows")]
const WINDOW_CHROME_STATE_EVENT: &str = "windowChromeState";
#[cfg(target_os = "windows")]
const WINDOW_EDGE_TOLERANCE: i32 = 2;
#[cfg(target_os = "windows")]
const WINDOW_DOCKED_EDGE_COUNT: usize = 2;

#[cfg(target_os = "windows")]
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowChromeState {
    maximized: bool,
    docked: bool,
    focused: bool,
}

pub fn ensure_main_window(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if app.get_webview_window("main").is_none() {
        let state = app.state::<AppState>();
        create_main_window(app, state.runtime_host().proxy_url(), true)?;
        configure_windows_webview_settings(app);
    }
    let state = app.state::<AppState>();
    start_host_services(app, &state);
    present_main_window(app);
    let _ = refresh_tray_menu(app, &state);
    Ok(())
}

pub(crate) async fn rebuild_main_window(
    app: &tauri::AppHandle,
    present: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let state = app.state::<AppState>();
    let _rebuild_guard = state.try_begin_main_window_rebuild().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "main window rebuild is already in progress",
        )
    })?;
    super::capture_background_resume_route(app, &state);

    if let Some(window) = app.get_webview_window("main") {
        super::sidebar_auto_hide::park(app, true);
        window.destroy()?;
        wait_for_main_window_destroyed(app).await?;
        vrcx_0_host_desktop::taskbar_overlay::forget_taskbar_overlay_notification();
    }

    create_main_window(app, state.runtime_host().proxy_url(), present)?;
    configure_windows_webview_settings(app);
    start_host_services(app, &state);
    if present {
        present_main_window(app);
    } else if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
        let _ = window.set_skip_taskbar(true);
    }
    let _ = refresh_tray_menu(app, &state);
    Ok(())
}

async fn wait_for_main_window_destroyed(
    app: &tauri::AppHandle,
) -> Result<(), Box<dyn std::error::Error>> {
    let wait_until_destroyed = async {
        while app.get_webview_window("main").is_some() {
            tokio::time::sleep(MAIN_WINDOW_REBUILD_DESTROY_POLL_INTERVAL).await;
        }
    };

    tokio::time::timeout(MAIN_WINDOW_REBUILD_DESTROY_TIMEOUT, wait_until_destroyed)
        .await
        .map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "main window label was not released before rebuild timeout",
            )
        })?;
    Ok(())
}

pub fn destroy_main_window_for_background_mode(app: &tauri::AppHandle) {
    super::sidebar_auto_hide::park(app, true);
    if let Some(window) = app.get_webview_window("main") {
        if let Err(error) = destroy_main_window_releasing_web_process(&window) {
            tracing::warn!(error = %error, "failed to destroy main window for background mode");
            let _ = window.hide();
            let _ = window.set_skip_taskbar(true);
        } else {
            vrcx_0_host_desktop::taskbar_overlay::forget_taskbar_overlay_notification();
        }
    }
}

pub(super) fn destroy_main_window_releasing_web_process(
    window: &tauri::WebviewWindow,
) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    use webkit2gtk::WebViewExt;

    #[cfg(target_os = "linux")]
    if let Err(error) =
        window.with_webview(|platform_webview| platform_webview.inner().terminate_web_process())
    {
        tracing::warn!(
            ?error,
            "failed to terminate WebKit process for background mode"
        );
    }
    let result = window.destroy();
    #[cfg(target_os = "linux")]
    if result.is_err() {
        let _ = window.with_webview(|platform_webview| platform_webview.inner().reload());
    }
    result
}

pub fn capture_background_resume_route(app: &tauri::AppHandle, state: &AppState) {
    let route = app
        .get_webview_window("main")
        .and_then(|window| window.url().ok())
        .and_then(|url| normalize_background_resume_route(url.fragment().unwrap_or_default()));
    match route {
        Some(route) => {
            state.runtime_host().storage_set(
                BACKGROUND_MODE_RESUME_ROUTE_STORAGE_KEY.to_string(),
                route.clone(),
            );
            state.set_background_resume_route(Some(route));
        }
        None => {
            let _ = state
                .runtime_host()
                .storage_remove(BACKGROUND_MODE_RESUME_ROUTE_STORAGE_KEY);
            state.set_background_resume_route(None);
        }
    }
}

pub async fn start_background_mode_for_current_session(
    app: &tauri::AppHandle,
    state: &AppState,
) -> Result<BackendRuntimeSnapshot, AppError> {
    cancel_background_delay(state);
    super::capture_background_resume_route(app, state);
    let snapshot = match state
        .runtime_host()
        .start_gui_backend_runtime(GuiRuntimeMode::Background)
        .await
    {
        Ok(snapshot) => snapshot,
        Err(error) => {
            show_auth_failure_notification_after_backend_start_error(app, state, &error);
            let _ = refresh_tray_menu(app, state);
            return Err(error.into());
        }
    };
    let current = state.runtime_host().backend_runtime_snapshot();
    if snapshot.mode == BackendRuntimeMode::Background
        && current.mode == BackendRuntimeMode::Background
        && current.phase == BackendRuntimePhase::Running
    {
        show_background_mode_started_notification(app, state);
        state.runtime_host().set_frontend_tray_notification(false);
        super::destroy_main_window_for_background_mode(app);
    }
    let _ = refresh_tray_menu(app, state);
    Ok(snapshot)
}

pub fn restore_foreground_window_from_background_mode(
    app: &tauri::AppHandle,
    state: &AppState,
) -> Result<BackendRuntimeSnapshot, Box<dyn std::error::Error>> {
    let current = state.runtime_host().backend_runtime_snapshot();
    if current.mode != BackendRuntimeMode::Background {
        ensure_main_window(app)?;
        let _ = refresh_tray_menu(app, state);
        return Ok(current);
    }
    let snapshot = state
        .runtime_host()
        .set_gui_backend_runtime_mode(GuiRuntimeMode::Foreground);
    ensure_main_window(app)?;
    let _ = refresh_tray_menu(app, state);
    Ok(snapshot)
}

fn normalize_background_resume_route(raw: &str) -> Option<String> {
    let route = raw.trim().trim_start_matches('#').trim();
    if route.is_empty()
        || route == "/"
        || route.starts_with("/login")
        || !route.starts_with('/')
        || route.starts_with("//")
        || route.len() > 2048
        || route.chars().any(char::is_control)
        || route.contains('\\')
    {
        return None;
    }
    Some(route.to_string())
}

fn present_main_window(app: &tauri::AppHandle) {
    super::sidebar_auto_hide::park(app, false);
    if let Some(state) = app.try_state::<AppState>() {
        cancel_background_delay(&state);
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_skip_taskbar(false);
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    #[cfg(windows)]
    if let Some(handle) = crate::commands::host::window::main_window_handle(app) {
        vrcx_0_host_desktop::taskbar_overlay::reapply_taskbar_overlay_notification(handle);
    }
}

pub(super) fn create_main_window(
    app: &tauri::AppHandle,
    proxy_url: Option<&str>,
    visible: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if app.get_webview_window("main").is_some() {
        return Ok(());
    }

    let window_config = app
        .config()
        .app
        .windows
        .iter()
        .find(|config| config.label == "main")
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "missing main window config")
        })?;

    let mut builder = WebviewWindowBuilder::from_config(app, window_config)?.visible(visible);
    let state = app.state::<AppState>();
    super::linux_rendering::resolve(app, &state);
    #[cfg(target_os = "windows")]
    {
        let system_frame = state
            .runtime_host()
            .storage_get("VRCX_SystemWindowFrame")
            .as_deref()
            == Some("true");
        if !system_frame {
            builder = builder.transparent(true).shadow(false);
        }
        builder = builder
            .initialization_script(format!(
                "window.__VRCX_SYSTEM_WINDOW_FRAME__ = {system_frame};"
            ))
            .browser_accelerator_keys(cfg!(feature = "devtools"));
    }
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .decorations(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .traffic_light_position(tauri::LogicalPosition::new(16.0, 16.0));
    }
    if let Some(route) = state.take_background_resume_route() {
        let route = serde_json::to_string(&route)?;
        builder = builder.initialization_script(format!(
            r#"
(() => {{
  const route = {route};
  if (typeof route === 'string' && route.startsWith('/')) {{
    window.__VRCX_BACKGROUND_ROUTE_RESUME_PENDING__ = true;
    window.location.hash = `#${{route}}`;
  }}
}})();
"#
        ));
    }
    if let Some(proxy_url) = proxy_url {
        let proxy_url = proxy_url
            .parse()
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
        builder = builder.proxy_url(proxy_url);
    }
    builder = builder.browser_extensions_enabled(false);

    if let Err(error) = app.save_window_state(MAIN_WINDOW_STATE_FLAGS) {
        tracing::warn!(
            ?error,
            "failed to save window state before creating main window"
        );
    }
    let main_window = builder.build()?;
    restore_main_window_state(&main_window);
    super::sidebar_auto_hide::attach(&main_window);
    super::webview_crash::attach(&main_window);
    #[cfg(target_os = "windows")]
    if let Ok(handle) = main_window.hwnd() {
        vrcx_0_host_desktop::window_icon::apply_window_icon(handle.0 as isize);
    }
    #[cfg(target_os = "windows")]
    attach_window_chrome_state_events(&main_window);
    #[cfg(target_os = "windows")]
    attach_minimized_state_sync(&main_window);
    #[cfg(target_os = "windows")]
    super::webview_visibility::attach(&main_window);
    #[cfg(not(target_os = "windows"))]
    let _ = main_window;
    Ok(())
}

fn restore_main_window_state(window: &tauri::WebviewWindow) {
    let mut flags = MAIN_WINDOW_STATE_FLAGS;
    if let Some(saved) = saved_main_window_size(window.app_handle()) {
        let monitors = window.available_monitors().unwrap_or_default();
        let fits = size_fits_monitors(
            PhysicalSize::new(saved.width, saved.height),
            monitors
                .iter()
                .map(|monitor| (*monitor.position(), *monitor.size())),
        );
        if !fits {
            tracing::warn!(
                width = saved.width,
                height = saved.height,
                "ignoring saved main window size that exceeds every monitor"
            );
            flags.remove(StateFlags::SIZE);
        }
    }
    if let Err(error) = window.restore_state(flags) {
        tracing::warn!(?error, "failed to restore main window state");
    }
}

fn saved_main_window_size(app: &tauri::AppHandle) -> Option<SavedWindowSize> {
    let path = app.path().app_config_dir().ok()?.join(app.filename());
    let bytes = std::fs::read(path).ok()?;
    let mut states: HashMap<String, SavedWindowSize> = serde_json::from_slice(&bytes).ok()?;
    states.remove("main")
}

fn size_fits_monitors(
    size: PhysicalSize<u32>,
    monitors: impl IntoIterator<Item = (PhysicalPosition<i32>, PhysicalSize<u32>)>,
) -> bool {
    let bounds = monitors
        .into_iter()
        .map(|(position, size)| {
            let left = i64::from(position.x);
            let top = i64::from(position.y);
            (
                left,
                top,
                left + i64::from(size.width),
                top + i64::from(size.height),
            )
        })
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
    let Some((left, top, right, bottom)) = bounds else {
        return true;
    };
    i64::from(size.width) <= right - left && i64::from(size.height) <= bottom - top
}

#[cfg(target_os = "windows")]
fn attach_window_chrome_state_events(window: &tauri::WebviewWindow) {
    let chrome_window = window.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_) => {
            let focused = chrome_window.is_focused().unwrap_or(true);
            emit_window_chrome_state(&chrome_window, focused);
        }
        tauri::WindowEvent::Focused(focused) => {
            emit_window_chrome_state(&chrome_window, *focused);
        }
        _ => {}
    });
}

#[cfg(target_os = "windows")]
fn attach_minimized_state_sync(window: &tauri::WebviewWindow) {
    let sync_window = window.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Resized(_))
            && sync_window.is_minimized().unwrap_or(false)
        {
            // tao only records minimize from WM_SYSCOMMAND; a window minimized by a plain
            // ShowWindow loses WS_MINIMIZE on the next hide() and the window-state plugin
            // then saves the minimized rect as the window size.
            let _ = sync_window.minimize();
        }
    });
}

#[cfg(target_os = "windows")]
fn emit_window_chrome_state(window: &tauri::WebviewWindow, focused: bool) {
    use tauri::Emitter;

    if super::sidebar_auto_hide::is_animating(window.app_handle()) {
        return;
    }

    let maximized = window.is_maximized().unwrap_or(false);
    let state = WindowChromeState {
        maximized,
        docked: maximized || is_window_docked(window),
        focused,
    };
    let _ = window.emit(WINDOW_CHROME_STATE_EVENT, state);
}

#[cfg(target_os = "windows")]
fn is_window_docked(window: &tauri::WebviewWindow) -> bool {
    let Ok(Some(monitor)) = window.current_monitor() else {
        return false;
    };
    let (Ok(position), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return false;
    };
    let area = monitor.work_area();
    let area_right = area.position.x + area.size.width as i32;
    let area_bottom = area.position.y + area.size.height as i32;
    let edges = [
        (position.x - area.position.x).abs() <= WINDOW_EDGE_TOLERANCE,
        (position.y - area.position.y).abs() <= WINDOW_EDGE_TOLERANCE,
        (position.x + size.width as i32 - area_right).abs() <= WINDOW_EDGE_TOLERANCE,
        (position.y + size.height as i32 - area_bottom).abs() <= WINDOW_EDGE_TOLERANCE,
    ];
    edges.iter().filter(|edge| **edge).count() >= WINDOW_DOCKED_EDGE_COUNT
}

pub(super) fn configure_windows_webview_settings(app: &tauri::AppHandle) {
    #[cfg(target_os = "windows")]
    if let Some(webview) = app.get_webview_window("main") {
        if let Err(error) = webview.with_webview(|platform_webview| {
            let result = unsafe {
                platform_webview
                    .controller()
                    .CoreWebView2()
                    .and_then(|webview| webview.Settings())
                    .and_then(|settings| {
                        settings.SetAreDefaultContextMenusEnabled(false)?;
                        settings.SetAreDefaultScriptDialogsEnabled(false)?;
                        settings.SetAreHostObjectsAllowed(false)
                    })
            };

            if let Err(error) = result {
                tracing::warn!(?error, "failed to configure WebView2 settings");
            }
        }) {
            tracing::warn!(?error, "failed to access WebView2 instance");
        }
    }

    #[cfg(not(target_os = "windows"))]
    let _ = app;
}

pub(super) fn configure_tray(app: &tauri::App, state: &AppState) -> Result<(), tauri::Error> {
    #[cfg(target_os = "linux")]
    {
        let mut tray = tauri::tray::TrayIconBuilder::with_id("main").tooltip("VRCX-0");
        if let Some(icon) = crate::commands::host::window::tray_icon_image(false) {
            tray = tray.icon(icon.clone());
        }
        if let Err(error) = tray.build(app) {
            tracing::warn!(
                ?error,
                "system tray disabled: failed to create the tray icon"
            );
            return Ok(());
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(tray) = app.tray_by_id("main") {
        crate::commands::host::window::apply_tray_icon(&tray, false);
    }
    refresh_tray_menu(app.handle(), state)
}

pub fn refresh_tray_menu(app: &tauri::AppHandle, state: &AppState) -> Result<(), tauri::Error> {
    if let Some(tray) = app.tray_by_id("main") {
        let labels = tray_labels(state);
        let background_mode_active = is_background_mode_active(state);
        let community_theme_enabled = is_community_theme_enabled(state);
        let do_not_disturb = state.runtime_host().notification_do_not_disturb_snapshot();
        let privacy_lock = state.runtime_host().privacy_lock().snapshot();
        let game_isolation = state.runtime_host().game_isolation_snapshot();
        let open_item = MenuItem::with_id(app, "tray-open", labels.open, true, None::<&str>)?;
        let background_item = CheckMenuItem::with_id(
            app,
            "tray-toggle-background-mode",
            labels.background_mode,
            true,
            background_mode_active,
            None::<&str>,
        )?;
        let do_not_disturb_one_hour = CheckMenuItem::with_id(
            app,
            "tray-dnd-one-hour",
            labels.do_not_disturb_one_hour,
            true,
            do_not_disturb.mode == NotificationDoNotDisturbMode::OneHour,
            None::<&str>,
        )?;
        let do_not_disturb_three_hours = CheckMenuItem::with_id(
            app,
            "tray-dnd-three-hours",
            labels.do_not_disturb_three_hours,
            true,
            do_not_disturb.mode == NotificationDoNotDisturbMode::ThreeHours,
            None::<&str>,
        )?;
        let do_not_disturb_until_stopped = CheckMenuItem::with_id(
            app,
            "tray-dnd-until-stopped",
            labels.do_not_disturb_until_stopped,
            true,
            do_not_disturb.mode == NotificationDoNotDisturbMode::UntilStopped,
            None::<&str>,
        )?;
        let do_not_disturb_turn_off = MenuItem::with_id(
            app,
            "tray-dnd-turn-off",
            labels.do_not_disturb_turn_off,
            do_not_disturb.mode != NotificationDoNotDisturbMode::Off,
            None::<&str>,
        )?;
        let do_not_disturb_menu = Submenu::with_id_and_items(
            app,
            "tray-dnd",
            labels.do_not_disturb,
            true,
            &[
                &do_not_disturb_one_hour,
                &do_not_disturb_three_hours,
                &do_not_disturb_until_stopped,
                &do_not_disturb_turn_off,
            ],
        )?;
        let game_isolation_item = CheckMenuItem::with_id(
            app,
            "tray-game-isolation",
            labels.game_isolation,
            true,
            game_isolation.enabled,
            None::<&str>,
        )?;
        #[cfg(target_os = "linux")]
        let rebuild_ui_item = MenuItem::with_id(
            app,
            "tray-rebuild-ui",
            labels.rebuild_ui,
            !background_mode_active,
            None::<&str>,
        )?;
        let sidebar_mode_item = CheckMenuItem::with_id(
            app,
            "tray-toggle-sidebar-mode",
            labels.sidebar_mode,
            !background_mode_active,
            super::sidebar_auto_hide::sidebar_mode(),
            None::<&str>,
        )?;
        let disable_theme_item = MenuItem::with_id(
            app,
            "tray-disable-theme",
            labels.disable_theme,
            true,
            None::<&str>,
        )?;
        let desktop_widget = state.runtime_host().desktop_widget().snapshot();
        let desktop_widget_menu =
            Submenu::with_id(app, "tray-desktop-widget", &labels.desktop_widget, true)?;
        if desktop_widget.enabled {
            desktop_widget_menu.append(&MenuItem::with_id(
                app,
                "tray-desktop-widget-show",
                &labels.desktop_widget_show,
                true,
                None::<&str>,
            )?)?;
            desktop_widget_menu.append(&CheckMenuItem::with_id(
                app,
                "tray-desktop-widget-pin",
                &labels.desktop_widget_pin,
                true,
                desktop_widget.pinned,
                None::<&str>,
            )?)?;
            desktop_widget_menu.append(&CheckMenuItem::with_id(
                app,
                "tray-desktop-widget-click-through",
                &labels.desktop_widget_click_through,
                true,
                desktop_widget.click_through,
                None::<&str>,
            )?)?;
            desktop_widget_menu.append(&MenuItem::with_id(
                app,
                "tray-desktop-widget-close",
                &labels.desktop_widget_close,
                true,
                None::<&str>,
            )?)?;
        } else {
            desktop_widget_menu.append(&MenuItem::with_id(
                app,
                "tray-desktop-widget-on",
                &labels.desktop_widget_turn_on,
                true,
                None::<&str>,
            )?)?;
        }
        let lock_item =
            MenuItem::with_id(app, "tray-privacy-lock", labels.lock, true, None::<&str>)?;
        let exit_item = MenuItem::with_id(app, "tray-exit", labels.exit, true, None::<&str>)?;
        let menu = Menu::new(app)?;
        menu.append(&open_item)?;
        menu.append(&background_item)?;
        if !privacy_lock.locked {
            if !privacy_lock.user_id.is_empty() {
                menu.append(&lock_item)?;
            }
            menu.append(&sidebar_mode_item)?;
            menu.append(&do_not_disturb_menu)?;
            if vrcx_0_host_desktop::host_capabilities::is_host_capability_available(
                vrcx_0_host_desktop::host_capabilities::HostCapability::GameProcessMonitor,
            ) {
                menu.append(&game_isolation_item)?;
            }
            if desktop_widget.supported {
                menu.append(&desktop_widget_menu)?;
            }
            #[cfg(target_os = "linux")]
            menu.append(&rebuild_ui_item)?;
            if community_theme_enabled {
                menu.append(&disable_theme_item)?;
            }
        }
        menu.append(&exit_item)?;
        let _ = tray.set_menu(Some(menu));
        let _ = tray.set_show_menu_on_left_click(false);
        crate::commands::host::window::refresh_tray_tooltip(app);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tauri::{PhysicalPosition, PhysicalSize};

    use super::size_fits_monitors;

    #[test]
    fn saved_size_must_fit_the_combined_monitor_bounds() {
        let monitors = [
            (PhysicalPosition::new(0, 0), PhysicalSize::new(1920, 1080)),
            (
                PhysicalPosition::new(1920, -200),
                PhysicalSize::new(2560, 1440),
            ),
        ];
        assert!(size_fits_monitors(PhysicalSize::new(4480, 1440), monitors));
        assert!(!size_fits_monitors(
            PhysicalSize::new(37232, 20144),
            monitors
        ));
        assert!(!size_fits_monitors(PhysicalSize::new(4481, 1024), monitors));
        assert!(!size_fits_monitors(PhysicalSize::new(1024, 1441), monitors));
    }

    #[test]
    fn saved_size_is_kept_when_no_monitor_is_reported() {
        assert!(size_fits_monitors(PhysicalSize::new(37232, 20144), []));
    }

    #[test]
    fn only_linux_opts_out_of_the_tauri_config_tray() {
        let base: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let linux: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.linux.conf.json")).unwrap();
        assert!(base["app"]["trayIcon"].is_object());
        assert_eq!(linux["app"].get("trayIcon"), Some(&serde_json::Value::Null));
    }

    #[test]
    fn macos_config_uses_monochrome_template_tray_icon() {
        let macos: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.macos.conf.json")).unwrap();
        assert_eq!(
            macos["app"]["trayIcon"]["iconPath"],
            serde_json::json!("icons/tray/tray-macos.png")
        );
        assert_eq!(
            macos["app"]["trayIcon"]["iconIsTemplate"],
            serde_json::json!(true)
        );
    }
}
