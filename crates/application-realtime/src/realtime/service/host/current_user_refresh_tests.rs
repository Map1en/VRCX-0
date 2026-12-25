use std::collections::{HashMap, VecDeque};
use std::sync::{OnceLock, Weak};

use serde_json::Value;
use vrcx_0_application_core::{
    Error, RespondingWebClientPort, Result, RuntimeTask, RuntimeTaskExecutor, RuntimeTaskHandle,
};
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use super::test_support::*;
use super::RealtimeStopRequest;
use crate::realtime::{
    RealtimeMessageSink, RealtimeSessionContext, RealtimeTransportStartResult,
    RealtimeTransportTermination, RealtimeWsStatus,
};

type RuntimeSlot = Arc<OnceLock<Weak<RealtimeHostRuntime>>>;
type Reply = Box<dyn FnOnce(&Arc<RealtimeHostRuntime>) -> Result<Value> + Send>;

struct Harness {
    _dir: TestDir,
    runtime: TestRealtimeHostRuntime,
    session: RealtimeSessionContext,
    replies: Arc<Mutex<VecDeque<Reply>>>,
}

impl Harness {
    fn new(name: &str) -> Self {
        let slot = RuntimeSlot::default();
        let replies = Arc::new(Mutex::new(VecDeque::<Reply>::new()));
        let web = {
            let (slot, replies) = (Arc::clone(&slot), Arc::clone(&replies));
            RespondingWebClientPort(
                move |request: vrcx_0_contracts::vrchat_api::VrchatRequest| {
                    assert_eq!(request.path.as_deref(), Some("/auth/user"));
                    let runtime = slot.get().and_then(Weak::upgrade).expect("runtime");
                    let reply = replies.lock().unwrap().pop_front().expect("reply");
                    Ok(VrchatResponse {
                        status: 200,
                        data: reply(&runtime)?.to_string(),
                    })
                },
            )
        };
        let (dir, runtime, session) = runtime_with_web_client(name, web).unwrap();
        slot.set(Arc::downgrade(runtime.runtime())).unwrap();
        runtime.set_task_executor_for_test(DiscardTaskExecutor);
        let harness = Self {
            _dir: dir,
            runtime,
            session,
            replies,
        };
        harness.runtime().stop(RealtimeStopRequest::default());
        harness
            .runtime
            .sync_friend_baseline(&harness.session, HashMap::new())
            .unwrap();
        harness
    }

    fn runtime(&self) -> &Arc<RealtimeHostRuntime> {
        self.runtime.runtime()
    }

    fn reply(
        &self,
        reply: impl FnOnce(&Arc<RealtimeHostRuntime>) -> Result<Value> + Send + 'static,
    ) {
        self.replies.lock().unwrap().push_back(Box::new(reply));
    }

    fn start(&self) -> RealtimeTransportStartResult {
        self.runtime()
            .start_from_friend_baseline(
                self.session.user_id.clone(),
                self.session.endpoint.clone(),
                self.session.websocket.clone(),
                1,
                user("active"),
            )
            .unwrap()
    }

    fn disconnect(&self, transport: RealtimeTransportStartResult) {
        self.runtime().finish_realtime_transport(
            transport,
            RealtimeTransportTermination::UnexpectedExit {
                reason: "websocket stream ended".into(),
                connected_secs: Some(60),
            },
        );
    }

    async fn connect(&self, transport: &RealtimeTransportStartResult) {
        self.runtime()
            .refresh_current_user_after_connect(transport.generation)
            .await;
    }

    fn status(&self) -> Value {
        self.runtime().current_user_snapshot().unwrap()["status"].clone()
    }
}

struct SpawningTaskExecutor;

impl RuntimeTaskExecutor for SpawningTaskExecutor {
    fn spawn(&self, task: RuntimeTask) -> Box<dyn RuntimeTaskHandle> {
        tokio::spawn(task);
        DiscardTaskExecutor.spawn(Box::pin(async {}))
    }
}

fn user(status: &str) -> Value {
    json!({ "id": "usr_self", "status": status, "statusDescription": "" })
}

fn write_status(runtime: &RealtimeHostRuntime, status: &str) {
    let expectation = runtime.capture_current_user_refresh_expectation().unwrap();
    assert!(runtime.apply_current_user_refreshed_snapshot_if_sequence(
        expectation,
        user(status),
        json!({ "status": status }),
    ));
}

#[tokio::test]
async fn a_status_written_before_the_first_connection_is_picked_up_once_connected() {
    let harness = Harness::new("status-before-first-connection");
    let transport = harness.start();
    assert_eq!(harness.status(), "active");

    harness.runtime.take_events_for_test();
    harness.reply(|_| Ok(user("busy")));
    harness.connect(&transport).await;

    assert_eq!(harness.status(), "busy");
    assert!(harness.runtime.take_events_for_test().iter().any(|event| {
        event.name == "realtimeCurrentUserProjection" && event.payload["patch"]["status"] == "busy"
    }));
}

#[tokio::test]
async fn a_reconnect_keeps_the_last_status_until_the_refresh_brings_a_newer_one() {
    let harness = Harness::new("status-reconnect");
    let transport = harness.start();
    write_status(harness.runtime(), "busy");
    harness.disconnect(transport);

    let transport = harness.start();
    assert_eq!(harness.status(), "busy");

    harness.reply(|_| Ok(user("join me")));
    harness.connect(&transport).await;
    assert_eq!(harness.status(), "join me");
}

#[tokio::test]
async fn a_failed_refresh_keeps_the_status_from_before_the_disconnect() {
    let harness = Harness::new("status-refresh-failed");
    let transport = harness.start();
    write_status(harness.runtime(), "busy");
    harness.disconnect(transport);

    let transport = harness.start();
    harness.reply(|_| Err(Error::Custom("offline".into())));
    harness.connect(&transport).await;

    assert_eq!(harness.status(), "busy");
}

#[tokio::test]
async fn a_status_changed_during_the_refresh_is_not_overwritten_by_the_older_response() {
    let harness = Harness::new("status-changed-during-refresh");
    let transport = harness.start();
    harness.reply(|runtime| {
        write_status(runtime, "busy");
        Ok(user("active"))
    });
    harness.reply(|_| Ok(user("busy")));

    harness.connect(&transport).await;

    assert_eq!(harness.status(), "busy");
    assert!(harness.replies.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_new_login_after_a_stop_starts_from_the_login_snapshot() {
    let harness = Harness::new("status-new-login");
    let transport = harness.start();
    write_status(harness.runtime(), "busy");
    harness.disconnect(transport);
    harness.runtime().stop(RealtimeStopRequest::default());
    harness
        .runtime
        .sync_friend_baseline(&harness.session, HashMap::new())
        .unwrap();

    harness.start();

    assert_eq!(harness.status(), "active");
}

#[tokio::test]
async fn connecting_requests_the_current_user() {
    let harness = Harness::new("status-connect-requests");
    let transport = harness.start();
    harness
        .runtime
        .set_task_executor_for_test(SpawningTaskExecutor);
    harness.reply(|_| Ok(user("busy")));

    RealtimeHostRuntimeMessageSink {
        runtime: Arc::clone(harness.runtime()),
    }
    .handle_realtime_transport_status(
        transport.generation,
        transport.session_generation,
        &harness.session,
        RealtimeWsStatus::Connected,
    );
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while harness.status() != "busy" {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the refresh should run after connecting");
}
