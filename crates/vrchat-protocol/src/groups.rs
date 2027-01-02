use std::collections::HashMap;

use serde_json::Value;
use vrcx_0_core::vrchat_endpoints::VRCHAT_API_DEFAULT_ENDPOINT;

use crate::http_api::{
    api_input, encode_path_segment, get_input, normalize_text, object_body, query_input,
    require_text, HttpApiError,
};
use vrcx_0_contracts::vrchat_api::VrchatRequest;

mod params;
mod request;

pub use params::GroupMemberSort;
pub use request::{
    GroupGalleryMutation, GroupMemberPatch, GroupMemberVisibility, GroupPostMutation,
    GroupPostVisibility, GroupProfileJoinState, GroupProfileUpdate, GroupRoleMutation,
};

fn group_path(group_id: &str, suffix: &str) -> String {
    if suffix.is_empty() {
        format!("groups/{}", encode_path_segment(group_id))
    } else {
        format!("groups/{}/{}", encode_path_segment(group_id), suffix)
    }
}

pub fn profile_get_input(
    endpoint: String,
    group_id: String,
    include_roles: bool,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupGet requires groupId.")?;
    Ok((
        group_id.clone(),
        get_input(
            endpoint,
            group_path(&group_id, ""),
            HashMap::from([(
                "includeRoles".to_string(),
                Value::String(if include_roles { "true" } else { "false" }.into()),
            )]),
        ),
    ))
}

pub fn user_groups_get_input(
    endpoint: String,
    user_id: String,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let user_id = require_text(user_id, "VrchatGroupUserGroupsGet requires userId.")?;
    Ok((
        user_id.clone(),
        get_input(
            endpoint,
            format!("users/{}/groups", encode_path_segment(&user_id)),
            HashMap::new(),
        ),
    ))
}

pub fn user_groups_by_membership_get_input(
    endpoint: String,
    user_id: String,
    membership_status: &str,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let user_id = require_text(user_id, "VrchatGroupMembershipListGet requires userId.")?;
    Ok((
        user_id.clone(),
        get_input(
            endpoint,
            format!(
                "users/{}/groups/{}",
                encode_path_segment(&user_id),
                membership_status
            ),
            HashMap::new(),
        ),
    ))
}

pub fn user_group_permissions_get_input(
    endpoint: String,
    user_id: String,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let user_id = require_text(user_id, "VrchatGroupUserPermissionsGet requires userId.")?;
    Ok((
        user_id.clone(),
        get_input(
            endpoint,
            format!("users/{}/groups/permissions", encode_path_segment(&user_id)),
            HashMap::new(),
        ),
    ))
}

pub fn group_paged_get_input(
    group_id: String,
    suffix: &str,
    n: i32,
    offset: i32,
    message: &str,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, message)?;
    Ok((
        group_id.clone(),
        get_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            group_path(&group_id, suffix),
            HashMap::from([
                ("n".to_string(), serde_json::json!(n)),
                ("offset".to_string(), serde_json::json!(offset)),
            ]),
        ),
    ))
}

pub fn group_get_no_params_input(
    group_id: String,
    suffix: &str,
    message: &str,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, message)?;
    Ok((
        group_id.clone(),
        get_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            group_path(&group_id, suffix),
            HashMap::new(),
        ),
    ))
}

pub fn member_get_input(
    endpoint: String,
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupMemberGet requires groupId.")?;
    let user_id = require_text(user_id, "VrchatGroupMemberGet requires userId.")?;
    Ok((
        group_id.clone(),
        user_id.clone(),
        get_input(
            endpoint,
            group_path(
                &group_id,
                &format!("members/{}", encode_path_segment(&user_id)),
            ),
            HashMap::new(),
        ),
    ))
}

pub fn members_get_input(
    group_id: String,
    n: i32,
    offset: i32,
    sort: GroupMemberSort,
    role_id: String,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupMembersGet requires groupId.")?;
    let role_id = normalize_text(role_id);
    let mut params = HashMap::from([
        ("n".to_string(), serde_json::json!(n)),
        ("offset".to_string(), serde_json::json!(offset)),
        (
            "sort".to_string(),
            Value::String(params::member_sort_param(sort).to_string()),
        ),
    ]);
    if !role_id.is_empty() {
        params.insert("roleId".to_string(), Value::String(role_id));
    }
    Ok((
        group_id.clone(),
        get_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            group_path(&group_id, "members"),
            params,
        ),
    ))
}

