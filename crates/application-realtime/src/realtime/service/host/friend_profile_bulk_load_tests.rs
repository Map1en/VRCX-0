use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use futures_util::future::BoxFuture;

use super::friend_profile::FriendProfileRefreshExpectation;
use super::friend_profile_bulk_load::{
    select_friend_profile_bulk_load_targets, FriendProfileBioLoader,
    FriendProfileBulkLoadInitialProgress, FriendProfileBulkLoadItemOutcome,
    FriendProfileBulkLoadStatus, FriendProfileBulkLoadTarget, FRIEND_PROFILE_BULK_LOAD_CONCURRENCY,
    FRIEND_PROFILE_BULK_LOAD_REQUEST_INTERVAL, FRIEND_PROFILE_BULK_LOAD_REQUEST_SPACING,
};
use super::test_support::*;
use super::*;
use crate::realtime::UserQueryKind;
use vrcx_0_application_core::{RequestPacer, RuntimeAuthScope};
use vrcx_0_contracts::vrchat_api::VrchatResponse;
use vrcx_0_core::friends::{FriendBaselineEntry, FriendRecord};

fn friend_record(extra: serde_json::Value) -> FriendRecord {
    let mut value = extra;
    value["id"] = json!(value["id"].as_str().unwrap_or("usr_test"));
    serde_json::from_value(value).unwrap()
}

fn friend_entry(extra: serde_json::Value) -> FriendBaselineEntry {
    serde_json::from_value(extra).unwrap()
}

#[derive(Default)]
struct TestProfileBioLoader {
    stale: HashSet<String>,
    loaded: Mutex<Vec<String>>,
}

impl FriendProfileBioLoader for TestProfileBioLoader {
    fn stale_user_ids(
        &self,
        _owner_user_id: &str,
        friend_ids: Vec<String>,
    ) -> Result<HashSet<String>> {
        Ok(friend_ids
            .into_iter()
            .filter(|user_id| self.stale.contains(user_id))
            .collect())
    }

    fn load<'a>(
        &'a self,
        _realtime: &'a Arc<RealtimeHostRuntime>,
        _owner_user_id: &'a str,
        _endpoint: &'a str,
        user_id: &'a str,
    ) -> BoxFuture<'a, Result<i32>> {
        self.loaded.lock().unwrap().push(user_id.to_string());
        Box::pin(async { Ok(200) })
    }
}

fn fresh_profiles() -> Arc<dyn FriendProfileBioLoader> {
    Arc::new(TestProfileBioLoader::default())
}

fn target(user_id: &str, needs_user: bool, needs_profile: bool) -> FriendProfileBulkLoadTarget {
    FriendProfileBulkLoadTarget {
        user_id: user_id.into(),
        needs_user,
        needs_profile,
    }
}

#[test]
fn select_targets_includes_friends_missing_date_joined() {
    let mut friends_by_id = HashMap::new();
    friends_by_id.insert(
        "usr_a".to_string(),
        friend_record(json!({"id": "usr_a", "displayName": "A"})),
    );
    friends_by_id.insert(
        "usr_b".to_string(),
        friend_record(json!({"id": "usr_b", "displayName": "B", "date_joined": ""})),
    );
    friends_by_id.insert(
        "usr_c".to_string(),
        friend_record(json!({"id": "usr_c", "displayName": "C", "date_joined": "2026-01-01"})),
    );

    let targets = select_friend_profile_bulk_load_targets(&friends_by_id, &HashSet::new());
    assert_eq!(
        targets,
        vec![target("usr_a", true, false), target("usr_b", true, false)]
    );
}

#[test]
fn select_targets_includes_friends_with_stale_profiles() {
    let friends_by_id = HashMap::from([
        ("usr_a".to_string(), friend_record(json!({"id": "usr_a"}))),
        (
            "usr_b".to_string(),
            friend_record(json!({"id": "usr_b", "date_joined": "2026-01-01"})),
        ),
        (
            "usr_c".to_string(),
            friend_record(json!({"id": "usr_c", "date_joined": "2026-01-01"})),
        ),
    ]);
    let stale = HashSet::from(["usr_a".to_string(), "usr_b".to_string()]);

    assert_eq!(
        select_friend_profile_bulk_load_targets(&friends_by_id, &stale),
        vec![target("usr_a", true, true), target("usr_b", false, true)]
    );
}

