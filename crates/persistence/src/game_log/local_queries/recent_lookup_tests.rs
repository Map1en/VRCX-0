use serde_json::json;

use super::test_support::*;
use super::*;
use crate::ownership::OwnerId;

#[test]
fn rejects_unknown_game_log_entry_kind() {
    let parsed = serde_json::from_value::<GameLogWriteKind>(json!("UnknownKind"));

    assert!(parsed.is_err());
}

#[test]
fn lookup_rows_respects_filters_vip_and_limit() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-lookup")?;
    seed_fixture(&test_db.db)?;

    let result = rows(query(
        &test_db.db,
        "lookupRows",
        json!({
            "filters": ["OnPlayerJoined", "PortalSpawn", "External", "VideoPlay"],
            "vipList": ["usr_vip"],
            "maxEntries": 10
        }),
    )?);
    let types = row_texts(&result, "type");
    let user_ids = row_texts(&result, "userId");

    assert_eq!(
        types,
        vec![
            "External".to_string(),
            "VideoPlay".to_string(),
            "PortalSpawn".to_string(),
            "OnPlayerJoined".to_string(),
        ]
    );
    assert!(user_ids.iter().all(|user_id| user_id == "usr_vip"));

    let limited = rows(query(
        &test_db.db,
        "lookupRows",
        json!({
            "filters": ["OnPlayerJoined", "OnPlayerLeft"],
            "maxEntries": 1
        }),
    )?);
    assert_eq!(limited.len(), 1);
    assert_eq!(limited[0]["created_at"], "2026-05-14T10:05:00Z");

    let negative_limit = rows(query(
        &test_db.db,
        "lookupRows",
        json!({ "filters": ["OnPlayerJoined"], "maxEntries": -1 }),
    )?);
    assert!(negative_limit.is_empty());
    Ok(())
}

#[test]
fn lookup_rows_limits_results_after_preserving_per_table_candidates() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-result-limit")?;
    write_game_log_batch(
        &test_db.db,
        &OwnerId::new("usr_test"),
        &GameLogWriteBatch {
            events: vec![
                GameLogEventEntry {
                    created_at: "2030-01-01T00:00:00Z".into(),
                    data: "newest-created-at".into(),
                },
                GameLogEventEntry {
                    created_at: "2020-01-01T00:00:00Z".into(),
                    data: "older-created-at".into(),
                },
                GameLogEventEntry {
                    created_at: "2021-01-01T00:00:00Z".into(),
                    data: "latest-id".into(),
                },
            ],
            ..Default::default()
        },
    )?;

    let result = rows(query(
        &test_db.db,
        "lookupRows",
        json!({
            "filters": ["Event"],
            "maxEntries": 3,
            "maxRows": 1
        }),
    )?);

    assert_eq!(result.len(), 1);
    assert_eq!(result[0]["data"], "newest-created-at");

    let limited = rows(query(
        &test_db.db,
        "lookupRows",
        json!({ "filters": ["Event"], "maxEntries": 1 }),
    )?);
    assert_eq!(row_texts(&limited, "data"), ["newest-created-at"]);
    Ok(())
}

#[test]
fn rows_by_location_filters_current_user_resource_kind_and_empty_filters(
) -> Result<(), crate::Error> {
    let test_db = test_db("local-query-location")?;
    seed_fixture(&test_db.db)?;

    let result = rows(query(
        &test_db.db,
        "rowsByLocation",
        json!({
            "instanceId": "inst-a",
            "currentUserId": "usr_self",
            "filters": ["OnPlayerJoined", "ImageLoad"],
            "maxEntries": 20
        }),
    )?);
    let types = row_texts(&result, "type");
    let user_ids = row_texts(&result, "userId");

    assert_eq!(
        types,
        vec![
            "ImageLoad".to_string(),
            "OnPlayerJoined".to_string(),
            "OnPlayerJoined".to_string(),
        ]
    );
    assert!(!user_ids.contains(&"usr_self".to_string()));
    assert!(!types.contains(&"StringLoad".to_string()));

    let empty = rows(query(
        &test_db.db,
        "rowsByLocation",
        json!({
            "instanceId": "inst-a",
            "filters": ["Event"]
        }),
    )?);
    assert!(empty.is_empty());
    Ok(())
}