pub fn members_search_input(
    group_id: String,
    n: i32,
    offset: i32,
    query: String,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupMembersSearch requires groupId.")?;
    Ok((
        group_id.clone(),
        get_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            group_path(&group_id, "members/search"),
            HashMap::from([
                ("n".to_string(), serde_json::json!(n)),
                ("offset".to_string(), serde_json::json!(offset)),
                ("query".to_string(), Value::String(query)),
            ]),
        ),
    ))
}

pub fn gallery_get_input(
    group_id: String,
    gallery_id: String,
    n: i32,
    offset: i32,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupGalleryGet requires groupId.")?;
    let gallery_id = require_text(gallery_id, "VrchatGroupGalleryGet requires galleryId.")?;
    Ok((
        group_id.clone(),
        gallery_id.clone(),
        get_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            group_path(&group_id, &gallery_path(&gallery_id, "")),
            HashMap::from([
                ("n".to_string(), serde_json::json!(n)),
                ("offset".to_string(), serde_json::json!(offset)),
            ]),
        ),
    ))
}

fn gallery_path(gallery_id: &str, suffix: &str) -> String {
    let gallery = format!("galleries/{}", encode_path_segment(gallery_id));
    if suffix.is_empty() {
        gallery
    } else {
        format!("{gallery}/{suffix}")
    }
}

fn gallery_body(mut gallery: GroupGalleryMutation) -> Result<Value, HttpApiError> {
    gallery.name = require_text(gallery.name, "VrchatGroupGallery requires name.")?;
    gallery.description = gallery.description.trim().to_string();
    serde_json::to_value(gallery).map_err(|error| HttpApiError::Custom(error.to_string()))
}

pub fn gallery_create_input(
    group_id: String,
    gallery: GroupGalleryMutation,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupGalleryCreate requires groupId.")?;
    Ok((
        group_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "POST",
            group_path(&group_id, "galleries"),
            Some(gallery_body(gallery)?),
        ),
    ))
}

pub fn gallery_edit_input(
    group_id: String,
    gallery_id: String,
    gallery: GroupGalleryMutation,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupGalleryEdit requires groupId.")?;
    let gallery_id = require_text(gallery_id, "VrchatGroupGalleryEdit requires galleryId.")?;
    Ok((
        group_id.clone(),
        gallery_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "PUT",
            group_path(&group_id, &gallery_path(&gallery_id, "")),
            Some(gallery_body(gallery)?),
        ),
    ))
}

pub fn gallery_delete_input(
    group_id: String,
    gallery_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupGalleryDelete requires groupId.")?;
    let gallery_id = require_text(gallery_id, "VrchatGroupGalleryDelete requires galleryId.")?;
    Ok((
        group_id.clone(),
        gallery_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "DELETE",
            group_path(&group_id, &gallery_path(&gallery_id, "")),
            None,
        ),
    ))
}

pub fn gallery_image_add_input(
    group_id: String,
    gallery_id: String,
    file_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupGalleryImageAdd requires groupId.")?;
    let gallery_id = require_text(gallery_id, "VrchatGroupGalleryImageAdd requires galleryId.")?;
    let file_id = require_text(file_id, "VrchatGroupGalleryImageAdd requires fileId.")?;
    Ok((
        group_id.clone(),
        gallery_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "POST",
            group_path(&group_id, &gallery_path(&gallery_id, "images")),
            Some(serde_json::json!({ "fileId": file_id })),
        ),
    ))
}

pub fn gallery_image_delete_input(
    group_id: String,
    gallery_id: String,
    image_id: String,
) -> Result<(String, String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupGalleryImageDelete requires groupId.")?;
    let gallery_id = require_text(
        gallery_id,
        "VrchatGroupGalleryImageDelete requires galleryId.",
    )?;
    let image_id = require_text(image_id, "VrchatGroupGalleryImageDelete requires imageId.")?;
    let images = format!("images/{}", encode_path_segment(&image_id));
    Ok((
        group_id.clone(),
        gallery_id.clone(),
        image_id,
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "DELETE",
            group_path(&group_id, &gallery_path(&gallery_id, &images)),
            None,
        ),
    ))
}

pub fn user_group_instances_get_input_for_endpoint(
    endpoint: String,
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupInstancesGet requires groupId.")?;
    let user_id = require_text(user_id, "VrchatGroupInstancesGet requires userId.")?;
    Ok((
        group_id.clone(),
        user_id.clone(),
        get_input(
            endpoint,
            format!(
                "users/{}/instances/groups/{}",
                encode_path_segment(&user_id),
                encode_path_segment(&group_id)
            ),
            HashMap::new(),
        ),
    ))
}

