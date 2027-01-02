use super::evaluation::{condition_matches, time_window_occurrence};
use super::*;
use serde_json::{json, Map};
use vrcx_0_application_core::MemoryConfigStore;

#[test]
fn presence_rule_storage_preserves_open_json_fields() {
    let config = MemoryConfigStore::default();
    let rule = json!({
        "id": "future-rule",
        "conditions": [{"type": "futureCondition", "extra": 42}],
        "actions": {"futureAction": {"enabled": true}}
    });

    presence_automation_rules_set(
        &config,
        PresenceAutomationRuleKind::Context,
        vec![RawJson::from(rule.clone())],
    )
    .unwrap();
    let loaded =
        presence_automation_rules_get(&config, PresenceAutomationRuleKind::Context).unwrap();

    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].as_value(), &rule);
}

#[test]
fn toggling_one_presence_rule_keeps_the_other_rules_and_fields() {
    let config = MemoryConfigStore::default();
    presence_automation_rules_set(
        &config,
        PresenceAutomationRuleKind::Time,
        vec![
            RawJson::from(json!({"id": "morning", "enabled": false, "label": "Wake"})),
            RawJson::from(json!({"id": "evening", "enabled": false})),
        ],
    )
    .unwrap();

    let saved = presence_automation_rule_enabled_set(
        &config,
        PresenceAutomationRuleKind::Time,
        "morning",
        true,
    )
    .unwrap();
    let loaded = presence_automation_rules_get(&config, PresenceAutomationRuleKind::Time).unwrap();

    let expected = vec![
        json!({"id": "morning", "enabled": true, "label": "Wake"}),
        json!({"id": "evening", "enabled": false}),
    ];
    let values = |rules: &[RawJson]| {
        rules
            .iter()
            .map(|rule| rule.as_value().clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(values(&saved), expected);
    assert_eq!(values(&loaded), expected);
}

#[test]
fn forcing_game_running_prepends_a_single_game_running_condition() {
    let rule = json!({
        "conditions": [
            {"type": "futureCondition", "value": "future-value"},
            {"type": "isGameRunning", "value": false},
            {"type": "isGameRunning"},
        ],
        "actions": {"status": "join me"},
    });
    let action_value = rule["actions"]["status"].as_str().unwrap().as_ptr();
    let condition_value = rule["conditions"][0]["value"].as_str().unwrap().as_ptr();

    let forced = force_game_running_condition(rule);

    assert_eq!(
        forced["conditions"],
        json!([
            {"type": "isGameRunning"},
            {"type": "futureCondition", "value": "future-value"},
        ])
    );
    assert_eq!(forced["actions"], json!({"status": "join me"}));
    assert_eq!(
        forced["actions"]["status"].as_str().unwrap().as_ptr(),
        action_value
    );
    assert_eq!(
        forced["conditions"][1]["value"].as_str().unwrap().as_ptr(),
        condition_value
    );
}

#[test]
fn alone_and_with_anyone_rules_expect_the_current_user_in_the_player_count() {
    let now = chrono::Local::now();
    for (player_count, alone, with_anyone) in
        [(1, true, false), (2, false, true), (0, false, false)]
    {
        let facts = BackgroundPresenceFacts {
            player_facts_known: true,
            player_count,
            ..Default::default()
        };
        assert_eq!(
            (
                condition_matches(&json!({"type": "isAlone"}), &facts, now),
                condition_matches(&json!({"type": "withCompany"}), &facts, now),
            ),
            (alone, with_anyone),
            "{player_count} players"
        );
    }
}

#[test]
fn legacy_company_rule_beats_alone_rule_by_priority() {
    let facts = BackgroundPresenceFacts {
        is_game_running: true,
        player_facts_known: true,
        player_count: 2,
        instance_type: "public".into(),
        ..Default::default()
    };
    let rules = vec![
        json!({
            "id": "legacy-alone",
            "enabled": true,
            "priority": 100,
            "conditions": [{"type": "playerFactsKnown"}],
            "actions": {"status": "join me"},
        }),
        json!({
            "id": "legacy-company",
            "enabled": true,
            "priority": 200,
            "conditions": [{"type": "withCompany"}],
            "actions": {"status": "busy"},
            "stopProcessing": true,
        }),
    ];

    let result = evaluate_presence_rules(&facts, &rules);

    assert_eq!(
        result.patch.get("status"),
        Some(&Value::String("busy".into()))
    );
}

#[test]
fn pronouns_rule_writes_truncated_pronouns_and_skips_rewriting_the_same_value_briefly() {
    let facts = BackgroundPresenceFacts {
        is_game_running: true,
        current_user: json!({ "pronouns": "they/them" }).into(),
        ..Default::default()
    };
    let rules = vec![json!({
        "id": "cast-name",
        "enabled": true,
        "conditions": [],
        "actions": {"pronouns": "Cast: a-very-long-event-cast-name-here"},
    })];
    assert!(has_presence_action(&rules[0]));

    let evaluation = evaluate_presence_rules(&facts, &rules);
    let changed = changed_patch(facts.current_user.as_value(), &evaluation.patch);
    let expected = "Cast: a-very-long-event-cast-nam";
    assert_eq!(
        changed.get("pronouns"),
        Some(&Value::String(expected.into()))
    );

    let throttle = PresenceAutomationThrottle {
        min_status_write_interval_ms: 60_000,
        min_description_write_interval_ms: 60_000,
        stable_location_ms: 30_000,
    };
    let mut state = BackgroundPresenceAutomationState::default();
    update_presence_write_timestamps(&mut state, &changed, 1_000);
    assert_eq!(
        throttle_skip_outcome(&changed, throttle, 10_000, &state),
        Some(PresenceAutomationOutcome::PronounsThrottled)
    );
    assert_eq!(
        throttle_skip_outcome(&changed, throttle, 16_000, &state),
        None
    );
}

#[test]
fn cached_automation_state_restores_previous_status_after_restart() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "vrcx-0-presence-state-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("presenceAutomationState.json");

    let mut state = BackgroundPresenceAutomationState {
        scope_key: "https://api.example:usr_1".into(),
        ..Default::default()
    };
    state.time_restore_snapshots.insert(
        "status".into(),
        TimeRestoreSnapshot {
            rule_id: "sleep".into(),
            previous_value: "active".into(),
            automated_value: "busy".into(),
        },
    );
    let mut last_serialized = String::new();
    state.persist_cached(&path, &mut last_serialized);
    assert!(!last_serialized.is_empty());
    let before_rewrite = std::fs::metadata(&path).unwrap().modified().unwrap();
    state.persist_cached(&path, &mut last_serialized);
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        before_rewrite
    );

    let mut loaded = BackgroundPresenceAutomationState::load_cached(&path);
    assert_eq!(loaded.scope_key, "https://api.example:usr_1");

    let facts = BackgroundPresenceFacts {
        current_user: json!({ "status": "busy" }).into(),
        ..Default::default()
    };
    let window_ended = outside_its_window(all_day_busy_rule().remove(0));
    let evaluation = evaluate_presence_rules(&facts, &[window_ended]);
    let effective = build_patch_with_time_restore(&facts, &evaluation, &mut loaded, 0);
    assert_eq!(
        effective.patch.get("status"),
        Some(&Value::String("active".into()))
    );

    let missing = BackgroundPresenceAutomationState::load_cached(&dir.join("missing.json"));
    assert!(missing.scope_key.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

fn all_day_busy_rule() -> Vec<Value> {
    vec![json!({
        "id": "sleep",
        "domain": "time",
        "enabled": true,
        "conditions": [{"type": "timeWindow", "start": "00:00", "end": "00:00"}],
        "actions": {"status": "busy"},
    })]
}

fn facts_with_status(status: &str) -> BackgroundPresenceFacts {
    BackgroundPresenceFacts {
        current_user: json!({ "status": status }).into(),
        ..Default::default()
    }
}

fn time_tick(
    status: &str,
    rules: &[Value],
    state: &mut BackgroundPresenceAutomationState,
    now_ms: i64,
    write_succeeds: bool,
) -> Map<String, Value> {
    let facts = facts_with_status(status);
    let evaluation = evaluate_presence_rules(&facts, rules);
    let effective = build_patch_with_time_restore(&facts, &evaluation, state, now_ms);
    let changed = changed_patch(facts.current_user.as_value(), &effective.patch);
    if write_succeeds {
        state.time_holds.extend(effective.time_holds);
    }
    changed
}

fn outside_its_window(mut rule: Value) -> Value {
    rule["conditions"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type": "isGameRunning"}));
    rule
}

#[test]
fn turning_off_the_active_time_rule_keeps_the_status_while_another_rule_is_on() {
    let active = all_day_busy_rule().remove(0);
    let mut later = outside_its_window(active.clone());
    later["id"] = json!("later");
    let mut state = BackgroundPresenceAutomationState::default();
    time_tick(
        "active",
        &[active.clone(), later.clone()],
        &mut state,
        1_000,
        true,
    );

    let mut turned_off = active;
    turned_off["enabled"] = json!(false);
    let changed = time_tick("busy", &[turned_off, later], &mut state, 4_000, true);

    assert!(changed.is_empty());
    assert!(state.time_restore_snapshots.is_empty());
}

#[test]
fn time_rule_no_longer_set_to_restore_keeps_the_status_when_its_window_ends() {
    let active = all_day_busy_rule().remove(0);
    let mut state = BackgroundPresenceAutomationState::default();
    time_tick(
        "active",
        std::slice::from_ref(&active),
        &mut state,
        1_000,
        true,
    );

    let mut ended = outside_its_window(active);
    ended["restorePreviousState"] = json!(false);

    assert!(time_tick("busy", &[ended], &mut state, 4_000, true).is_empty());
}

#[test]
fn time_rule_restores_the_previous_status_when_its_window_ends() {
    let active = all_day_busy_rule().remove(0);
    let mut state = BackgroundPresenceAutomationState::default();
    time_tick(
        "active",
        std::slice::from_ref(&active),
        &mut state,
        1_000,
        true,
    );

    let ended = time_tick(
        "busy",
        &[outside_its_window(active)],
        &mut state,
        4_000,
        true,
    );

    assert_eq!(ended.get("status"), Some(&Value::String("active".into())));
}

#[test]
fn time_rule_writes_once_and_leaves_a_manual_change_in_the_window_alone() {
    let rules = all_day_busy_rule();
    let mut state = BackgroundPresenceAutomationState::default();

    let first = time_tick("active", &rules, &mut state, 1_000, true);
    assert_eq!(first.get("status"), Some(&Value::String("busy".into())));

    let after_manual_change = time_tick("join me", &rules, &mut state, 4_000, true);
    assert!(after_manual_change.is_empty());

    let ended_rules = [outside_its_window(rules[0].clone())];
    let window_ended = time_tick("join me", &ended_rules, &mut state, 7_000, true);
    assert!(window_ended.is_empty());
}

#[test]
fn failed_time_rule_write_is_retried_instead_of_read_as_a_manual_change() {
    let rules = all_day_busy_rule();
    let mut state = BackgroundPresenceAutomationState::default();

    time_tick("active", &rules, &mut state, 1_000, false);
    let retried = time_tick("active", &rules, &mut state, 4_000, true);

    assert_eq!(retried.get("status"), Some(&Value::String("busy".into())));
}

#[test]
fn time_rule_already_matching_the_current_status_still_yields_to_a_later_manual_change() {
    let rules = all_day_busy_rule();
    let mut state = BackgroundPresenceAutomationState::default();

    assert!(time_tick("busy", &rules, &mut state, 1_000, false).is_empty());

    assert!(time_tick("join me", &rules, &mut state, 4_000, false).is_empty());
}

#[test]
fn time_rule_rewrites_when_its_value_changes_or_another_rule_releases_the_field() {
    let mut state = BackgroundPresenceAutomationState::default();
    time_tick("active", &all_day_busy_rule(), &mut state, 1_000, true);

    let mut edited = all_day_busy_rule();
    edited[0]["actions"]["status"] = json!("ask me");
    let after_edit = time_tick("join me", &edited, &mut state, 4_000, true);
    assert_eq!(
        after_edit.get("status"),
        Some(&Value::String("ask me".into()))
    );

    time_tick("join me", &[], &mut state, 7_000, true);
    let regained = time_tick("join me", &edited, &mut state, 10_000, true);
    assert_eq!(
        regained.get("status"),
        Some(&Value::String("ask me".into()))
    );
}

#[test]
fn time_hold_survives_a_restart_in_the_same_window_but_not_into_the_next_one() {
    let rules = all_day_busy_rule();
    let mut state = BackgroundPresenceAutomationState::default();
    time_tick("active", &rules, &mut state, 1_000, true);
    let saved = serde_json::to_string(&state).unwrap();

    let mut same_window: BackgroundPresenceAutomationState = serde_json::from_str(&saved).unwrap();
    assert!(time_tick("join me", &rules, &mut same_window, 600_000, true).is_empty());

    let mut next_window: BackgroundPresenceAutomationState = serde_json::from_str(&saved).unwrap();
    next_window.time_holds.get_mut("status").unwrap().occurrence = "earlier-window".into();
    let reapplied = time_tick("join me", &rules, &mut next_window, 600_000, true);
    assert_eq!(reapplied.get("status"), Some(&Value::String("busy".into())));
}

#[test]
fn back_to_back_time_windows_with_the_same_value_do_not_rewrite() {
    let rules = all_day_busy_rule();
    let mut state = BackgroundPresenceAutomationState::default();
    time_tick("active", &rules, &mut state, 1_000, true);
    state.time_holds.get_mut("status").unwrap().occurrence = "previous-window".into();

    assert!(time_tick("join me", &rules, &mut state, 4_000, true).is_empty());
}

#[test]
fn time_window_occurrence_is_keyed_by_the_day_the_window_started() {
    use chrono::TimeZone;
    let overnight = json!({"type": "timeWindow", "start": "23:00", "end": "07:00"});
    let at = |hour| {
        chrono::Local
            .with_ymd_and_hms(2026, 12, 13, hour, 0, 0)
            .unwrap()
    };

    assert_eq!(
        time_window_occurrence(&overnight, at(1)).as_deref(),
        Some("2026-12-12 1380")
    );
    assert_eq!(
        time_window_occurrence(&overnight, at(23)).as_deref(),
        Some("2026-12-13 1380")
    );
    assert_eq!(time_window_occurrence(&overnight, at(12)), None);

    let saturday_only = json!({
        "type": "timeWindow", "start": "23:00", "end": "07:00", "days": [6]
    });
    assert!(time_window_occurrence(&saturday_only, at(1)).is_some());
    assert!(time_window_occurrence(&saturday_only, at(23)).is_none());
}

#[test]
fn world_in_favorite_groups_matches_selected_or_any_group() {
    let facts = BackgroundPresenceFacts {
        current_world_favorite_group_keys: vec!["world:worlds1".into()],
        ..Default::default()
    };

    let any_group = json!({ "type": "worldInFavoriteGroups", "values": [] });
    let selected = json!({ "type": "worldInFavoriteGroups", "values": ["world:worlds1"] });
    let other = json!({ "type": "worldInFavoriteGroups", "values": ["local:Favorites"] });

    let now = chrono::Local::now();
    assert!(condition_matches(&any_group, &facts, now));
    assert!(condition_matches(&selected, &facts, now));
    assert!(!condition_matches(&other, &facts, now));
    assert!(!condition_matches(
        &any_group,
        &BackgroundPresenceFacts::default(),
        now
    ));
}

#[test]
fn instance_group_in_matches_only_selected_group_instances() {
    let facts = BackgroundPresenceFacts {
        parsed_location: vrcx_0_core::location::parse_location(
            "wrld_1:12345~group(grp_selected)~groupAccessType(members)~region(jp)",
        ),
        ..Default::default()
    };

    let selected = json!({ "type": "instanceGroupIn", "values": ["grp_selected"] });
    let other = json!({ "type": "instanceGroupIn", "values": ["grp_other"] });
    let none = json!({ "type": "instanceGroupIn", "values": [] });

    let now = chrono::Local::now();
    assert!(condition_matches(&selected, &facts, now));
    assert!(!condition_matches(&other, &facts, now));
    assert!(!condition_matches(&none, &facts, now));
    assert!(!condition_matches(
        &selected,
        &BackgroundPresenceFacts {
            parsed_location: vrcx_0_core::location::parse_location("wrld_1:12345~region(jp)"),
            ..Default::default()
        },
        now
    ));
}

struct UnusedRemote;

#[async_trait::async_trait]
impl BackgroundRemoteApi for UnusedRemote {
    async fn get_world(
        &self,
        _endpoint: &str,
        _world_id: &str,
    ) -> Result<vrcx_0_contracts::VrchatResponse> {
        unreachable!("presence automation does not fetch worlds")
    }

    async fn world_image_url(&self, _endpoint: &str, _world_id: &str) -> Option<String> {
        unreachable!("presence automation does not fetch world images")
    }

    async fn get_group(
        &self,
        _endpoint: &str,
        _group_id: &str,
    ) -> Result<vrcx_0_contracts::VrchatResponse> {
        unreachable!("presence automation does not fetch groups")
    }

    fn prepare_current_user_update(
        &self,
        _endpoint: &str,
        _user_id: &str,
        _patch: Value,
    ) -> Result<vrcx_0_contracts::VrchatRequest> {
        unreachable!("no update is prepared without an enabled rule")
    }

    async fn send_current_user_update(
        &self,
        _request: vrcx_0_contracts::VrchatRequest,
    ) -> Result<vrcx_0_contracts::VrchatResponse> {
        unreachable!("no update is sent without an enabled rule")
    }
}

#[tokio::test]
async fn turning_off_the_last_rule_drops_the_saved_status_without_an_update() {
    let config = MemoryConfigStore::default();
    let mut rules = all_day_busy_rule();
    rules[0]["enabled"] = json!(false);
    config
        .set_json("presenceAutomationTimeRules", &Value::Array(rules))
        .unwrap();
    let auth_scope = RuntimeAuthScope::new();
    auth_scope.set("usr_1", "https://api.example.test/api/1");
    let facts = BackgroundPresenceFacts {
        current_user_id: "usr_1".into(),
        endpoint: "https://api.example.test/api/1".into(),
        ..facts_with_status("busy")
    };
    let mut state = BackgroundPresenceAutomationState {
        scope_key: "https://api.example.test/api/1:usr_1".into(),
        time_restore_snapshots: HashMap::from([(
            "status".into(),
            TimeRestoreSnapshot {
                rule_id: "sleep".into(),
                previous_value: "active".into(),
                automated_value: "busy".into(),
            },
        )]),
        ..Default::default()
    };

    let result = run_background_presence_automation(
        &config,
        &UnusedRemote,
        &auth_scope,
        &RemoteMutationGate::default(),
        &facts,
        &mut state,
    )
    .await
    .unwrap();

    assert_eq!(result.outcome, PresenceAutomationOutcome::Disabled);
    assert!(state.time_restore_snapshots.is_empty());
}
