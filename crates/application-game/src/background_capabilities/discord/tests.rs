use std::time::{Duration, Instant};

use crate::NowPlayingSnapshot;
use serde_json::{json, Value};
use vrcx_0_core::location::parse_location;

use super::super::presence_facts::BackgroundPresenceFacts;
use super::activity_builders::{
    build_access_name, build_discord_activity, timestamp_seconds, DEFAULT_APP_ID,
};
use super::{
    discord_enrichment_status_retryable, set_assets_or_noop, BackgroundDiscordActivityPayload,
    BackgroundDiscordPresenceCommand, BackgroundDiscordPresenceState, DiscordConfig,
    DiscordLocationDetails, DiscordPresenceLabels, DISCORD_ACTIVITY_REFRESH_INTERVAL,
    DISCORD_ENRICHMENT_RETRY_MAX,
};

#[test]
fn discord_clear_failure_remains_retryable() {
    let mut state = BackgroundDiscordPresenceState::default();

    state.apply_clear_failure();
    assert!(state.is_active);

    state.apply_clear_result();
    assert!(!state.is_active);
    assert!(state.last_payload.is_none());
}

#[test]
fn discord_location_enrichment_retries_with_bounded_backoff() {
    let now = Instant::now();
    let location = "wrld_test:12345~group(grp_test)";
    let mut details = DiscordLocationDetails {
        tag: location.into(),
        parsed: Some(parse_location(location)),
        world_name: "Cached World".into(),
        world_lookup_complete: true,
        ..Default::default()
    };

    assert!(!details.can_reuse(location, now));
    details.schedule_enrichment_retry(now);
    assert!(details.can_reuse(location, now + Duration::from_secs(4)));
    assert!(!details.can_reuse(location, now + Duration::from_secs(5)));
    assert_eq!(details.world_name, "Cached World");

    for _ in 0..8 {
        details.schedule_enrichment_retry(now);
    }
    assert_eq!(
        details.enrichment_retry_at,
        Some(now + DISCORD_ENRICHMENT_RETRY_MAX)
    );
}

#[test]
fn discord_location_enrichment_retries_only_transient_statuses() {
    for status in [408, 409, 425, 429, 500, 503, 599, -1] {
        assert!(discord_enrichment_status_retryable(status));
    }
    for status in [400, 401, 403, 404, 422] {
        assert!(!discord_enrichment_status_retryable(status));
    }
}

#[test]
fn discord_rpc_world_uses_now_playing_details_and_thumbnail() {
    let config = DiscordConfig {
        discord_world_integration: true,
        discord_world_name_as_discord_status: true,
        discord_instance: true,
        discord_join_button: true,
        ..Default::default()
    };
    let facts = BackgroundPresenceFacts {
        is_game_running: true,
        is_steamvr_running: true,
        current_location_started_at: "2026-05-19T00:00:00Z".into(),
        current_user: json!({ "status": "active" }).into(),
        now_playing: std::sync::Arc::new(NowPlayingSnapshot {
            url: "https://video.example/watch".into(),
            name: "Example Movie".into(),
            thumbnail_url: "https://image.example/thumb.jpg".into(),
            started_at: Some("2026-05-19T01:00:00Z".into()),
            length: 120,
            ..Default::default()
        }),
        ..Default::default()
    };
    let parsed = parse_location("wrld_266523e8-9161-40da-acd0-6bd82e075833:12345");
    let details = DiscordLocationDetails {
        world_name: "Popcorn Palace".into(),
        thumbnail_image_url: "https://image.example/world.jpg".into(),
        world_capacity: 32,
        world_link: "https://vrchat.com/home/world/wrld_266523e8-9161-40da-acd0-6bd82e075833"
            .into(),
        parsed: Some(parsed.clone()),
        ..Default::default()
    };

    let labels = DiscordPresenceLabels::default();
    let payload = build_discord_activity(&config, &facts, &labels, &details, &parsed);
    let activity = payload.activity.as_object().unwrap();

    assert_eq!(payload.app_id, "1095440531821170820");
    assert_eq!(
        activity.get("details"),
        Some(&Value::String("Example Movie".into()))
    );
    assert_eq!(
        activity
            .get("assets")
            .and_then(|value| value.get("large_image")),
        Some(&Value::String("https://image.example/thumb.jpg".into()))
    );
    assert_eq!(
        activity
            .get("timestamps")
            .and_then(|value| value.get("start"))
            .and_then(Value::as_i64),
        timestamp_seconds("2026-05-19T01:00:00Z")
    );
    assert_eq!(
        activity
            .get("timestamps")
            .and_then(|value| value.get("end"))
            .and_then(Value::as_i64),
        timestamp_seconds("2026-05-19T01:02:00Z")
    );
}

