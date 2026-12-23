use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::common::{row_string, ParamsBuilder};
use crate::database::DatabaseService;
use crate::ownership::{owner_id_for_filter, OwnerId};
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

use super::types::{ActivityBucket, TimeWindow};

/// Resolve the latest known world name for each world id from the global game
/// log, so aggregations can surface readable world names instead of raw ids.
pub(crate) fn world_names_for_ids(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    world_ids: &BTreeSet<String>,
) -> Result<HashMap<String, String>, Error> {
    if world_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let mut placeholders = Vec::with_capacity(world_ids.len());
    let mut params = ParamsBuilder::new().set("owner_id", owner_id_for_filter(db, owner_user_id)?);
    for (index, world_id) in world_ids.iter().enumerate() {
        let key = format!("w{index}");
        placeholders.push(format!("@{key}"));
        params = params.set(&key, world_id.clone());
    }
    let sql = format!(
        "SELECT world_id, world_name
         FROM (
             SELECT
                 world_id,
                 world_name,
                 ROW_NUMBER() OVER (PARTITION BY world_id ORDER BY id DESC) AS rn
             FROM gamelog_location
             WHERE owner_id IN (0, @owner_id)
               AND world_id IN ({}) AND trim(world_name) <> ''
         )
         WHERE rn = 1",
        placeholders.join(", ")
    );
    let mut names = HashMap::new();
    for row in db.execute(&sql, &params.build())? {
        let world_id = row_string(&row, 0);
        if !world_id.is_empty() {
            names.insert(world_id, row_string(&row, 1));
        }
    }
    Ok(names)
}

/// Resolve the latest observed display name for each user id from the global
/// game log, so callers that aggregate by user id in SQL can resolve names for
/// just the bounded result set instead of carrying names through the fold.
pub(crate) fn latest_display_names_for_users(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_ids: &[String],
) -> Result<HashMap<String, String>, Error> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let mut placeholders = Vec::with_capacity(user_ids.len());
    let mut params = ParamsBuilder::new().set("owner_id", owner_id_for_filter(db, owner_user_id)?);
    for (index, user_id) in user_ids.iter().enumerate() {
        let key = format!("u{index}");
        placeholders.push(format!("@{key}"));
        params = params.set(&key, user_id.clone());
    }
    let sql = format!(
        "SELECT user_id, display_name
         FROM (
             SELECT
                 user_id,
                 display_name,
                 ROW_NUMBER() OVER (PARTITION BY user_id ORDER BY created_at DESC) AS rn
             FROM gamelog_join_leave
             WHERE owner_id IN (0, @owner_id)
               AND user_id IN ({}) AND trim(display_name) <> ''
         )
         WHERE rn = 1",
        placeholders.join(", ")
    );
    let mut names = HashMap::new();
    for row in db.execute(&sql, &params.build())? {
        let user_id = row_string(&row, 0);
        if !user_id.is_empty() {
            names.insert(user_id, row_string(&row, 1));
        }
    }
    Ok(names)
}

/// Name of the owner's current-friends table, or `None` when the owner is
/// unknown or the table has not been created yet.
pub(crate) fn friend_current_table_name(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Option<String>, Error> {
    let owner = owner_user_id.as_str().trim();
    if owner.is_empty() {
        return Ok(None);
    }
    let user_prefix = normalize_user_table_prefix(owner)?;
    let table_name = format!("{user_prefix}_friend_log_current");
    Ok(table_exists(db, &table_name)?.then_some(table_name))
}

pub(crate) fn current_friend_id_set(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<HashSet<String>, Error> {
    let Some(table_name) = friend_current_table_name(db, owner_user_id)? else {
        return Ok(HashSet::new());
    };
    let rows = db.execute(
        &format!("SELECT user_id FROM {table_name}"),
        &ParamsBuilder::new().build(),
    )?;
    Ok(rows
        .into_iter()
        .map(|row| row_string(&row, 0))
        .filter(|value| !value.is_empty())
        .collect())
}

/// Append the timezone that hour/weekday buckets were computed in to a caveat
/// list, so callers that pass a `utcOffsetMinutes` get one consistent note.
pub(crate) fn with_tz_caveat(mut caveats: Vec<String>, utc_offset_minutes: i64) -> Vec<String> {
    caveats.push(format!(
        "Hour/weekday buckets are in {}.",
        tz_offset_label(utc_offset_minutes)
    ));
    caveats
}

/// SQLite `strftime` modifier that shifts a UTC timestamp into a local zone, so
/// hour/weekday buckets are computed in the caller's timezone instead of UTC.
pub(crate) fn tz_offset_modifier(utc_offset_minutes: i64) -> String {
    let sign = if utc_offset_minutes < 0 { '-' } else { '+' };
    format!("{sign}{} minutes", utc_offset_minutes.unsigned_abs())
}

/// Human-readable timezone label for caveats, e.g. "UTC+09:00" or "UTC".
pub(crate) fn tz_offset_label(utc_offset_minutes: i64) -> String {
    if utc_offset_minutes == 0 {
        return "UTC".to_string();
    }
    let sign = if utc_offset_minutes < 0 { '-' } else { '+' };
    let total = utc_offset_minutes.unsigned_abs();
    format!("UTC{sign}{:02}:{:02}", total / 60, total % 60)
}

pub(crate) fn append_time_window_filter(
    sql: &mut String,
    params: &mut ParamsBuilder,
    time_window: &TimeWindow,
    column: &str,
) {
    if let Some(from) = time_window
        .from
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        sql.push_str(&format!(" AND {column} >= @from"));
        *params = std::mem::take(params).set("from", from);
    }
    if let Some(to) = time_window
        .to
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        sql.push_str(&format!(" AND {column} <= @to"));
        *params = std::mem::take(params).set("to", to);
    }
}

