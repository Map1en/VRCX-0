use futures_util::future::BoxFuture;

use std::{collections::HashSet, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vrcx_0_core::json::RawJson;
use vrcx_0_core::vrchat_json::response_error_message;

use crate::remote::VrchatRequestPort;
use vrcx_0_application_core::{
    is_remote_mutation_request, AuthenticatedMutationContext, Error, Result,
};
use vrcx_0_contracts::vrchat_api::{VrchatRequest, VrchatScope};

pub const BATCH_MUTATION_MAX_ITEMS: usize = 1_000;
const BATCH_REMOTE_MUTATION_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AvatarContentTagsBatchInput {
    #[serde(default)]
    pub avatar_ids: Vec<String>,
    #[serde(default)]
    pub content_tags: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum BatchMutationItemState {
    Updated,
    RolledBack,
    RollbackFailed,
    Failed,
    NotAttempted,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BatchMutationItemResult {
    pub id: String,
    pub state: BatchMutationItemState,
    pub message: String,
    pub entity: Option<RawJson>,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BatchMutationResult {
    pub total: u32,
    pub succeeded: u32,
    pub failed: u32,
    pub applied_before_failure: u32,
    pub rolled_back: u32,
    pub rollback_failed: u32,
    pub items: Vec<BatchMutationItemResult>,
    pub last_error: Option<String>,
}

pub trait BatchMutationActions: Send + Sync {
    fn fetch_avatar<'a>(&'a self, avatar_id: &'a str) -> BoxFuture<'a, Result<Value>>;
    fn save_avatar_tags<'a>(
        &'a self,
        avatar_id: &'a str,
        tags: &'a [String],
    ) -> BoxFuture<'a, Result<Value>>;
    fn current_user_id(&self) -> &str;
}

pub struct VrchatBatchMutationActions<'a> {
    remote: &'a dyn VrchatRequestPort,
    mutation: AuthenticatedMutationContext<'a>,
}

impl<'a> VrchatBatchMutationActions<'a> {
    pub fn new(
        remote: &'a dyn VrchatRequestPort,
        mutation: AuthenticatedMutationContext<'a>,
    ) -> Self {
        Self { remote, mutation }
    }
}

impl VrchatBatchMutationActions<'_> {
    async fn execute_json(&self, mut request: VrchatRequest, action: &str) -> Result<Value> {
        self.mutation.ensure_current()?;
        if is_remote_mutation_request(&request) {
            self.mutation.pace(BATCH_REMOTE_MUTATION_INTERVAL).await;
            self.mutation.ensure_current()?;
            request.endpoint = Some(self.mutation.scope().endpoint.clone());
        }
        let response = self.remote.send(request, VrchatScope::Vrchat).await?;
        self.mutation.ensure_current()?;
        let payload = serde_json::from_str::<Value>(&response.data)
            .unwrap_or_else(|_| Value::String(response.data.clone()));
        if response.status >= 400 || payload.get("error").is_some() {
            return Err(Error::Custom(response_error_message(
                &payload,
                response.status,
                action,
            )));
        }
        Ok(payload)
    }
}

impl BatchMutationActions for VrchatBatchMutationActions<'_> {
    fn fetch_avatar<'a>(&'a self, avatar_id: &'a str) -> BoxFuture<'a, Result<Value>> {
        Box::pin(async move {
            let request = vrcx_0_vrchat_protocol::avatars::avatar_get_input(
                self.mutation.scope().endpoint.clone(),
                avatar_id.to_string(),
            )?
            .1;
            self.execute_json(request, "avatar snapshot").await
        })
    }

    fn save_avatar_tags<'a>(
        &'a self,
        avatar_id: &'a str,
        tags: &'a [String],
    ) -> BoxFuture<'a, Result<Value>> {
        Box::pin(async move {
            let request = vrcx_0_vrchat_protocol::avatars::avatar_save_input(
                self.mutation.scope().endpoint.clone(),
                avatar_id.to_string(),
                vrcx_0_vrchat_protocol::avatars::AvatarUpdateRequest {
                    id: avatar_id.to_string(),
                    tags: Some(tags.to_vec()),
                    name: None,
                    description: None,
                    primary_style: None,
                    secondary_style: None,
                    release_status: None,
                },
            )?
            .1;
            self.execute_json(request, "avatar content tag update")
                .await
        })
    }

    fn current_user_id(&self) -> &str {
        &self.mutation.scope().current_user_id
    }
}

