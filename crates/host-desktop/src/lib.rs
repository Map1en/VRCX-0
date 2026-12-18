pub mod asset_bundle_cache;
pub mod auto_launch;
pub mod background_thread;
pub mod calendar;
pub mod clipboard;
#[cfg(windows)]
pub mod desktop_widget_window;
pub mod discord_rpc;
pub mod game_launch;
pub mod game_window;
pub mod gpu_usage;
pub mod heart_rate_ble;
pub mod host_capabilities;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod linux_registry;
pub mod local_player_moderations;
pub mod local_test_avatars;
pub mod log_scanner;
pub mod media_session;
pub mod osc_udp;
#[cfg(any(windows, target_os = "linux"))]
pub mod overlay_notifications;
pub mod process_status;
pub mod shell_actions;
#[cfg(windows)]
pub mod shortcut_recorder;
pub mod sidebar_window;
pub mod system_fonts;
pub mod system_theme;
pub mod system_usage;
pub mod taskbar_overlay;
pub mod tts;
pub mod updater_policy;
pub mod vrchat_ipc;
pub mod vrchat_log;
pub mod vrchat_paths;
pub mod vrchat_registry;
#[cfg(windows)]
pub mod window_icon;
