use std::sync::Arc;
use std::time::{Duration, Instant};

use vrcx_0_application_activity::notification::NotificationRemoteFuture;
use vrcx_0_application_activity::{
    ActivityActorRelation, ActivityCategory, ActivityContent, ActivityDelivery, ActivityEntry,
    ActivityRouter,
};
use vrcx_0_application_core::{
    ConfigStore, MemoryConfigStore, MemoryWorldCachePort, NoopWebClientPort, RuntimeAuthScope,
    TaskSupervisor, WebClient, WorldCache,
};
use vrcx_0_application_game::{NowPlayingSnapshot, RuntimeSnapshot};
use vrcx_0_contracts::activity::ActivityKind;

use super::frame::StaticWristFrameProducer;
use super::surface_layout::{
    hmd_surface_config, HMD_STACK_INSET_PX, HMD_SURFACE_SIZE, HMD_SURFACE_WIDTH_METERS,
};
use super::{load_runtime_config, VrOverlayRuntime};
use crate::config::{
    HmdNotificationPosition, HmdNotificationStyle, HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY,
    HMD_NOTIFICATION_AVATARS_CONFIG_KEY, HMD_NOTIFICATION_OPACITY_CONFIG_KEY,
    HMD_NOTIFICATION_POSITION_CONFIG_KEY, HMD_NOTIFICATION_START_MODE_CONFIG_KEY,
    HMD_NOTIFICATION_STYLE_CONFIG_KEY, HMD_NOTIFICATION_TIMEOUT_CONFIG_KEY,
    HMD_NOTIFICATION_TRACKER_DISCONNECT_CONFIG_KEY, VR_OVERLAY_HIDE_PRIVATE_WORLDS_CONFIG_KEY,
};
use crate::tracker_watch::TrackerDisconnect;
use crate::VrOverlayRuntimeServices;
use vrcx_0_vr_overlay_backend::OverlayPlacement;

struct TestServices {
    config: Arc<dyn ConfigStore>,
    web: Arc<WebClient>,
    auth_scope: RuntimeAuthScope,
    world_cache: Arc<WorldCache>,
    tasks: TaskSupervisor,
    activity_router: ActivityRouter,
}

impl VrOverlayRuntimeServices for TestServices {
    fn config(&self) -> &Arc<dyn ConfigStore> {
        &self.config
    }

    fn web_client(&self) -> &Arc<WebClient> {
        &self.web
    }

    fn auth_scope(&self) -> &RuntimeAuthScope {
        &self.auth_scope
    }

    fn world_cache(&self) -> &Arc<WorldCache> {
        &self.world_cache
    }

    fn tasks(&self) -> &TaskSupervisor {
        &self.tasks
    }

    fn activity_router(&self) -> ActivityRouter {
        self.activity_router.clone()
    }

    fn hmd_notifications_allowed(&self) -> bool {
        true
    }

    fn notification_friend_image(&self, _endpoint: &str, _user_id: &str) -> Option<String> {
        None
    }

    fn cached_notification_group_name(&self, _group_id: &str) -> Option<String> {
        None
    }

    fn notification_group_name<'a>(
        &'a self,
        _endpoint: &'a str,
        _group_id: &'a str,
    ) -> NotificationRemoteFuture<'a, String> {
        Box::pin(async { None })
    }

    fn set_hmd_afk(&self, _is_hmd_afk: bool) {}

    fn game_log_snapshot(&self) -> RuntimeSnapshot {
        RuntimeSnapshot::default()
    }

    fn now_playing(&self) -> NowPlayingSnapshot {
        NowPlayingSnapshot::default()
    }

    fn game_started_at(&self) -> Option<String> {
        None
    }
}

