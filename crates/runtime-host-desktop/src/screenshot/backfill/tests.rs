use super::*;
use std::fs;
use vrcx_0_core::OwnerId;
use vrcx_0_media::screenshot_metadata::{get_screenshot_metadata, write_vrcx_metadata};
use vrcx_0_persistence::game_log::{
    self, GameLogJoinLeaveEntry, GameLogLocationEntry, GameLogWriteBatch,
};

fn history(
    db: &Arc<DatabaseService>,
    captured_at: i64,
    author_id: &str,
    xmp_world_id: &str,
) -> Result<ScreenshotHistoryBackfill> {
    let accounts = BTreeMap::from([
        ("usr_me".to_string(), "Me".to_string()),
        ("usr_other".to_string(), "Other".to_string()),
    ]);
    Ok(screenshot_history_backfill(
        &PersistenceGameStateStore::new(Arc::clone(db)),
        &accounts,
        "usr_me",
        author_id,
        captured_at,
        xmp_world_id,
    )?)
}

fn has_history(result: Result<ScreenshotHistoryBackfill>) -> Result<bool> {
    Ok(matches!(result?, ScreenshotHistoryBackfill::Metadata(_)))
}

#[test]
fn screenshot_backfill_scopes_history_and_isolates_failures() -> Result<()> {
    let dir = std::env::temp_dir().join(format!(
        "vrcx-backfill-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    let folder = dir.join("album");
    fs::create_dir_all(folder.join("nested"))?;
    let db = Arc::new(DatabaseService::new(&dir.join("db.sqlite3"))?);
    let shot = "VRChat_2026-11-03_00-19-11.674_2160x3840";
    let time = vrcx_0_core::screenshots::screenshot_capture_time(None, shot).unwrap();
    let start = chrono::DateTime::from_timestamp_millis(time - 3600000)
        .unwrap()
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let location = "wrld_test:1";
    let mut batch = GameLogWriteBatch {
        locations: vec![GameLogLocationEntry {
            created_at: start.clone(),
            location: location.into(),
            world_id: "wrld_test".into(),
            world_name: "Test".into(),
            time: 3601000,
            group_name: String::new(),
        }],
        join_leave: vec![GameLogJoinLeaveEntry {
            created_at: start,
            event_type: "OnPlayerJoined".into(),
            display_name: "Me".into(),
            location: location.into(),
            user_id: "usr_me".into(),
            world_name: "Test".into(),
            time: 0,
        }],
        ..Default::default()
    };
    let owner = OwnerId::new("usr_me");
    game_log::write_batch(&db, &owner, &batch)?;
    assert!(!has_history(history(&db, time + 1000, "", ""))?);
    assert!(!has_history(history(&db, time, "usr_other", ""))?);
    assert!(has_history(history(&db, time, "", "wrld_test"))?);
    assert!(!has_history(history(&db, time, "", "wrld_other"))?);
    assert_eq!(
        history(&db, time, "usr_absent", "")?,
        ScreenshotHistoryBackfill::UnknownAuthor
    );
    for suffix in ["a", "b", "c", "other", "absent"] {
        let path = folder.join(format!("{shot}_{suffix}.png"));
        fs::write(
            &path,
            include_bytes!("../../../../../src-tauri/icons/32x32.png"),
        )?;
        if matches!(suffix, "other" | "absent") {
            let data =
                serde_json::json!({"application":"VRCX-0","author":{"id":format!("usr_{suffix}")}});
            assert!(write_vrcx_metadata(
                &data.to_string(),
                path.to_str().unwrap()
            ));
        }
    }
    fs::copy(
        folder.join(format!("{shot}_a.png")),
        folder.join("nested").join(format!("{shot}.png")),
    )?;
    let plan = || {
        let mut accounts =
            PersistenceGameStateStore::new(Arc::clone(&db)).screenshot_history_accounts()?;
        assert_eq!(accounts["usr_me"], "Me");
        accounts.insert("usr_other".into(), "Other".into());
        DesktopScreenshotRuntime::plan_backfill(
            &PersistenceGameStateStore::new(Arc::clone(&db)),
            folder.clone(),
            accounts,
            "usr_me".into(),
            1,
        )
    };
    let preview = plan()?;
    assert_eq!(preview.report.eligible, 3);
    assert_eq!(preview.report.unknown_author, 1);
    assert_eq!(preview.report.no_history, 1);
    assert_eq!(preview.execute(&AtomicBool::new(true), |_| {}).remaining, 3);
    let preview = plan()?;
    fs::remove_file(&preview.files[0].0)?;
    let good = preview.files[1].0.clone();
    let progress = std::cell::RefCell::new(Vec::new());
    let result = preview.execute(&AtomicBool::new(false), |processed| {
        progress.borrow_mut().push(processed)
    });
    assert_eq!(*progress.borrow(), vec![1, 2, 3]);
    assert_eq!((result.failed, result.written, result.remaining), (1, 2, 0));
    let saved = get_screenshot_metadata(good.to_str().unwrap()).unwrap();
    assert_eq!(saved.author.id, "usr_me");
    assert_eq!(saved.players.len(), 1);
    assert_eq!(saved.inferred_from_history, Some(true));
    assert_eq!(plan()?.report.has_players, 2);
    drop(db);
    let db = Arc::new(DatabaseService::new(&dir.join("interrupted.sqlite3"))?);
    batch.locations[0].time = 0;
    game_log::write_batch(&db, &owner, &batch)?;
    assert!(!has_history(history(&db, time, "", "wrld_test"))?);
    drop(db);
    let _ = fs::remove_dir_all(dir);
    Ok(())
}
