#![allow(non_snake_case)]

use tauri::State;

use crate::commands::blocking::run_blocking;
use crate::error::AppError;
use crate::state::AppState;

use vrcx_0_contracts::memos::{
    AvatarMemoOutput, MemoSaveResult, UserMemoOutput, UserNoteOutput, WorldMemoOutput,
};
use vrcx_0_core::OwnerId;

#[tauri::command(async)]
#[specta::specta]
pub fn app__memo_get_avatar(
    state: State<'_, AppState>,
    avatar_id: String,
) -> Result<Option<AvatarMemoOutput>, AppError> {
    state
        .runtime_host()
        .local_data()
        .memo_get_avatar(avatar_id)
        .map_err(AppError::from)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__memo_get_user(
    state: State<'_, AppState>,
    user_id: String,
) -> Result<Option<UserMemoOutput>, AppError> {
    state
        .runtime_host()
        .local_data()
        .memo_get_user(user_id)
        .map_err(AppError::from)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__memo_get_world(
    state: State<'_, AppState>,
    world_id: String,
) -> Result<Option<WorldMemoOutput>, AppError> {
    state
        .runtime_host()
        .local_data()
        .memo_get_world(world_id)
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__memo_list_user_notes(
    state: State<'_, AppState>,
    owner_user_id: OwnerId,
) -> Result<Vec<UserNoteOutput>, AppError> {
    let local_data = state.runtime_host().local_data().clone();
    run_blocking("memo list user notes", move || {
        local_data.memo_list_user_notes(owner_user_id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__memo_list_users(
    state: State<'_, AppState>,
) -> Result<Vec<UserMemoOutput>, AppError> {
    let local_data = state.runtime_host().local_data().clone();
    run_blocking("memo list users", move || local_data.memo_list_users()).await
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__memo_save_avatar(
    state: State<'_, AppState>,
    avatar_id: String,
    memo: String,
) -> Result<MemoSaveResult, AppError> {
    state
        .runtime_host()
        .local_data()
        .memo_save_avatar(avatar_id, memo)
        .map_err(AppError::from)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__memo_save_user(
    state: State<'_, AppState>,
    user_id: String,
    memo: String,
) -> Result<MemoSaveResult, AppError> {
    state
        .runtime_host()
        .local_data()
        .memo_save_user(user_id, memo)
        .map_err(AppError::from)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__memo_save_world(
    state: State<'_, AppState>,
    world_id: String,
    memo: String,
) -> Result<MemoSaveResult, AppError> {
    state
        .runtime_host()
        .local_data()
        .memo_save_world(world_id, memo)
        .map_err(AppError::from)
}
