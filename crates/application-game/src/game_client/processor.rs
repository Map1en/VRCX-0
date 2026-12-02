use std::sync::{Arc, Mutex};

use chrono::Utc;
use vrcx_0_contracts::game_log::{GameLogEventEntry, GameLogWriteBatch};
use vrcx_0_core::game_log_parser::LogLocationSnapshot;

use crate::activity_events::game_log_event;
use crate::game_client::actions::{GameClientActions, GameClientDebugLoggingActions};
use crate::game_client::lifecycle::{plan_crash_relaunch, CrashRelaunchConfig, CrashRelaunchPlan};
use crate::RuntimeEventBus;
use crate::RuntimeGameEventBusExt;
use crate::{
    CrashRelaunchDecisionPayload, GameClientEvent, RuntimeGameLogEventPayload,
    RuntimeNotificationLevel, RuntimeNotificationPayload,
};
use crate::{Error, Result};
use crate::{HostSessionRuntime, RuntimeAuthScope, TaskSupervisor};
use vrcx_0_application_core::ActivityIngress;
use vrcx_0_application_core::BackendRuntimeStatusPublisher;
use vrcx_0_application_core::ConfigStore;
use vrcx_0_core::time::now_iso;
use vrcx_0_core::OwnerId;

const CRASH_RELAUNCH_MESSAGE: &str = "VRChat crashed, attempting to rejoin last instance.";

pub trait GameClientLocationSource: Send + Sync {
    fn vrc_closed_gracefully(&self) -> bool;
    fn current_location_snapshot(&self) -> Option<LogLocationSnapshot>;
}

pub trait GameClientWindowActions: Send + Sync {
    fn focus_main_window(&self);
}

