use std::collections::HashSet;

use crate::activity::parse_activity_time_ms;
use crate::common::{row_i64, row_string, ParamsBuilder};
use crate::database::schema::ensure_user_store_tables;
use crate::database::DatabaseService;
use crate::game_log::ensure_game_log_tables;
use crate::ownership::{owner_id_for_filter, OwnerId};
use crate::realtime::normalize_user_table_prefix;
use crate::social_aggregates::is_first_leave_or_rejoined_sql;
use crate::Error;

use vrcx_0_contracts::annual_recap::{
    AnnualRecapFirstMet, AnnualRecapFriendAdd, AnnualRecapFriendLog, AnnualRecapGroupVisit,
    AnnualRecapPerson, AnnualRecapPlace, AnnualRecapPresence, AnnualRecapVideoPlay,
    AnnualRecapView, CachedAnnualRecap,
};

pub fn read_cached_recap(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    year: i32,
) -> Result<Option<CachedAnnualRecap>, Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let rows = db.execute(
        &format!(
            "SELECT payload_version, payload_json, notified
             FROM {user_prefix}_annual_recap
             WHERE user_id = @user_id AND year = @year
             LIMIT 1"
        ),
        &ParamsBuilder::new()
            .set("user_id", owner_user_id.as_str())
            .set("year", year)
            .build(),
    )?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let Ok(mut view) = serde_json::from_str::<AnnualRecapView>(&row_string(row, 1)) else {
        return Ok(None);
    };
    view.notified = row_i64(row, 2) != 0;
    Ok(Some(CachedAnnualRecap {
        view,
        payload_version: row_i64(row, 0),
    }))
}

pub fn write_cached_recap(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    recap: &CachedAnnualRecap,
) -> Result<(), Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let payload_json = serde_json::to_string(&recap.view)
        .map_err(|error| Error::Custom(format!("failed to encode annual recap: {error}")))?;
    db.execute_non_query(
        &format!(
            "INSERT INTO {user_prefix}_annual_recap
                (user_id, year, payload_version, payload_json, built_at)
             VALUES (@user_id, @year, @payload_version, @payload_json, @built_at)
             ON CONFLICT (user_id, year) DO UPDATE SET
                payload_version = excluded.payload_version,
                payload_json = excluded.payload_json,
                built_at = excluded.built_at"
        ),
        &ParamsBuilder::new()
            .set("user_id", owner_user_id.as_str())
            .set("year", recap.view.year)
            .set("payload_version", recap.payload_version)
            .set("payload_json", payload_json)
            .set("built_at", recap.view.built_at.as_str())
            .build(),
    )?;
    Ok(())
}

pub fn mark_recap_notified(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    year: i32,
) -> Result<(), Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    db.execute_non_query(
        &format!(
            "UPDATE {user_prefix}_annual_recap SET notified = 1
             WHERE user_id = @user_id AND year = @year"
        ),
        &ParamsBuilder::new()
            .set("user_id", owner_user_id.as_str())
            .set("year", year)
            .build(),
    )?;
    Ok(())
}

pub fn list_friend_adds(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_iso: &str,
    to_iso: &str,
) -> Result<Vec<AnnualRecapFriendAdd>, Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let rows = db.execute(
        &format!(
            "SELECT user_id, MAX(display_name), MIN(created_at) FROM {user_prefix}_friend_log_history h
             WHERE type = 'Friend'
               AND trim(COALESCE(user_id, '')) <> ''
               AND julianday(created_at) >= julianday(@from)
               AND julianday(created_at) < julianday(@to)
               AND EXISTS (SELECT 1 FROM {user_prefix}_friend_log_current current
                           WHERE current.user_id = h.user_id)
               AND NOT EXISTS (SELECT 1 FROM {user_prefix}_friend_log_history earlier
                               WHERE earlier.user_id = h.user_id
                                 AND earlier.type = 'Friend'
                                 AND julianday(earlier.created_at) < julianday(@from))
             GROUP BY user_id
             ORDER BY MIN(julianday(created_at)) ASC"
        ),
        &ParamsBuilder::new()
            .set("from", from_iso)
            .set("to", to_iso)
            .build(),
    )?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            Some(AnnualRecapFriendAdd {
                added_ms: parse_activity_time_ms(&row_string(row, 2))?,
                person: AnnualRecapPerson {
                    user_id: row_string(row, 0),
                    display_name: row_string(row, 1),
                },
            })
        })
        .collect())
}

