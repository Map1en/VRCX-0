use serde_json::json;

use super::test_support::*;
use crate::game_log::{
    get_previous_instances_by_group_id, get_previous_instances_by_world_id,
    get_user_id_from_display_name, previous_instance_event_rows_query, write_batch,
    GameLogJoinLeaveEntry, GameLogLocationEntry, GameLogWriteBatch,
};
use crate::ownership::OwnerId;
use crate::player_list::{instance_activity_dates_get, instance_activity_rows_get};

#[test]
fn world_and_user_stat_queries_return_defaults_and_skip_current_matches() -> Result<(), crate::Error>
{
    let test_db = test_db("local-query-stats")?;
    seed_fixture(&test_db.db)?;

    assert_eq!(
        query(
            &test_db.db,
            "lastVisit",
            json!({
                "worldId": "wrld_alpha",
                "currentWorldMatch": true
            }),
        )?["created_at"],
        "2026-05-14T08:00:00Z"
    );
    assert_eq!(
        query(
            &test_db.db,
            "visitCount",
            json!({ "worldId": "wrld_alpha" })
        )?["visitCount"],
        2
    );
    assert_eq!(
        query(
            &test_db.db,
            "timeSpentInWorld",
            json!({ "worldId": "wrld_alpha" }),
        )?["timeSpent"],
        150_000
    );
    assert_eq!(
        query(
            &test_db.db,
            "lastGroupVisit",
            json!({ "groupId": "grp_alpha" })
        )?["created_at"],
        "2026-05-14T10:00:00Z"
    );
    assert_eq!(
        query(
            &test_db.db,
            "lastSeen",
            json!({
                "userId": "usr_vip",
                "displayName": "Vip Friend",
                "inCurrentWorld": true
            }),
        )?["created_at"],
        "2026-05-14T08:01:00Z"
    );
    assert_eq!(
        query(
            &test_db.db,
            "joinCount",
            json!({
                "userId": "usr_vip",
                "displayName": "Vip Friend"
            }),
        )?["joinCount"],
        1
    );
    assert_eq!(
        query(
            &test_db.db,
            "timeSpent",
            json!({
                "userId": "usr_vip",
                "displayName": "Vip Friend"
            }),
        )?["timeSpent"],
        1_800_000
    );

    let stats = query(
        &test_db.db,
        "userStats",
        json!({
            "userId": "usr_target",
            "displayName": "New Target"
        }),
    )?;
    assert_eq!(stats["joinCount"], 1);
    assert_eq!(stats["timeSpent"], 900_000);
    assert_eq!(
        stats["previousDisplayNames"][0]["displayName"],
        "Old Target"
    );

    assert_eq!(
        query(
            &test_db.db,
            "lastVisit",
            json!({ "worldId": "wrld_missing" })
        )?,
        json!({ "created_at": "", "worldId": "" })
    );
    Ok(())
}

#[test]
fn user_stats_match_names_only_on_rows_without_a_user_id() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-user-stats-name-fallback")?;
    let left = |created_at: &str, display_name: &str, user_id: &str, location: &str, time| {
        GameLogJoinLeaveEntry {
            created_at: created_at.into(),
            event_type: "OnPlayerLeft".into(),
            display_name: display_name.into(),
            location: location.into(),
            user_id: user_id.into(),
            world_name: String::new(),
            time,
        }
    };
    write_batch(
        &test_db.db,
        &OwnerId::new("usr_test"),
        &GameLogWriteBatch {
            join_leave: vec![
                left(
                    "2026-05-14T08:00:00Z",
                    "Shared Name",
                    "usr_friend",
                    "wrld_a:1",
                    60_000,
                ),
                left(
                    "2026-05-14T09:00:00Z",
                    "Shared Name",
                    "",
                    "wrld_b:1",
                    30_000,
                ),
                left(
                    "2026-05-14T10:00:00Z",
                    "Shared Name",
                    "usr_stranger",
                    "wrld_c:1",
                    600_000,
                ),
            ],
            ..Default::default()
        },
    )?;

    let stats = query(
        &test_db.db,
        "userStats",
        json!({
            "userId": "usr_friend",
            "displayName": "Shared Name"
        }),
    )?;
    assert_eq!(stats["timeSpent"], 90_000);
    assert_eq!(stats["joinCount"], 2);
    assert_eq!(stats["lastSeen"], "2026-05-14T09:00:00Z");

    let all_stats = rows(query(
        &test_db.db,
        "allUserStats",
        json!({
            "userIds": ["usr_friend"],
            "displayNames": ["Shared Name"]
        }),
    )?);
    let mut owners = row_texts(&all_stats, "userId");
    owners.sort();
    assert_eq!(owners, vec![String::new(), "usr_friend".to_string()]);
    Ok(())
}