#[test]
fn select_targets_excludes_fully_loaded_roster() {
    let mut friends_by_id = HashMap::new();
    friends_by_id.insert(
        "usr_a".to_string(),
        friend_record(json!({"id": "usr_a", "date_joined": "2026-01-01"})),
    );
    assert!(select_friend_profile_bulk_load_targets(&friends_by_id, &HashSet::new()).is_empty());
}

#[tokio::test(start_paused = true)]
async fn pacer_releases_concurrency_slots_within_one_interval() {
    let pacer = RequestPacer::new(FRIEND_PROFILE_BULK_LOAD_REQUEST_SPACING);
    let start = tokio::time::Instant::now();
    for _ in 0..FRIEND_PROFILE_BULK_LOAD_CONCURRENCY {
        pacer.acquire_slot().await;
    }
    assert!(start.elapsed() < FRIEND_PROFILE_BULK_LOAD_REQUEST_INTERVAL);

    pacer.acquire_slot().await;
    assert_eq!(
        start.elapsed(),
        FRIEND_PROFILE_BULK_LOAD_REQUEST_SPACING * 3
    );
}

#[test]
fn initial_progress_counts_preloaded_friends_in_the_full_roster() {
    let progress = FriendProfileBulkLoadInitialProgress::new(170, 118);
    assert_eq!(progress.total, 170);
    assert_eq!(progress.processed, 52);
}

#[test]
fn start_requires_active_realtime_session() -> Result<()> {
    let store = Arc::new(TestRealtimeStore::default());
    let web = Arc::new(WebClient::new(vrcx_0_application_core::NoopWebClientPort));
    let world_cache = Arc::new(vrcx_0_application_core::WorldCache::new(
        vrcx_0_application_core::NoopWorldCachePort,
    ));
    let event_bus = RuntimeEventBus::new();
    let runtime = Arc::new(RealtimeHostRuntime::new(
        RealtimeHostRuntimeDeps {
            config: Arc::new(store.config.clone()),
            store,
            transport: Arc::new(TestRealtimeTransport),
            remote_requests: Arc::new(TestRealtimeRemoteRequests),
            event_bus: event_bus.clone(),
            backend_status: vrcx_0_application_core::BackendRuntimeStatusPublisher::new(
                vrcx_0_application_core::BackendRuntime::new(
                    vrcx_0_application_core::RuntimeHostProfile::Desktop,
                ),
                event_bus.clone(),
            ),
            friend_projection_sink: crate::FriendProjectionSink::new(event_bus.clone(), None),
            sync: RuntimeSyncEngine::new(),
            tasks: TaskSupervisor::new(),
            session: HostSessionRuntime::new(),
            auth_scope: RuntimeAuthScope::new(),
            remote_mutations: Arc::new(vrcx_0_application_core::RemoteMutationGate::default()),
            local_game_context: Arc::new(UnavailableLocalGameContextSource),
            activity: None,
            notification_projection_observer: None,
            world_cache,
            file_cache: vrcx_0_application_core::FileCache::new(
                vrcx_0_application_core::MemoryFileCachePort::default(),
            ),
            instance_dwell: Arc::new(crate::InstanceDwellRegistry::new()),
            print_cleanup: Arc::new(vrcx_0_application_core::NoopPrintCleanupInputSink),
            current_user_snapshot_sink: None,
        },
        web,
    ));

    assert!(runtime
        .start_friend_profile_bulk_load(fresh_profiles())
        .is_err());
    Ok(())
}

#[test]
fn start_completes_immediately_when_no_targets() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-bulk-load-empty")?;
    runtime.runtime().friends.set_baseline(
        vrcx_0_core::friends::FriendRosterBaseline {
            current_user_id: active_session.user_id.clone(),
            endpoint: active_session.endpoint.clone(),
            websocket: active_session.websocket.clone(),
            friends_by_id: {
                let mut map = HashMap::new();
                map.insert(
                    "usr_a".to_string(),
                    friend_entry(json!({"id": "usr_a", "date_joined": "2026-01-01"})),
                );
                map
            },
        },
        7,
        1,
    );

    let payload = runtime
        .runtime()
        .start_friend_profile_bulk_load(fresh_profiles())?;
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Completed);
    assert_eq!(payload.total, 1);
    assert_eq!(payload.processed, 1);
    Ok(())
}