pub fn list_presence(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_iso: &str,
    to_iso: &str,
) -> Result<Vec<AnnualRecapPresence>, Error> {
    let friends = list_ever_friend_ids(db, owner_user_id)?;
    ensure_game_log_tables(db)?;
    let rows = db.execute(
        &format!(
            "SELECT g.user_id, COALESCE(g.display_name, ''), g.created_at, g.time
         FROM gamelog_join_leave g
         WHERE g.owner_id IN (0, @owner_id)
           AND g.type = 'OnPlayerLeft'
           AND g.time > 0
           AND trim(COALESCE(g.user_id, '')) <> ''
           AND g.user_id <> @owner_user_id
           AND g.created_at >= @from
           AND g.created_at < @to
           AND {}",
            is_first_leave_or_rejoined_sql("g")
        ),
        &ParamsBuilder::new()
            .set("owner_id", owner_id_for_filter(db, owner_user_id)?)
            .set("owner_user_id", owner_user_id.as_str())
            .set("from", from_iso)
            .set("to", to_iso)
            .build(),
    )?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let end_ms = parse_activity_time_ms(&row_string(row, 2))?;
            let user_id = row_string(row, 0);
            Some(AnnualRecapPresence {
                is_friend: friends.contains(&user_id),
                user_id,
                display_name: row_string(row, 1),
                start_ms: end_ms - row_i64(row, 3),
                end_ms,
            })
        })
        .collect())
}

pub fn list_ever_friend_ids(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<HashSet<String>, Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let rows = db.execute(
        &format!(
            "SELECT user_id FROM {user_prefix}_friend_log_history
             WHERE type = 'Friend' AND trim(COALESCE(user_id, '')) <> ''
             UNION
             SELECT user_id FROM {user_prefix}_friend_log_current
             WHERE trim(COALESCE(user_id, '')) <> ''"
        ),
        &Default::default(),
    )?;
    Ok(rows.iter().map(|row| row_string(row, 0)).collect())
}

pub fn list_current_friend_ids(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<HashSet<String>, Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let rows = db.execute(
        &format!("SELECT user_id FROM {user_prefix}_friend_log_current"),
        &Default::default(),
    )?;
    Ok(rows.iter().map(|row| row_string(row, 0)).collect())
}

pub fn friend_log(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_iso: &str,
    to_iso: &str,
) -> Result<AnnualRecapFriendLog, Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let rows = db.execute(
        &format!(
            "SELECT (SELECT COUNT(*) FROM {user_prefix}_friend_log_current),
                    COALESCE(SUM(type = 'Friend' AND julianday(created_at) < julianday(@to)), 0),
                    COALESCE(SUM(type = 'Unfriend' AND julianday(created_at) < julianday(@to)), 0),
                    COALESCE(SUM(type = 'Friend' AND julianday(created_at) >= julianday(@to)), 0),
                    COALESCE(SUM(type = 'Unfriend' AND julianday(created_at) >= julianday(@to)), 0)
             FROM {user_prefix}_friend_log_history
             WHERE type IN ('Friend', 'Unfriend')
               AND julianday(created_at) >= julianday(@from)"
        ),
        &ParamsBuilder::new()
            .set("from", from_iso)
            .set("to", to_iso)
            .build(),
    )?;
    let Some(row) = rows.first() else {
        return Ok(AnnualRecapFriendLog::default());
    };
    Ok(AnnualRecapFriendLog {
        current: row_i64(row, 0) - row_i64(row, 3) + row_i64(row, 4),
        added: row_i64(row, 1),
        removed: row_i64(row, 2),
    })
}

