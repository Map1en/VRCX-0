use super::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::DateTime;
use rmcp::handler::server::wrapper::Parameters;
use vrcx_0_application::favorites::{FavoriteMutationCoordinator, FavoriteMutationRuntimeDeps};
use vrcx_0_application::social::MutualGraphFetchRuntime;
use vrcx_0_application_core::{
    HostSessionRuntime, LocalGameContextSource, NoopPrintCleanupInputSink, RuntimeAuthScope,
    RuntimeDiagnostics, RuntimeEventBus, RuntimeSyncEngine, TaskSupervisor,
    UnavailableLocalGameContextSource, WebClient, WorldCache,
};
use vrcx_0_application_realtime::{RealtimeHostRuntime, RealtimeHostRuntimeDeps};
use vrcx_0_persistence::game_log::{
    write_batch, GameLogJoinLeaveEntry, GameLogLocationEntry, GameLogWriteBatch,
};
use vrcx_0_persistence::{
    game_log::ensure_game_log_tables, storage::StorageService, DatabaseService,
};

#[test]
fn activity_bucket_accepts_loose_spellings() {
    for raw in [
        "hour_of_day",
        "hourOfDay",
        "Hour of day",
        "hour-of-day",
        "hour",
        "HOURLY",
    ] {
        assert_eq!(
            serde_json::from_value::<ActivityBucketParam>(serde_json::json!(raw)).unwrap(),
            ActivityBucketParam::HourOfDay,
            "{raw}"
        );
    }
    for raw in [
        "day_of_week",
        "dayOfWeek",
        "day of week",
        "Weekday",
        "weekdays",
        "day",
    ] {
        assert_eq!(
            serde_json::from_value::<ActivityBucketParam>(serde_json::json!(raw)).unwrap(),
            ActivityBucketParam::DayOfWeek,
            "{raw}"
        );
    }
    assert_eq!(
        serde_json::from_value::<ActivityBucketParam>(serde_json::Value::Null).unwrap(),
        ActivityBucketParam::HourOfDay
    );
    let error = serde_json::from_value::<ActivityBucketParam>(serde_json::json!("month"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("unknown variant `month`"), "{error}");
}

#[test]
fn copresence_group_by_accepts_loose_spellings() {
    for raw in ["friend", "Friends", "person"] {
        assert_eq!(
            serde_json::from_value::<CopresenceGroupByParam>(serde_json::json!(raw)).unwrap(),
            CopresenceGroupByParam::Friend,
            "{raw}"
        );
    }
    for raw in [
        "friend_world",
        "friendWorld",
        "friend world",
        "friend, world",
        "world",
    ] {
        assert_eq!(
            serde_json::from_value::<CopresenceGroupByParam>(serde_json::json!(raw)).unwrap(),
            CopresenceGroupByParam::FriendWorld,
            "{raw}"
        );
    }
    assert!(
        serde_json::from_value::<CopresenceGroupByParam>(serde_json::json!("instance"))
            .unwrap_err()
            .to_string()
            .contains("unknown variant")
    );
}

#[test]
fn copresence_friends_only_accepts_boolean_strings() {
    for (value, expected) in [("true", true), ("false", false)] {
        let input: CopresenceSummaryParams = serde_json::from_value(serde_json::json!({
            "friendsOnly": value
        }))
        .unwrap();

        assert_eq!(input.friends_only, Some(expected));
    }
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("vrcx-0-mcp-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn test_server(
    name: &str,
    auth_scope_user_id: &str,
) -> Result<(TestDir, VrcxMcpServer), Box<dyn std::error::Error>> {
    let (dir, server, _) = test_server_with_game_context(
        name,
        auth_scope_user_id,
        Arc::new(UnavailableLocalGameContextSource),
    )?;
    Ok((dir, server))
}

type TestServerWithDatabase = (TestDir, VrcxMcpServer, Arc<DatabaseService>);

fn test_server_with_game_context(
    name: &str,
    auth_scope_user_id: &str,
    local_game_context: Arc<dyn LocalGameContextSource>,
) -> Result<TestServerWithDatabase, Box<dyn std::error::Error>> {
    let dir = TestDir::new(name);
    let db = Arc::new(DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?);
    ensure_game_log_tables(db.as_ref())?;
    let storage = Arc::new(StorageService::new(&dir.path.join("storage.json"))?);
    let web = Arc::new(WebClient::new(
        vrcx_0_outbound_adapters::LocalWebClientAdapter::new(
            &storage,
            Arc::clone(&db),
            "wss://pipeline.vrchat.cloud".into(),
            env!("CARGO_PKG_VERSION"),
        )?,
    ));
    let auth_scope = RuntimeAuthScope::new();
    if !auth_scope_user_id.trim().is_empty() {
        auth_scope.set(auth_scope_user_id, "https://api.vrchat.cloud/api/1");
    }
    let event_bus = RuntimeEventBus::new();
    let sync = RuntimeSyncEngine::new();
    let diagnostics = RuntimeDiagnostics::new();
    let tasks = TaskSupervisor::new();
    let session = HostSessionRuntime::new();
    let world_cache = Arc::new(WorldCache::new(
        vrcx_0_outbound_adapters::LocalWorldCacheAdapter::new(
            Arc::clone(&db),
            Arc::clone(&web),
            512,
            Duration::from_secs(30 * 60),
        ),
    ));
    let remote_mutations = Arc::new(vrcx_0_application_core::RemoteMutationGate::default());
    let favorite_mutations = FavoriteMutationCoordinator::new(
        Arc::new(vrcx_0_outbound_adapters::LocalFavoriteStore::new(
            Arc::clone(&db),
        )),
        Arc::new(vrcx_0_outbound_adapters::VrchatFavoriteRemote::new(
            Arc::clone(&web),
            diagnostics.clone(),
            sync.clone(),
            Arc::clone(&world_cache),
        )),
        FavoriteMutationRuntimeDeps::new(
            diagnostics,
            sync.clone(),
            event_bus.clone(),
            auth_scope.clone(),
            Arc::clone(&remote_mutations),
            Arc::clone(&world_cache),
        ),
    );
    let backend_status = vrcx_0_application_core::BackendRuntimeStatusPublisher::new(
        vrcx_0_application_core::BackendRuntime::new(
            vrcx_0_application_core::RuntimeHostProfile::Desktop,
        ),
        event_bus.clone(),
    );
    let realtime_transport: Arc<dyn vrcx_0_application_realtime::RealtimeTransport> =
        Arc::new(vrcx_0_outbound_adapters::VrchatRealtimeTransport::new(
            db.db_path().to_path_buf(),
            Arc::clone(&web),
            backend_status.clone(),
        ));
    let realtime_runtime = Arc::new(RealtimeHostRuntime::new(
        RealtimeHostRuntimeDeps {
            store: Arc::new(vrcx_0_outbound_adapters::PersistenceRealtimeStore::new(
                Arc::clone(&db),
            )),
            config: Arc::new(vrcx_0_outbound_adapters::LocalConfigStore::new(
                Arc::clone(&db),
                Arc::clone(&storage),
            )),
            transport: realtime_transport,
            remote_requests: Arc::new(vrcx_0_outbound_adapters::VrchatRealtimeRemoteRequests),
            event_bus: event_bus.clone(),
            backend_status,
            friend_projection_sink: vrcx_0_application_realtime::FriendProjectionSink::new(
                event_bus.clone(),
                None,
            ),
            sync,
            tasks: tasks.clone(),
            session,
            auth_scope: auth_scope.clone(),
            remote_mutations,
            local_game_context,
            activity: None,
            notification_projection_observer: None,
            world_cache,
            file_cache: vrcx_0_application_core::FileCache::new(
                vrcx_0_application_core::MemoryFileCachePort::default(),
            ),
            instance_dwell: Arc::new(vrcx_0_application_realtime::InstanceDwellRegistry::new()),
            print_cleanup: Arc::new(NoopPrintCleanupInputSink),
            current_user_snapshot_sink: None,
        },
        Arc::clone(&web),
    ));
    let runtime = crate::runtime::McpRuntime {
        realtime_runtime,
        auth_scope: auth_scope.clone(),
        config: Arc::new(vrcx_0_application_core::MemoryConfigStore::default()),
        activity_queries: Arc::new(crate::test_support::TestMcpActivityQueryAdapter::new(
            Arc::clone(&db),
        )),
        social_history_queries: Arc::new(
            crate::test_support::TestMcpSocialHistoryQueryAdapter::new(Arc::clone(&db)),
        ),
        friend_local_data: Arc::new(crate::test_support::TestMcpFriendLocalDataAdapter::new(
            Arc::clone(&db),
        )),
        favorites_queries: Arc::new(crate::test_support::TestMcpFavoritesQueryAdapter::new(
            Arc::clone(&db),
        )),
        feed_queries: Arc::new(crate::test_support::TestMcpFeedQueryAdapter::new(
            Arc::clone(&db),
        )),
        world_lookup: Arc::new(crate::test_support::TestMcpWorldLookup(None)),
        screenshots: Arc::new(crate::test_support::TestMcpScreenshots::new(&dir.path)),
        chatbox: Arc::new(crate::test_support::TestMcpChatbox::default()),
        mutual_graph: Arc::new(crate::test_support::TestMcpMutualGraphAdapter::new(
            MutualGraphFetchRuntime::new(),
            Arc::clone(&db),
            Arc::clone(&web),
            auth_scope.clone(),
            tasks.clone(),
        )),
        favorite_mutations,
        tasks,
        caller: crate::runtime::McpCaller::ExternalServer,
    };
    Ok((dir, VrcxMcpServer::new(runtime), db))
}

fn ms(value: &str) -> i64 {
    DateTime::parse_from_rfc3339(value)
        .unwrap()
        .timestamp_millis()
}

#[test]
fn timeline_output_echoes_bucket_and_keeps_histogram_rows() {
    let rows = activity_buckets::activity_timeline(
        &[(ms("2025-01-01T18:00:00Z"), ms("2025-01-01T20:00:00Z"))],
        ActivityTimeBucket::HourOfDay,
        540,
        None,
        None,
    );

    let output = activity_timeline_output(ActivityTimelineBucketParam::HourOfDay, 540, rows);

    assert_eq!(output.bucket, "hourOfDay");
    assert_eq!(output.rows.len(), 24);
    assert!(output.rows.iter().any(|row| row.minutes == 60));
    assert!(!output.summary.is_empty());
    assert!(output
        .caveats
        .iter()
        .any(|caveat| caveat.contains("UTC+09:00")));
}

#[test]
fn streaks_output_includes_summary_and_dates() {
    let streaks = activity_buckets::activity_streaks(
        &[(ms("2025-01-01T01:00:00Z"), ms("2025-01-01T02:00:00Z"))],
        ms("2025-01-04T01:00:00Z"),
        0,
    );

    let output = activity_streaks_output(0, streaks);

    assert_eq!(output.current_break_days, 3);
    assert_eq!(
        output.first_session_at.as_deref(),
        Some("2025-01-01T01:00:00Z")
    );
    assert!(!output.summary.is_empty());
    assert!(output.caveats.iter().any(|caveat| caveat.contains("UTC")));
}

#[tokio::test]
async fn copresence_summary_requires_auth_scope_owner() {
    let (_dir, server) =
        test_server("copresence-empty-owner", "").expect("test server should build");

    let error = server
        .get_copresence_summary(Parameters(CopresenceSummaryParams {
            time_window: TimeWindowParams::default(),
            group_by: CopresenceGroupByParam::Friend,
            min_minutes: None,
            limit: Some(5),
            friends_only: None,
            utc_offset_minutes: None,
        }))
        .await
        .expect_err("empty auth_scope owner must reject the tool call");

    assert!(
        error.contains("current user unknown"),
        "unexpected error: {error}"
    );
}

#[test]
fn timeline_bucket_accepts_camel_and_snake_case() {
    let camel: ActivityTimelineParams =
        serde_json::from_value(serde_json::json!({ "bucket": "dayOfWeek" })).unwrap();
    let snake: ActivityTimelineParams =
        serde_json::from_value(serde_json::json!({ "bucket": "hour_of_day" })).unwrap();

    assert_eq!(camel.bucket, ActivityTimelineBucketParam::DayOfWeek);
    assert_eq!(snake.bucket, ActivityTimelineBucketParam::HourOfDay);
}

fn world_visit(minute: usize, world_id: &str, created_on: &str, time: i64) -> GameLogLocationEntry {
    GameLogLocationEntry {
        created_at: format!("{created_on}T{:02}:{:02}:00.000Z", minute / 60, minute % 60),
        location: format!("{world_id}:1"),
        world_id: world_id.into(),
        world_name: world_id.into(),
        time,
        group_name: String::new(),
    }
}

fn seed_locations(db: &DatabaseService, locations: Vec<GameLogLocationEntry>) {
    write_batch(
        db,
        &OwnerId::new("usr_owner"),
        &GameLogWriteBatch {
            locations,
            ..GameLogWriteBatch::default()
        },
    )
    .unwrap();
}

#[test]
fn social_period_top_worlds_count_every_visit_in_the_window() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("social-period-top-worlds", "usr_owner")
            .unwrap();
    let mut locations = (0..150)
        .map(|minute| world_visit(minute, "wrld_often", "2026-06-01", 60_000))
        .collect::<Vec<_>>();
    locations
        .extend((150..250).map(|minute| world_visit(minute, "wrld_recent", "2026-06-01", 60_000)));
    seed_locations(db.as_ref(), locations);
    let server = VrcxMcpServer::new(runtime);

    let output = server
        .summarize_social_period_output(
            OwnerId::new("usr_owner"),
            SummarizeSocialPeriodParams::default(),
        )
        .unwrap();

    assert_eq!(output.top_worlds[0].world_id, "wrld_often");
    assert_eq!(output.top_worlds[0].visits, 150);
}

#[test]
fn my_activity_buckets_weekdays_in_the_callers_timezone() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("my-activity-local-weekday", "usr_owner")
            .unwrap();
    write_batch(
        db.as_ref(),
        &OwnerId::new("usr_owner"),
        &GameLogWriteBatch {
            join_leave: vec![closed_stay("2026-06-07T21:00:00.000Z", 60)],
            ..GameLogWriteBatch::default()
        },
    )
    .unwrap();
    let server = VrcxMcpServer::new(runtime);

    let output = server
        .get_my_activity_output(
            OwnerId::new("usr_owner"),
            MyActivityParams {
                time_window: None,
                utc_offset_minutes: Some(540),
            },
        )
        .unwrap();

    assert_eq!(output.by_weekday.get("Monday"), Some(&60));
    assert_eq!(output.by_weekday.get("Sunday"), None);
    assert!(output
        .caveats
        .iter()
        .any(|caveat| caveat.contains("UTC+09:00")));
}