#[test]
fn start_is_idempotent_while_a_run_is_active() -> Result<()> {
    let (_dir, runtime, _active_session) =
        runtime_with_active_session("friend-profile-bulk-load-idempotent")?;
    runtime
        .runtime()
        .test_force_friend_profile_bulk_load_running(5, 3);

    let payload = runtime
        .runtime()
        .start_friend_profile_bulk_load(fresh_profiles())?;
    assert_eq!(payload.run_id, 5);
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Running);
    assert_eq!(payload.total, 3);
    Ok(())
}

async fn wait_for_bulk_load_processed(runtime: &Arc<RealtimeHostRuntime>, processed: u32) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while runtime.friend_profile_bulk_load_status().processed < processed
        && std::time::Instant::now() < deadline
    {
        tokio::task::yield_now().await;
    }
}

async fn park_bulk_worker_on_the_transport_gate() {
    tokio::time::sleep(
        super::friend_profile_bulk_load::FRIEND_PROFILE_BULK_LOAD_REQUEST_INTERVAL
            + Duration::from_millis(500),
    )
    .await;
}

#[tokio::test]
async fn unexpected_exit_and_same_account_replacement_keep_bulk_worker_active() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-bulk-load-passive-reconnect")?;
    let friends_by_id = HashMap::from([
        (
            "usr_a".to_string(),
            friend_entry(json!({"id": "usr_a", "displayName": "A"})),
        ),
        (
            "usr_b".to_string(),
            friend_entry(json!({"id": "usr_b", "displayName": "B"})),
        ),
    ]);
    runtime.runtime().friends.set_baseline(
        vrcx_0_core::friends::FriendRosterBaseline {
            current_user_id: active_session.user_id.clone(),
            endpoint: active_session.endpoint.clone(),
            websocket: active_session.websocket.clone(),
            friends_by_id: friends_by_id.clone(),
        },
        7,
        1,
    );
    let first_response = Arc::new(VrchatResponse {
        status: 200,
        data: json!({"id": "usr_a", "displayName": "A", "date_joined": "2026-01-01"}).to_string(),
    });
    runtime
        .runtime()
        .user_query_cache
        .get_or_fetch(
            UserQueryKind::LiveFriend,
            &active_session.endpoint,
            "usr_a",
            async move { Ok(first_response) },
        )
        .await
        .expect("first bulk response should be cached");
    let started = runtime
        .runtime()
        .start_friend_profile_bulk_load(fresh_profiles())?;
    assert_eq!(started.status, FriendProfileBulkLoadStatus::Running);
    wait_for_bulk_load_processed(runtime.runtime(), 1).await;
    assert_eq!(
        runtime
            .runtime()
            .friend_profile_bulk_load_status()
            .processed,
        1
    );

    let active = runtime
        .runtime()
        .state
        .lock()
        .unwrap()
        .connection
        .active_context
        .clone()
        .unwrap();

    runtime.runtime().finish_realtime_transport(
        RealtimeTransportStartResult {
            generation: active.generation,
            client_run_id: active.client_run_id,
            session_generation: active.session_generation,
        },
        RealtimeTransportTermination::UnexpectedExit {
            reason: "passive disconnect".into(),
            connected_secs: None,
        },
    );
    assert_eq!(
        runtime.runtime().friend_profile_bulk_load_status().status,
        FriendProfileBulkLoadStatus::Running
    );
    park_bulk_worker_on_the_transport_gate().await;

    runtime
        .runtime()
        .deps
        .tasks
        .set_executor(DiscardTaskExecutor);
    runtime.runtime().start(
        active_session.user_id.clone(),
        active_session.endpoint.clone(),
        active_session.websocket.clone(),
        2,
        json!({"id": "usr_self"}),
        friends_by_id,
    )?;
    let payload = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(payload.run_id, started.run_id);
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Running);

    let second_response = Arc::new(VrchatResponse {
        status: 200,
        data: json!({"id": "usr_b", "displayName": "B", "date_joined": "2026-01-01"}).to_string(),
    });
    runtime
        .runtime()
        .user_query_cache
        .get_or_fetch(
            UserQueryKind::LiveFriend,
            &active_session.endpoint,
            "usr_b",
            async move { Ok(second_response) },
        )
        .await
        .expect("second bulk response should be cached");

    for _ in 0..200 {
        if runtime.runtime().friend_profile_bulk_load_status().status
            == FriendProfileBulkLoadStatus::Completed
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let payload = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Completed);
    assert_eq!(payload.processed, 2);
    assert_eq!(payload.loaded + payload.failed, payload.processed);
    Ok(())
}