pub trait GameClientCacheActions: Send + Sync {
    fn sweep_vrchat_cache(&self) -> Vec<String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum DebugLoggingOutcomeKind {
    Unavailable,
    Enabled,
    Repaired,
    NeedsUserAction,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DebugLoggingOutcome {
    pub check_id: u64,
    pub kind: DebugLoggingOutcomeKind,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct NoopGameClientCacheActions;

impl GameClientCacheActions for NoopGameClientCacheActions {
    fn sweep_vrchat_cache(&self) -> Vec<String> {
        Vec::new()
    }
}

#[derive(Default)]
pub struct NoopGameClientWindowActions;

impl GameClientWindowActions for NoopGameClientWindowActions {
    fn focus_main_window(&self) {}
}

#[derive(Clone)]
pub struct GameClientProcessorDeps {
    pub(crate) game_log_writer: Arc<dyn crate::GameLogWriter>,
    pub(crate) config: Arc<dyn ConfigStore>,
    pub event_bus: RuntimeEventBus,
    pub backend_status: BackendRuntimeStatusPublisher,
    pub tasks: TaskSupervisor,
    pub session: HostSessionRuntime,
    pub auth_scope: RuntimeAuthScope,
    pub actions: Arc<dyn GameClientActions>,
    pub cache_actions: Arc<dyn GameClientCacheActions>,
    pub location_source: Arc<dyn GameClientLocationSource>,
    pub window_actions: Arc<dyn GameClientWindowActions>,
    pub debug_logging_actions: Arc<dyn GameClientDebugLoggingActions>,
    pub activity: Arc<dyn ActivityIngress>,
}

#[derive(Default)]
pub struct GameClientState {
    pub last_crash_at_ms: Option<i64>,
    pub debug_logging_outcome: Option<DebugLoggingOutcome>,
    pub debug_logging_check_id: u64,
    pub debug_logging_generation: u64,
    pub last_launch_arguments: Option<String>,
}

#[derive(Clone)]
pub enum GameClientJob {
    GameStarted,
    GameStopped,
    DebugLoggingCheck {
        delay: std::time::Duration,
        game_generation: Option<u64>,
    },
}

#[derive(Clone)]
pub struct GameClientProcessor {
    deps: GameClientProcessorDeps,
    state: Arc<Mutex<GameClientState>>,
}

impl GameClientProcessor {
    pub fn new(deps: GameClientProcessorDeps, state: Arc<Mutex<GameClientState>>) -> Self {
        Self { deps, state }
    }

    pub fn handle_jobs(&self, jobs: Vec<GameClientJob>) -> Result<()> {
        let mut first_error = None;
        for job in jobs {
            match job {
                GameClientJob::GameStarted => self.capture_launch_arguments(),
                GameClientJob::GameStopped => match self.prepare_game_stopped() {
                    Ok(Some(plan)) => {
                        let processor = self.clone();
                        self.deps.tasks.spawn(async move {
                            if let Err(error) = processor.execute_crash_relaunch(plan).await {
                                tracing::warn!("GameClient stopped-game handling failed: {error}");
                            }
                        });
                    }
                    Ok(None) => {}
                    Err(error) => {
                        self.deps.event_bus.emit_game_client_event(
                            GameClientEvent::CrashRelaunchDecision(
                                CrashRelaunchDecisionPayload::Failure {
                                    handled: false,
                                    error: error.to_string(),
                                },
                            ),
                        );
                        remember_error(&mut first_error, error);
                    }
                },
                GameClientJob::DebugLoggingCheck {
                    delay,
                    game_generation,
                } => {
                    if !delay.is_zero() {
                        std::thread::sleep(delay);
                    }
                    if self.should_run_debug_logging_check(game_generation) {
                        self.check_debug_logging();
                    }
                }
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    fn check_debug_logging(&self) {
        let (kind, error) = resolve_debug_logging_outcome(self.deps.debug_logging_actions.as_ref());
        let mut outcome = DebugLoggingOutcome {
            check_id: 0,
            kind,
            error,
        };
        if let Ok(mut state) = self.state.lock() {
            state.debug_logging_check_id = state.debug_logging_check_id.saturating_add(1);
            outcome.check_id = state.debug_logging_check_id;
            state.debug_logging_outcome = Some(outcome.clone());
        }
        self.deps
            .event_bus
            .emit_game_client_event(GameClientEvent::DebugLoggingOutcome(outcome));
    }

    fn should_run_debug_logging_check(&self, game_generation: Option<u64>) -> bool {
        let Some(expected_generation) = game_generation else {
            return true;
        };
        let generation_matches = self
            .state
            .lock()
            .map(|state| state.debug_logging_generation == expected_generation)
            .unwrap_or(false);
        generation_matches && self.is_game_running()
    }

    fn capture_launch_arguments(&self) {
        let arguments = self.deps.actions.running_game_launch_arguments();
        if arguments.is_none() {
            tracing::debug!("VRChat launch arguments are unavailable");
        }
        if let Ok(mut state) = self.state.lock() {
            state.last_launch_arguments = arguments;
        }
    }

    fn prepare_game_stopped(&self) -> Result<Option<CrashRelaunchPlan>> {
        if let Err(error) = self.persist_game_stop_session() {
            tracing::warn!("failed to persist runtime game-stop session: {error}");
        }
        if let Err(error) = self.sweep_vrchat_cache_if_enabled() {
            tracing::warn!("failed to sweep VRChat cache after game stop: {error}");
        }

        let config = CrashRelaunchConfig {
            enabled: self
                .deps
                .config
                .get_bool("relaunchVRChatAfterCrash", false)?,
            is_game_no_vr: self
                .deps
                .config
                .get_bool(crate::IS_GAME_NO_VR_CONFIG_KEY, false)?,
            launch_arguments: self.deps.config.get_string("launchArguments", "")?,
            previous_launch_arguments: self.lock_state()?.last_launch_arguments.clone(),
            launch_path_override: self.deps.config.get_string("vrcLaunchPathOverride", "")?,
        };
        let location = self.current_location();
        let closed_gracefully = self.deps.location_source.vrc_closed_gracefully();
        let now_ms = Utc::now().timestamp_millis();
        let plan = {
            let mut state = self.lock_state()?;
            let plan = plan_crash_relaunch(
                &config,
                &location,
                closed_gracefully,
                now_ms,
                state.last_crash_at_ms,
            );
            if plan.is_some() {
                state.last_crash_at_ms = Some(now_ms);
            }
            plan
        };

        self.emit_crash_relaunch_decision(plan.as_ref(), &location);
        Ok(plan)
    }

    fn persist_game_stop_session(&self) -> Result<()> {
        let snapshot = self.deps.session.snapshot();
        let Some(started_at) = snapshot.last_game_started_at.as_deref() else {
            return Ok(());
        };
        let Ok(started_at) = chrono::DateTime::parse_from_rfc3339(started_at) else {
            return Ok(());
        };
        let offline_at = Utc::now().timestamp_millis();
        let session_duration = offline_at.saturating_sub(started_at.timestamp_millis());
        if session_duration <= 0 {
            return Ok(());
        }
        self.deps
            .config
            .set_string("lastGameSessionMs", &session_duration.to_string())?;
        self.deps
            .config
            .set_string("lastGameOfflineAt", &offline_at.to_string())?;
        Ok(())
    }

    fn sweep_vrchat_cache_if_enabled(&self) -> Result<()> {
        if !self.deps.config.get_bool("autoSweepVRChatCache", false)? {
            return Ok(());
        }
        let removed_count = self.deps.cache_actions.sweep_vrchat_cache().len();
        tracing::info!(removed_count, "swept the VRChat cache");
        Ok(())
    }

    async fn execute_crash_relaunch(&self, plan: CrashRelaunchPlan) -> Result<()> {
        tokio::time::sleep(plan.delay).await;
        if self.is_game_running() {
            tracing::info!("VRChat is already running; skipping crash relaunch");
            return Ok(());
        }
        if !plan.desktop_mode && !self.is_steamvr_running() {
            tracing::info!("SteamVR is not running; skipping VRChat crash relaunch");
            return Ok(());
        }

        self.deps.window_actions.focus_main_window();
        self.persist_crash_relaunch_event()?;

        let launched = if plan.launch_path_override.trim().is_empty() {
            self.deps.actions.start_game(&plan.launch_arguments)?
        } else {
            self.deps
                .actions
                .start_game_from_path(&plan.launch_path_override, &plan.launch_arguments)?
        };
        if !launched {
            self.deps
                .event_bus
                .emit_game_client_event(GameClientEvent::Notification(
                RuntimeNotificationPayload {
                    level: RuntimeNotificationLevel::Error,
                    title: "VRChat relaunch failed".into(),
                    message:
                        "Failed to find VRChat. Configure a custom launch path in launch options."
                            .into(),
                },
            ));
            return Err(Error::Custom("VRChat crash relaunch failed".into()));
        }

        Ok(())
    }

    fn current_location(&self) -> String {
        current_location_from_source(self.deps.location_source.as_ref())
    }

    fn emit_crash_relaunch_decision(&self, plan: Option<&CrashRelaunchPlan>, location: &str) {
        self.deps
            .event_bus
            .emit_game_client_event(GameClientEvent::CrashRelaunchDecision(
                CrashRelaunchDecisionPayload::Evaluated {
                    handled: plan.is_some(),
                    location: location.into(),
                    delay_ms: plan.map(|entry| entry.delay.as_millis() as u64),
                },
            ));
    }

    fn is_game_running(&self) -> bool {
        self.deps.session.snapshot().is_game_running || self.deps.actions.is_game_running()
    }

    fn is_steamvr_running(&self) -> bool {
        self.deps.session.snapshot().is_steamvr_running || self.deps.actions.is_steamvr_running()
    }

    fn persist_crash_relaunch_event(&self) -> Result<()> {
        let created_at = now_iso();
        let affected_count = self
            .deps
            .game_log_writer
            .write_game_log(
                &OwnerId::new(self.deps.auth_scope.snapshot().current_user_id),
                &GameLogWriteBatch {
                    events: vec![GameLogEventEntry {
                        created_at: created_at.clone(),
                        data: CRASH_RELAUNCH_MESSAGE.into(),
                    }],
                    ..Default::default()
                },
            )?
            .affected();
        self.deps
            .backend_status
            .publish_game_log_persisted(affected_count);
        self.deps
            .activity
            .ingest_activity(vec![game_log_event(&created_at, CRASH_RELAUNCH_MESSAGE)]);
        self.deps
            .event_bus
            .emit_runtime_game_log_event(RuntimeGameLogEventPayload {
                raw: vec![
                    "runtime-game-client".into(),
                    created_at,
                    "event".into(),
                    CRASH_RELAUNCH_MESSAGE.into(),
                ],
            });
        self.deps
            .event_bus
            .emit_game_client_event(GameClientEvent::Notification(RuntimeNotificationPayload {
                level: RuntimeNotificationLevel::Warning,
                title: "VRChat crash detected".into(),
                message: CRASH_RELAUNCH_MESSAGE.into(),
            }));
        Ok(())
    }

    fn lock_state(&self) -> Result<std::sync::MutexGuard<'_, GameClientState>> {
        self.state
            .lock()
            .map_err(|error| Error::Custom(format!("GameClient state lock: {error}")))
    }
}

fn current_location_from_source(location_source: &dyn GameClientLocationSource) -> String {
    location_source
        .current_location_snapshot()
        .map(|snapshot| snapshot.location)
        .unwrap_or_default()
}

fn resolve_debug_logging_outcome(
    actions: &dyn GameClientDebugLoggingActions,
) -> (DebugLoggingOutcomeKind, Option<String>) {
    match actions.read_debug_logging_enabled() {
        Ok(None) => (DebugLoggingOutcomeKind::Unavailable, None),
        Ok(Some(true)) => (DebugLoggingOutcomeKind::Enabled, None),
        Ok(Some(false)) => match actions.enable_debug_logging() {
            Ok(true) => (DebugLoggingOutcomeKind::Repaired, None),
            Ok(false) => (DebugLoggingOutcomeKind::NeedsUserAction, None),
            Err(error) => (
                DebugLoggingOutcomeKind::NeedsUserAction,
                Some(error.to_string()),
            ),
        },
        Err(error) => (
            DebugLoggingOutcomeKind::Unavailable,
            Some(error.to_string()),
        ),
    }
}

fn remember_error(first_error: &mut Option<Error>, error: Error) {
    if first_error.is_none() {
        *first_error = Some(error);
    } else {
        tracing::warn!("GameClient worker job failed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use vrcx_0_application_activity::ActivityRouter;
    use vrcx_0_contracts::activity::ActivityKind;

    struct FakeDebugLoggingActions {
        enabled: Option<bool>,
        repair_succeeds: bool,
        repair_attempts: AtomicUsize,
    }

    impl GameClientDebugLoggingActions for FakeDebugLoggingActions {
        fn read_debug_logging_enabled(&self) -> Result<Option<bool>> {
            Ok(self.enabled)
        }

        fn enable_debug_logging(&self) -> Result<bool> {
            self.repair_attempts.fetch_add(1, Ordering::AcqRel);
            Ok(self.repair_succeeds)
        }
    }

    struct FakeLocationSource {
        snapshot: Option<LogLocationSnapshot>,
    }

    impl GameClientLocationSource for FakeLocationSource {
        fn vrc_closed_gracefully(&self) -> bool {
            false
        }

        fn current_location_snapshot(&self) -> Option<LogLocationSnapshot> {
            self.snapshot.clone()
        }
    }

    struct IdleGameClientActions;

    impl GameClientActions for IdleGameClientActions {
        fn is_game_running(&self) -> bool {
            false
        }

        fn is_steamvr_running(&self) -> bool {
            false
        }

        fn running_game_launch_arguments(&self) -> Option<String> {
            Some("--profile=3".into())
        }

        fn start_game(&self, _arguments: &str) -> Result<bool> {
            Ok(true)
        }

        fn start_game_from_path(&self, _path: &str, _arguments: &str) -> Result<bool> {
            Ok(true)
        }
    }

    fn crash_relaunch_processor(
        location: &str,
        activity_router: ActivityRouter,
    ) -> GameClientProcessor {
        let store = Arc::new(crate::ports::TestGameStateStore::default());
        store
            .config
            .set_bool("relaunchVRChatAfterCrash", true)
            .unwrap();
        let event_bus = RuntimeEventBus::new();
        GameClientProcessor::new(
            GameClientProcessorDeps {
                config: Arc::new(store.config.clone()),
                game_log_writer: store,
                event_bus: event_bus.clone(),
                backend_status: BackendRuntimeStatusPublisher::new(
                    vrcx_0_application_core::BackendRuntime::new(
                        vrcx_0_application_core::RuntimeHostProfile::Desktop,
                    ),
                    event_bus,
                ),
                tasks: TaskSupervisor::new(),
                session: HostSessionRuntime::new(),
                auth_scope: RuntimeAuthScope::new(),
                actions: Arc::new(IdleGameClientActions),
                cache_actions: Arc::new(NoopGameClientCacheActions),
                location_source: Arc::new(FakeLocationSource {
                    snapshot: Some(LogLocationSnapshot {
                        location: location.into(),
                        world_name: "Current World".into(),
                        created_at: "2026-09-01T00:00:00Z".into(),
                        file_name: "output_log_current.txt".into(),
                    }),
                }),
                window_actions: Arc::new(NoopGameClientWindowActions),
                debug_logging_actions: Arc::new(FakeDebugLoggingActions {
                    enabled: Some(true),
                    repair_succeeds: false,
                    repair_attempts: AtomicUsize::new(0),
                }),
                activity: Arc::new(activity_router),
            },
            Arc::new(Mutex::new(GameClientState::default())),
        )
    }

    #[test]
    fn crash_relaunch_rejoins_the_game_log_location() {
        let location = "wrld_current:12345";
        let processor = crash_relaunch_processor(location, ActivityRouter::new());

        let plan = processor.prepare_game_stopped().unwrap().unwrap();

        assert_eq!(plan.location, location);
        assert!(plan
            .launch_arguments
            .starts_with("vrchat://launch?id=wrld_current:12345"));
    }

    #[test]
    fn crash_relaunch_reuses_the_arguments_the_game_was_started_with() {
        let processor = crash_relaunch_processor("wrld_current:12345", ActivityRouter::new());

        processor
            .handle_jobs(vec![GameClientJob::GameStarted])
            .unwrap();
        let plan = processor.prepare_game_stopped().unwrap().unwrap();

        assert_eq!(
            plan.launch_arguments,
            "vrchat://launch?id=wrld_current:12345 --profile=3"
        );
    }

    #[test]
    fn crash_relaunch_event_reaches_overlay_activity_notifications() {
        let activity_router = ActivityRouter::new();
        let processor = crash_relaunch_processor("wrld_current:12345", activity_router.clone());

        processor.persist_crash_relaunch_event().unwrap();

        let entries = activity_router.snapshot().entries;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, ActivityKind::Event);
        assert_eq!(entries[0].content.detail, CRASH_RELAUNCH_MESSAGE);
    }

    #[test]
    fn debug_logging_disabled_registry_value_is_repaired_once() {
        let actions = FakeDebugLoggingActions {
            enabled: Some(false),
            repair_succeeds: true,
            repair_attempts: AtomicUsize::new(0),
        };

        let (kind, error) = resolve_debug_logging_outcome(&actions);

        assert_eq!(kind, DebugLoggingOutcomeKind::Repaired);
        assert_eq!(error, None);
        assert_eq!(actions.repair_attempts.load(Ordering::Acquire), 1);
    }
}