pub(crate) fn table_exists(db: &DatabaseService, table_name: &str) -> Result<bool, Error> {
    Ok(!db
        .execute(
            "SELECT name FROM sqlite_schema WHERE type = 'table' AND name = @name LIMIT 1",
            &ParamsBuilder::new().set("name", table_name).build(),
        )?
        .is_empty())
}

fn window_bound_ms_sql(param: &str) -> String {
    format!("(CAST(strftime('%s', @{param}) AS INTEGER) * 1000)")
}

/// Co-presence rows carry the whole shared interval, so a window has to clip the
/// stored duration instead of counting rows that merely end inside it.
pub(crate) fn clipped_millis_sql(time_window: &TimeWindow) -> String {
    let leave_ms = "(CAST(strftime('%s', g.created_at) AS INTEGER) * 1000)";
    let enter_ms = format!("({leave_ms} - COALESCE(g.time, 0))");
    let mut start = enter_ms.clone();
    let mut end = leave_ms.to_string();
    if window_bound(time_window, WindowBound::From).is_some() {
        start = format!("MAX({start}, {})", window_bound_ms_sql("from"));
    }
    if window_bound(time_window, WindowBound::To).is_some() {
        end = format!("MIN({end}, {})", window_bound_ms_sql("to"));
    }
    if start == enter_ms && end == leave_ms {
        return "COALESCE(g.time, 0)".to_string();
    }
    format!("MAX(0, {end} - {start})")
}

pub(crate) fn append_copresence_window_filter(
    sql: &mut String,
    params: &mut ParamsBuilder,
    time_window: &TimeWindow,
) {
    let leave_ms = "(CAST(strftime('%s', g.created_at) AS INTEGER) * 1000)";
    let enter_ms = format!("({leave_ms} - COALESCE(g.time, 0))");
    if let Some(from) = window_bound(time_window, WindowBound::From) {
        sql.push_str(&format!(
            " AND g.created_at >= date(@from, '-1 day') AND {leave_ms} > {}",
            window_bound_ms_sql("from")
        ));
        *params = std::mem::take(params).set("from", from);
    }
    if let Some(to) = window_bound(time_window, WindowBound::To) {
        sql.push_str(&format!(" AND {enter_ms} < {}", window_bound_ms_sql("to")));
        *params = std::mem::take(params).set("to", to);
    }
}

enum WindowBound {
    From,
    To,
}

fn window_bound(time_window: &TimeWindow, bound: WindowBound) -> Option<&str> {
    let value = match bound {
        WindowBound::From => &time_window.from,
        WindowBound::To => &time_window.to,
    };
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn same_player_and_instance_sql(leave: &str, event: &str) -> String {
    format!(
        "{event}.owner_id IN (0, @owner_id)
         AND {event}.user_id IS {leave}.user_id
         AND (COALESCE({leave}.user_id, '') <> '' OR {event}.display_name = {leave}.display_name)
         AND {event}.location = {leave}.location
         AND {event}.created_at < {leave}.created_at"
    )
}

fn no_earlier_leave_of_stay_sql(leave: &str, earlier_filter: &str) -> String {
    format!(
        "NOT EXISTS (
             SELECT 1 FROM gamelog_join_leave earlier
             WHERE {}
               AND earlier.created_at >= strftime('%Y-%m-%dT%H:%M:%fZ', {leave}.created_at,
                                                  '-' || ({leave}.time * 1.0 / 1000) || ' seconds')
               AND earlier.type = 'OnPlayerLeft'
               AND earlier.time > 0
               AND ROUND((julianday({leave}.created_at) - julianday(earlier.created_at)) * 86400000)
                   = {leave}.time - earlier.time
               {earlier_filter}
         )",
        same_player_and_instance_sql(leave, "earlier")
    )
}