#[tokio::test]
async fn bulk_load_refreshes_stale_profile_bios_of_loaded_friends() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-bulk-load-profile-bio")?;
    runtime.runtime().friends.set_baseline(
        vrcx_0_core::friends::FriendRosterBaseline {
            current_user_id: active_session.user_id.clone(),
            endpoint: active_session.endpoint.clone(),
            websocket: active_session.websocket.clone(),
            friends_by_id: HashMap::from([
                (
                    "usr_a".to_string(),
                    friend_entry(json!({"id": "usr_a", "date_joined": "2026-01-01"})),
                ),
                (
                    "usr_b".to_string(),
                    friend_entry(json!({"id": "usr_b", "date_joined": "2026-01-01"})),
                ),
            ]),
        },
        7,
        1,
    );
    let profile_bio = Arc::new(TestProfileBioLoader {
        stale: HashSet::from(["usr_a".to_string()]),
        ..TestProfileBioLoader::default()
    });

    let started = runtime
        .runtime()
        .start_friend_profile_bulk_load(profile_bio.clone())?;
    assert_eq!(started.status, FriendProfileBulkLoadStatus::Running);
    assert_eq!(started.total, 2);
    assert_eq!(started.processed, 1);

    for _ in 0..200 {
        if runtime.runtime().friend_profile_bulk_load_status().status
            == FriendProfileBulkLoadStatus::Completed
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let finished = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(finished.status, FriendProfileBulkLoadStatus::Completed);
    assert_eq!(finished.processed, 2);
    assert_eq!(finished.loaded, 1);
    assert_eq!(
        *profile_bio.loaded.lock().unwrap(),
        vec!["usr_a".to_string()]
    );
    Ok(())
}

#[test]
fn cancel_transitions_running_to_cancelling() -> Result<()> {
    let (_dir, runtime, _active_session) =
        runtime_with_active_session("friend-profile-bulk-load-cancel")?;
    runtime
        .runtime()
        .test_force_friend_profile_bulk_load_running(9, 2);

    let payload = runtime.runtime().cancel_friend_profile_bulk_load()?;
    assert_eq!(payload.run_id, 9);
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Cancelling);
    Ok(())
}

#[test]
fn cancel_prevents_in_flight_progress_from_advancing() -> Result<()> {
    let (_dir, runtime, _active_session) =
        runtime_with_active_session("friend-profile-bulk-load-cancel-progress")?;
    runtime
        .runtime()
        .test_force_friend_profile_bulk_load_running(10, 2);

    let payload = runtime.runtime().cancel_friend_profile_bulk_load()?;
    assert_eq!(payload.processed, 0);
    assert!(!runtime
        .runtime()
        .test_friend_profile_bulk_load_record_progress(
            10,
            FriendProfileBulkLoadItemOutcome::Loaded,
        ));
    let payload = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Cancelling);
    assert_eq!(payload.processed, 0);
    assert_eq!(payload.loaded, 0);
    Ok(())
}

#[test]
fn cancel_is_a_noop_when_idle() -> Result<()> {
    let (_dir, runtime, _active_session) =
        runtime_with_active_session("friend-profile-bulk-load-cancel-idle")?;
    let payload = runtime.runtime().cancel_friend_profile_bulk_load()?;
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Idle);
    Ok(())
}