#[test]
fn my_activity_reads_a_calendar_day_window_in_the_callers_timezone() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("my-activity-local-day", "usr_owner")
            .unwrap();
    write_batch(
        db.as_ref(),
        &OwnerId::new("usr_owner"),
        &GameLogWriteBatch {
            join_leave: vec![closed_stay("2026-06-07T21:00:00.000Z", 60)],
            ..GameLogWriteBatch::default()
        },
    )
    .unwrap();
    let server = VrcxMcpServer::new(runtime);

    let output = server
        .get_my_activity_output(
            OwnerId::new("usr_owner"),
            MyActivityParams {
                time_window: Some(serde_json::from_value(serde_json::json!("2026-06-08")).unwrap()),
                utc_offset_minutes: Some(540),
            },
        )
        .unwrap();

    assert_eq!(output.total_minutes, 60);
}

#[test]
fn my_activity_tolerates_an_out_of_range_utc_offset() {
    let (_dir, runtime, _db) =
        crate::test_support::test_runtime_with_database("my-activity-huge-offset", "usr_owner")
            .unwrap();
    let server = VrcxMcpServer::new(runtime);

    assert!(server
        .get_my_activity_output(
            OwnerId::new("usr_owner"),
            MyActivityParams {
                time_window: None,
                utc_offset_minutes: Some(i64::MAX),
            },
        )
        .is_ok());
}

