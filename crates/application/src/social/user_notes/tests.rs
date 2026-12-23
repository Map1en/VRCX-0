use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde_json::json;
use vrcx_0_application_core::{CallRecorder, ScriptedResults};
use vrcx_0_contracts::vrchat_api::VrchatRequest;

use super::*;
use crate::remote::VrchatRequestFuture;

const OWNER: &str = "usr_self";
const ENDPOINT: &str = "https://api.vrchat.cloud/api/1";

type SyncCall = (Vec<UserNoteOutput>, Vec<UserNoteOutput>);

#[derive(Default)]
struct MemoryStore {
    known: Vec<UserNoteOutput>,
    cleared_during_sync: &'static str,
    listed: AtomicBool,
    synced: Mutex<Vec<SyncCall>>,
    saved: Mutex<Vec<UserNoteOutput>>,
}

impl UserNoteStore for MemoryStore {
    fn list(&self, _owner: &OwnerId) -> Result<Vec<UserNoteOutput>> {
        let mut notes = self.known.clone();
        if self.listed.swap(true, Ordering::Relaxed) {
            notes.retain(|note| note.user_id != self.cleared_during_sync);
        }
        Ok(notes)
    }

    fn sync(
        &self,
        _owner: &OwnerId,
        remote: &[UserNoteOutput],
        removed: &[UserNoteOutput],
    ) -> Result<()> {
        self.synced
            .lock()
            .unwrap()
            .push((remote.to_vec(), removed.to_vec()));
        Ok(())
    }

    fn save(&self, _owner: &OwnerId, note: &UserNoteOutput) -> Result<()> {
        self.saved.lock().unwrap().push(note.clone());
        Ok(())
    }
}

struct ScriptedRemote {
    responses: ScriptedResults<VrchatResponse>,
    offsets: CallRecorder<Value>,
    switch_account: Option<RuntimeAuthScope>,
}

impl ScriptedRemote {
    fn new(responses: impl IntoIterator<Item = VrchatResponse>) -> Self {
        Self {
            responses: ScriptedResults::new(responses),
            offsets: CallRecorder::default(),
            switch_account: None,
        }
    }
}

impl VrchatRequestPort for ScriptedRemote {
    fn send(&self, input: VrchatRequest, _scope: VrchatScope) -> VrchatRequestFuture<'_> {
        self.offsets
            .record(input.query_params.unwrap()["offset"].clone());
        if let Some(scope) = &self.switch_account {
            scope.set("usr_other", ENDPOINT);
        }
        let response = self.responses.next();
        Box::pin(async move { Ok(response) })
    }
}

fn response(status: i32, body: Value) -> VrchatResponse {
    VrchatResponse {
        status,
        data: body.to_string(),
    }
}

fn remote_row(user_id: &str, note: &str) -> Value {
    json!({
        "targetUserId": user_id,
        "note": note,
        "createdAt": "2026-06-01T00:00:00.000Z",
        "targetUser": { "displayName": "Name" }
    })
}

fn known(user_id: &str) -> UserNoteOutput {
    UserNoteOutput {
        user_id: user_id.into(),
        display_name: "Name".into(),
        note: "old".into(),
        created_at: "2026-05-01T00:00:00.000Z".into(),
    }
}

async fn sync(store: &MemoryStore, remote: &ScriptedRemote) -> Result<Option<usize>> {
    let auth_scope = remote.switch_account.clone().unwrap_or_default();
    auth_scope.set(OWNER, ENDPOINT);
    sync_user_notes(
        UserNotesSyncDeps {
            store,
            remote,
            auth_scope: &auth_scope,
        },
        OWNER,
        ENDPOINT,
    )
    .await
}

#[tokio::test(start_paused = true)]
async fn sync_reads_every_page_and_reports_notes_that_disappeared() {
    let store = MemoryStore {
        known: vec![known("usr_a"), known("usr_gone")],
        ..Default::default()
    };
    let remote = ScriptedRemote::new([
        response(
            200,
            json!([remote_row("usr_a", "what？"), remote_row("usr_b", "hi")]),
        ),
        response(200, json!([remote_row("usr_c", "yo")])),
        response(200, json!([])),
    ]);

    assert_eq!(sync(&store, &remote).await.unwrap(), Some(3));

    assert_eq!(remote.offsets.snapshot(), [json!(0), json!(2), json!(3)]);
    let synced = store.synced.lock().unwrap();
    let (rows, removed) = &synced[0];
    assert_eq!(rows[0].note, "what?");
    assert_eq!(rows[0].display_name, "Name");
    assert_eq!(rows.len(), 3);
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].user_id, "usr_gone");
}

#[tokio::test(start_paused = true)]
async fn a_note_cleared_while_pages_load_is_not_restored() {
    let store = MemoryStore {
        known: vec![known("usr_cleared")],
        cleared_during_sync: "usr_cleared",
        ..Default::default()
    };
    let remote = ScriptedRemote::new([
        response(
            200,
            json!([
                remote_row("usr_cleared", "old"),
                remote_row("usr_new", "hi")
            ]),
        ),
        response(200, json!([])),
    ]);

    assert_eq!(sync(&store, &remote).await.unwrap(), Some(1));

    let synced = store.synced.lock().unwrap();
    assert_eq!(synced[0].0[0].user_id, "usr_new");
}

#[tokio::test(start_paused = true)]
async fn a_failed_page_leaves_local_notes_untouched() {
    for failure in [
        response(429, json!({ "error": { "message": "slow down" } })),
        response(200, json!({})),
    ] {
        let store = MemoryStore {
            known: vec![known("usr_gone")],
            ..Default::default()
        };
        let remote =
            ScriptedRemote::new([response(200, json!([remote_row("usr_a", "hi")])), failure]);

        assert!(sync(&store, &remote).await.is_err());
        assert!(store.synced.lock().unwrap().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn switching_accounts_mid_sync_writes_nothing() {
    let store = MemoryStore::default();
    let mut remote = ScriptedRemote::new([response(200, json!([]))]);
    remote.switch_account = Some(RuntimeAuthScope::new());

    assert_eq!(sync(&store, &remote).await.unwrap(), None);
    assert!(store.synced.lock().unwrap().is_empty());
}

#[test]
fn only_an_accepted_save_is_recorded() {
    let store = MemoryStore::default();
    let owner = OwnerId::new(OWNER);
    let rejected = response(400, json!({ "error": { "message": "nope" } }));
    record_saved_user_note(&store, &owner, "usr_a", "hi", &rejected).unwrap();
    assert!(store.saved.lock().unwrap().is_empty());

    let accepted = response(200, remote_row("usr_a", "hi"));
    record_saved_user_note(&store, &owner, "usr_a", "hi", &accepted).unwrap();
    let saved = store.saved.lock().unwrap();
    assert_eq!(saved[0].user_id, "usr_a");
    assert_eq!(saved[0].note, "hi");
    assert_eq!(saved[0].created_at, "2026-06-01T00:00:00.000Z");
}
