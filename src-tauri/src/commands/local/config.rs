#![allow(non_snake_case)]

use tauri::{AppHandle, Manager, State};

use crate::commands::blocking::run_blocking;
use crate::error::AppError;
use crate::state::AppState;

use vrcx_0_contracts::{ConfigReadEntry, ConfigWriteEntry};

#[tauri::command]
#[specta::specta]
pub async fn app__config_list_values(
    state: State<'_, AppState>,
) -> Result<Vec<ConfigReadEntry>, AppError> {
    let local_data = state.runtime_host().local_data().clone();
    run_blocking("config list values", move || {
        local_data.config_list_values()
    })
    .await
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__config_remove_value(state: State<'_, AppState>, key: String) -> Result<i64, AppError> {
    state
        .runtime_host()
        .config_remove_value(key)
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__config_set_values(
    app: AppHandle,
    entries: Vec<ConfigWriteEntry>,
) -> Result<(), AppError> {
    run_blocking("config set values", move || {
        app.state::<AppState>()
            .runtime_host()
            .config_set_values(entries)
    })
    .await
}