#[test]
fn realtime_stop_cancels_active_bulk_load_immediately() -> Result<()> {
    let (_dir, runtime, _active_session) =
        runtime_with_active_session("friend-profile-bulk-load-session-stop")?;
    runtime
        .runtime()
        .test_force_friend_profile_bulk_load_running(11, 4);

    runtime.runtime().stop(RealtimeStopRequest {
        generation: Some(7),
        ..RealtimeStopRequest::default()
    });

    let payload = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(payload.run_id, 11);
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Cancelled);
    assert_eq!(payload.processed, 0);
    assert!(payload.finished_at.is_some());
    assert!(!runtime
        .runtime()
        .test_friend_profile_bulk_load_record_progress(
            11,
            FriendProfileBulkLoadItemOutcome::Loaded,
        ));
    assert_eq!(
        runtime
            .runtime()
            .friend_profile_bulk_load_status()
            .processed,
        0
    );
    Ok(())
}

#[tokio::test]
async fn explicit_stop_keeps_a_real_worker_cancelled_after_it_exits() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-bulk-load-real-worker-stop")?;
    runtime.runtime().friends.set_baseline(
        vrcx_0_core::friends::FriendRosterBaseline {
            current_user_id: active_session.user_id.clone(),
            endpoint: active_session.endpoint.clone(),
            websocket: active_session.websocket.clone(),
            friends_by_id: HashMap::from([(
                "usr_a".to_string(),
                friend_entry(json!({"id": "usr_a", "displayName": "A"})),
            )]),
        },
        7,
        1,
    );

    let started = runtime
        .runtime()
        .start_friend_profile_bulk_load(fresh_profiles())?;
    assert_eq!(started.status, FriendProfileBulkLoadStatus::Running);
    runtime.runtime().stop(RealtimeStopRequest {
        user_id: Some(active_session.user_id),
        endpoint: Some(active_session.endpoint),
        ..RealtimeStopRequest::default()
    });

    tokio::time::sleep(Duration::from_millis(25)).await;
    let finished = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(finished.run_id, started.run_id);
    assert_eq!(finished.status, FriendProfileBulkLoadStatus::Cancelled);
    assert!(finished.finished_at.is_some());
    Ok(())
}

#[test]
fn auth_expired_keeps_bulk_load_active_for_the_reconnect() -> Result<()> {
    let (_dir, runtime, _active_session) =
        runtime_with_active_session("friend-profile-bulk-load-auth-expired")?;
    runtime
        .runtime()
        .test_force_friend_profile_bulk_load_running(12, 4);
    let active = runtime
        .runtime()
        .state
        .lock()
        .unwrap()
        .connection
        .active_context
        .clone()
        .unwrap();
    runtime.runtime().finish_realtime_transport(
        RealtimeTransportStartResult {
            generation: active.generation,
            client_run_id: active.client_run_id,
            session_generation: active.session_generation,
        },
        RealtimeTransportTermination::AuthExpired {
            reason: "auth transport bootstrap failed (401)".into(),
            status_code: Some(401),
        },
    );

    let payload = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(payload.run_id, 12);
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Running);
    assert!(payload.finished_at.is_none());
    assert!(runtime
        .runtime()
        .state
        .lock()
        .unwrap()
        .connection
        .active_context
        .is_none());
    Ok(())
}

#[test]
fn explicit_stop_during_passive_reconnect_cancels_bulk_load() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-bulk-load-reconnect-stop")?;
    runtime
        .runtime()
        .test_force_friend_profile_bulk_load_running(12, 4);
    let active = runtime
        .runtime()
        .state
        .lock()
        .unwrap()
        .connection
        .active_context
        .clone()
        .unwrap();
    runtime.runtime().finish_realtime_transport(
        RealtimeTransportStartResult {
            generation: active.generation,
            client_run_id: active.client_run_id,
            session_generation: active.session_generation,
        },
        RealtimeTransportTermination::UnexpectedExit {
            reason: "passive disconnect".into(),
            connected_secs: None,
        },
    );

    runtime.runtime().stop(RealtimeStopRequest {
        user_id: Some(active_session.user_id),
        endpoint: Some(active_session.endpoint),
        generation: Some(active.generation),
        ..RealtimeStopRequest::default()
    });

    let payload = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(payload.status, FriendProfileBulkLoadStatus::Cancelled);
    assert!(payload.finished_at.is_some());
    assert!(!runtime
        .runtime()
        .test_friend_profile_bulk_load_record_progress(
            12,
            FriendProfileBulkLoadItemOutcome::Loaded,
        ));
    Ok(())
}

