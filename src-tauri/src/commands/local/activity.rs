#![allow(non_snake_case)]

use tauri::{AppHandle, State};

use crate::commands::blocking::run_blocking;
use crate::commands::host::screenshots::ensure_screenshot_read_allowed;
use crate::error::AppError;
use crate::state::AppState;

use vrcx_0_application_activity::activity_page::{ActivityPageBuildInput, ActivityPageView};
use vrcx_0_contracts::activity_page::{
    ActivityJourneyDayInput, ActivityJourneyDaysInput, ActivityJourneyVisit,
};
use vrcx_0_contracts::activity_view::{
    ActivityOverlapViewBuildInput, ActivityOverlapViewOutput, ActivityViewBuildInput,
    ActivityViewOutput,
};
use vrcx_0_contracts::annual_recap::{AnnualRecapAudio, AnnualRecapInput, AnnualRecapView};
use vrcx_0_core::OwnerId;
use vrcx_0_host_desktop::host_capabilities::{require_host_capability, HostCapability};
use vrcx_0_runtime_host_desktop::{
    annual_recap_mark_notified, annual_recap_snapshot_exists, annual_recap_view,
    AnnualRecapPreparation, AnnualRecapReadiness, RecapAudioRuntime,
};

#[tauri::command]
#[specta::specta]
pub async fn app__activity_overlap_view(
    state: State<'_, AppState>,
    input: ActivityOverlapViewBuildInput,
) -> Result<ActivityOverlapViewOutput, AppError> {
    let local_data = state.runtime_host().local_data().clone();
    tauri::async_runtime::spawn_blocking(move || local_data.activity_overlap_view(input))
        .await
        .map_err(|error| AppError::Custom(format!("activity overlap view task: {error}")))?
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__activity_view(
    state: State<'_, AppState>,
    input: ActivityViewBuildInput,
) -> Result<ActivityViewOutput, AppError> {
    let local_data = state.runtime_host().local_data().clone();
    tauri::async_runtime::spawn_blocking(move || local_data.activity_view(input))
        .await
        .map_err(|error| AppError::Custom(format!("activity view task: {error}")))?
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__activity_page_view(
    state: State<'_, AppState>,
    input: ActivityPageBuildInput,
) -> Result<ActivityPageView, AppError> {
    let local_data = state.runtime_host().local_data().clone();
    tauri::async_runtime::spawn_blocking(move || local_data.activity_page_view(input))
        .await
        .map_err(|error| AppError::Custom(format!("activity page view task: {error}")))?
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__activity_journey_visits(
    state: State<'_, AppState>,
    input: ActivityJourneyDayInput,
) -> Result<Vec<ActivityJourneyVisit>, AppError> {
    let local_data = state.runtime_host().local_data().clone();
    tauri::async_runtime::spawn_blocking(move || local_data.activity_journey_visits(input))
        .await
        .map_err(|error| AppError::Custom(format!("activity journey visits task: {error}")))?
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__activity_journey_days(
    state: State<'_, AppState>,
    input: ActivityJourneyDaysInput,
) -> Result<Vec<String>, AppError> {
    let local_data = state.runtime_host().local_data().clone();
    tauri::async_runtime::spawn_blocking(move || local_data.activity_journey_days(input))
        .await
        .map_err(|error| AppError::Custom(format!("activity journey days task: {error}")))?
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__annual_recap_view(
    state: State<'_, AppState>,
    preparation: State<'_, AnnualRecapPreparation>,
    input: AnnualRecapInput,
) -> Result<Option<AnnualRecapView>, AppError> {
    let host = state.runtime_host();
    if input.regenerate {
        host.rescan_screenshots();
    }
    let snapshot_data = host.local_data().clone();
    let snapshot_input = input.clone();
    let turn = preparation
        .turn(input.owner_user_id.as_str(), host, move || {
            annual_recap_snapshot_exists(&snapshot_data, &snapshot_input)
        })
        .await?;
    let local_data = host.local_data().clone();
    let screenshots = host.screenshots().clone();
    let home_world_id = host.home_world_id(&input.owner_user_id);
    let friend_ids = host.current_friend_ids(&input.owner_user_id);
    turn.run(move |cancellation| {
        annual_recap_view(
            &local_data,
            &screenshots,
            home_world_id,
            friend_ids,
            input,
            &|| cancellation.is_cancelled(),
        )
    })
    .await
    .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__annual_recap_mark_notified(
    state: State<'_, AppState>,
    owner_user_id: OwnerId,
    year: i32,
) -> Result<(), AppError> {
    let local_data = state.runtime_host().local_data().clone();
    run_blocking("annual recap mark notified", move || {
        annual_recap_mark_notified(&local_data, &owner_user_id, year)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__annual_recap_photo(
    state: State<'_, AppState>,
    path: String,
) -> Result<String, AppError> {
    require_host_capability(HostCapability::ScreenshotCache)?;
    ensure_screenshot_read_allowed(&state, &path)?;
    let screenshots = state.runtime_host().screenshots().clone();
    tauri::async_runtime::spawn_blocking(move || screenshots.ensure_recap_photo(&path))
        .await
        .map_err(|error| AppError::Custom(format!("annual recap photo task: {error}")))?
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__annual_recap_audio_prepare(
    app: AppHandle,
    recap_audio: State<'_, RecapAudioRuntime>,
) -> Result<AnnualRecapAudio, AppError> {
    recap_audio
        .prepare(app.package_info().version.to_string())
        .await
        .map_err(AppError::from)
}