#[test]
fn rows_by_location_scopes_world_ids_by_prefix_and_group_ids_by_substring(
) -> Result<(), crate::Error> {
    let test_db = test_db("local-query-location-scope")?;
    seed_fixture(&test_db.db)?;

    let locations_for = |instance_id: &str| -> Result<Vec<String>, crate::Error> {
        let result = query(
            &test_db.db,
            "rowsByLocation",
            json!({
                "instanceId": instance_id,
                "filters": ["Location"],
                "maxEntries": 20
            }),
        )?;
        Ok(row_texts(&rows(result), "location"))
    };

    let alpha_locations = vec![
        "wrld_alpha:inst-c~group(grp_alpha)".to_string(),
        "wrld_alpha:inst-a~group(grp_alpha)".to_string(),
    ];
    assert_eq!(locations_for("wrld_alpha")?, alpha_locations);
    assert_eq!(locations_for("wrld_alph")?, alpha_locations);
    assert_eq!(locations_for("grp_alpha")?, alpha_locations);
    assert_eq!(locations_for("WRLD_alpha")?, alpha_locations);
    assert_eq!(locations_for("wrld_ALPHA")?, alpha_locations);
    assert_eq!(
        locations_for("wrld_alpha:inst-a~group(grp_alpha)")?,
        vec!["wrld_alpha:inst-a~group(grp_alpha)"]
    );
    assert!(locations_for("wrld_gamma")?.is_empty());
    Ok(())
}

#[test]
fn rows_by_location_matches_every_event_family_through_both_filter_forms(
) -> Result<(), crate::Error> {
    let test_db = test_db("local-query-location-families")?;
    seed_fixture(&test_db.db)?;

    let types_for = |instance_id: &str| -> Result<Vec<String>, crate::Error> {
        let result = query(
            &test_db.db,
            "rowsByLocation",
            json!({
                "instanceId": instance_id,
                "currentUserId": "usr_self",
                "filters": [
                    "Location",
                    "OnPlayerJoined",
                    "OnPlayerLeft",
                    "PortalSpawn",
                    "VideoPlay",
                    "StringLoad",
                    "ImageLoad"
                ],
                "maxEntries": 50
            }),
        )?;
        Ok(row_texts(&rows(result), "type"))
    };

    let by_prefix = types_for("wrld_alpha")?;
    for family in ["Location", "OnPlayerJoined", "PortalSpawn"] {
        assert!(
            by_prefix.iter().any(|kind| kind == family),
            "{family} missing from {by_prefix:?}"
        );
    }
    assert!(by_prefix
        .iter()
        .any(|kind| kind == "StringLoad" || kind == "ImageLoad"));
    assert_eq!(by_prefix, types_for("grp_alpha")?);
    Ok(())
}

#[test]
fn search_rows_matches_all_searchable_event_families() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-search")?;
    seed_fixture(&test_db.db)?;

    let result = rows(query(
        &test_db.db,
        "searchRows",
        json!({
            "search": "Needle",
            "currentUserId": "usr_self",
            "filters": ["Location", "Event", "External", "VideoPlay", "ImageLoad"],
            "maxEntries": 20
        }),
    )?);
    let types = row_texts(&result, "type");

    assert_eq!(
        types,
        vec![
            "External".to_string(),
            "Event".to_string(),
            "ImageLoad".to_string(),
            "VideoPlay".to_string(),
        ]
    );
    assert_eq!(result[0]["message"], "Needle External");
    assert_eq!(result[1]["data"], "Needle Event");
    assert_eq!(
        result[2]["resourceUrl"],
        "https://assets.example/needle.png"
    );
    assert_eq!(result[3]["videoName"], "Needle Video");
    Ok(())
}