#[test]
fn all_user_stats_keep_the_latest_last_seen_after_importing_an_older_log(
) -> Result<(), crate::Error> {
    let test_db = test_db("local-query-last-seen-import")?;
    for created_at in ["2026-05-14T08:00:00.000Z", "2025-05-14T08:00:00.000Z"] {
        write_batch(
            &test_db.db,
            &OwnerId::new("usr_test"),
            &GameLogWriteBatch {
                join_leave: vec![GameLogJoinLeaveEntry {
                    created_at: created_at.into(),
                    event_type: "OnPlayerLeft".into(),
                    display_name: "Friend".into(),
                    location: "wrld_alpha:1".into(),
                    user_id: "usr_friend".into(),
                    world_name: "Alpha World".into(),
                    time: 60_000,
                }],
                ..Default::default()
            },
        )?;
    }

    let stats = rows(query(
        &test_db.db,
        "allUserStats",
        json!({ "userIds": ["usr_friend"], "displayNames": [] }),
    )?);
    assert_eq!(row_texts(&stats, "lastSeen"), ["2026-05-14T08:00:00.000Z"]);
    Ok(())
}

#[test]
fn name_lookups_keep_the_latest_visit_after_importing_an_older_log() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-name-lookup-import")?;
    let owner = OwnerId::new("usr_test");
    for (created_at, world_name, user_id) in [
        ("2026-05-14T08:00:00.000Z", "New Name", "usr_current"),
        ("2026-05-15T08:00:00.000Z", "", "usr_current"),
        ("2025-05-14T08:00:00.000Z", "Old Name", "usr_former"),
    ] {
        write_batch(
            &test_db.db,
            &owner,
            &GameLogWriteBatch {
                locations: vec![GameLogLocationEntry {
                    created_at: created_at.into(),
                    location: "wrld_alpha:1".into(),
                    world_id: "wrld_alpha".into(),
                    world_name: world_name.into(),
                    time: 0,
                    group_name: String::new(),
                }],
                join_leave: vec![GameLogJoinLeaveEntry {
                    created_at: created_at.into(),
                    event_type: "OnPlayerJoined".into(),
                    display_name: "Maple".into(),
                    location: "wrld_alpha:1".into(),
                    user_id: user_id.into(),
                    world_name: world_name.into(),
                    time: 0,
                }],
                ..Default::default()
            },
        )?;
    }

    assert_eq!(
        query(
            &test_db.db,
            "worldNameByWorldId",
            json!({ "worldId": "wrld_alpha" }),
        )?,
        "New Name"
    );
    assert_eq!(
        crate::realtime::lookup_game_log_world_name(&test_db.db, "wrld_alpha")?,
        "New Name"
    );
    assert_eq!(
        query(
            &test_db.db,
            "userIdFromDisplayName",
            json!({ "displayName": "Maple" }),
        )?,
        "usr_current"
    );
    assert_eq!(
        get_user_id_from_display_name(&test_db.db, &owner, "Maple")?,
        "usr_current"
    );
    Ok(())
}

