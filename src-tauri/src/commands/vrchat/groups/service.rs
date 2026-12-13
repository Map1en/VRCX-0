#![allow(non_snake_case)]

use tauri::State;
use vrcx_0_application::social::{
    VrchatGroupGalleryCreateInput, VrchatGroupGalleryDeleteInput, VrchatGroupGalleryEditInput,
    VrchatGroupGalleryImageAddInput, VrchatGroupGalleryImageDeleteInput, VrchatGroupGalleryInput,
    VrchatGroupIdInput, VrchatGroupJoinRequestRespondInput, VrchatGroupJoinRequestsInput,
    VrchatGroupLogsInput, VrchatGroupMemberPropsInput, VrchatGroupMemberRoleInput,
    VrchatGroupMembersInput, VrchatGroupMembersSearchInput, VrchatGroupMembershipListInput,
    VrchatGroupPagedInput, VrchatGroupPostCreateInput, VrchatGroupPostDeleteInput,
    VrchatGroupPostEditInput, VrchatGroupProfileInput, VrchatGroupRepresentationInput,
    VrchatGroupRoleCreateInput, VrchatGroupRoleInput, VrchatGroupRoleUpdateInput,
    VrchatGroupUpdateInput, VrchatGroupUserGroupsInput, VrchatGroupUserInput,
};
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use crate::error::AppError;
use crate::state::AppState;

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_get(
    state: State<'_, AppState>,
    input: VrchatGroupProfileInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .get(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_user_groups_get(
    state: State<'_, AppState>,
    input: VrchatGroupUserGroupsInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .user_groups(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_posts_get(
    state: State<'_, AppState>,
    input: VrchatGroupPagedInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .posts(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_join_request_count_get(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<Option<u32>, AppError> {
    state
        .runtime_host()
        .groups()
        .join_request_count(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_member_role_ids_get(
    state: State<'_, AppState>,
    input: VrchatGroupUserInput,
) -> Result<Option<Vec<String>>, AppError> {
    state
        .runtime_host()
        .groups()
        .member_role_ids(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_members_get(
    state: State<'_, AppState>,
    input: VrchatGroupMembersInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .members(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_members_search(
    state: State<'_, AppState>,
    input: VrchatGroupMembersSearchInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .search_members(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_gallery_get(
    state: State<'_, AppState>,
    input: VrchatGroupGalleryInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .gallery(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_bans_get(
    state: State<'_, AppState>,
    input: VrchatGroupPagedInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .bans(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_invites_get(
    state: State<'_, AppState>,
    input: VrchatGroupPagedInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .invites(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_join_requests_get(
    state: State<'_, AppState>,
    input: VrchatGroupJoinRequestsInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .join_requests(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_audit_log_types_get(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .audit_log_types(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_logs_get(
    state: State<'_, AppState>,
    input: VrchatGroupLogsInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .logs(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_user_instances_get(
    state: State<'_, AppState>,
    input: VrchatGroupUserGroupsInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .user_instances(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_update(
    state: State<'_, AppState>,
    input: VrchatGroupUpdateInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .update(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_delete(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .delete(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_gallery_create(
    state: State<'_, AppState>,
    input: VrchatGroupGalleryCreateInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .create_gallery(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_gallery_edit(
    state: State<'_, AppState>,
    input: VrchatGroupGalleryEditInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .edit_gallery(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_gallery_delete(
    state: State<'_, AppState>,
    input: VrchatGroupGalleryDeleteInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .delete_gallery(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_gallery_image_add(
    state: State<'_, AppState>,
    input: VrchatGroupGalleryImageAddInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .add_gallery_image(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_gallery_image_delete(
    state: State<'_, AppState>,
    input: VrchatGroupGalleryImageDeleteInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .delete_gallery_image(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_post_create(
    state: State<'_, AppState>,
    input: VrchatGroupPostCreateInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .create_post(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_post_edit(
    state: State<'_, AppState>,
    input: VrchatGroupPostEditInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .edit_post(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_post_delete(
    state: State<'_, AppState>,
    input: VrchatGroupPostDeleteInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .delete_post(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_join(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .join(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_leave(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .leave(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_request_cancel(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .cancel_request(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_invite_send(
    state: State<'_, AppState>,
    input: VrchatGroupUserInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .send_invite(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_member_kick(
    state: State<'_, AppState>,
    input: VrchatGroupUserInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .kick_member(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_member_ban(
    state: State<'_, AppState>,
    input: VrchatGroupUserInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .ban_member(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_member_unban(
    state: State<'_, AppState>,
    input: VrchatGroupUserInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .unban_member(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_member_role_add(
    state: State<'_, AppState>,
    input: VrchatGroupMemberRoleInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .add_member_role(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_member_role_remove(
    state: State<'_, AppState>,
    input: VrchatGroupMemberRoleInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .remove_member_role(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_invite_delete(
    state: State<'_, AppState>,
    input: VrchatGroupUserInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .delete_invite(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_join_request_respond(
    state: State<'_, AppState>,
    input: VrchatGroupJoinRequestRespondInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .respond_join_request(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_representation_set(
    state: State<'_, AppState>,
    input: VrchatGroupRepresentationInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .set_representation(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_member_props_set(
    state: State<'_, AppState>,
    input: VrchatGroupMemberPropsInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .set_member_props(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_block(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .block(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_unblock(
    state: State<'_, AppState>,
    input: VrchatGroupUserInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .unblock(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_membership_list_get(
    state: State<'_, AppState>,
    input: VrchatGroupMembershipListInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .membership_list(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_invite_decline(
    state: State<'_, AppState>,
    input: VrchatGroupUserInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .decline_invite(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_roles_get(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .roles(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_permissions_get(
    state: State<'_, AppState>,
    input: VrchatGroupIdInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .permissions(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_role_create(
    state: State<'_, AppState>,
    input: VrchatGroupRoleCreateInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .create_role(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_role_update(
    state: State<'_, AppState>,
    input: VrchatGroupRoleUpdateInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .update_role(input)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_group_role_delete(
    state: State<'_, AppState>,
    input: VrchatGroupRoleInput,
) -> Result<VrchatResponse, AppError> {
    state
        .runtime_host()
        .groups()
        .delete_role(input)
        .await
        .map_err(AppError::from)
}
