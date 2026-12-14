mod adapters;
mod autostart;
mod background_delay;
pub(crate) mod linux_rendering;
mod notification;
mod protocol;
mod setup;
mod shared;
pub(crate) mod sidebar_auto_hide;
pub(crate) mod tray_shortcut;
mod webview_crash;
#[cfg(target_os = "windows")]
mod webview_visibility;
mod window;

pub(crate) use adapters::block_on_runtime_task;
pub(crate) use autostart::request_startup_foreground;
pub(crate) use background_delay::{arm_background_delay, cancel_background_delay};
pub(crate) use notification::{
    show_auth_failure_notification_after_backend_start_error, show_auth_failure_notification_once,
    show_background_mode_started_notification, tray_realtime_reconnecting_label,
};
pub use protocol::{
    background_image_protocol_response, recap_audio_protocol_response,
    screenshot_protocol_response, screenshot_thumbnail_protocol_response,
};
pub use setup::{
    app_update_build_badge, app_update_build_label, app_update_check_disabled,
    configure_webview2_environment, init_error_logging, init_tls_crypto_provider,
    setup_app_with_data_dir,
};
pub use window::{
    capture_background_resume_route, destroy_main_window_for_background_mode, ensure_main_window,
    refresh_tray_menu, restore_foreground_window_from_background_mode,
    start_background_mode_for_current_session,
};
pub(crate) use window::{rebuild_main_window, MAIN_WINDOW_STATE_FLAGS};