fn now_playing_activity(now_playing: NowPlayingSnapshot) -> serde_json::Map<String, Value> {
    let config = DiscordConfig {
        discord_world_integration: true,
        ..Default::default()
    };
    let facts = BackgroundPresenceFacts {
        is_game_running: true,
        current_location_started_at: "2026-10-30T13:00:00Z".into(),
        current_user: json!({ "status": "active" }).into(),
        now_playing: std::sync::Arc::new(now_playing),
        ..Default::default()
    };
    let parsed = parse_location("wrld_club:1");
    let details = DiscordLocationDetails {
        world_name: "Club".into(),
        thumbnail_image_url: "https://image.example/world.jpg".into(),
        parsed: Some(parsed.clone()),
        ..Default::default()
    };
    let payload = build_discord_activity(
        &config,
        &facts,
        &DiscordPresenceLabels::default(),
        &details,
        &parsed,
    );
    assert_eq!(payload.app_id, DEFAULT_APP_ID);
    payload.activity.as_object().unwrap().clone()
}

#[test]
fn any_world_shows_titled_media_as_watching_from_its_real_position() {
    let titled = NowPlayingSnapshot {
        url: "https://youtu.be/abcdefghijk".into(),
        name: "Song".into(),
        thumbnail_url: "https://image.example/cover.jpg".into(),
        started_at: Some("2026-10-30T13:40:57Z".into()),
        position: 129,
        length: 216,
        titled: true,
        ..Default::default()
    };
    let activity = now_playing_activity(titled.clone());
    let started = timestamp_seconds("2026-10-30T13:40:57Z").unwrap() - 129;
    assert_eq!(activity["type"], json!(3));
    assert_eq!(activity["details"], json!("Club"));
    assert_eq!(activity["timestamps"]["start"], json!(started));
    assert_eq!(activity["timestamps"]["end"], json!(started + 216));
    assert_eq!(
        activity["assets"]["large_image"],
        json!("https://image.example/cover.jpg")
    );

    for hidden in [
        NowPlayingSnapshot {
            paused: true,
            ..titled.clone()
        },
        NowPlayingSnapshot {
            titled: false,
            ..titled
        },
    ] {
        let activity = now_playing_activity(hidden);
        assert_eq!(activity["type"], json!(0));
        assert_eq!(activity["timestamps"].get("end"), None);
        assert_eq!(
            activity["assets"]["large_image"],
            json!("https://image.example/world.jpg")
        );
    }
}

#[test]
fn discord_payload_keeps_platform_spacing_labels_and_session_floor() {
    let config = DiscordConfig {
        discord_instance: true,
        discord_show_platform: true,
        ..Default::default()
    };
    let facts = BackgroundPresenceFacts {
        is_game_running: true,
        is_steamvr_running: true,
        last_game_started_at: Some("2026-05-19T02:00:00Z".into()),
        current_location_started_at: "2026-05-19T01:00:00Z".into(),
        current_user: json!({ "status": "active" }).into(),
        player_count: 2,
        ..Default::default()
    };
    let parsed = parse_location("wrld_test:12345");
    let details = DiscordLocationDetails {
        world_name: "Test World".into(),
        world_capacity: 16,
        parsed: Some(parsed.clone()),
        ..Default::default()
    };
    let labels = DiscordPresenceLabels {
        access_public: "公開".into(),
        platform_vr: "VR".into(),
        status_active: "オンライン".into(),
        ..Default::default()
    };

    let payload = build_discord_activity(&config, &facts, &labels, &details, &parsed);
    let activity = payload.activity.as_object().unwrap();

    assert_eq!(activity.get("state"), Some(&json!("公開 #12345 (VR)")));
    assert_eq!(
        activity
            .get("assets")
            .and_then(|value| value.get("small_text")),
        Some(&json!("オンライン"))
    );
    assert_eq!(
        activity
            .get("timestamps")
            .and_then(|value| value.get("start"))
            .and_then(Value::as_i64),
        timestamp_seconds("2026-05-19T02:00:00Z")
    );
}