#[test]
fn social_period_states_the_best_time_bucket_timezone() {
    let (_dir, runtime, _db) = crate::test_support::test_runtime_with_database(
        "social-period-best-time-timezone",
        "usr_owner",
    )
    .unwrap();
    let server = VrcxMcpServer::new(runtime);

    let output = server
        .summarize_social_period_output(
            OwnerId::new("usr_owner"),
            SummarizeSocialPeriodParams {
                time_window: None,
                utc_offset_minutes: Some(540),
            },
        )
        .unwrap();

    assert!(output
        .caveats
        .iter()
        .any(|caveat| caveat.contains("Best-time buckets are in UTC+09:00")));
}

#[tokio::test]
async fn friend_activity_pattern_without_a_user_returns_the_most_active_friends() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("activity-pattern-ranked", "usr_owner")
            .unwrap();
    for (user_id, online_events) in [("usr_quiet", 1), ("usr_busy", 3), ("usr_mid", 2)] {
        for index in 0..online_events {
            let created_at = format!("2026-06-0{}T10:00:00Z", index + 1);
            vrcx_0_persistence::feed::test_support::seed_feed_online_row(
                &db,
                "usr_owner",
                (&created_at, user_id, user_id),
            )
            .unwrap();
        }
    }
    let server = VrcxMcpServer::new(runtime);

    let result = server
        .get_friend_activity_pattern(Parameters(
            serde_json::from_value(serde_json::json!({ "limit": 2 })).unwrap(),
        ))
        .await
        .unwrap();

    let structured = result.structured_content.unwrap();
    let users: Vec<&str> = structured["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["userId"].as_str().unwrap())
        .collect();
    assert_eq!(users, ["usr_busy", "usr_mid"]);
    assert!(structured["caveats"]
        .as_array()
        .unwrap()
        .iter()
        .any(|caveat| caveat.as_str().unwrap().contains("2 most active of 3")));
}