#[test]
fn aggregate_and_lookup_queries_cover_group_world_player_and_dates() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-aggregates")?;
    seed_fixture(&test_db.db)?;

    let group_rows =
        get_previous_instances_by_group_id(&test_db.db, &OwnerId::new("usr_test"), "grp_alpha")?;
    assert_eq!(group_rows.len(), 2);
    assert_eq!(group_rows[0].location, "wrld_alpha:inst-c~group(grp_alpha)");
    assert_eq!(group_rows[0].created_at, "2026-05-14T10:00:00Z");
    assert_eq!(group_rows[0].time, 90_000);
    assert_eq!(
        serde_json::to_value(&group_rows)?,
        query(
            &test_db.db,
            "previousInstancesByGroupId",
            json!({ "groupId": "grp_alpha" }),
        )?
    );

    let all_stats = rows(query(
        &test_db.db,
        "allUserStats",
        json!({
            "userIds": ["usr_vip"],
            "displayNames": ["New Target"]
        }),
    )?);
    assert_eq!(row_texts(&all_stats, "userId"), vec!["usr_vip".to_string()]);

    assert_eq!(
        query(&test_db.db, "lastDate", json!({}))?,
        json!("2026-05-14T10:05:00Z")
    );

    let previous_by_user = previous_instance_event_rows_query(
        &test_db.db,
        &OwnerId::new("usr_test"),
        "usr_vip",
        "2026-05-14T08:00:00Z",
        "2026-05-14T08:10:00Z",
        0,
    )?;
    assert_eq!(previous_by_user.len(), 1);
    assert_eq!(previous_by_user[0].world_name, "Alpha World");

    let world_rows =
        get_previous_instances_by_world_id(&test_db.db, &OwnerId::new("usr_test"), "wrld_alpha")?;
    assert_eq!(world_rows.len(), 2);
    assert_eq!(world_rows[0].created_at, "2026-05-14T10:00:00Z");
    assert_eq!(world_rows[0].time, 90_000);
    assert_eq!(
        serde_json::to_value(&world_rows)?,
        query(
            &test_db.db,
            "previousInstancesByWorldId",
            json!({ "worldId": "wrld_alpha" }),
        )?
    );

    let players = rows(query(
        &test_db.db,
        "playersFromInstanceRows",
        json!({ "location": "wrld_alpha:inst-a~group(grp_alpha)" }),
    )?);
    assert_eq!(players.len(), 4);

    assert_eq!(
        query(
            &test_db.db,
            "locationBeforeOrAt",
            json!({ "createdAt": "2026-05-14T09:30:00Z" }),
        )?["worldId"],
        "wrld_beta"
    );

    let range = rows(query(
        &test_db.db,
        "joinLeaveRange",
        json!({
            "location": "wrld_alpha:inst-a~group(grp_alpha)",
            "afterDate": "2026-05-14T08:00:00Z",
            "beforeDate": "2026-05-14T08:02:00Z"
        }),
    )?);
    assert_eq!(range.len(), 2);

    let detail = rows(query(
        &test_db.db,
        "playerDetailFromInstance",
        json!({ "location": "wrld_alpha:inst-a~group(grp_alpha)" }),
    )?);
    assert_eq!(detail[0]["display_name"], "Vip Friend");

    let names = rows(query(
        &test_db.db,
        "previousDisplayNamesByUserId",
        json!({ "userId": "usr_target" }),
    )?);
    assert_eq!(
        row_texts(&names, "displayName"),
        vec!["New Target".to_string(), "Old Target".to_string(),]
    );

    let instance_times = rows(query(&test_db.db, "instanceTimes", json!({}))?);
    assert_eq!(instance_times.len(), 3);

    let online = rows(query(
        &test_db.db,
        "onlineSessions",
        json!({
            "fromDate": "2026-05-14T09:30:00Z",
            "toDate": "2026-05-14T10:30:00Z"
        }),
    )?);
    assert_eq!(
        row_texts(&online, "created_at"),
        vec![
            "2026-05-14T09:00:00Z".to_string(),
            "2026-05-14T10:00:00Z".to_string(),
        ]
    );

    let after = rows(query(
        &test_db.db,
        "onlineSessionsAfter",
        json!({
            "afterCreatedAt": "2026-05-14T09:00:00Z",
            "inclusive": false
        }),
    )?);
    assert_eq!(
        row_texts(&after, "created_at"),
        vec!["2026-05-14T10:00:00Z".to_string(),]
    );

    Ok(())
}