#[test]
fn discord_platform_uses_vrchat_launch_mode_instead_of_steamvr_process() {
    let config = DiscordConfig {
        discord_instance: true,
        discord_show_platform: true,
        ..Default::default()
    };
    let facts = BackgroundPresenceFacts {
        is_game_running: true,
        is_steamvr_running: true,
        is_game_no_vr: true,
        current_user: json!({ "status": "active" }).into(),
        ..Default::default()
    };
    let parsed = parse_location("wrld_test:12345");
    let details = DiscordLocationDetails {
        world_name: "Test World".into(),
        parsed: Some(parsed.clone()),
        ..Default::default()
    };

    let payload = build_discord_activity(
        &config,
        &facts,
        &DiscordPresenceLabels::default(),
        &details,
        &parsed,
    );

    assert_eq!(
        payload.activity.get("state"),
        Some(&json!("Public #12345 (Desktop)"))
    );
}

fn club_activity(config: &DiscordConfig, status: &str, now_playing: NowPlayingSnapshot) -> Value {
    let facts = BackgroundPresenceFacts {
        is_game_running: true,
        current_user: json!({ "status": status }).into(),
        player_count: 71,
        now_playing: std::sync::Arc::new(now_playing),
        ..Default::default()
    };
    let parsed = parse_location("wrld_club:riddim");
    let details = DiscordLocationDetails {
        world_name: "Club World".into(),
        world_capacity: 80,
        parsed: Some(parsed.clone()),
        ..Default::default()
    };
    let payload = build_discord_activity(
        config,
        &facts,
        &DiscordPresenceLabels::default(),
        &details,
        &parsed,
    );
    Value::Object(payload.activity.as_object().unwrap().clone())
}

#[test]
fn discord_hidden_player_count_keeps_instance_details() {
    let shown = DiscordConfig {
        discord_instance: true,
        ..Default::default()
    };
    let activity = club_activity(&shown, "active", NowPlayingSnapshot::default());
    assert_eq!(activity.pointer("/party/size"), Some(&json!([71, 80])));

    let hidden = DiscordConfig {
        discord_hide_player_count: true,
        ..shown
    };
    let activity = club_activity(&hidden, "active", NowPlayingSnapshot::default());
    assert_eq!(activity.get("state"), Some(&json!("Public #riddim")));
    assert!(activity.get("party").is_none());
}

#[test]
fn discord_listening_mode_adds_custom_text_unless_media_or_privacy_takes_over() {
    let config = DiscordConfig {
        discord_instance: true,
        discord_world_integration: true,
        discord_listening_mode: true,
        discord_listening_text: "  Club, Dance, Drinking  ".into(),
        ..Default::default()
    };
    let activity = club_activity(&config, "active", NowPlayingSnapshot::default());
    assert_eq!(activity["type"], json!(2));
    assert_eq!(
        activity.pointer("/assets/large_text"),
        Some(&json!("Club, Dance, Drinking"))
    );

    let media = NowPlayingSnapshot {
        url: "https://youtu.be/abcdefghijk".into(),
        name: "Song".into(),
        titled: true,
        ..Default::default()
    };
    let activity = club_activity(&config, "active", media);
    assert_eq!(activity["type"], json!(3));
    assert_eq!(activity.pointer("/assets/large_text"), None);

    let activity = club_activity(&config, "busy", NowPlayingSnapshot::default());
    assert_eq!(activity["type"], json!(0));
    assert_eq!(activity.pointer("/assets/large_text"), None);

    let long_text = DiscordConfig {
        discord_listening_text: "a".repeat(200),
        ..config.clone()
    };
    let activity = club_activity(&long_text, "active", NowPlayingSnapshot::default());
    assert_eq!(
        activity.pointer("/assets/large_text"),
        Some(&json!("a".repeat(128)))
    );

    let blank = DiscordConfig {
        discord_listening_text: "   ".into(),
        ..config
    };
    let activity = club_activity(&blank, "active", NowPlayingSnapshot::default());
    assert_eq!(activity["type"], json!(2));
    assert_eq!(activity.pointer("/assets/large_text"), None);
}

#[test]
fn discord_group_members_access_uses_localized_label() {
    let parsed = parse_location("wrld_test:12345~group(grp_test)~groupAccessType(members)");
    let labels = DiscordPresenceLabels {
        access_group: "群组".into(),
        group_access_members: "仅限成员".into(),
        ..Default::default()
    };

    assert_eq!(
        build_access_name(&parsed, "测试群组", "", &labels),
        "群组 仅限成员(测试群组) #12345"
    );
}