#[tokio::test]
async fn empty_copresence_window_says_it_is_the_complete_answer() {
    let (_dir, runtime, _db) =
        crate::test_support::test_runtime_with_database("copresence-empty-window", "usr_owner")
            .unwrap();
    let server = VrcxMcpServer::new(runtime);

    let result = server
        .get_copresence_summary(Parameters(
            serde_json::from_value(serde_json::json!({ "timeWindow": "7d" })).unwrap(),
        ))
        .await
        .unwrap();

    let summary = result.structured_content.unwrap()["summary"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        summary.contains("complete answer for this window"),
        "{summary}"
    );
}

#[test]
fn social_period_fading_splits_an_open_ended_window_at_its_midpoint() {
    let (_dir, runtime, _db) = crate::test_support::test_runtime_with_database(
        "social-period-open-window-fading",
        "usr_owner",
    )
    .unwrap();
    let server = VrcxMcpServer::new(runtime);
    let from = Utc::now() - chrono::Duration::days(14);

    for to in [None, Some(Utc::now() + chrono::Duration::days(30))] {
        let input = server
            .summary_fading_input(
                &OwnerId::new("usr_owner"),
                &social_aggregates::TimeWindow {
                    from: Some(rfc3339_z(from)),
                    to: to.map(rfc3339_z),
                },
            )
            .unwrap();

        assert_eq!(input.prior_from, rfc3339_z(from));
        let pivot = DateTime::parse_from_rfc3339(&input.pivot).unwrap();
        assert!(
            (pivot.with_timezone(&Utc) - (from + chrono::Duration::days(7)))
                .num_minutes()
                .abs()
                <= 1
        );
    }
}

