use serde_json::Value;

use crate::common::{row_i64, row_string, ParamsBuilder};
use crate::database::schema::ensure_user_store_tables;
use crate::database::DatabaseService;
use crate::game_log::{ensure_game_log_tables, REVISED_TABLES, TABLE_REVISION};
use crate::ownership::OwnerId;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

use vrcx_0_contracts::activity_page::{ActivityPageView, CachedActivityPage as CachedPage};

pub fn read_cached_page(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    range_days: i64,
) -> Result<Option<CachedPage>, Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let rows = db.execute(
        &format!(
            "SELECT payload_version, built_from_cursor, payload_json
             FROM {user_prefix}_activity_page_cache
             WHERE user_id = @user_id AND range_days = @range_days
             LIMIT 1"
        ),
        &ParamsBuilder::new()
            .set("user_id", owner_user_id.as_str())
            .set("range_days", range_days)
            .build(),
    )?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let payload_version = row_i64(row, 0);
    let built_from_cursor = row_string(row, 1);
    let Ok(view) = serde_json::from_str::<ActivityPageView>(&row_string(row, 2)) else {
        return Ok(None);
    };
    Ok(Some(CachedPage {
        view,
        built_from_cursor,
        payload_version,
    }))
}

pub fn write_cached_page(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    range_days: i64,
    payload_version: i64,
    view: &ActivityPageView,
) -> Result<(), Error> {
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let payload_json = serde_json::to_string(view)
        .map_err(|error| Error::Custom(format!("failed to encode activity page cache: {error}")))?;
    db.execute_non_query(
        &format!(
            "INSERT OR REPLACE INTO {user_prefix}_activity_page_cache
                (user_id, range_days, payload_version, built_from_cursor, payload_json, built_at)
             VALUES (@user_id, @range_days, @payload_version, @built_from_cursor, @payload_json, @built_at)"
        ),
        &ParamsBuilder::new()
            .set("user_id", owner_user_id.as_str())
            .set("range_days", range_days)
            .set("payload_version", payload_version)
            .set("built_from_cursor", view.built_from_cursor.as_str())
            .set("payload_json", payload_json)
            .set("built_at", view.built_at.as_str())
            .build(),
    )?;
    Ok(())
}

pub fn source_cursor(db: &DatabaseService, owner_user_id: &OwnerId) -> Result<String, Error> {
    ensure_game_log_tables(db)?;
    let user_prefix = normalize_user_table_prefix(owner_user_id.as_str())?;
    ensure_user_store_tables(db, &user_prefix)?;
    let max_ids = REVISED_TABLES
        .iter()
        .map(|table| format!("(SELECT MAX(id) FROM {table})"))
        .collect::<Vec<_>>()
        .join(", ");
    let friend_log = format!("{user_prefix}_friend_log_history");
    Ok(db
        .execute(
            &format!(
                "SELECT {max_ids},
                        (SELECT value FROM {TABLE_REVISION} WHERE id = 1),
                        (SELECT MAX(created_at) FROM {friend_log}),
                        (SELECT COUNT(*) FROM {friend_log})"
            ),
            &Default::default(),
        )?
        .first()
        .map(|row| {
            row.iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("|")
        })
        .unwrap_or_default())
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
            "vrcx-0-activity-cache-{name}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        DatabaseService::new(&dir.join("VRCX-0.sqlite3")).unwrap()
    }

    #[test]
    fn cursor_moves_when_only_an_unclosed_stay_end_event_arrives() {
        let db = test_db("unclosed-ends");
        let owner = OwnerId::new("usr_me");
        let mut cursor = source_cursor(&db, &owner).unwrap();
        for table in [
            "gamelog_video_play",
            "gamelog_portal_spawn",
            "gamelog_resource_load",
        ] {
            db.execute_non_query(
                &format!(
                    "INSERT INTO {table} (created_at, location)
                     VALUES ('2026-10-28T00:00:00.000Z', 'wrld_a:1')"
                ),
                &Default::default(),
            )
            .unwrap();
            let next = source_cursor(&db, &owner).unwrap();
            assert_ne!(next, cursor, "{table}");
            cursor = next;
        }
    }

    #[test]
    fn cursor_moves_on_updates_and_deletes_of_older_rows_only() {
        let db = test_db("updates-deletes");
        let owner = OwnerId::new("usr_me");
        source_cursor(&db, &owner).unwrap();
        for created_at in ["2026-10-28T00:00:00.000Z", "2026-10-28T01:00:00.000Z"] {
            db.execute_non_query(
                &format!(
                    "INSERT INTO gamelog_location (created_at, location, time)
                     VALUES ('{created_at}', 'wrld_a:1', 0)"
                ),
                &Default::default(),
            )
            .unwrap();
        }
        let initial = source_cursor(&db, &owner).unwrap();
        assert_eq!(source_cursor(&db, &owner).unwrap(), initial);

        db.execute_non_query(
            "UPDATE gamelog_location SET time = 60000 WHERE created_at = '2026-10-28T00:00:00.000Z'",
            &Default::default(),
        )
        .unwrap();
        let updated = source_cursor(&db, &owner).unwrap();
        assert_ne!(updated, initial);

        db.execute_non_query(
            "DELETE FROM gamelog_location WHERE created_at = '2026-10-28T00:00:00.000Z'",
            &Default::default(),
        )
        .unwrap();
        assert_ne!(source_cursor(&db, &owner).unwrap(), updated);
    }
}
