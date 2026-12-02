#![allow(non_snake_case)]

use tauri::{AppHandle, Manager, State};
use vrcx_0_host_desktop::host_capabilities::{
    require_host_capability, require_host_capability_supported, HostCapability,
};
use vrcx_0_host_desktop::{game_launch, process_status};

use crate::commands::blocking::run_blocking;
use crate::error::AppError;
use crate::state::AppState;

#[tauri::command(async)]
#[specta::specta]
pub fn app__is_game_running(state: State<'_, AppState>) -> Result<bool, AppError> {
    require_host_capability(HostCapability::GameProcessMonitor)?;
    Ok(state.runtime_host().is_game_running())
}

#[tauri::command]
#[specta::specta]
pub async fn app__check_game_launch_profile(
    launch_arguments: String,
) -> Result<process_status::LaunchProfileCheck, AppError> {
    require_host_capability_supported(HostCapability::GameLaunch)?;
    run_blocking("check game launch profile", move || {
        Ok::<_, AppError>(process_status::check_launch_profile(&launch_arguments))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__start_game(launch_arguments: String) -> Result<bool, AppError> {
    require_host_capability(HostCapability::GameLaunch)?;
    run_blocking("start game", move || {
        game_launch::start_game(&launch_arguments)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__start_game_from_path(
    app: AppHandle,
    path: String,
    launch_arguments: String,
) -> Result<bool, AppError> {
    require_host_capability_supported(HostCapability::GameLaunch)?;
    run_blocking("start game from path", move || {
        app.state::<AppState>()
            .runtime_host()
            .start_game_from_path(path, launch_arguments)
    })
    .await
}