fn test_runtime() -> (MemoryConfigStore, VrOverlayRuntime) {
    let config = MemoryConfigStore::default();
    let runtime = VrOverlayRuntime::new(Arc::new(TestServices {
        config: Arc::new(config.clone()),
        web: Arc::new(WebClient::new(NoopWebClientPort)),
        auth_scope: RuntimeAuthScope::new(),
        world_cache: Arc::new(WorldCache::new(MemoryWorldCachePort::default())),
        tasks: TaskSupervisor::new(),
        activity_router: ActivityRouter::new(),
    }));
    (config, runtime)
}

#[test]
fn reconciling_reloads_config_after_any_repository_write() {
    let (config, runtime) = test_runtime();
    assert!(!runtime.current_runtime_config().render.hide_private_worlds);

    config
        .set_bool(VR_OVERLAY_HIDE_PRIVATE_WORLDS_CONFIG_KEY, true)
        .unwrap();
    runtime.reconcile_current();
    assert!(runtime.current_runtime_config().render.hide_private_worlds);

    config
        .set_bool(VR_OVERLAY_HIDE_PRIVATE_WORLDS_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    assert!(!runtime.current_runtime_config().render.hide_private_worlds);
}

#[test]
fn a_config_write_stays_pending_while_no_surface_is_active_until_reconciled() {
    let (config, runtime) = test_runtime();
    runtime.reconcile_current();
    assert!(!runtime.has_pending_config_change());

    config
        .set_bool(VR_OVERLAY_HIDE_PRIVATE_WORLDS_CONFIG_KEY, true)
        .unwrap();
    assert!(!runtime.has_active_surface());
    assert!(runtime.has_pending_config_change());

    runtime.reconcile_current();
    assert!(!runtime.has_pending_config_change());
    assert!(runtime.current_runtime_config().render.hide_private_worlds);
}

#[test]
fn hmd_avatars_have_their_own_switch_that_defaults_on() {
    let (config, runtime) = test_runtime();
    assert!(runtime.current_runtime_config().hmd.avatars);

    config.set_bool("imageNotifications", false).unwrap();
    runtime.reconcile_current();
    assert!(runtime.current_runtime_config().hmd.avatars);

    config
        .set_bool(HMD_NOTIFICATION_AVATARS_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    assert!(!runtime.current_runtime_config().hmd.avatars);
}

#[test]
fn hmd_tracker_disconnect_alerts_default_on_and_can_be_turned_off() {
    let (config, runtime) = test_runtime();
    assert!(runtime.current_runtime_config().hmd.tracker_disconnect);

    config
        .set_bool(HMD_NOTIFICATION_TRACKER_DISCONNECT_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    assert!(!runtime.current_runtime_config().hmd.tracker_disconnect);
}

#[test]
fn hmd_notifications_sit_top_center_or_bottom_and_unknown_values_fall_back_to_bottom() {
    let (config, runtime) = test_runtime();
    for (value, position) in [
        ("top", HmdNotificationPosition::Top),
        ("center", HmdNotificationPosition::Center),
        ("bottom", HmdNotificationPosition::Bottom),
        ("topLeft", HmdNotificationPosition::Bottom),
        ("right", HmdNotificationPosition::Bottom),
    ] {
        config
            .set_string(HMD_NOTIFICATION_POSITION_CONFIG_KEY, value)
            .unwrap();
        runtime.reconcile_current();
        assert_eq!(runtime.current_runtime_config().hmd.position, position);
    }

    assert_eq!(
        runtime.current_runtime_config().hmd.style,
        HmdNotificationStyle::Standard
    );
    config
        .set_string(HMD_NOTIFICATION_STYLE_CONFIG_KEY, "compact")
        .unwrap();
    runtime.reconcile_current();
    assert_eq!(
        runtime.current_runtime_config().hmd.style,
        HmdNotificationStyle::Compact
    );
}

#[test]
fn the_newest_hmd_card_lands_on_the_same_angle_for_each_position() {
    let meters_per_px = HMD_SURFACE_WIDTH_METERS / HMD_SURFACE_SIZE.width as f32;
    for (position, angle) in [
        (HmdNotificationPosition::Top, 4.0_f32),
        (HmdNotificationPosition::Center, -6.0),
        (HmdNotificationPosition::Bottom, -18.0),
    ] {
        for (style, card_height_px) in [
            (HmdNotificationStyle::Standard, 112.0_f32),
            (HmdNotificationStyle::Compact, 60.0),
        ] {
            let OverlayPlacement::HeadLocked {
                offset_y_meters,
                distance_meters,
            } = hmd_surface_config(position, style).placement
            else {
                panic!("HMD notifications are head locked");
            };
            let inset =
                (HMD_SURFACE_SIZE.height as f32 / 2.0 - HMD_STACK_INSET_PX - card_height_px / 2.0)
                    * meters_per_px;
            let newest_card_y = if position.stacks_upward() {
                offset_y_meters - inset
            } else {
                offset_y_meters + inset
            };
            let newest_card_angle = (newest_card_y / distance_meters).atan().to_degrees();
            assert!(
                (newest_card_angle - angle).abs() < 0.01,
                "{position:?} {style:?}: {newest_card_angle}"
            );
        }
    }
}

#[test]
fn hmd_notifications_default_to_ninety_percent_opacity() {
    let (config, runtime) = test_runtime();
    runtime.reconcile_current();
    assert_eq!(runtime.current_runtime_config().hmd.opacity_percent, 90);

    config
        .set_string(HMD_NOTIFICATION_OPACITY_CONFIG_KEY, "100")
        .unwrap();
    runtime.reconcile_current();
    assert_eq!(runtime.current_runtime_config().hmd.opacity_percent, 100);
}

#[test]
fn hmd_panel_keeps_the_original_angular_width() {
    let OverlayPlacement::HeadLocked {
        distance_meters, ..
    } = hmd_surface_config(
        HmdNotificationPosition::Bottom,
        HmdNotificationStyle::Standard,
    )
    .placement
    else {
        panic!("HMD notifications are head locked");
    };
    let angular_width =
        |width: f32, distance: f32| (width / 2.0 / distance).atan().to_degrees() * 2.0;

    assert!(
        (angular_width(HMD_SURFACE_WIDTH_METERS, distance_meters) - angular_width(0.95, 1.15))
            .abs()
            < 0.05
    );
}

#[test]
fn hmd_toasts_follow_the_router_hmd_flag_and_the_hmd_switch() {
    let (config, _) = test_runtime();
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, true)
        .unwrap();
    config
        .set_string(HMD_NOTIFICATION_START_MODE_CONFIG_KEY, "steamvr")
        .unwrap();
    let services: Arc<dyn VrOverlayRuntimeServices> = Arc::new(TestServices {
        config: Arc::new(config.clone()),
        web: Arc::new(WebClient::new(NoopWebClientPort)),
        auth_scope: RuntimeAuthScope::new(),
        world_cache: Arc::new(WorldCache::new(MemoryWorldCachePort::default())),
        tasks: TaskSupervisor::new(),
        activity_router: ActivityRouter::new(),
    });
    let runtime = Arc::new(VrOverlayRuntime::new_with_frame_producer_factory(
        true,
        Some(Arc::clone(&services)),
        load_runtime_config(services.as_ref()),
        Box::new(|| Box::<StaticWristFrameProducer>::default()),
    ));
    runtime.update_process_status(true, true);
    let delivery = |source_id: &str, hmd: bool| ActivityDelivery {
        entry: ActivityEntry {
            sequence: 1,
            source_id: source_id.into(),
            kind: ActivityKind::Status,
            category: ActivityCategory::FavoriteMovement,
            created_at: "2026-10-02T00:00:00Z".into(),
            actor_user_id: "usr_actor".into(),
            actor_display_name: "Actor".into(),
            content: ActivityContent::default(),
            actor_relation: ActivityActorRelation::Friend,
        },
        desktop: !hmd,
        vr: false,
        hmd,
        webhook: false,
        tts: false,
        widget: false,
    };
    let queued = || runtime.hmd_toasts.lock().unwrap().len();

    runtime.ingest_hmd_delivery(delivery("desktop-only", false));
    assert_eq!(queued(), 0);
    runtime.ingest_hmd_delivery(delivery("hmd", true));
    assert_eq!(queued(), 1);

    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    runtime.ingest_hmd_delivery(delivery("hmd-switched-off", true));
    assert_eq!(queued(), 0);
}

#[test]
fn tracker_disconnect_toasts_follow_their_own_switch_and_the_hmd_switch() {
    let (config, _) = test_runtime();
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, true)
        .unwrap();
    config
        .set_string(HMD_NOTIFICATION_START_MODE_CONFIG_KEY, "steamvr")
        .unwrap();
    let services: Arc<dyn VrOverlayRuntimeServices> = Arc::new(TestServices {
        config: Arc::new(config.clone()),
        web: Arc::new(WebClient::new(NoopWebClientPort)),
        auth_scope: RuntimeAuthScope::new(),
        world_cache: Arc::new(WorldCache::new(MemoryWorldCachePort::default())),
        tasks: TaskSupervisor::new(),
        activity_router: ActivityRouter::new(),
    });
    let runtime = Arc::new(VrOverlayRuntime::new_with_frame_producer_factory(
        true,
        Some(Arc::clone(&services)),
        load_runtime_config(services.as_ref()),
        Box::new(|| Box::<StaticWristFrameProducer>::default()),
    ));
    runtime.update_process_status(true, true);
    let disconnect = TrackerDisconnect {
        count: 1,
        battery_percent: Some(12),
    };
    let queued = || runtime.hmd_toasts.lock().unwrap().len();

    runtime.deliver_tracker_disconnect_toast(disconnect);
    assert_eq!(queued(), 1);

    runtime.clear_hmd_notifications();
    config
        .set_bool(HMD_NOTIFICATION_TRACKER_DISCONNECT_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    runtime.deliver_tracker_disconnect_toast(disconnect);
    assert_eq!(queued(), 0);

    config
        .set_bool(HMD_NOTIFICATION_TRACKER_DISCONNECT_CONFIG_KEY, true)
        .unwrap();
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    runtime.deliver_tracker_disconnect_toast(disconnect);
    assert_eq!(queued(), 0);
}

#[test]
fn the_startup_notice_waits_for_a_quiet_moment_and_shows_once_per_steamvr_session() {
    let (config, runtime) = test_runtime();
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, true)
        .unwrap();
    config
        .set_string(HMD_NOTIFICATION_START_MODE_CONFIG_KEY, "steamvr")
        .unwrap();
    config
        .set_string(HMD_NOTIFICATION_TIMEOUT_CONFIG_KEY, "30000")
        .unwrap();
    let services = Arc::clone(runtime.services.as_ref().unwrap());
    let runtime = VrOverlayRuntime::new_with_frame_producer_factory(
        true,
        Some(Arc::clone(&services)),
        load_runtime_config(services.as_ref()),
        Box::new(|| Box::<StaticWristFrameProducer>::default()),
    );
    runtime.update_process_status(false, true);
    let start = Instant::now();
    let advance = |seconds| {
        runtime.advance_startup_notice(true, start + Duration::from_secs(seconds));
    };
    let queued = || runtime.hmd_toasts.lock().unwrap().len();

    advance(0);
    runtime.deliver_tracker_disconnect_toast(TrackerDisconnect {
        count: 1,
        battery_percent: None,
    });
    advance(5);
    assert_eq!(queued(), 1);

    runtime.clear_hmd_notifications();
    advance(6);
    assert_eq!(queued(), 1);

    runtime.clear_hmd_notifications();
    advance(60);
    assert_eq!(queued(), 0);

    runtime.update_process_status(false, false);
    runtime.update_process_status(false, true);
    advance(100);
    advance(105);
    assert_eq!(queued(), 1);

    runtime.update_process_status(false, false);
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, false)
        .unwrap();
    runtime.update_process_status(false, true);
    advance(200);
    advance(205);
    assert_eq!(queued(), 0);
}