pub fn first_meeting(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
) -> Result<Option<AnnualRecapFirstMet>, Error> {
    ensure_game_log_tables(db)?;
    let rows = db.execute(
        "SELECT first.created_at, COALESCE(l.world_id, ''), COALESCE(l.world_name, '')
         FROM (SELECT g.created_at, g.location FROM gamelog_join_leave g
               WHERE g.owner_id IN (0, @owner_id)
                 AND g.type = 'OnPlayerJoined'
                 AND g.user_id = @user_id
               ORDER BY g.created_at ASC
               LIMIT 1) first
         LEFT JOIN gamelog_location l ON l.id = (
             SELECT p.id FROM gamelog_location p
             WHERE p.owner_id IN (0, @owner_id) AND p.location = first.location
               AND p.created_at <= first.created_at
             ORDER BY p.created_at DESC LIMIT 1)",
        &ParamsBuilder::new()
            .set("owner_id", owner_id_for_filter(db, owner_user_id)?)
            .set("user_id", user_id)
            .build(),
    )?;
    Ok(rows.first().and_then(|row| {
        let world_id = row_string(row, 1);
        Some(AnnualRecapFirstMet {
            user_id: user_id.to_owned(),
            at_ms: parse_activity_time_ms(&row_string(row, 0))?,
            world: (!world_id.is_empty()).then(|| AnnualRecapPlace {
                world_id,
                world_name: row_string(row, 2),
            }),
        })
    }))
}

pub fn presence_log_start(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Option<i64>, Error> {
    ensure_game_log_tables(db)?;
    let rows = db.execute(
        "SELECT MIN(created_at) FROM gamelog_join_leave WHERE owner_id IN (0, @owner_id)",
        &ParamsBuilder::new()
            .set("owner_id", owner_id_for_filter(db, owner_user_id)?)
            .build(),
    )?;
    Ok(rows
        .first()
        .and_then(|row| parse_activity_time_ms(&row_string(row, 0))))
}

pub fn list_video_plays(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_iso: &str,
    to_iso: &str,
) -> Result<Vec<AnnualRecapVideoPlay>, Error> {
    ensure_game_log_tables(db)?;
    let rows = db.execute(
        "SELECT created_at, COALESCE(video_url, ''), COALESCE(video_name, '')
         FROM gamelog_video_play
         WHERE owner_id IN (0, @owner_id)
           AND trim(COALESCE(video_url, '')) <> ''
           AND created_at >= @from
           AND created_at < @to",
        &ParamsBuilder::new()
            .set("owner_id", owner_id_for_filter(db, owner_user_id)?)
            .set("from", from_iso)
            .set("to", to_iso)
            .build(),
    )?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            Some(AnnualRecapVideoPlay {
                at_ms: parse_activity_time_ms(&row_string(row, 0))?,
                url: row_string(row, 1),
                title: row_string(row, 2),
            })
        })
        .collect())
}