#[test]
fn session_replacement_cancels_old_run_without_blocking_the_new_owner() -> Result<()> {
    let (_dir, runtime, _active_session) =
        runtime_with_active_session("friend-profile-bulk-load-session-replacement")?;
    runtime
        .runtime()
        .deps
        .tasks
        .set_executor(DiscardTaskExecutor);
    runtime
        .runtime()
        .test_force_friend_profile_bulk_load_running(13, 4);

    runtime
        .auth_scope()
        .set("usr_next", "https://api.vrchat.cloud/api/1");
    runtime.runtime().start(
        "usr_next".into(),
        "https://api.vrchat.cloud/api/1".into(),
        "wss://pipeline.vrchat.cloud".into(),
        2,
        json!({"id": "usr_next"}),
        HashMap::new(),
    )?;

    let cancelled = runtime.runtime().friend_profile_bulk_load_status();
    assert_eq!(cancelled.run_id, 13);
    assert_eq!(cancelled.status, FriendProfileBulkLoadStatus::Cancelled);
    assert_eq!(cancelled.processed, 0);
    assert!(cancelled.finished_at.is_some());
    assert!(!runtime
        .runtime()
        .test_friend_profile_bulk_load_record_progress(
            13,
            FriendProfileBulkLoadItemOutcome::Loaded,
        ));

    let next = runtime
        .runtime()
        .start_friend_profile_bulk_load(fresh_profiles())?;
    assert_eq!(next.run_id, 14);
    assert_eq!(next.status, FriendProfileBulkLoadStatus::Completed);
    assert_eq!(next.total, 0);
    Ok(())
}

#[test]
fn bulk_profile_refresh_applies_when_friend_rev_matches() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-bulk-load-refresh")?;
    runtime.runtime().friends.set_baseline(
        vrcx_0_core::friends::FriendRosterBaseline {
            current_user_id: active_session.user_id.clone(),
            endpoint: active_session.endpoint.clone(),
            websocket: active_session.websocket.clone(),
            friends_by_id: {
                let mut map = HashMap::new();
                map.insert(
                    "usr_friend".to_string(),
                    friend_entry(json!({"id": "usr_friend", "displayName": "Friend"})),
                );
                map
            },
        },
        7,
        1,
    );
    let expected_rev = runtime
        .runtime()
        .friends
        .friend_rev_of(7, "usr_friend")
        .expect("friend should have a causal sequence");
    let profile = json!({
        "id": "usr_friend",
        "displayName": "Friend",
        "state": "offline",
        "status": "active",
        "date_joined": "2026-01-01"
    });

    assert!(!runtime.runtime().apply_friend_profile_refresh(
        active_session.endpoint.clone(),
        "usr_friend".to_string(),
        profile.clone(),
        FriendProfileRefreshExpectation {
            generation: 6,
            rev: expected_rev,
        },
    )?);
    assert!(runtime.runtime().apply_friend_profile_refresh(
        active_session.endpoint.clone(),
        "usr_friend".to_string(),
        profile,
        FriendProfileRefreshExpectation {
            generation: 7,
            rev: expected_rev,
        },
    )?);

    let events = runtime.runtime().deps.event_bus.take_events_for_test();
    for event_name in ["realtimeUserProjection", "realtimeFriendProjection"] {
        assert!(events.iter().any(|event| event.name == event_name));
    }
    Ok(())
}