fn closed_stay(left_at: &str, minutes: i64) -> GameLogJoinLeaveEntry {
    GameLogJoinLeaveEntry {
        created_at: left_at.into(),
        event_type: "OnPlayerLeft".into(),
        display_name: "Owner".into(),
        user_id: "usr_owner".into(),
        location: "wrld_stay:1".into(),
        world_name: "Stay".into(),
        time: minutes * 60_000,
    }
}

#[test]
fn my_activity_counts_only_closed_instance_stays() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("my-activity-closed-stays", "usr_owner")
            .unwrap();
    write_batch(
        db.as_ref(),
        &OwnerId::new("usr_owner"),
        &GameLogWriteBatch {
            locations: vec![
                world_visit(0, "wrld_open", "2026-06-07", 0),
                world_visit(20 * 60, "wrld_stay", "2026-06-07", 0),
            ],
            join_leave: vec![closed_stay("2026-06-07T21:00:00.000Z", 60)],
            ..GameLogWriteBatch::default()
        },
    )
    .unwrap();
    let server = VrcxMcpServer::new(runtime);

    let output = server
        .get_my_activity_output(
            OwnerId::new("usr_owner"),
            MyActivityParams {
                time_window: None,
                utc_offset_minutes: Some(540),
            },
        )
        .unwrap();

    assert_eq!(output.total_minutes, 60);
    assert_eq!(output.session_count, 1);
    assert_eq!(output.by_weekday.get("Monday"), Some(&60));
}