pub fn join_requests_get_input(
    group_id: String,
    n: i32,
    offset: i32,
    blocked: bool,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupJoinRequestsGet requires groupId.")?;
    Ok((
        group_id.clone(),
        get_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            group_path(&group_id, "requests"),
            HashMap::from([
                ("n".to_string(), serde_json::json!(n)),
                ("offset".to_string(), serde_json::json!(offset)),
                ("blocked".to_string(), Value::Bool(blocked)),
            ]),
        ),
    ))
}

#[derive(Default)]
pub struct GroupLogsFilter {
    pub event_types: String,
    pub start_date: String,
    pub end_date: String,
    pub target_ids: String,
    pub actor_ids: String,
}

pub fn logs_get_input(
    group_id: String,
    n: i32,
    offset: i32,
    filter: GroupLogsFilter,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupLogsGet requires groupId.")?;
    let mut params = HashMap::from([
        ("n".to_string(), serde_json::json!(n)),
        ("offset".to_string(), serde_json::json!(offset)),
    ]);
    for (key, value) in [
        ("eventTypes", filter.event_types),
        ("startDate", filter.start_date),
        ("endDate", filter.end_date),
        ("targetIds", filter.target_ids),
        ("actorIds", filter.actor_ids),
    ] {
        let value = normalize_text(value);
        if !value.is_empty() {
            params.insert(key.to_string(), Value::String(value));
        }
    }
    Ok((
        group_id.clone(),
        get_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            group_path(&group_id, "auditLogs"),
            params,
        ),
    ))
}

pub fn current_user_group_instances_get_input(
    endpoint: String,
    user_id: String,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let user_id = require_text(user_id, "VrchatGroupUserInstancesGet requires userId.")?;
    Ok((
        user_id.clone(),
        get_input(
            endpoint,
            format!("users/{}/instances/groups", encode_path_segment(&user_id)),
            HashMap::new(),
        ),
    ))
}

pub fn profile_update_input(
    group_id: String,
    params: GroupProfileUpdate,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupUpdate requires groupId.")?;
    let params = request::validated_profile_update(params)?;
    Ok((
        group_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "PUT",
            group_path(&group_id, ""),
            Some(serde_json::json!(params)),
        ),
    ))
}

pub fn delete_input(group_id: String) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupDelete requires groupId.")?;
    Ok((
        group_id.clone(),
        query_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "DELETE",
            group_path(&group_id, ""),
            HashMap::from([("hardDelete".to_string(), Value::Bool(false))]),
        ),
    ))
}

pub fn post_create_input(
    group_id: String,
    params: GroupPostMutation,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupPostCreate requires groupId.")?;
    let params = request::validated_post(params)?;
    Ok((
        group_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "POST",
            group_path(&group_id, "posts"),
            Some(serde_json::json!(params)),
        ),
    ))
}

pub fn post_edit_input(
    group_id: String,
    post_id: String,
    params: GroupPostMutation,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupPostEdit requires groupId.")?;
    let post_id = require_text(post_id, "VrchatGroupPostEdit requires postId.")?;
    let params = request::validated_post(params)?;
    Ok((
        group_id.clone(),
        post_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "PUT",
            group_path(
                &group_id,
                &format!("posts/{}", encode_path_segment(&post_id)),
            ),
            Some(serde_json::json!(params)),
        ),
    ))
}

pub fn post_delete_input(
    group_id: String,
    post_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupPostDelete requires groupId.")?;
    let post_id = require_text(post_id, "VrchatGroupPostDelete requires postId.")?;
    Ok((
        group_id.clone(),
        post_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "DELETE",
            group_path(
                &group_id,
                &format!("posts/{}", encode_path_segment(&post_id)),
            ),
            None,
        ),
    ))
}

fn simple_group_action_input(
    endpoint: String,
    group_id: String,
    command_message: &str,
    method: &str,
    suffix: &str,
    body: Option<Value>,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, command_message)?;
    Ok((
        group_id.clone(),
        api_input(
            endpoint,
            method,
            group_path(&group_id, suffix),
            body.map(|value| object_body(Some(value))),
        ),
    ))
}

pub fn join_input(group_id: String) -> Result<(String, VrchatRequest), HttpApiError> {
    simple_group_action_input(
        VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        "VrchatGroupJoin requires groupId.",
        "POST",
        "join",
        Some(serde_json::json!({})),
    )
}

