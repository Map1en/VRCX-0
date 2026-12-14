use crate::common::ParamsBuilder;
use crate::game_log::ensure_game_log_tables;
use crate::realtime::ensure_realtime_tables;

use super::*;

struct TestDir {
    path: std::path::PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("vrcx-0-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn insert_current_friends(db: &DatabaseService, user_prefix: &str, count: usize) {
    for index in 0..count {
        db.execute_non_query(
            &format!(
                "INSERT INTO {user_prefix}_friend_log_current (user_id, display_name, trust_level, friend_number) \
                 VALUES (@user_id, @display_name, @trust_level, @friend_number)"
            ),
            &ParamsBuilder::new()
                .set("user_id", format!("usr_{index}"))
                .set("display_name", format!("friend {index}"))
                .set("trust_level", "known")
                .set("friend_number", index as i64)
                .build(),
        )
        .unwrap();
    }
}

#[test]
fn scale_estimate_reports_file_size_and_friend_count() -> Result<(), Error> {
    let dir = TestDir::new("scale-single-account");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;
    ensure_realtime_tables(&db, "usrtest")?;
    insert_current_friends(&db, "usrtest", 2);

    let estimate = database_scale_estimate(&db)?;

    assert!(estimate.db_bytes > 0);
    assert_eq!(estimate.friend_count, Some(2));
    Ok(())
}

#[test]
fn scale_estimate_reports_no_friend_count_without_account_tables() -> Result<(), Error> {
    let dir = TestDir::new("scale-no-account");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;

    let estimate = database_scale_estimate(&db)?;

    assert_eq!(estimate.friend_count, None);
    Ok(())
}

#[test]
fn scale_estimate_reports_the_largest_account_friend_count() -> Result<(), Error> {
    let dir = TestDir::new("scale-two-accounts");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;
    ensure_realtime_tables(&db, "usrsmall")?;
    ensure_realtime_tables(&db, "usrlarge")?;
    insert_current_friends(&db, "usrsmall", 5);
    insert_current_friends(&db, "usrlarge", 1);

    let estimate = database_scale_estimate(&db)?;

    assert_eq!(estimate.friend_count, Some(5));
    Ok(())
}
