#![allow(non_snake_case)]

use tauri::State;
use vrcx_0_application_game::heart_rate::{
    HeartRateParameters, HeartRateParametersEditor, HeartRateSource, HeartRateStatus,
};
use vrcx_0_runtime_host_desktop::{PulsoidSignInOutcome, PulsoidSignInStart};

use crate::commands::blocking::run_blocking;
use crate::error::AppError;
use crate::state::AppState;

#[tauri::command(async)]
#[specta::specta]
pub fn app__heart_rate_status_get(state: State<'_, AppState>) -> HeartRateStatus {
    state.runtime_host().heart_rate().refreshed_status()
}

#[tauri::command]
#[specta::specta]
pub async fn app__heart_rate_connected_set(
    state: State<'_, AppState>,
    connected: bool,
) -> Result<HeartRateStatus, AppError> {
    let heart_rate = state.runtime_host().heart_rate();
    run_blocking("heart rate connection", move || {
        heart_rate.set_connected(connected)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__heart_rate_send_parameters_set(
    state: State<'_, AppState>,
    send_parameters: bool,
) -> Result<HeartRateStatus, AppError> {
    let heart_rate = state.runtime_host().heart_rate();
    run_blocking("heart rate send parameters", move || {
        heart_rate.set_send_parameters(send_parameters)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__heart_rate_source_set(
    state: State<'_, AppState>,
    source: HeartRateSource,
) -> Result<HeartRateStatus, AppError> {
    let heart_rate = state.runtime_host().heart_rate();
    run_blocking("heart rate source", move || heart_rate.set_source(source)).await
}

#[tauri::command]
#[specta::specta]
pub async fn app__heart_rate_pulsoid_sign_in_start(
    state: State<'_, AppState>,
) -> Result<PulsoidSignInStart, AppError> {
    Ok(state
        .runtime_host()
        .heart_rate()
        .start_pulsoid_sign_in()
        .await)
}

#[tauri::command]
#[specta::specta]
pub async fn app__heart_rate_pulsoid_sign_in_wait(
    state: State<'_, AppState>,
    attempt_id: String,
) -> Result<PulsoidSignInOutcome, AppError> {
    Ok(state
        .runtime_host()
        .heart_rate()
        .await_pulsoid_sign_in(&attempt_id)
        .await?)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__heart_rate_pulsoid_sign_in_cancel(state: State<'_, AppState>) {
    state.runtime_host().heart_rate().cancel_pulsoid_sign_in();
}

#[tauri::command]
#[specta::specta]
pub async fn app__heart_rate_pulsoid_sign_out(
    state: State<'_, AppState>,
) -> Result<HeartRateStatus, AppError> {
    let heart_rate = state.runtime_host().heart_rate();
    run_blocking("heart rate pulsoid sign out", move || {
        heart_rate.sign_out_of_pulsoid()
    })
    .await
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__heart_rate_parameters_get(state: State<'_, AppState>) -> HeartRateParametersEditor {
    state.runtime_host().heart_rate().parameters_editor()
}

#[tauri::command]
#[specta::specta]
pub async fn app__heart_rate_parameters_set(
    state: State<'_, AppState>,
    parameters: HeartRateParameters,
) -> Result<HeartRateParameters, AppError> {
    let heart_rate = state.runtime_host().heart_rate();
    run_blocking("heart rate parameters", move || {
        heart_rate.set_parameters(parameters)
    })
    .await
}