pub fn leave_input(
    endpoint: String,
    group_id: String,
) -> Result<(String, VrchatRequest), HttpApiError> {
    simple_group_action_input(
        endpoint,
        group_id,
        "VrchatGroupLeave requires groupId.",
        "POST",
        "leave",
        Some(serde_json::json!({})),
    )
}

pub fn request_cancel_input(group_id: String) -> Result<(String, VrchatRequest), HttpApiError> {
    simple_group_action_input(
        VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        "VrchatGroupRequestCancel requires groupId.",
        "DELETE",
        "requests",
        None,
    )
}

pub fn group_block_input(group_id: String) -> Result<(String, VrchatRequest), HttpApiError> {
    simple_group_action_input(
        VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        "VrchatGroupBlock requires groupId.",
        "POST",
        "block",
        Some(serde_json::json!({})),
    )
}

enum UserActionTarget {
    Collection(&'static str),
    Item(&'static str),
}

enum UserActionBody {
    Empty,
    UserId,
    Json(Value),
}

struct GroupUserActionInput<'a> {
    endpoint: String,
    group_id: String,
    user_id: String,
    group_message: &'a str,
    user_message: &'a str,
    method: &'a str,
    target: UserActionTarget,
    body: UserActionBody,
}

fn group_user_action_input(
    input: GroupUserActionInput<'_>,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(input.group_id, input.group_message)?;
    let user_id = require_text(input.user_id, input.user_message)?;
    let suffix = match input.target {
        UserActionTarget::Collection(name) => name.to_string(),
        UserActionTarget::Item(name) => format!("{name}/{}", encode_path_segment(&user_id)),
    };
    let body = match input.body {
        UserActionBody::Empty => None,
        UserActionBody::UserId => Some(serde_json::json!({ "userId": user_id })),
        UserActionBody::Json(body) => Some(body),
    };
    Ok((
        group_id.clone(),
        user_id.clone(),
        api_input(
            input.endpoint,
            input.method,
            group_path(&group_id, &suffix),
            body,
        ),
    ))
}

pub fn invite_send_input(
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    group_user_action_input(GroupUserActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id,
        group_message: "VrchatGroupInviteSend requires groupId.",
        user_message: "VrchatGroupInviteSend requires userId.",
        method: "POST",
        target: UserActionTarget::Collection("invites"),
        body: UserActionBody::UserId,
    })
}

pub fn member_kick_input(
    endpoint: String,
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    group_user_action_input(GroupUserActionInput {
        endpoint,
        group_id,
        user_id,
        group_message: "VrchatGroupMemberKick requires groupId.",
        user_message: "VrchatGroupMemberKick requires userId.",
        method: "DELETE",
        target: UserActionTarget::Item("members"),
        body: UserActionBody::Empty,
    })
}

pub fn member_ban_input(
    endpoint: String,
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    group_user_action_input(GroupUserActionInput {
        endpoint,
        group_id,
        user_id,
        group_message: "VrchatGroupMemberBan requires groupId.",
        user_message: "VrchatGroupMemberBan requires userId.",
        method: "POST",
        target: UserActionTarget::Collection("bans"),
        body: UserActionBody::UserId,
    })
}

pub fn member_unban_input(
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    group_user_action_input(GroupUserActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id,
        group_message: "VrchatGroupMemberUnban requires groupId.",
        user_message: "VrchatGroupMemberUnban requires userId.",
        method: "DELETE",
        target: UserActionTarget::Item("bans"),
        body: UserActionBody::Empty,
    })
}

pub fn invite_delete_input(
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    group_user_action_input(GroupUserActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id,
        group_message: "VrchatGroupInviteDelete requires groupId.",
        user_message: "VrchatGroupInviteDelete requires userId.",
        method: "DELETE",
        target: UserActionTarget::Item("invites"),
        body: UserActionBody::Empty,
    })
}

pub fn unblock_input(
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    group_user_action_input(GroupUserActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id,
        group_message: "VrchatGroupUnblock requires groupId.",
        user_message: "VrchatGroupUnblock requires userId.",
        method: "DELETE",
        target: UserActionTarget::Item("members"),
        body: UserActionBody::Empty,
    })
}

pub fn role_create_input(
    group_id: String,
    role: GroupRoleMutation,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let role = request::validated_role(role, true)?;
    simple_group_action_input(
        VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        "VrchatGroupRoleCreate requires groupId.",
        "POST",
        "roles",
        Some(serde_json::to_value(role).map_err(|error| HttpApiError::Custom(error.to_string()))?),
    )
}

