use std::sync::Arc;

use vrcx_0_application::social::{
    sync_user_notes, UserNotesSyncDeps, BACKGROUND_USER_NOTES_CADENCE_SECONDS,
    BACKGROUND_USER_NOTES_SYNC_JOB,
};

use super::super::{background_capability_session_identity, emit_background_warning};
use super::BackgroundTickContext;

pub(in crate::state) async fn run_background_user_notes_sync(context: &BackgroundTickContext<'_>) {
    let jobs = context.background_jobs;
    if let Some(session) = background_capability_session_identity(context.session_slot) {
        jobs.mark_running(BACKGROUND_USER_NOTES_SYNC_JOB, "Syncing VRChat user notes.");
        let store = vrcx_0_outbound_adapters::LocalUserNoteStore::new(Arc::clone(context.db));
        let remote = vrcx_0_outbound_adapters::VrchatRequestAdapter::new(Arc::clone(context.web));
        let deps = UserNotesSyncDeps {
            store: &store,
            remote: &remote,
            auth_scope: &context.runtime_context.auth_scope,
        };
        match sync_user_notes(deps, &session.current_user_id, &session.endpoint).await {
            Ok(Some(count)) => jobs.mark_completed(
                BACKGROUND_USER_NOTES_SYNC_JOB,
                format!("{count} user notes synced."),
            ),
            Ok(None) => jobs.mark_completed(
                BACKGROUND_USER_NOTES_SYNC_JOB,
                "User notes sync skipped after the session changed.",
            ),
            Err(error) => {
                tracing::warn!(error = %error, "background user notes sync failed");
                emit_background_warning(
                    context.runtime_context,
                    context.backend_runtime,
                    format!("user notes sync failed: {error}."),
                );
                jobs.mark_failed(BACKGROUND_USER_NOTES_SYNC_JOB, error.to_string());
            }
        }
    }
    jobs.mark_scheduled(
        BACKGROUND_USER_NOTES_SYNC_JOB,
        "Next user notes sync is waiting.",
        BACKGROUND_USER_NOTES_CADENCE_SECONDS,
    );
}