#[test]
fn bulk_profile_refresh_is_discarded_when_friend_rev_advanced() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-bulk-load-refresh-stale")?;
    runtime.runtime().friends.set_baseline(
        vrcx_0_core::friends::FriendRosterBaseline {
            current_user_id: active_session.user_id.clone(),
            endpoint: active_session.endpoint.clone(),
            websocket: active_session.websocket.clone(),
            friends_by_id: {
                let mut map = HashMap::new();
                map.insert(
                    "usr_friend".to_string(),
                    friend_entry(json!({"id": "usr_friend", "displayName": "Friend"})),
                );
                map
            },
        },
        7,
        1,
    );
    let stale_rev = runtime
        .runtime()
        .friends
        .friend_rev_of(7, "usr_friend")
        .expect("friend should have a causal sequence");

    // A websocket update advances the friend-state sequence past the captured one.
    runtime.handle_active_friend_ws_message_for_test(&RealtimeWsMessagePayload {
        json: json!({
            "type": "friend-update",
            "content": {
                "userId": "usr_friend",
                "user": {
                    "id": "usr_friend",
                    "displayName": "Friend",
                    "state": "online",
                    "status": "join me",
                    "statusDescription": "live"
                }
            }
        }),
        raw: "{}".into(),
        received_at: "2026-05-15T00:00:01Z".into(),
    });

    assert!(!runtime.runtime().apply_friend_profile_refresh(
        active_session.endpoint.clone(),
        "usr_friend".to_string(),
        json!({
            "id": "usr_friend",
            "displayName": "Friend",
            "state": "offline",
            "status": "active",
            "statusDescription": "stale"
        }),
        FriendProfileRefreshExpectation {
            generation: 7,
            rev: stale_rev,
        },
    )?);

    let snapshot = runtime.runtime().friend_snapshot().unwrap();
    let friend = &snapshot.friends_by_id["usr_friend"];
    assert_eq!(friend.status, "join me");
    assert_eq!(friend.status_description, "live");
    Ok(())
}

#[tokio::test]
async fn cached_user_response_is_not_replayed_into_friend_state() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-cached-response-no-replay")?;
    runtime.runtime().friends.set_baseline(
        vrcx_0_core::friends::FriendRosterBaseline {
            current_user_id: active_session.user_id.clone(),
            endpoint: active_session.endpoint.clone(),
            websocket: active_session.websocket.clone(),
            friends_by_id: {
                let mut map = HashMap::new();
                map.insert(
                    "usr_friend".to_string(),
                    friend_entry(json!({"id": "usr_friend", "displayName": "Friend"})),
                );
                map
            },
        },
        7,
        1,
    );

    runtime.handle_active_friend_ws_message_for_test(&RealtimeWsMessagePayload {
        json: json!({
            "type": "friend-update",
            "content": {
                "userId": "usr_friend",
                "user": {
                    "id": "usr_friend",
                    "displayName": "Friend",
                    "state": "online",
                    "status": "join me",
                    "statusDescription": "live"
                }
            }
        }),
        raw: "{}".into(),
        received_at: "2026-05-15T00:00:01Z".into(),
    });

    let stale_profile = json!({
        "id": "usr_friend",
        "displayName": "Friend",
        "state": "offline",
        "status": "active",
        "statusDescription": "stale"
    });
    let canned = std::sync::Arc::new(VrchatResponse {
        status: 200,
        data: stale_profile.to_string(),
    });
    runtime
        .runtime()
        .user_query_cache
        .get_or_fetch(
            UserQueryKind::LiveFriend,
            &active_session.endpoint,
            "usr_friend",
            async move { Ok(canned) },
        )
        .await
        .expect("priming the user query cache should succeed");

    let response = runtime
        .runtime()
        .get_user_via_cache(
            active_session.endpoint.clone(),
            "usr_friend".to_string(),
            false,
            false,
            Some(true),
        )
        .await?;
    assert_eq!(response.status, 200);

    let snapshot = runtime.runtime().friend_snapshot().unwrap();
    let friend = &snapshot.friends_by_id["usr_friend"];
    assert_eq!(friend.status, "join me");
    assert_eq!(friend.status_description, "live");
    Ok(())
}