#[test]
fn typed_group_previous_instances_preserve_legacy_location_aggregation() -> Result<(), crate::Error>
{
    let test_db = test_db("typed-group-previous-instances")?;
    let location = "wrld_alpha:inst-a~group(grp_alpha)";
    write_batch(
        &test_db.db,
        &OwnerId::new("usr_test"),
        &GameLogWriteBatch {
            locations: vec![
                GameLogLocationEntry {
                    created_at: "2026-05-14T08:00:00Z".into(),
                    location: location.into(),
                    world_id: "wrld_alpha".into(),
                    world_name: "Alpha World".into(),
                    time: 60_000,
                    group_name: "Group Alpha".into(),
                },
                GameLogLocationEntry {
                    created_at: "2026-05-14T09:00:00Z".into(),
                    location: location.into(),
                    world_id: "wrld_alpha".into(),
                    world_name: "Alpha World Updated".into(),
                    time: 30_000,
                    group_name: "Group Alpha Updated".into(),
                },
            ],
            ..Default::default()
        },
    )?;

    let rows =
        get_previous_instances_by_group_id(&test_db.db, &OwnerId::new("usr_test"), "grp_alpha")?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].created_at, "2026-05-14T08:00:00Z");
    assert_eq!(rows[0].world_name, "Alpha World");
    assert_eq!(rows[0].group_name, "Group Alpha");
    assert_eq!(rows[0].time, 90_000);
    assert_eq!(
        serde_json::to_value(&rows)?,
        query(
            &test_db.db,
            "previousInstancesByGroupId",
            json!({ "groupId": "grp_alpha" }),
        )?
    );

    Ok(())
}

#[test]
fn activity_and_session_queries_cover_empty_and_cursor_edges() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-sessions")?;
    seed_fixture(&test_db.db)?;

    let activity = instance_activity_rows_get(
        &test_db.db,
        &OwnerId::new("usr_test"),
        "2026-05-14T08:00:00Z".into(),
        "2026-05-14T08:10:00Z".into(),
    )?;
    assert_eq!(activity[0].display_name, "Vip Friend");

    assert_eq!(
        instance_activity_dates_get(&test_db.db, &OwnerId::new("usr_test"), "usr_vip".into(),)?,
        vec![
            "2026-05-14T08:30:00Z".to_string(),
            "2026-05-14T08:01:00Z".to_string()
        ]
    );

    let join_history = rows(query(
        &test_db.db,
        "instanceJoinHistory",
        json!({
            "userId": "usr_vip",
            "createdAt": "2026-05-14T08:00:00Z"
        }),
    )?);
    assert_eq!(
        join_history[0]["location"],
        "wrld_alpha:inst-a~group(grp_alpha)"
    );

    assert_eq!(
        query(
            &test_db.db,
            "worldNameByWorldId",
            json!({ "worldId": "wrld_alpha" }),
        )?,
        json!("Alpha World")
    );
    assert_eq!(
        query(
            &test_db.db,
            "userIdFromDisplayName",
            json!({ "displayName": "Vip Friend" }),
        )?,
        json!("usr_vip")
    );

    Ok(())
}

#[test]
fn previous_instances_stay_newest_first_after_importing_an_older_log() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-previous-instances-import")?;
    let owner = OwnerId::new("usr_test");
    for created_at in ["2026-05-14T08:00:00.000Z", "2025-05-14T08:00:00.000Z"] {
        write_batch(
            &test_db.db,
            &owner,
            &GameLogWriteBatch {
                locations: vec![GameLogLocationEntry {
                    created_at: created_at.into(),
                    location: format!("wrld_alpha:{}~group(grp_alpha)", &created_at[..4]),
                    world_id: "wrld_alpha".into(),
                    world_name: "Alpha World".into(),
                    time: 60_000,
                    group_name: "Group Alpha".into(),
                }],
                ..Default::default()
            },
        )?;
    }
    let newest_first = ["2026-05-14T08:00:00.000Z", "2025-05-14T08:00:00.000Z"];

    let world_rows = get_previous_instances_by_world_id(&test_db.db, &owner, "wrld_alpha")?;
    assert_eq!(
        world_rows
            .iter()
            .map(|row| row.created_at.as_str())
            .collect::<Vec<_>>(),
        newest_first
    );
    let group_rows = get_previous_instances_by_group_id(&test_db.db, &owner, "grp_alpha")?;
    assert_eq!(
        group_rows
            .iter()
            .map(|row| row.created_at.as_str())
            .collect::<Vec<_>>(),
        newest_first
    );
    Ok(())
}
