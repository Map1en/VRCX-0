use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Map};
use vrcx_0_application_core::{
    DiscardTaskExecutor, RuntimeTask, RuntimeTaskExecutor, RuntimeTaskHandle, TaskSupervisor,
};
use vrcx_0_core::friends::{FriendBaselineEntry, FriendBaselinePresence, FriendRecord};
use vrcx_0_persistence::realtime::{
    write_realtime_batch, FriendLogUpsert, RealtimePersistenceBatch,
};

use super::*;
use crate::test_support::{test_runtime, TestMcpWorldLookup};
use vrcx_0_core::OwnerId;
use vrcx_0_persistence::feed::test_support::seed_feed_bio_row;

fn friend(id: &str, display_name: &str, state_bucket: &str, location: &str) -> FriendBaselineEntry {
    FriendBaselineEntry {
        record: FriendRecord {
            id: id.into(),
            display_name: display_name.into(),
            status: "active".into(),
            ..FriendRecord::default()
        },
        presence: FriendBaselinePresence {
            state: state_bucket.into(),
            location: location.into(),
            ..FriendBaselinePresence::default()
        },
    }
}

fn seed_live_friends(runtime: &mut McpRuntime, friends: HashMap<String, FriendBaselineEntry>) {
    runtime.tasks.set_executor(DiscardTaskExecutor);
    runtime
        .realtime_runtime
        .start(
            "usr_owner".into(),
            "https://api.vrchat.cloud/api/1".into(),
            "wss://pipeline.vrchat.cloud".into(),
            1,
            json!({ "id": "usr_owner" }),
            friends,
        )
        .unwrap();
    runtime.tasks = TaskSupervisor::new();
}

#[tokio::test]
async fn in_process_bridge_lists_the_real_server_tools() {
    let (_dir, runtime) = test_runtime("in-process-list", "usr_owner").unwrap();
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let descriptors = tools.list_tools().await.unwrap();
    let favorites = descriptors
        .iter()
        .find(|tool| tool.name == "get_favorites")
        .expect("get_favorites should cross the in-process bridge");

    assert!(!favorites.description.is_empty());
    assert_eq!(favorites.parameters["type"], "object");
    assert!(favorites.read_only);
    let remote_write = descriptors
        .iter()
        .find(|tool| tool.name == "favorite_vrchat")
        .expect("favorite_vrchat should cross the in-process bridge");
    assert!(!remote_write.read_only);
}

