use std::collections::BTreeMap;
use vrcx_0_contracts::game_log::{GameLogJoinLeaveSnapshot, GameLogLocationSnapshot};
use vrcx_0_core::OwnerId;
use vrcx_0_persistence::{game_log, DatabaseService};

use crate::Result;

pub struct ScreenshotHistory {
    pub location: GameLogLocationSnapshot,
    pub events: Vec<GameLogJoinLeaveSnapshot>,
}

pub fn backfill_accounts(db: &DatabaseService) -> Result<BTreeMap<String, String>> {
    Ok(game_log::screenshot_history_accounts(db)?
        .into_iter()
        .collect())
}

pub fn backfill_history(
    db: &DatabaseService,
    captured_at: i64,
    id: &str,
    xmp_world_id: &str,
) -> Result<Option<ScreenshotHistory>> {
    let owner = OwnerId::new(id);
    let Some(time) = chrono::DateTime::from_timestamp_millis(captured_at) else {
        return Ok(None);
    };
    let at = time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    // A crash can leave even the latest visit without a known end.
    let Some(span) = game_log::get_visit_span_at(db, &owner, &at)? else {
        return Ok(None);
    };
    if span.time_ms == 0 || (!xmp_world_id.is_empty() && xmp_world_id != span.world_id) {
        return Ok(None);
    }
    let Ok(start) = chrono::DateTime::parse_from_rfc3339(&span.created_at) else {
        return Ok(None);
    };
    let elapsed = captured_at - start.timestamp_millis();
    if elapsed < 0 || elapsed >= span.time_ms {
        return Ok(None);
    }
    let Some(location) = game_log::get_location_before_or_at(db, &owner, &at)? else {
        return Ok(None);
    };
    if location.created_at != span.created_at || location.location.is_empty() {
        return Ok(None);
    }
    let events = game_log::get_join_leave_entries_for_location_range(
        db,
        &owner,
        &location.location,
        &location.created_at,
        &at,
    )?;
    Ok(Some(ScreenshotHistory { location, events }))
}