pub fn role_update_input(
    group_id: String,
    role_id: String,
    role: GroupRoleMutation,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let role = request::validated_role(role, false)?;
    group_user_action_input(GroupUserActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id: role_id,
        group_message: "VrchatGroupRoleUpdate requires groupId.",
        user_message: "VrchatGroupRoleUpdate requires roleId.",
        method: "PUT",
        target: UserActionTarget::Item("roles"),
        body: UserActionBody::Json(
            serde_json::to_value(role).map_err(|error| HttpApiError::Custom(error.to_string()))?,
        ),
    })
}

pub fn role_delete_input(
    group_id: String,
    role_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    group_user_action_input(GroupUserActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id: role_id,
        group_message: "VrchatGroupRoleDelete requires groupId.",
        user_message: "VrchatGroupRoleDelete requires roleId.",
        method: "DELETE",
        target: UserActionTarget::Item("roles"),
        body: UserActionBody::Empty,
    })
}

pub fn invite_decline_input(
    group_id: String,
    user_id: String,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    group_user_action_input(GroupUserActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id,
        group_message: "VrchatGroupInviteDecline requires groupId.",
        user_message: "VrchatGroupInviteDecline requires userId.",
        method: "DELETE",
        target: UserActionTarget::Item("members"),
        body: UserActionBody::Empty,
    })
}

pub fn join_request_respond_input(
    group_id: String,
    user_id: String,
    action: vrcx_0_core::GroupJoinRequestAction,
    block: bool,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupJoinRequestRespond requires groupId.")?;
    let user_id = require_text(user_id, "VrchatGroupJoinRequestRespond requires userId.")?;
    let mut body = serde_json::json!({ "action": action });
    if block {
        body["block"] = Value::Bool(true);
    }
    Ok((
        group_id.clone(),
        user_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "PUT",
            group_path(
                &group_id,
                &format!("requests/{}", encode_path_segment(&user_id)),
            ),
            Some(body),
        ),
    ))
}

pub fn representation_set_input(
    group_id: String,
    is_representing: bool,
) -> Result<(String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupRepresentationSet requires groupId.")?;
    Ok((
        group_id.clone(),
        api_input(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            "PUT",
            group_path(&group_id, "representation"),
            Some(serde_json::json!({ "isRepresenting": is_representing })),
        ),
    ))
}

pub fn member_props_set_input(
    endpoint: String,
    group_id: String,
    user_id: String,
    params: GroupMemberPatch,
) -> Result<(String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(group_id, "VrchatGroupMemberPropsSet requires groupId.")?;
    let user_id = require_text(user_id, "VrchatGroupMemberPropsSet requires userId.")?;
    Ok((
        group_id.clone(),
        user_id.clone(),
        api_input(
            endpoint,
            "PUT",
            group_path(
                &group_id,
                &format!("members/{}", encode_path_segment(&user_id)),
            ),
            Some(serde_json::json!(params)),
        ),
    ))
}

struct GroupMemberRoleActionInput<'a> {
    endpoint: String,
    group_id: String,
    user_id: String,
    role_id: String,
    group_message: &'a str,
    user_message: &'a str,
    role_message: &'a str,
    method: &'a str,
}

fn member_role_action_input(
    input: GroupMemberRoleActionInput<'_>,
) -> Result<(String, String, String, VrchatRequest), HttpApiError> {
    let group_id = require_text(input.group_id, input.group_message)?;
    let user_id = require_text(input.user_id, input.user_message)?;
    let role_id = require_text(input.role_id, input.role_message)?;
    Ok((
        group_id.clone(),
        user_id.clone(),
        role_id.clone(),
        api_input(
            input.endpoint,
            input.method,
            group_path(
                &group_id,
                &format!(
                    "members/{}/roles/{}",
                    encode_path_segment(&user_id),
                    encode_path_segment(&role_id)
                ),
            ),
            None,
        ),
    ))
}

pub fn member_role_add_input(
    group_id: String,
    user_id: String,
    role_id: String,
) -> Result<(String, String, String, VrchatRequest), HttpApiError> {
    member_role_action_input(GroupMemberRoleActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id,
        role_id,
        group_message: "VrchatGroupMemberRoleAdd requires groupId.",
        user_message: "VrchatGroupMemberRoleAdd requires userId.",
        role_message: "VrchatGroupMemberRoleAdd requires roleId.",
        method: "PUT",
    })
}