#[test]
fn discord_unknown_status_preserves_private_fallback() {
    let config = DiscordConfig {
        discord_hide_invite: true,
        discord_instance: true,
        ..Default::default()
    };
    let facts = BackgroundPresenceFacts {
        is_game_running: true,
        current_user: json!({ "status": "unknown" }).into(),
        ..Default::default()
    };
    let parsed = parse_location("wrld_test:12345");
    let details = DiscordLocationDetails {
        world_name: "Test World".into(),
        parsed: Some(parsed.clone()),
        ..Default::default()
    };
    let labels = DiscordPresenceLabels {
        private_world: "非公開ワールド".into(),
        status_offline: "オフライン".into(),
        ..Default::default()
    };

    let payload = build_discord_activity(&config, &facts, &labels, &details, &parsed);

    assert_eq!(
        payload.activity.get("details"),
        Some(&json!("非公開ワールド"))
    );
    assert_eq!(
        payload.activity.pointer("/assets/small_text"),
        Some(&json!("オフライン"))
    );
    assert!(payload.activity.get("party").is_none());
    assert!(payload.activity.get("buttons").is_none());
}

#[test]
fn discord_status_image_accepts_spaceless_status_aliases() {
    let parsed = parse_location("wrld_266523e8-9161-40da-acd0-6bd82e075833:12345");
    let details = DiscordLocationDetails {
        world_name: "Popcorn Palace".into(),
        parsed: Some(parsed.clone()),
        ..Default::default()
    };
    let labels = DiscordPresenceLabels::default();

    for (status, expected_image) in [
        ("join me", "joinme"),
        ("joinme", "joinme"),
        ("ask me", "askme"),
        ("askme", "askme"),
        ("JoinMe", "joinme"),
    ] {
        let config = DiscordConfig {
            discord_world_integration: true,
            ..Default::default()
        };
        let facts = BackgroundPresenceFacts {
            is_game_running: true,
            current_user: json!({ "status": status }).into(),
            ..Default::default()
        };
        let payload = build_discord_activity(&config, &facts, &labels, &details, &parsed);
        assert_eq!(
            payload
                .activity
                .get("assets")
                .and_then(|value| value.get("small_image")),
            Some(&Value::String(expected_image.into())),
            "status {status} should map to {expected_image}"
        );
    }
}

#[test]
fn discord_unchanged_payload_is_not_published_twice() {
    let payload = BackgroundDiscordActivityPayload {
        app_id: DEFAULT_APP_ID.into(),
        activity: json!({ "details": "VRChat" }).into(),
        detail: "VRChat".into(),
    };
    let mut state = BackgroundDiscordPresenceState::default();
    state.apply_set_assets_result(&payload, true);
    let now = Instant::now();

    assert!(matches!(
        set_assets_or_noop(&state, payload.clone(), false, now),
        BackgroundDiscordPresenceCommand::Noop { .. }
    ));
    assert!(matches!(
        set_assets_or_noop(&state, payload, true, now),
        BackgroundDiscordPresenceCommand::SetAssets { .. }
    ));
}

#[test]
fn discord_unchanged_payload_is_refreshed_after_interval() {
    let payload = BackgroundDiscordActivityPayload {
        app_id: DEFAULT_APP_ID.into(),
        activity: json!({ "details": "VRChat" }).into(),
        detail: "VRChat".into(),
    };
    let mut state = BackgroundDiscordPresenceState::default();
    state.apply_set_assets_result(&payload, true);
    let published_at = state.last_published_at.unwrap();

    assert!(matches!(
        set_assets_or_noop(
            &state,
            payload.clone(),
            false,
            published_at + DISCORD_ACTIVITY_REFRESH_INTERVAL - Duration::from_secs(1),
        ),
        BackgroundDiscordPresenceCommand::Noop { .. }
    ));
    assert!(matches!(
        set_assets_or_noop(
            &state,
            payload.clone(),
            false,
            published_at + DISCORD_ACTIVITY_REFRESH_INTERVAL,
        ),
        BackgroundDiscordPresenceCommand::SetAssets { .. }
    ));

    state.apply_set_assets_result(&payload, false);
    assert!(state.last_published_at.is_none());
}