pub async fn run_avatar_content_tags_batch(
    actions: &dyn BatchMutationActions,
    input: AvatarContentTagsBatchInput,
) -> Result<BatchMutationResult> {
    let avatar_ids = normalize_avatar_ids(input.avatar_ids)?;
    let content_tags = normalize_content_tags(input.content_tags)?;
    let mut snapshots = Vec::with_capacity(avatar_ids.len());
    for (index, avatar_id) in avatar_ids.iter().enumerate() {
        let avatar = match actions.fetch_avatar(avatar_id).await {
            Ok(avatar) => avatar,
            Err(error) => {
                return Ok(preflight_failure(&avatar_ids, index, error.to_string()));
            }
        };
        if value_text(&avatar, &["id"]) != *avatar_id {
            return Ok(preflight_failure(
                &avatar_ids,
                index,
                "Avatar snapshot id did not match request.".into(),
            ));
        }
        if value_text(&avatar, &["authorId"]) != actions.current_user_id() {
            return Ok(preflight_failure(
                &avatar_ids,
                index,
                format!("Avatar {avatar_id} is not owned by the authenticated user."),
            ));
        }
        let original_tags = value_string_array(&avatar, "tags");
        let mut next_tags = original_tags
            .iter()
            .filter(|tag| !tag.starts_with("content_"))
            .cloned()
            .collect::<Vec<_>>();
        next_tags.extend(content_tags.iter().cloned());
        snapshots.push((original_tags, next_tags));
    }

    let mut items = avatar_ids
        .iter()
        .map(|id| not_attempted(id))
        .collect::<Vec<_>>();
    let mut applied = Vec::new();
    let mut failure = None;
    for (index, avatar_id) in avatar_ids.iter().enumerate() {
        match actions
            .save_avatar_tags(avatar_id, &snapshots[index].1)
            .await
        {
            Ok(entity) => {
                items[index] = BatchMutationItemResult {
                    id: avatar_id.clone(),
                    state: BatchMutationItemState::Updated,
                    message: String::new(),
                    entity: Some(RawJson::from(entity)),
                };
                applied.push(index);
            }
            Err(error) => {
                let message = error.to_string();
                items[index] = failed_item(avatar_id, message.clone());
                failure = Some(message);
                break;
            }
        }
    }

    if let Some(last_error) = failure {
        let applied_before_failure = applied.len();
        let mut rolled_back = 0;
        let mut rollback_failed = 0;
        for index in applied.into_iter().rev() {
            let avatar_id = &avatar_ids[index];
            match actions
                .save_avatar_tags(avatar_id, &snapshots[index].0)
                .await
            {
                Ok(entity) => {
                    rolled_back += 1;
                    items[index] = BatchMutationItemResult {
                        id: avatar_id.clone(),
                        state: BatchMutationItemState::RolledBack,
                        message: String::new(),
                        entity: Some(RawJson::from(entity)),
                    };
                }
                Err(error) => {
                    rollback_failed += 1;
                    let entity = items[index].entity.take();
                    items[index] = BatchMutationItemResult {
                        id: avatar_id.clone(),
                        state: BatchMutationItemState::RollbackFailed,
                        message: error.to_string(),
                        entity,
                    };
                }
            }
        }
        return Ok(BatchMutationResult {
            total: crate::wire_count(items.len()),
            succeeded: 0,
            failed: crate::wire_count(items.len()),
            applied_before_failure: crate::wire_count(applied_before_failure),
            rolled_back,
            rollback_failed,
            items,
            last_error: Some(last_error),
        });
    }

    Ok(BatchMutationResult {
        total: crate::wire_count(items.len()),
        succeeded: crate::wire_count(items.len()),
        failed: 0,
        applied_before_failure: crate::wire_count(items.len()),
        rolled_back: 0,
        rollback_failed: 0,
        items,
        last_error: None,
    })
}

fn normalize_avatar_ids(ids: Vec<String>) -> Result<Vec<String>> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::new();
    for id in ids {
        let id = id.trim().to_string();
        if !id.starts_with("avtr_") || id.len() == "avtr_".len() {
            return Err(Error::Custom(
                "Batch mutation contains an invalid avtr_ entity id.".into(),
            ));
        }
        if seen.insert(id.clone()) {
            normalized.push(id);
        }
    }
    let ids = normalized;
    if ids.is_empty() {
        Err(Error::Custom(
            "Batch mutation requires at least one valid entity id.".into(),
        ))
    } else if ids.len() > BATCH_MUTATION_MAX_ITEMS {
        Err(Error::Custom(format!(
            "Batch mutation cannot exceed {BATCH_MUTATION_MAX_ITEMS} items."
        )))
    } else {
        Ok(ids)
    }
}

fn normalize_content_tags(tags: Vec<String>) -> Result<Vec<String>> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::new();
    for tag in tags {
        let tag = tag.trim().to_string();
        if !tag.starts_with("content_") || tag.len() == "content_".len() {
            return Err(Error::Custom(
                "Avatar content tag batch contains an invalid content tag.".into(),
            ));
        }
        if seen.insert(tag.clone()) {
            normalized.push(tag);
        }
    }
    Ok(normalized)
}

fn value_string_array(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn value_text(value: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn not_attempted(id: &str) -> BatchMutationItemResult {
    succeeded_item(id, BatchMutationItemState::NotAttempted)
}

fn succeeded_item(id: &str, state: BatchMutationItemState) -> BatchMutationItemResult {
    BatchMutationItemResult {
        id: id.to_string(),
        state,
        message: String::new(),
        entity: None,
    }
}

fn failed_item(id: &str, message: String) -> BatchMutationItemResult {
    BatchMutationItemResult {
        id: id.to_string(),
        state: BatchMutationItemState::Failed,
        message,
        entity: None,
    }
}

fn preflight_failure(ids: &[String], failed_index: usize, message: String) -> BatchMutationResult {
    let mut items = ids.iter().map(|id| not_attempted(id)).collect::<Vec<_>>();
    items[failed_index] = failed_item(&ids[failed_index], message.clone());
    BatchMutationResult {
        total: crate::wire_count(items.len()),
        succeeded: 0,
        failed: crate::wire_count(items.len()),
        applied_before_failure: 0,
        rolled_back: 0,
        rollback_failed: 0,
        items,
        last_error: Some(message),
    }
}

#[cfg(test)]
mod tests;
