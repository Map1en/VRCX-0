use futures_util::future::BoxFuture;

use std::sync::Mutex;

use serde_json::json;

use super::*;

struct FakeActions {
    calls: Mutex<Vec<String>>,
    fail_update_id: Option<String>,
    fail_rollback_id: Option<String>,
}

impl FakeActions {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl BatchMutationActions for FakeActions {
    fn fetch_avatar<'a>(&'a self, avatar_id: &'a str) -> BoxFuture<'a, Result<Value>> {
        Box::pin(async move {
            Ok(json!({
                "id": avatar_id,
                "authorId": if avatar_id == "avtr_not_owned" { "usr_other" } else { "usr_self" },
                "tags": [format!("content_original_{avatar_id}")]
            }))
        })
    }

    fn save_avatar_tags<'a>(
        &'a self,
        avatar_id: &'a str,
        tags: &'a [String],
    ) -> BoxFuture<'a, Result<Value>> {
        Box::pin(async move {
            let rollback = tags
                .iter()
                .any(|tag| tag == &format!("content_original_{avatar_id}"));
            self.calls
                .lock()
                .unwrap()
                .push(format!("avatar:{avatar_id}:{rollback}"));
            if (!rollback && self.fail_update_id.as_deref() == Some(avatar_id))
                || (rollback && self.fail_rollback_id.as_deref() == Some(avatar_id))
            {
                return Err(Error::Custom(format!("save failed for {avatar_id}")));
            }
            Ok(json!({ "id": avatar_id, "tags": tags }))
        })
    }

    fn current_user_id(&self) -> &str {
        "usr_self"
    }
}

#[tokio::test]
async fn avatar_batch_rolls_back_in_reverse_order_and_reports_rollback_failure() {
    let first = "avtr_first";
    let second = "avtr_second";
    let third = "avtr_third";
    let actions = FakeActions {
        calls: Mutex::new(Vec::new()),
        fail_update_id: Some(third.into()),
        fail_rollback_id: Some(first.into()),
    };

    let output = run_avatar_content_tags_batch(
        &actions,
        AvatarContentTagsBatchInput {
            avatar_ids: vec![first.into(), second.into(), third.into()],
            content_tags: vec!["content_horror".into()],
        },
    )
    .await
    .unwrap();

    assert_eq!(output.applied_before_failure, 2);
    assert_eq!(output.rolled_back, 1);
    assert_eq!(output.rollback_failed, 1);
    assert_eq!(
        actions.calls(),
        vec![
            "avatar:avtr_first:false",
            "avatar:avtr_second:false",
            "avatar:avtr_third:false",
            "avatar:avtr_second:true",
            "avatar:avtr_first:true",
        ]
    );
    assert_eq!(
        output.items[0].state,
        BatchMutationItemState::RollbackFailed
    );
    assert_eq!(output.items[1].state, BatchMutationItemState::RolledBack);
    assert_eq!(output.items[2].state, BatchMutationItemState::Failed);
}

#[test]
fn batch_validation_rejects_invalid_items_instead_of_dropping_them() {
    assert!(normalize_avatar_ids(vec!["avtr_valid".into(), "wrld_wrong-kind".into()]).is_err());
    assert!(normalize_content_tags(vec!["content_horror".into(), "not-content".into()]).is_err());
}

#[tokio::test]
async fn avatar_preflight_failure_reports_every_item_terminal_state() {
    let actions = FakeActions {
        calls: Mutex::new(Vec::new()),
        fail_update_id: None,
        fail_rollback_id: None,
    };

    let output = run_avatar_content_tags_batch(
        &actions,
        AvatarContentTagsBatchInput {
            avatar_ids: vec!["avtr_first".into(), "avtr_not_owned".into()],
            content_tags: vec!["content_horror".into()],
        },
    )
    .await
    .unwrap();

    assert_eq!(output.items[0].state, BatchMutationItemState::NotAttempted);
    assert_eq!(output.items[1].state, BatchMutationItemState::Failed);
    assert!(actions.calls().is_empty());
}