#[test]
fn my_activity_splits_a_stay_across_local_midnight() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("my-activity-midnight", "usr_owner")
            .unwrap();
    write_batch(
        db.as_ref(),
        &OwnerId::new("usr_owner"),
        &GameLogWriteBatch {
            join_leave: vec![closed_stay("2026-06-07T15:30:00.000Z", 60)],
            ..GameLogWriteBatch::default()
        },
    )
    .unwrap();
    let server = VrcxMcpServer::new(runtime);

    let output = server
        .get_my_activity_output(
            OwnerId::new("usr_owner"),
            MyActivityParams {
                time_window: None,
                utc_offset_minutes: Some(540),
            },
        )
        .unwrap();

    assert_eq!(output.total_minutes, 60);
    assert_eq!(output.by_weekday.get("Sunday"), Some(&30));
    assert_eq!(output.by_weekday.get("Monday"), Some(&30));
}

struct FixedLocalGameContext(LocalGameContextSnapshot);

impl LocalGameContextSource for FixedLocalGameContext {
    fn snapshot(&self) -> LocalGameContextSnapshot {
        self.0.clone()
    }
}

#[test]
fn my_activity_counts_the_current_stay_while_the_game_is_running() {
    let (_dir, server, db) = test_server_with_game_context(
        "my-activity-open-stay",
        "usr_owner",
        Arc::new(FixedLocalGameContext(LocalGameContextSnapshot::Available {
            is_game_running: true,
            location: "wrld_open:1".into(),
            destination: String::new(),
            world_name: "Open".into(),
            player_user_ids: Vec::new(),
        })),
    )
    .unwrap();
    let started_at = Utc::now() - chrono::Duration::minutes(90);
    write_batch(
        db.as_ref(),
        &OwnerId::new("usr_owner"),
        &GameLogWriteBatch {
            locations: vec![GameLogLocationEntry {
                created_at: vrcx_0_core::time::iso_millis(started_at),
                location: "wrld_open:1".into(),
                world_id: "wrld_open".into(),
                world_name: "Open".into(),
                time: 0,
                group_name: String::new(),
            }],
            ..GameLogWriteBatch::default()
        },
    )
    .unwrap();

    let future_end = rfc3339_z(Utc::now() + chrono::Duration::days(30));
    for time_window in [
        None,
        Some(serde_json::from_value(serde_json::json!({ "to": future_end })).unwrap()),
    ] {
        let output = server
            .get_my_activity_output(
                OwnerId::new("usr_owner"),
                MyActivityParams {
                    time_window,
                    utc_offset_minutes: None,
                },
            )
            .unwrap();

        assert!(
            (89..=91).contains(&output.total_minutes),
            "{}",
            output.total_minutes
        );
        assert_eq!(output.session_count, 1);
    }
}

#[test]
fn back_to_back_instance_stays_count_as_one_play_session() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("my-activity-merged-stays", "usr_owner")
            .unwrap();
    write_batch(
        db.as_ref(),
        &OwnerId::new("usr_owner"),
        &GameLogWriteBatch {
            join_leave: vec![
                closed_stay("2026-06-07T21:30:00.000Z", 30),
                closed_stay("2026-06-07T22:00:20.000Z", 30),
            ],
            ..GameLogWriteBatch::default()
        },
    )
    .unwrap();
    let server = VrcxMcpServer::new(runtime);

    let output = server
        .get_my_activity_output(
            OwnerId::new("usr_owner"),
            MyActivityParams {
                time_window: None,
                utc_offset_minutes: None,
            },
        )
        .unwrap();

    assert_eq!(output.total_minutes, 60);
    assert_eq!(output.session_count, 1);
    assert_eq!(output.longest_session_minutes, 60);
}

#[test]
fn timeline_bucket_accepts_day_synonyms_and_rejects_unknown() {
    for raw in ["day", "daily", "Days"] {
        let params: ActivityTimelineParams =
            serde_json::from_value(serde_json::json!({ "bucket": raw })).unwrap();
        assert_eq!(params.bucket, ActivityTimelineBucketParam::Day, "{raw}");
    }
    let weekday: ActivityTimelineParams =
        serde_json::from_value(serde_json::json!({ "bucket": "weekday" })).unwrap();
    assert_eq!(weekday.bucket, ActivityTimelineBucketParam::DayOfWeek);

    let error = serde_json::from_value::<ActivityTimelineParams>(
        serde_json::json!({ "bucket": "fortnight" }),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("day"), "unexpected error: {error}");
}
