use std::collections::HashSet;
use std::time::Duration;

use serde_json::Value;
use vrcx_0_application_core::{Error, Result, RuntimeAuthScope};
use vrcx_0_contracts::memos::UserNoteOutput;
use vrcx_0_contracts::vrchat_api::{VrchatJsonResponse, VrchatResponse, VrchatScope};
use vrcx_0_core::text::restore_vrchat_symbols;
use vrcx_0_core::OwnerId;

use crate::remote::VrchatRequestPort;

#[cfg(test)]
mod tests;

const USER_NOTES_PAGE_SIZE: usize = 100;
const USER_NOTES_MAX_PAGES: usize = 100;
const USER_NOTES_PAGE_INTERVAL: Duration = Duration::from_secs(1);

pub trait UserNoteStore: Send + Sync {
    fn list(&self, owner: &OwnerId) -> Result<Vec<UserNoteOutput>>;
    fn sync(
        &self,
        owner: &OwnerId,
        remote: &[UserNoteOutput],
        removed: &[UserNoteOutput],
    ) -> Result<()>;
    fn save(&self, owner: &OwnerId, note: &UserNoteOutput) -> Result<()>;
}

pub struct UserNotesSyncDeps<'a> {
    pub store: &'a dyn UserNoteStore,
    pub remote: &'a dyn VrchatRequestPort,
    pub auth_scope: &'a RuntimeAuthScope,
}

/// Returns `None` without writing when the session changed while pages were loading.
pub async fn sync_user_notes(
    deps: UserNotesSyncDeps<'_>,
    owner_user_id: &str,
    endpoint: &str,
) -> Result<Option<usize>> {
    let owner = OwnerId::new(owner_user_id);
    let known = deps.store.list(&owner)?;
    let mut remote = Vec::new();
    let mut offset = 0;
    let mut complete = false;
    for page in 0..USER_NOTES_MAX_PAGES {
        if page > 0 {
            tokio::time::sleep(USER_NOTES_PAGE_INTERVAL).await;
        }
        if !deps.auth_scope.matches(owner_user_id, endpoint) {
            return Ok(None);
        }
        let rows = fetch_page(deps.remote, endpoint, offset).await?;
        if rows.is_empty() {
            complete = true;
            break;
        }
        offset += rows.len();
        remote.extend(rows.iter().filter_map(remote_user_note));
    }
    if !deps.auth_scope.matches(owner_user_id, endpoint) {
        return Ok(None);
    }
    let current_ids = deps
        .store
        .list(&owner)?
        .into_iter()
        .map(|note| note.user_id)
        .collect::<HashSet<_>>();
    let cleared_ids = known
        .iter()
        .map(|note| note.user_id.as_str())
        .filter(|user_id| !current_ids.contains(*user_id))
        .collect::<HashSet<_>>();
    remote.retain(|note| !cleared_ids.contains(note.user_id.as_str()));
    let removed = if complete {
        let remote_ids = remote
            .iter()
            .map(|note| note.user_id.as_str())
            .collect::<HashSet<_>>();
        known
            .into_iter()
            .filter(|note| !remote_ids.contains(note.user_id.as_str()))
            .collect()
    } else {
        Vec::new()
    };
    deps.store.sync(&owner, &remote, &removed)?;
    Ok(Some(remote.len()))
}

async fn fetch_page(
    remote: &dyn VrchatRequestPort,
    endpoint: &str,
    offset: usize,
) -> Result<Vec<Value>> {
    let request = vrcx_0_vrchat_protocol::tools::user_notes_get_input(
        endpoint.to_string(),
        USER_NOTES_PAGE_SIZE,
        offset,
    );
    let response = remote.send(request, VrchatScope::Vrchat).await?;
    let response = VrchatJsonResponse::from(&response);
    if let Some(failure) = response.failure_or("VRChat user notes request failed") {
        return Err(failure.into());
    }
    match response.json {
        Value::Array(rows) => Ok(rows),
        _ => Err(Error::Custom(
            "VRChat user notes response is not a list.".into(),
        )),
    }
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn remote_user_note(row: &Value) -> Option<UserNoteOutput> {
    let user_id = text(row, "targetUserId");
    let note = restore_vrchat_symbols(&text(row, "note"));
    if user_id.is_empty() || note.is_empty() {
        return None;
    }
    let display_name = row
        .get("targetUser")
        .map(|user| text(user, "displayName"))
        .unwrap_or_default();
    Some(UserNoteOutput {
        user_id,
        display_name,
        note,
        created_at: text(row, "createdAt"),
    })
}

pub fn record_saved_user_note(
    store: &dyn UserNoteStore,
    owner: &OwnerId,
    user_id: &str,
    note: &str,
    response: &VrchatResponse,
) -> Result<()> {
    let response = VrchatJsonResponse::from(response);
    if response.is_failure() {
        return Ok(());
    }
    store.save(
        owner,
        &UserNoteOutput {
            user_id: user_id.to_string(),
            display_name: String::new(),
            note: note.to_string(),
            created_at: text(&response.json, "createdAt"),
        },
    )
}