#[test]
fn search_rows_ignores_case_and_matches_wildcards_literally() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-search-unicode")?;
    let join = |display_name: &str| GameLogJoinLeaveEntry {
        created_at: "2026-05-14T10:00:00Z".into(),
        event_type: "OnPlayerJoined".into(),
        display_name: display_name.into(),
        location: "wrld_alpha:1".into(),
        user_id: format!("usr_{display_name}"),
        world_name: String::new(),
        time: 0,
    };
    write_game_log_batch(
        &test_db.db,
        &OwnerId::new("usr_test"),
        &GameLogWriteBatch {
            join_leave: vec![join("Дмитрий"), join("neo_x"), join("neo2x")],
            ..Default::default()
        },
    )?;

    for (search, expected) in [("дмитрий", "Дмитрий"), ("neo_x", "neo_x")] {
        let found = rows(query(
            &test_db.db,
            "searchRows",
            json!({
                "search": search,
                "currentUserId": "usr_self",
                "filters": ["OnPlayerJoined"],
                "maxEntries": 20
            }),
        )?);
        assert_eq!(row_texts(&found, "displayName"), [expected]);
    }
    Ok(())
}

#[test]
fn search_page_walks_every_match_once_in_stream_order() -> Result<(), crate::Error> {
    let test_db = test_db("local-query-search-page")?;
    let location = |created_at: &str| GameLogLocationEntry {
        created_at: created_at.into(),
        location: "wrld_tie:1".into(),
        world_id: "wrld_tie".into(),
        world_name: "Tie World".into(),
        time: 0,
        group_name: String::new(),
    };
    let join = |created_at: &str, display_name: &str| GameLogJoinLeaveEntry {
        created_at: created_at.into(),
        event_type: "OnPlayerJoined".into(),
        display_name: display_name.into(),
        location: "wrld_tie:1".into(),
        user_id: format!("usr_{display_name}"),
        world_name: String::new(),
        time: 0,
    };
    write_game_log_batch(
        &test_db.db,
        &OwnerId::new("usr_test"),
        &GameLogWriteBatch {
            locations: vec![
                location("2026-05-14T10:00:00Z"),
                location("2026-05-14T10:05:00Z"),
            ],
            join_leave: vec![
                join("2026-05-14T10:05:00Z", "Tie A"),
                join("2026-05-14T10:05:00Z", "Tie B"),
                join("2026-05-14T10:01:00Z", "Tie C"),
                join("2026-05-14T10:06:00Z", "Other"),
            ],
            video_plays: vec![GameLogVideoPlayEntry {
                created_at: "2026-05-14T10:05:00Z".into(),
                video_url: "https://video.example/tie".into(),
                video_name: "Tie Clip".into(),
                video_id: String::new(),
                location: "wrld_tie:1".into(),
                display_name: String::new(),
                user_id: String::new(),
            }],
            ..Default::default()
        },
    )?;

    let mut walked = Vec::new();
    let mut cursor = Value::Null;
    loop {
        let page = query(
            &test_db.db,
            "searchPage",
            json!({
                "search": "Tie",
                "currentUserId": "usr_self",
                "filters": ["Location", "OnPlayerJoined", "VideoPlay"],
                "limit": 2,
                "cursor": cursor
            }),
        )?;
        let page_rows = rows(page["rows"].clone());
        assert!(page_rows.len() <= 2);
        walked.extend(
            page_rows
                .iter()
                .map(|row| format!("{} {}", row["type"].as_str().unwrap(), row["rowId"])),
        );
        cursor = page["nextCursor"].clone();
        if cursor.is_null() {
            break;
        }
    }

    assert_eq!(
        walked,
        vec![
            "VideoPlay 1",
            "OnPlayerJoined 2",
            "OnPlayerJoined 1",
            "Location 2",
            "OnPlayerJoined 3",
            "Location 1",
        ]
    );
    Ok(())
}