pub fn list_group_visits(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_iso: &str,
    to_iso: &str,
) -> Result<Vec<AnnualRecapGroupVisit>, Error> {
    ensure_game_log_tables(db)?;
    let rows = db.execute(
        "SELECT created_at, group_name, COALESCE(world_id, ''), COALESCE(world_name, ''), time
         FROM gamelog_location
         WHERE owner_id IN (0, @owner_id)
           AND trim(COALESCE(group_name, '')) <> ''
           AND time > 0
           AND created_at >= @from
           AND created_at < @to",
        &ParamsBuilder::new()
            .set("owner_id", owner_id_for_filter(db, owner_user_id)?)
            .set("from", from_iso)
            .set("to", to_iso)
            .build(),
    )?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            Some(AnnualRecapGroupVisit {
                at_ms: parse_activity_time_ms(&row_string(row, 0))?,
                group_name: row_string(row, 1),
                world: AnnualRecapPlace {
                    world_id: row_string(row, 2),
                    world_name: row_string(row, 3),
                },
                duration_ms: row_i64(row, 4),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db(name: &str) -> DatabaseService {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "vrcx-0-annual-recap-{name}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        DatabaseService::new(&dir.join("VRCX-0.sqlite3")).unwrap()
    }

    #[test]
    fn cached_recap_round_trips_per_year() {
        let db = test_db("round-trip");
        let owner = OwnerId::new("usr_me");
        let recap = CachedAnnualRecap {
            view: AnnualRecapView {
                year: 2026,
                total_minutes: 600,
                built_at: "2026-12-01T00:00:00.000Z".into(),
                ..Default::default()
            },
            payload_version: 3,
        };
        write_cached_recap(&db, &owner, &recap).unwrap();

        assert_eq!(read_cached_recap(&db, &owner, 2026).unwrap(), Some(recap));
        assert_eq!(read_cached_recap(&db, &owner, 2025).unwrap(), None);
    }

    #[test]
    fn the_ready_notice_stays_marked_per_year_across_rebuilds() {
        let db = test_db("notified");
        let owner = OwnerId::new("usr_me");
        let recap = |year: i32, payload_version: i64| CachedAnnualRecap {
            view: AnnualRecapView {
                year,
                ..Default::default()
            },
            payload_version,
        };
        write_cached_recap(&db, &owner, &recap(2026, 1)).unwrap();
        write_cached_recap(&db, &owner, &recap(2027, 1)).unwrap();
        mark_recap_notified(&db, &owner, 2026).unwrap();
        write_cached_recap(&db, &owner, &recap(2026, 2)).unwrap();

        let notified = |year: i32| {
            read_cached_recap(&db, &owner, year)
                .unwrap()
                .map(|cached| (cached.payload_version, cached.view.notified))
        };
        assert_eq!(notified(2026), Some((2, true)));
        assert_eq!(notified(2027), Some((1, false)));
    }

    #[test]
    fn lists_each_friend_added_inside_the_window_once() {
        let db = test_db("friends");
        let owner = OwnerId::new("usr_me");
        let user_prefix = normalize_user_table_prefix(owner.as_str()).unwrap();
        ensure_user_store_tables(&db, &user_prefix).unwrap();
        for user_id in ["usr_old", "usr_back", "usr_x", "usr_y"] {
            db.execute_non_query(
                &format!(
                    "INSERT INTO {user_prefix}_friend_log_current (user_id) VALUES (@user_id)"
                ),
                &ParamsBuilder::new().set("user_id", user_id).build(),
            )
            .unwrap();
        }
        for (created_at, kind, user_id) in [
            ("2025-12-31T23:00:00.000Z", "Friend", "usr_old"),
            ("2025-05-01T00:00:00.000Z", "Friend", "usr_back"),
            ("2025-06-01T00:00:00.000Z", "Unfriend", "usr_back"),
            ("2026-03-01T00:00:00.000Z", "Friend", "usr_back"),
            ("2026-01-02T00:00:00.000Z", "Friend", "usr_x"),
            ("2026-06-01T00:00:00.000Z", "Unfriend", "usr_x"),
            ("2026-07-01T00:00:00.000Z", "Friend", "usr_x"),
            ("2026-08-01T00:00:00.000Z", "Friend", "usr_y"),
            ("2026-09-01T00:00:00.000Z", "Friend", "usr_gone"),
            ("2026-10-01T00:00:00.000Z", "Unfriend", "usr_gone"),
        ] {
            db.execute_non_query(
                &format!(
                    "INSERT INTO {user_prefix}_friend_log_history (created_at, type, user_id, display_name)
                     VALUES (@created_at, @type, @user_id, @user_id)"
                ),
                &ParamsBuilder::new()
                    .set("created_at", created_at)
                    .set("type", kind)
                    .set("user_id", user_id)
                    .build(),
            )
            .unwrap();
        }

        let adds = list_friend_adds(
            &db,
            &owner,
            "2026-01-01T00:00:00.000Z",
            "2027-01-01T00:00:00.000Z",
        )
        .unwrap();
        let ids: Vec<&str> = adds.iter().map(|add| add.person.user_id.as_str()).collect();
        assert_eq!(ids, ["usr_x", "usr_y"]);
        assert_eq!(
            adds[0].added_ms,
            parse_activity_time_ms("2026-01-02T00:00:00.000Z").unwrap()
        );
    }

    #[test]
    fn friend_log_counts_the_window_and_rewinds_later_changes() {
        let db = test_db("friend-log");
        let owner = OwnerId::new("usr_me");
        let user_prefix = normalize_user_table_prefix(owner.as_str()).unwrap();
        ensure_user_store_tables(&db, &user_prefix).unwrap();
        for user_id in ["usr_a", "usr_b", "usr_c", "usr_late"] {
            db.execute_non_query(
                &format!(
                    "INSERT INTO {user_prefix}_friend_log_current (user_id) VALUES (@user_id)"
                ),
                &ParamsBuilder::new().set("user_id", user_id).build(),
            )
            .unwrap();
        }
        for (created_at, kind, user_id) in [
            ("2025-11-01T00:00:00.000Z", "Friend", "usr_a"),
            ("2026-02-01T00:00:00.000Z", "Friend", "usr_b"),
            ("2026-03-01T00:00:00.000Z", "Friend", "usr_c"),
            ("2026-04-01T00:00:00.000Z", "Unfriend", "usr_gone"),
            ("2026-05-01T00:00:00.000Z", "DisplayName", "usr_c"),
            ("2027-01-05T00:00:00.000Z", "Friend", "usr_late"),
            ("2027-01-06T00:00:00.000Z", "Unfriend", "usr_later_gone"),
        ] {
            db.execute_non_query(
                &format!(
                    "INSERT INTO {user_prefix}_friend_log_history (created_at, type, user_id, display_name)
                     VALUES (@created_at, @type, @user_id, @user_id)"
                ),
                &ParamsBuilder::new()
                    .set("created_at", created_at)
                    .set("type", kind)
                    .set("user_id", user_id)
                    .build(),
            )
            .unwrap();
        }

        let log = friend_log(
            &db,
            &owner,
            "2026-01-01T00:00:00.000Z",
            "2027-01-01T00:00:00.000Z",
        )
        .unwrap();

        assert_eq!(
            log,
            AnnualRecapFriendLog {
                current: 4,
                added: 2,
                removed: 1,
            }
        );
    }

    #[test]
    fn first_meeting_finds_the_earliest_join_and_its_world() {
        let db = test_db("first-meeting");
        let owner = OwnerId::new("usr_me");
        ensure_game_log_tables(&db).unwrap();
        db.execute_non_query(
            "INSERT INTO gamelog_location (created_at, location, world_id, world_name, time)
             VALUES ('2025-04-01T09:00:00.000Z', 'wrld_a:1', 'wrld_a', 'World A', 0)",
            &Default::default(),
        )
        .unwrap();
        for (created_at, kind, user_id) in [
            ("2025-03-01T10:00:00.000Z", "OnPlayerJoined", "usr_other"),
            ("2025-04-01T10:00:00.000Z", "OnPlayerJoined", "usr_friend"),
            ("2025-06-01T10:00:00.000Z", "OnPlayerJoined", "usr_friend"),
        ] {
            db.execute_non_query(
                "INSERT INTO gamelog_join_leave (created_at, type, display_name, location, user_id, time)
                 VALUES (@created_at, @type, @user_id, 'wrld_a:1', @user_id, 0)",
                &ParamsBuilder::new()
                    .set("created_at", created_at)
                    .set("type", kind)
                    .set("user_id", user_id)
                    .build(),
            )
            .unwrap();
        }

        assert_eq!(
            first_meeting(&db, &owner, "usr_friend").unwrap(),
            Some(AnnualRecapFirstMet {
                user_id: "usr_friend".into(),
                at_ms: parse_activity_time_ms("2025-04-01T10:00:00.000Z").unwrap(),
                world: Some(AnnualRecapPlace {
                    world_id: "wrld_a".into(),
                    world_name: "World A".into(),
                }),
            })
        );
        assert_eq!(first_meeting(&db, &owner, "usr_nobody").unwrap(), None);
        assert_eq!(
            presence_log_start(&db, &owner).unwrap(),
            parse_activity_time_ms("2025-03-01T10:00:00.000Z")
        );
    }

    #[test]
    fn presence_marks_friends_and_skips_the_owner() {
        let db = test_db("presence");
        let owner = OwnerId::new("usr_me");
        let user_prefix = normalize_user_table_prefix(owner.as_str()).unwrap();
        ensure_user_store_tables(&db, &user_prefix).unwrap();
        ensure_game_log_tables(&db).unwrap();
        db.execute_non_query(
            &format!(
                "INSERT INTO {user_prefix}_friend_log_current (user_id) VALUES ('usr_friend')"
            ),
            &Default::default(),
        )
        .unwrap();
        for (user_id, kind, time) in [
            ("usr_friend", "OnPlayerLeft", 600_000),
            ("usr_stranger", "OnPlayerLeft", 300_000),
            ("usr_me", "OnPlayerLeft", 900_000),
            ("usr_stranger", "OnPlayerJoined", 0),
        ] {
            db.execute_non_query(
                "INSERT INTO gamelog_join_leave (created_at, type, display_name, location, user_id, time)
                 VALUES ('2026-03-01T10:00:00.000Z', @type, @user_id, 'wrld_a:1', @user_id, @time)",
                &ParamsBuilder::new()
                    .set("type", kind)
                    .set("user_id", user_id)
                    .set("time", time)
                    .build(),
            )
            .unwrap();
        }

        let mut rows = list_presence(
            &db,
            &owner,
            "2026-01-01T00:00:00.000Z",
            "2027-01-01T00:00:00.000Z",
        )
        .unwrap();
        rows.sort_by(|a, b| a.user_id.cmp(&b.user_id));
        let end_ms = parse_activity_time_ms("2026-03-01T10:00:00.000Z").unwrap();
        assert_eq!(
            rows,
            [
                AnnualRecapPresence {
                    user_id: "usr_friend".into(),
                    display_name: "usr_friend".into(),
                    start_ms: end_ms - 600_000,
                    end_ms,
                    is_friend: true,
                },
                AnnualRecapPresence {
                    user_id: "usr_stranger".into(),
                    display_name: "usr_stranger".into(),
                    start_ms: end_ms - 300_000,
                    end_ms,
                    is_friend: false,
                },
            ]
        );
    }

    #[test]
    fn presence_lists_a_stay_with_repeated_leaves_once() {
        let db = test_db("presence-repeated");
        let owner = OwnerId::new("usr_me");
        ensure_game_log_tables(&db).unwrap();
        for (created_at, time) in [
            ("2026-03-01T10:00:00.000Z", 3_600_000),
            ("2026-03-01T21:00:00.000Z", 43_200_000),
        ] {
            db.execute_non_query(
                "INSERT INTO gamelog_join_leave (created_at, type, display_name, location, user_id, time)
                 VALUES (@created_at, 'OnPlayerLeft', 'Friend', 'wrld_a:1', 'usr_friend', @time)",
                &ParamsBuilder::new()
                    .set("created_at", created_at)
                    .set("time", time)
                    .build(),
            )
            .unwrap();
        }

        let rows = list_presence(
            &db,
            &owner,
            "2026-01-01T00:00:00.000Z",
            "2027-01-01T00:00:00.000Z",
        )
        .unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].end_ms - rows[0].start_ms, 3_600_000);
    }

    #[test]
    fn video_plays_and_group_visits_stay_inside_the_window() {
        let db = test_db("videos-groups");
        let owner = OwnerId::new("usr_me");
        ensure_game_log_tables(&db).unwrap();
        for (created_at, url, name) in [
            ("2025-12-31T23:00:00.000Z", "https://old", "Old"),
            ("2026-02-01T10:00:00.000Z", "https://a", "A"),
            ("2026-02-01T11:00:00.000Z", "", "No url"),
        ] {
            db.execute_non_query(
                "INSERT INTO gamelog_video_play (created_at, video_url, video_name, location)
                 VALUES (@created_at, @url, @name, 'wrld_a:1')",
                &ParamsBuilder::new()
                    .set("created_at", created_at)
                    .set("url", url)
                    .set("name", name)
                    .build(),
            )
            .unwrap();
        }
        for (created_at, group_name, time) in [
            ("2026-03-01T10:00:00.000Z", "Club", 3_600_000),
            ("2026-03-02T10:00:00.000Z", "", 3_600_000),
            ("2026-03-03T10:00:00.000Z", "Club", 0),
            ("2027-01-01T10:00:00.000Z", "Club", 3_600_000),
        ] {
            db.execute_non_query(
                "INSERT INTO gamelog_location (created_at, location, world_id, world_name, time, group_name)
                 VALUES (@created_at, 'wrld_a:1', 'wrld_a', 'World A', @time, @group_name)",
                &ParamsBuilder::new()
                    .set("created_at", created_at)
                    .set("group_name", group_name)
                    .set("time", time)
                    .build(),
            )
            .unwrap();
        }
        let (from, to) = ("2026-01-01T00:00:00.000Z", "2027-01-01T00:00:00.000Z");

        let plays = list_video_plays(&db, &owner, from, to).unwrap();
        let visits = list_group_visits(&db, &owner, from, to).unwrap();

        assert_eq!(
            plays,
            [AnnualRecapVideoPlay {
                at_ms: parse_activity_time_ms("2026-02-01T10:00:00.000Z").unwrap(),
                url: "https://a".into(),
                title: "A".into(),
            }]
        );
        assert_eq!(
            visits,
            [AnnualRecapGroupVisit {
                at_ms: parse_activity_time_ms("2026-03-01T10:00:00.000Z").unwrap(),
                group_name: "Club".into(),
                world: AnnualRecapPlace {
                    world_id: "wrld_a".into(),
                    world_name: "World A".into(),
                },
                duration_ms: 3_600_000,
            }]
        );
    }
}