#[tokio::test]
async fn in_process_bridge_returns_structured_read_only_results() {
    let (_dir, runtime) = test_runtime("in-process-call", "usr_owner").unwrap();
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let outcome = tools
        .call_tool("get_favorites", Some(Map::new()))
        .await
        .unwrap();

    assert!(!outcome.is_error);
    let structured = outcome.structured.expect("structured tool result");
    assert_eq!(structured["rows"], json!([]));
    assert!(structured["summary"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
}

#[tokio::test]
async fn an_unknown_name_says_the_empty_lookup_is_the_answer() {
    let (_dir, runtime) = test_runtime("in-process-unknown-name", "usr_owner").unwrap();
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    for (tool, argument) in [("find_user", "name"), ("get_friend_profile", "user")] {
        let structured = tools
            .call_tool(
                tool,
                Some(Map::from_iter([(argument.into(), json!("Nobody Here"))])),
            )
            .await
            .unwrap()
            .structured
            .unwrap();
        let summary = structured["summary"].as_str().unwrap_or_default();
        assert!(
            summary.contains("That is the answer"),
            "{tool}: {structured}"
        );
    }
}

#[tokio::test]
async fn favorites_list_the_newest_rows_and_count_every_group() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("in-process-favorites", "usr_owner")
            .unwrap();
    for (world_id, group) in [
        ("wrld_a", "Chill"),
        ("wrld_b", "Chill"),
        ("wrld_c", "Games"),
    ] {
        let group = vrcx_0_persistence::favorites::favorite_group_create(
            db.as_ref(),
            Some(&OwnerId::new("usr_owner")),
            vrcx_0_core::FavoriteEntityKind::World,
            group,
        )
        .unwrap();
        vrcx_0_persistence::favorites::favorite_add(
            db.as_ref(),
            Some(&OwnerId::new("usr_owner")),
            vrcx_0_core::FavoriteEntityKind::World,
            world_id.into(),
            group.id,
        )
        .unwrap();
    }
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let listed = tools
        .call_tool(
            "get_favorites",
            Some(Map::from_iter([("limit".into(), json!(1))])),
        )
        .await
        .unwrap()
        .structured
        .unwrap();
    assert_eq!(listed["rows"].as_array().unwrap().len(), 1);
    assert_eq!(listed["totalRows"], 3);
    assert_eq!(listed["truncated"], true);
    assert!(listed["summary"]
        .as_str()
        .unwrap()
        .contains("By kind: world 3, friend 0, avatar 0."));
    assert_eq!(
        listed["groups"],
        json!([
            { "kind": "world", "group": "Chill", "count": 2 },
            { "kind": "world", "group": "Games", "count": 1 },
        ])
    );

    let duplicate = tools
        .call_tool(
            "get_favorites",
            Some(Map::from_iter([("entityId".into(), json!("wrld_c"))])),
        )
        .await
        .unwrap()
        .structured
        .unwrap();
    assert_eq!(duplicate["totalRows"], 1);
    assert_eq!(duplicate["rows"][0]["group"], "Games");
}

#[tokio::test]
async fn friend_feed_search_resolves_target_pages_results_and_searches_global_history() {
    let (_dir, runtime, db) =
        crate::test_support::test_runtime_with_database("in-process-friend-feed", "usr_owner")
            .unwrap();
    write_realtime_batch(
        db.as_ref(),
        &OwnerId::new("usr_owner"),
        &RealtimePersistenceBatch {
            friend_log_upserts: vec![FriendLogUpsert {
                target_user_id: "usr_alice".into(),
                display_name: "Alice".into(),
                trust_level: "trusted".into(),
                friend_number: 1,
                created_at: "2026-08-01T00:00:00.000Z".into(),
                force_history: false,
            }],
            ..RealtimePersistenceBatch::default()
        },
    )
    .unwrap();
    for row in [
        (
            "2026-08-12T10:00:00.000Z",
            "usr_alice",
            "Alice",
            "new needle text",
            "older text",
        ),
        (
            "2026-08-11T10:00:00.000Z",
            "usr_alice",
            "Alice",
            "older needle text",
            "oldest text",
        ),
        (
            "2026-08-12T11:00:00.000Z",
            "usr_bob",
            "Bob",
            "other needle text",
            "",
        ),
    ] {
        seed_feed_bio_row(db.as_ref(), "usr_owner", row).unwrap();
    }
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let first = tools
        .call_tool(
            "search_friend_feed",
            Some(Map::from_iter([
                ("query".into(), json!("needle")),
                ("target".into(), json!("Alice")),
                ("eventTypes".into(), json!(["bio"])),
                ("limit".into(), json!(1)),
            ])),
        )
        .await
        .unwrap();
    assert!(!first.is_error, "{}", first.text);
    let first = first.structured.expect("structured friend Feed result");
    assert_eq!(first["resolvedUser"]["userId"], "usr_alice");
    assert_eq!(first["rows"].as_array().unwrap().len(), 1);
    assert_eq!(first["rows"][0]["bio"], "new needle text");
    assert_eq!(first["truncated"], true);
    let cursor = first["nextCursor"].as_str().unwrap().to_string();

    let second = tools
        .call_tool(
            "search_friend_feed",
            Some(Map::from_iter([
                ("query".into(), json!("needle")),
                ("target".into(), json!("usr_alice")),
                ("eventTypes".into(), json!(["bio"])),
                ("limit".into(), json!(1)),
                ("cursor".into(), json!(cursor)),
            ])),
        )
        .await
        .unwrap();
    assert!(!second.is_error, "{}", second.text);
    let second = second.structured.expect("structured second page");
    assert_eq!(second["rows"][0]["bio"], "older needle text");
    assert_eq!(second["truncated"], false);

    let target_history = tools
        .call_tool(
            "search_friend_feed",
            Some(Map::from_iter([
                ("target".into(), json!("usr_alice")),
                ("eventTypes".into(), json!(["bio"])),
                (
                    "timeWindow".into(),
                    json!({ "from": "2026-08-12T00:00:00Z" }),
                ),
            ])),
        )
        .await
        .unwrap();
    assert!(!target_history.is_error, "{}", target_history.text);
    let target_history = target_history
        .structured
        .expect("structured target history");
    assert_eq!(target_history["rows"].as_array().unwrap().len(), 1);
    assert_eq!(target_history["rows"][0]["bio"], "new needle text");

    let bounded_global_history = tools
        .call_tool(
            "search_friend_feed",
            Some(Map::from_iter([
                ("eventTypes".into(), json!(["bio"])),
                ("limit".into(), json!(10)),
                ("timeWindow".into(), json!("24h")),
            ])),
        )
        .await
        .unwrap();
    assert!(
        !bounded_global_history.is_error,
        "{}",
        bounded_global_history.text
    );

    let string_window = tools
        .call_tool(
            "search_friend_feed",
            Some(Map::from_iter([
                ("target".into(), json!("usr_alice")),
                ("eventTypes".into(), json!(["bio"])),
                ("timeWindow".into(), json!("all history")),
            ])),
        )
        .await
        .unwrap();
    assert!(!string_window.is_error, "{}", string_window.text);
    assert_eq!(
        string_window.structured.unwrap()["rows"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    for invalid_time_window in [json!("whenever-ish"), json!({ "from": 7 })] {
        let invalid = tools
            .call_tool(
                "search_friend_feed",
                Some(Map::from_iter([
                    ("target".into(), json!("usr_alice")),
                    ("timeWindow".into(), invalid_time_window),
                ])),
            )
            .await
            .unwrap();
        assert!(invalid.is_error);
        assert!(invalid.text.contains("timeWindow"));
    }

    for global_history in [
        Map::from_iter([("query".into(), json!("needle"))]),
        Map::from_iter([
            ("eventTypes".into(), json!(["bio"])),
            ("timeWindow".into(), json!("all")),
        ]),
    ] {
        let unbounded = tools
            .call_tool("search_friend_feed", Some(global_history))
            .await
            .unwrap();
        assert!(!unbounded.is_error, "{}", unbounded.text);
        assert_eq!(
            unbounded.structured.unwrap()["rows"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
    }
}

#[tokio::test]
async fn in_process_bridge_preserves_tool_errors_and_dispatch_failures() {
    let (_dir, runtime) = test_runtime("in-process-errors", "usr_owner").unwrap();
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let invalid = tools
        .call_tool(
            "get_favorites",
            Some(Map::from_iter([("kind".into(), json!(42))])),
        )
        .await
        .unwrap();
    assert!(invalid.is_error);
    assert!(!invalid.text.is_empty());

    let unknown = tools.call_tool("missing_tool", Some(Map::new())).await;
    assert!(unknown
        .unwrap_err()
        .to_string()
        .contains("call_tool failed"));
}

#[tokio::test]
async fn in_process_bridge_tolerates_reported_assistant_argument_shapes() {
    let (_dir, runtime) = test_runtime("in-process-assistant-args", "usr_owner").unwrap();
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let copresence = tools
        .call_tool(
            "get_copresence_summary",
            Some(Map::from_iter([
                ("friendsOnly".into(), json!("true")),
                ("limit".into(), json!(10)),
            ])),
        )
        .await
        .unwrap();
    assert!(!copresence.is_error, "{}", copresence.text);

    let capitalized_bool = tools
        .call_tool(
            "get_copresence_summary",
            Some(Map::from_iter([
                ("friendsOnly".into(), json!("True")),
                ("groupBy".into(), json!("friend")),
                ("limit".into(), json!(10)),
                ("utcOffsetMinutes".into(), json!(540)),
            ])),
        )
        .await
        .unwrap();
    assert!(!capitalized_bool.is_error, "{}", capitalized_bool.text);

    let activity = tools
        .call_tool(
            "get_friend_activity_pattern",
            Some(Map::from_iter([
                ("bucket".into(), json!("weekday")),
                ("user".into(), json!("Alice")),
                ("utcOffsetMinutes".into(), json!(540)),
            ])),
        )
        .await
        .unwrap();
    assert!(!activity.is_error, "{}", activity.text);

    let companions = tools
        .call_tool(
            "get_companions_of",
            Some(Map::from_iter([("limit".into(), json!(10))])),
        )
        .await
        .unwrap();
    assert!(!companions.is_error, "{}", companions.text);
    let structured = companions.structured.expect("structured tool result");
    assert_eq!(structured["needsDisambiguation"], true);
    assert_eq!(
        structured["summary"],
        "Which person's regular companions should I analyze?"
    );
}

#[tokio::test]
async fn online_friends_tool_filters_sorts_and_projects_live_presence() {
    let (_dir, mut runtime) = test_runtime("in-process-online-friends", "usr_owner").unwrap();
    let mut friends = HashMap::new();
    let mut alpha = friend(
        "usr_alpha",
        "Alpha",
        "online",
        "wrld_alpha:123~group(grp_alpha)",
    );
    alpha.record.last_platform = "android".into();
    let mut zulu = friend("usr_zulu", "Zulu", "online", "wrld_zulu:456");
    zulu.presence.platform = "standalonewindows".into();
    friends.insert(alpha.record.id.clone(), alpha);
    friends.insert(zulu.record.id.clone(), zulu);
    friends.insert(
        "usr_offline".into(),
        friend("usr_offline", "Offline", "offline", "offline"),
    );
    seed_live_friends(&mut runtime, friends);
    runtime.world_lookup = Arc::new(TestMcpWorldLookup(Some(
        json!({ "id": "wrld_alpha", "name": "Alpha World" }),
    )));
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let outcome = tools
        .call_tool("get_online_friends", Some(Map::new()))
        .await
        .unwrap();
    let structured = outcome.structured.expect("structured tool result");

    assert_eq!(structured["summary"], "2 friends online now: Alpha, Zulu.");
    assert_eq!(structured["rows"][0]["userId"], "usr_alpha");
    assert_eq!(structured["rows"][0]["worldId"], "wrld_alpha");
    assert_eq!(structured["rows"][0]["worldName"], "Alpha World");
    assert_eq!(structured["rows"][0]["instanceAccessType"], "group");
    assert_eq!(structured["rows"][0]["platform"], "android");
    assert_eq!(structured["rows"][1]["userId"], "usr_zulu");
    assert_eq!(structured["rows"][1]["worldName"], "");
    assert_eq!(structured["rows"][1]["platform"], "standalonewindows");
}

#[tokio::test]
async fn online_friends_tool_honors_custom_states_and_location_redaction() {
    let (_dir, mut runtime) = test_runtime("in-process-offline-friends", "usr_owner").unwrap();
    let offline = friend("usr_offline", "Offline", "offline", "offline");
    seed_live_friends(
        &mut runtime,
        [(offline.record.id.clone(), offline)].into_iter().collect(),
    );
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let outcome = tools
        .call_tool(
            "get_online_friends",
            Some(Map::from_iter([
                ("states".into(), json!([" OFFLINE ", ""])),
                ("includeLocation".into(), json!(false)),
            ])),
        )
        .await
        .unwrap();
    let structured = outcome.structured.expect("structured tool result");

    assert_eq!(structured["rows"].as_array().unwrap().len(), 1);
    assert_eq!(structured["rows"][0]["userId"], "usr_offline");
    assert!(structured["rows"][0]["location"].is_null());
    assert!(structured["rows"][0]["worldId"].is_null());
    assert!(structured["rows"][0]["worldName"].is_null());
    assert!(structured["rows"][0]["instanceAccessType"].is_null());
}

struct TokioTaskExecutor;

struct TokioTaskHandle(tokio::task::JoinHandle<()>);

impl RuntimeTaskExecutor for TokioTaskExecutor {
    fn spawn(&self, task: RuntimeTask) -> Box<dyn RuntimeTaskHandle> {
        Box::new(TokioTaskHandle(tokio::spawn(task)))
    }
}

impl RuntimeTaskHandle for TokioTaskHandle {
    fn abort(&self) {
        self.0.abort();
    }

    fn is_finished(&self) -> bool {
        self.0.is_finished()
    }

    fn join_or_abort(&mut self, _timeout: Duration) {
        self.0.abort();
    }
}

struct GatedFavoritesQueries {
    release: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
}

impl crate::ports::McpFavoritesQueryPort for GatedFavoritesQueries {
    fn favorite_list(
        &self,
        _owner_user_id: &OwnerId,
        _kind: vrcx_0_core::FavoriteEntityKind,
    ) -> vrcx_0_application_core::Result<Vec<vrcx_0_contracts::FavoriteRow>> {
        match self
            .release
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(2))
        {
            Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Ok(Vec::new()),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(
                vrcx_0_application_core::Error::Custom("the query was never released".into()),
            ),
        }
    }
}

#[tokio::test]
async fn blocking_tool_queries_leave_the_async_runtime_free() {
    let (_dir, mut runtime) = test_runtime("in-process-blocking-query", "usr_owner").unwrap();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    runtime.favorites_queries = std::sync::Arc::new(GatedFavoritesQueries {
        release: std::sync::Mutex::new(release_rx),
    });
    runtime.tasks.set_executor(TokioTaskExecutor);
    let tools = spawn_in_process_tools(runtime).await.unwrap();

    let release = async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let _ = release_tx.send(());
    };
    let (outcome, ()) = tokio::join!(tools.call_tool("get_favorites", None), release);

    let outcome = outcome.unwrap();
    assert!(!outcome.is_error, "{}", outcome.text);
}

#[test]
fn friend_feed_search_completes_with_one_blocking_thread() {
    let executor = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let outcome = executor.block_on(async {
        let (_dir, runtime, db) = crate::test_support::test_runtime_with_database(
            "in-process-single-blocking-thread",
            "usr_owner",
        )
        .unwrap();
        runtime.tasks.set_executor(TokioTaskExecutor);
        seed_feed_bio_row(
            db.as_ref(),
            "usr_owner",
            (
                "2026-08-12T10:00:00.000Z",
                "usr_alice",
                "Alice",
                "needle",
                "",
            ),
        )
        .unwrap();
        let tools = spawn_in_process_tools(runtime).await.unwrap();
        let outcome = tokio::time::timeout(
            Duration::from_secs(2),
            tools.call_tool(
                "search_friend_feed",
                Some(Map::from_iter([
                    ("query".into(), json!("needle")),
                    ("eventTypes".into(), json!(["bio"])),
                ])),
            ),
        )
        .await;
        tools.client.cancel().await.unwrap();
        outcome
    });
    executor.shutdown_timeout(Duration::from_secs(2));
    let outcome = outcome
        .expect("Feed search must not wait for a second blocking thread")
        .unwrap();
    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.structured.unwrap()["returnedRows"], 1);
}

#[derive(Default)]
struct FeedQueryUntilCancelled {
    started: tokio::sync::Notify,
    cancelled: std::sync::atomic::AtomicBool,
}

impl crate::McpFeedQueryPort for FeedQueryUntilCancelled {
    fn feed_rows_interruptible(
        &self,
        _input: vrcx_0_contracts::feed::FeedRowsQueryInput,
        should_interrupt: crate::McpInterruptCheck,
    ) -> vrcx_0_application_core::Result<Vec<vrcx_0_contracts::feed::FeedRowOutput>> {
        self.started.notify_one();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < deadline {
            if should_interrupt() {
                self.cancelled
                    .store(true, std::sync::atomic::Ordering::Release);
                return Err(vrcx_0_application_core::Error::Custom(
                    "query interrupted".into(),
                ));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Err(vrcx_0_application_core::Error::Custom(
            "query was not cancelled".into(),
        ))
    }
}

#[test]
fn friend_feed_cancellation_releases_the_only_blocking_thread() {
    let executor = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let query = std::sync::Arc::new(FeedQueryUntilCancelled::default());
    let (started, next_call) = executor.block_on(async {
        let (_dir, mut runtime) = test_runtime("in-process-feed-cancellation", "usr_owner").unwrap();
        runtime.tasks.set_executor(TokioTaskExecutor);
        runtime.feed_queries = query.clone();
        let tools = spawn_in_process_tools(runtime).await.unwrap();
        let started = {
            let call = tools.call_tool(
                "search_friend_feed",
                Some(Map::new()),
            );
            tokio::pin!(call);
            tokio::select! {
                started = tokio::time::timeout(Duration::from_secs(2), query.started.notified()) => started,
                outcome = &mut call => panic!("Feed search ended before cancellation: {outcome:?}"),
            }
        };
        let next_call = tokio::time::timeout(
            Duration::from_secs(3),
            tools.call_tool("get_favorites", None),
        )
        .await;
        tools.client.cancel().await.unwrap();
        (started, next_call)
    });
    executor.shutdown_timeout(Duration::from_secs(2));
    started.expect("Feed query must start without a spare blocking thread");
    assert!(query.cancelled.load(std::sync::atomic::Ordering::Acquire));
    let next_call = next_call
        .expect("cancelled search must release its blocking thread")
        .unwrap();
    assert!(!next_call.is_error, "{}", next_call.text);
}