#[tokio::test]
async fn cached_user_response_does_not_revert_display_name() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-cached-response-no-rename-flap")?;
    runtime.runtime().friends.set_baseline(
        vrcx_0_core::friends::FriendRosterBaseline {
            current_user_id: active_session.user_id.clone(),
            endpoint: active_session.endpoint.clone(),
            websocket: active_session.websocket.clone(),
            friends_by_id: {
                let mut map = HashMap::new();
                map.insert(
                    "usr_friend".to_string(),
                    friend_entry(json!({"id": "usr_friend", "displayName": "Friend"})),
                );
                map
            },
        },
        7,
        1,
    );
    runtime
        .runtime()
        .deps
        .tasks
        .set_executor(DiscardTaskExecutor);

    let rename_rev = runtime
        .runtime()
        .friends
        .friend_rev_of(7, "usr_friend")
        .expect("friend should have a causal sequence");
    assert!(runtime.runtime().apply_friend_profile_refresh(
        active_session.endpoint.clone(),
        "usr_friend".to_string(),
        json!({
            "id": "usr_friend",
            "displayName": "Fresh Name",
            "state": "online",
            "status": "active"
        }),
        FriendProfileRefreshExpectation {
            generation: 7,
            rev: rename_rev,
        },
    )?);

    let stale_profile = json!({
        "id": "usr_friend",
        "displayName": "Friend",
        "state": "online",
        "status": "active"
    });
    let canned = std::sync::Arc::new(VrchatResponse {
        status: 200,
        data: stale_profile.to_string(),
    });
    runtime
        .runtime()
        .user_query_cache
        .get_or_fetch(
            UserQueryKind::LiveFriend,
            &active_session.endpoint,
            "usr_friend",
            async move { Ok(canned) },
        )
        .await
        .expect("priming the user query cache should succeed");

    let response = runtime
        .runtime()
        .get_user_via_cache(
            active_session.endpoint.clone(),
            "usr_friend".to_string(),
            false,
            false,
            Some(true),
        )
        .await?;
    assert_eq!(response.status, 200);

    let snapshot = runtime.runtime().friend_snapshot().unwrap();
    assert_eq!(
        snapshot.friends_by_id["usr_friend"].display_name,
        "Fresh Name"
    );
    Ok(())
}

#[tokio::test]
async fn cached_non_object_user_response_is_returned_verbatim() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-cached-non-object")?;
    let canned = std::sync::Arc::new(VrchatResponse {
        status: 200,
        data: " 42 ".into(),
    });
    runtime
        .runtime()
        .user_query_cache
        .get_or_fetch(
            UserQueryKind::LiveNonFriend,
            &active_session.endpoint,
            "usr_non_object",
            async move { Ok(canned) },
        )
        .await
        .expect("priming the user query cache should succeed");

    let response = runtime
        .runtime()
        .get_user_via_cache(
            active_session.endpoint,
            "usr_non_object".into(),
            false,
            false,
            Some(false),
        )
        .await?;

    assert_eq!(response.data, " 42 ");
    Ok(())
}

#[tokio::test]
async fn batched_user_lookup_returns_only_successful_profiles_once_per_id() -> Result<()> {
    let (_dir, runtime, active_session) =
        runtime_with_active_session("friend-profile-batched-users")?;
    for (user_id, status, data) in [
        ("usr_a", 200, r#"{"id":"usr_a","displayName":"A"}"#),
        ("usr_b", 200, r#"{"id":"usr_b","displayName":"B"}"#),
        ("usr_missing", 404, r#"{"error":{"message":"not found"}}"#),
    ] {
        let canned = std::sync::Arc::new(VrchatResponse {
            status,
            data: data.into(),
        });
        runtime
            .runtime()
            .user_query_cache
            .get_or_fetch(
                UserQueryKind::LiveNonFriend,
                &active_session.endpoint,
                user_id,
                async move { Ok(canned) },
            )
            .await
            .expect("priming the user query cache should succeed");
    }

    let profiles = runtime
        .runtime()
        .get_users_via_cache(
            active_session.endpoint,
            vec![
                " usr_a ".into(),
                "usr_a".into(),
                String::new(),
                "usr_b".into(),
                "usr_missing".into(),
            ],
        )
        .await;

    let mut ids = profiles.keys().cloned().collect::<Vec<_>>();
    ids.sort();
    assert_eq!(ids, ["usr_a", "usr_b"]);
    assert_eq!(
        profiles["usr_b"].as_value()["displayName"],
        serde_json::json!("B")
    );
    Ok(())
}