pub fn member_role_remove_input(
    group_id: String,
    user_id: String,
    role_id: String,
) -> Result<(String, String, String, VrchatRequest), HttpApiError> {
    member_role_action_input(GroupMemberRoleActionInput {
        endpoint: VRCHAT_API_DEFAULT_ENDPOINT.into(),
        group_id,
        user_id,
        role_id,
        group_message: "VrchatGroupMemberRoleRemove requires groupId.",
        user_message: "VrchatGroupMemberRoleRemove requires userId.",
        role_message: "VrchatGroupMemberRoleRemove requires roleId.",
        method: "DELETE",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint() -> String {
        "https://api.vrchat.cloud/api/1".to_string()
    }

    #[test]
    fn members_get_serializes_the_closed_sort_value() {
        let (_, request) = members_get_input(
            "grp_1".into(),
            50,
            0,
            GroupMemberSort::JoinedAtDesc,
            String::new(),
        )
        .unwrap();

        assert_eq!(
            request
                .query_params
                .as_ref()
                .and_then(|params| params.get("sort")),
            Some(&Value::String("joinedAt:desc".into()))
        );
    }

    #[test]
    fn logs_get_sends_only_the_filters_that_are_set() {
        let (_, request) = logs_get_input(
            "grp_1".into(),
            100,
            0,
            GroupLogsFilter {
                start_date: "2026-11-01T00:00:00.000Z".into(),
                target_ids: "usr_1".into(),
                actor_ids: "usr_2".into(),
                ..GroupLogsFilter::default()
            },
        )
        .unwrap();
        let params = request.query_params.unwrap();

        assert_eq!(
            params.get("startDate"),
            Some(&Value::String("2026-11-01T00:00:00.000Z".into()))
        );
        assert_eq!(
            params.get("targetIds"),
            Some(&Value::String("usr_1".into()))
        );
        assert_eq!(params.get("actorIds"), Some(&Value::String("usr_2".into())));
        assert!(!params.contains_key("endDate"));
        assert!(!params.contains_key("eventTypes"));
    }

    #[test]
    fn group_post_serializes_null_image_and_rejects_public_roles() {
        let post = GroupPostMutation {
            title: "Title".into(),
            text: "Text".into(),
            send_notification: true,
            visibility: GroupPostVisibility::Group,
            role_ids: vec!["grol_1".into()],
            image_id: None,
        };
        let (_, request) = post_create_input("grp_1".into(), post).unwrap();
        assert_eq!(
            request.body.as_json(),
            Some(&serde_json::json!({
                "title": "Title",
                "text": "Text",
                "sendNotification": true,
                "visibility": "group",
                "roleIds": ["grol_1"],
                "imageId": null,
            }))
        );

        let public_post = GroupPostMutation {
            title: "Title".into(),
            text: "Text".into(),
            send_notification: false,
            visibility: GroupPostVisibility::Public,
            role_ids: vec!["grol_1".into()],
            image_id: None,
        };
        assert!(post_create_input("grp_1".into(), public_post).is_err());
    }

    fn profile_update() -> GroupProfileUpdate {
        GroupProfileUpdate {
            name: " Group ".into(),
            short_code: "GRP1".into(),
            description: "Description".into(),
            join_state: GroupProfileJoinState::Request,
            languages: vec!["eng".into()],
            rules: String::new(),
            links: vec![" https://example.com ".into()],
            icon_id: Some("file_icon".into()),
            banner_id: None,
            allow_group_join_prompt: false,
        }
    }

    #[test]
    fn group_profile_update_puts_every_field() {
        let (group_id, request) = profile_update_input("grp_1".into(), profile_update()).unwrap();

        assert_eq!(group_id, "grp_1");
        assert_eq!(request.method.as_deref(), Some("PUT"));
        assert_eq!(request.path.as_deref(), Some("groups/grp%5F1"));
        assert_eq!(
            request.body.as_json(),
            Some(&serde_json::json!({
                "name": "Group",
                "shortCode": "GRP1",
                "description": "Description",
                "joinState": "request",
                "languages": ["eng"],
                "rules": "",
                "links": ["https://example.com"],
                "iconId": "file_icon",
                "bannerId": null,
                "allowGroupJoinPrompt": false,
            }))
        );
    }

    #[test]
    fn group_profile_update_leaves_list_limits_to_vrchat() {
        let languages: Vec<String> = (0..10).map(|index| format!("l{index}")).collect();
        let links: Vec<String> = (0..4)
            .map(|index| format!("https://{index}.test"))
            .collect();
        let (_, request) = profile_update_input(
            "grp_1".into(),
            GroupProfileUpdate {
                languages: languages.clone(),
                links: links.clone(),
                ..profile_update()
            },
        )
        .unwrap();

        let body = request.body.as_json().unwrap();
        assert_eq!(body["languages"], serde_json::json!(languages));
        assert_eq!(body["links"], serde_json::json!(links));
    }

    #[test]
    fn group_profile_update_rejects_invalid_fields() {
        let invalid = [
            GroupProfileUpdate {
                name: "ab".into(),
                ..profile_update()
            },
            GroupProfileUpdate {
                short_code: "grp1".into(),
                ..profile_update()
            },
            GroupProfileUpdate {
                languages: vec![" ".into()],
                ..profile_update()
            },
            GroupProfileUpdate {
                banner_id: Some("banner".into()),
                ..profile_update()
            },
        ];
        for params in invalid {
            assert!(profile_update_input("grp_1".into(), params).is_err());
        }
    }

    #[test]
    fn group_delete_soft_deletes_the_group() {
        let (group_id, request) = delete_input("grp_1".into()).unwrap();

        assert_eq!(group_id, "grp_1");
        assert_eq!(request.method.as_deref(), Some("DELETE"));
        assert_eq!(request.path.as_deref(), Some("groups/grp%5F1"));
        assert_eq!(
            request
                .query_params
                .as_ref()
                .and_then(|params| params.get("hardDelete")),
            Some(&Value::Bool(false))
        );
    }

    #[test]
    fn group_member_patch_serializes_only_selected_properties() {
        let (_, _, request) = member_props_set_input(
            endpoint(),
            "grp_1".into(),
            "usr_1".into(),
            GroupMemberPatch {
                visibility: Some(GroupMemberVisibility::Friends),
                ..GroupMemberPatch::default()
            },
        )
        .unwrap();

        assert_eq!(
            request.body.as_json(),
            Some(&serde_json::json!({ "visibility": "friends" }))
        );
    }

    #[test]
    fn role_mutations_send_only_the_changed_fields() {
        let (_, create) = role_create_input(
            "grp_1".into(),
            GroupRoleMutation {
                name: Some(" Staff ".into()),
                permissions: Some(vec!["group-members-manage".into()]),
                ..GroupRoleMutation::default()
            },
        )
        .unwrap();
        assert_eq!(create.method.as_deref(), Some("POST"));
        assert_eq!(create.path.as_deref(), Some("groups/grp%5F1/roles"));
        assert_eq!(
            create.body.as_json(),
            Some(&serde_json::json!({
                "name": "Staff",
                "permissions": ["group-members-manage"],
            }))
        );
        assert!(role_create_input("grp_1".into(), GroupRoleMutation::default()).is_err());

        let (_, role_id, reorder) = role_update_input(
            "grp_1".into(),
            "grol_1".into(),
            GroupRoleMutation {
                order: Some(3),
                ..GroupRoleMutation::default()
            },
        )
        .unwrap();
        assert_eq!(role_id, "grol_1");
        assert_eq!(reorder.method.as_deref(), Some("PUT"));
        assert_eq!(
            reorder.path.as_deref(),
            Some("groups/grp%5F1/roles/grol%5F1")
        );
        assert_eq!(
            reorder.body.as_json(),
            Some(&serde_json::json!({ "order": 3 }))
        );

        let (_, _, delete) = role_delete_input("grp_1".into(), "grol_1".into()).unwrap();
        assert_eq!(delete.method.as_deref(), Some("DELETE"));
        assert_eq!(
            delete.path.as_deref(),
            Some("groups/grp%5F1/roles/grol%5F1")
        );
    }

    #[test]
    fn user_actions_send_the_trimmed_target_id_in_path_and_body() {
        let padded = || " usr_1 ".to_string();
        let group = || " grp_1 ".to_string();
        let user_body = serde_json::json!({ "userId": "usr_1" });
        for (request, path, body) in [
            (
                invite_send_input(group(), padded()).unwrap().2,
                "groups/grp%5F1/invites",
                Some(&user_body),
            ),
            (
                member_kick_input(endpoint(), group(), padded()).unwrap().2,
                "groups/grp%5F1/members/usr%5F1",
                None,
            ),
            (
                member_ban_input(endpoint(), group(), padded()).unwrap().2,
                "groups/grp%5F1/bans",
                Some(&user_body),
            ),
            (
                member_unban_input(group(), padded()).unwrap().2,
                "groups/grp%5F1/bans/usr%5F1",
                None,
            ),
            (
                invite_delete_input(group(), padded()).unwrap().2,
                "groups/grp%5F1/invites/usr%5F1",
                None,
            ),
            (
                unblock_input(group(), padded()).unwrap().2,
                "groups/grp%5F1/members/usr%5F1",
                None,
            ),
            (
                invite_decline_input(group(), padded()).unwrap().2,
                "groups/grp%5F1/members/usr%5F1",
                None,
            ),
            (
                role_delete_input(group(), " grol_1 ".into()).unwrap().2,
                "groups/grp%5F1/roles/grol%5F1",
                None,
            ),
        ] {
            assert_eq!(request.path.as_deref(), Some(path));
            assert_eq!(request.body.as_json(), body, "{path}");
        }
    }

    #[test]
    fn membership_list_and_invite_decline_target_the_current_user() {
        let (_, invited) =
            user_groups_by_membership_get_input(endpoint(), "usr me".into(), "invited").unwrap();
        assert_eq!(invited.method.as_deref(), Some("GET"));
        assert_eq!(
            invited.path.as_deref(),
            Some("users/usr%20me/groups/invited")
        );

        let (_, _, decline) = invite_decline_input("grp 1".into(), "usr me".into()).unwrap();
        assert_eq!(decline.method.as_deref(), Some("DELETE"));
        assert_eq!(
            decline.path.as_deref(),
            Some("groups/grp%201/members/usr%20me")
        );
        assert!(invite_decline_input("grp_1".into(), " ".into()).is_err());
    }

    #[test]
    fn user_group_permissions_get_uses_permissions_endpoint() {
        let (user_id, request) =
            user_group_permissions_get_input(endpoint(), "usr me".into()).unwrap();

        assert_eq!(user_id, "usr me");
        assert_eq!(
            request.path.as_deref(),
            Some("users/usr%20me/groups/permissions")
        );
        assert_eq!(request.method.as_deref(), Some("GET"));
    }

    #[test]
    fn member_get_reads_one_group_member() {
        let (group_id, user_id, request) =
            member_get_input(endpoint(), "grp 1".into(), "usr 1".into()).unwrap();

        assert_eq!(group_id, "grp 1");
        assert_eq!(user_id, "usr 1");
        assert_eq!(
            request.path.as_deref(),
            Some("groups/grp%201/members/usr%201")
        );
        assert_eq!(request.method.as_deref(), Some("GET"));
    }

    #[test]
    fn member_unban_deletes_ban_row_not_member_row() {
        let (_, _, request) = member_unban_input("grp 1".into(), "usr 1".into()).unwrap();

        assert_eq!(request.path.as_deref(), Some("groups/grp%201/bans/usr%201"));
        assert_eq!(request.method.as_deref(), Some("DELETE"));
    }

    #[test]
    fn unblock_group_deletes_current_users_member_row_not_a_ban_row() {
        let (_, _, request) = unblock_input("grp 1".into(), "usr 1".into()).unwrap();

        assert_eq!(
            request.path.as_deref(),
            Some("groups/grp%201/members/usr%201")
        );
        assert_eq!(request.method.as_deref(), Some("DELETE"));
    }

    #[test]
    fn member_role_add_puts_the_role_onto_the_member() {
        let (group_id, user_id, role_id, request) =
            member_role_add_input("grp 1".into(), "usr 1".into(), "grol 1".into()).unwrap();

        assert_eq!(group_id, "grp 1");
        assert_eq!(user_id, "usr 1");
        assert_eq!(role_id, "grol 1");
        assert_eq!(
            request.path.as_deref(),
            Some("groups/grp%201/members/usr%201/roles/grol%201")
        );
        assert_eq!(request.method.as_deref(), Some("PUT"));
    }

    #[test]
    fn member_role_remove_deletes_the_role_from_the_member() {
        let (group_id, user_id, role_id, request) =
            member_role_remove_input("grp 1".into(), "usr 1".into(), "grol 1".into()).unwrap();

        assert_eq!(group_id, "grp 1");
        assert_eq!(user_id, "usr 1");
        assert_eq!(role_id, "grol 1");
        assert_eq!(
            request.path.as_deref(),
            Some("groups/grp%201/members/usr%201/roles/grol%201")
        );
        assert_eq!(request.method.as_deref(), Some("DELETE"));
    }
}