pub(crate) fn is_first_leave_of_stay_sql(leave: &str) -> String {
    no_earlier_leave_of_stay_sql(leave, "")
}

pub(crate) fn is_first_leave_or_rejoined_sql(leave: &str) -> String {
    no_earlier_leave_of_stay_sql(
        leave,
        &format!(
            "AND NOT EXISTS (
                 SELECT 1 FROM gamelog_join_leave rejoined
                 WHERE {}
                   AND rejoined.type = 'OnPlayerJoined'
                   AND rejoined.created_at > earlier.created_at
             )",
            same_player_and_instance_sql(leave, "rejoined")
        ),
    )
}

pub(crate) fn access_bucket_sql(location_column: &str) -> String {
    format!(
        "CASE
            WHEN {location_column} LIKE '%~private(%' AND {location_column} LIKE '%~canRequestInvite%' THEN 'invitePlus'
            WHEN {location_column} LIKE '%~private(%' THEN 'invite'
            WHEN {location_column} LIKE '%~friends(%' THEN 'friends'
            WHEN {location_column} LIKE '%~hidden(%' THEN 'friendsPlus'
            WHEN {location_column} LIKE '%~group(%' THEN 'group'
            WHEN substr({location_column}, 1, 5) = 'wrld_' AND instr({location_column}, ':') > 0 THEN 'public'
            ELSE 'unknown'
         END"
    )
}

pub(crate) fn world_id_from_location_sql(location_column: &str) -> String {
    format!(
        "CASE
            WHEN substr({location_column}, 1, 5) = 'wrld_' AND instr({location_column}, ':') > 0
                THEN substr({location_column}, 1, instr({location_column}, ':') - 1)
            WHEN substr({location_column}, 1, 5) = 'wrld_' AND instr({location_column}, ':') = 0
                THEN {location_column}
            ELSE ''
         END"
    )
}

pub fn normalize_access_bucket(access_type: &str) -> String {
    match access_type {
        "" => "unknown".into(),
        "invite+" => "invitePlus".into(),
        "friends+" => "friendsPlus".into(),
        other => other.to_string(),
    }
}

pub(crate) fn millis_to_minutes(millis: i64) -> i64 {
    millis / 60_000
}

pub(crate) fn format_minutes(minutes: i64) -> String {
    if minutes < 60 {
        return format!("{minutes}m");
    }
    let hours = minutes / 60;
    let remainder = minutes % 60;
    if remainder == 0 {
        format!("{hours}h")
    } else {
        format!("{hours}h {remainder}m")
    }
}

pub(crate) fn clamped_optional_limit(limit: Option<i64>, default: i64, max: i64) -> i64 {
    limit.unwrap_or(default).clamp(1, max)
}

pub(crate) fn date_part(value: &str) -> String {
    value.chars().take(10).collect()
}

pub(crate) fn typical_online_window(
    buckets: &BTreeMap<String, i64>,
    bucket: &ActivityBucket,
) -> String {
    let Some((key, _)) = buckets
        .iter()
        .max_by(|left, right| left.1.cmp(right.1).then_with(|| right.0.cmp(left.0)))
    else {
        return String::new();
    };
    bucket_label(bucket, key)
}

pub(crate) fn bucket_label(bucket: &ActivityBucket, key: &str) -> String {
    match bucket {
        ActivityBucket::HourOfDay => {
            let hour = key.parse::<u8>().unwrap_or(0).min(23);
            format!("{hour:02}:00-{next:02}:00", next = (hour + 1) % 24)
        }
        ActivityBucket::DayOfWeek => vrcx_0_core::activity_buckets::weekday_label(key)
            .unwrap_or_default()
            .to_string(),
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LatestName {
    name: String,
    at: String,
}

impl LatestName {
    pub(crate) fn observe(&mut self, name: &str, created_at: &str) {
        if self.name.is_empty() || created_at > self.at.as_str() {
            self.name = name.to_string();
            self.at = created_at.to_string();
        }
    }

    pub(crate) fn into_name(self) -> String {
        self.name
    }
}
