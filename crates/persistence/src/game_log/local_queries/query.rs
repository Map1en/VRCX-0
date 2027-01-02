use super::*;
use crate::ownership::OwnerId;

fn non_negative_limit(requested: Option<i64>, default_value: i64) -> i64 {
    requested.unwrap_or(default_value).max(0)
}

fn normalized_list(values: &[String]) -> Vec<String> {
    values
        .iter()
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowQueryMode {
    ByLocation,
    Lookup,
    Search,
    SearchPage,
}

impl RowQueryMode {
    fn of(query: &GameLogQuery) -> Self {
        match query {
            GameLogQuery::RowsByLocation { .. } => Self::ByLocation,
            GameLogQuery::LookupRows { .. } => Self::Lookup,
            GameLogQuery::SearchPage { .. } => Self::SearchPage,
            _ => Self::Search,
        }
    }

    fn filters(self, query: &GameLogQuery) -> &[String] {
        match query {
            GameLogQuery::RowsByLocation { filters, .. }
            | GameLogQuery::LookupRows { filters, .. }
            | GameLogQuery::SearchRows { filters, .. }
            | GameLogQuery::SearchPage { filters, .. } => filters,
            _ => &[],
        }
    }

    fn vip_list(self, query: &GameLogQuery) -> &[String] {
        match query {
            GameLogQuery::RowsByLocation { vip_list, .. }
            | GameLogQuery::LookupRows { vip_list, .. }
            | GameLogQuery::SearchRows { vip_list, .. }
            | GameLogQuery::SearchPage { vip_list, .. } => vip_list,
            _ => &[],
        }
    }

    fn limits(self, query: &GameLogQuery) -> (Option<i64>, Option<i64>) {
        match query {
            GameLogQuery::RowsByLocation {
                max_entries,
                max_rows,
                ..
            }
            | GameLogQuery::LookupRows {
                max_entries,
                max_rows,
                ..
            }
            | GameLogQuery::SearchRows {
                max_entries,
                max_rows,
                ..
            } => (*max_entries, *max_rows),
            GameLogQuery::SearchPage { limit, .. } => {
                let page_rows = Some(page_limit(*limit) + 1);
                (page_rows, page_rows)
            }
            _ => (None, None),
        }
    }

    fn output(self, rows: Vec<GameLogRowOutput>) -> GameLogQueryOutput {
        match self {
            Self::ByLocation => GameLogQueryOutput::RowsByLocation(rows),
            Self::Lookup => GameLogQueryOutput::LookupRows(rows),
            Self::Search | Self::SearchPage => GameLogQueryOutput::SearchRows(rows),
        }
    }
}

fn page_limit(limit: i64) -> i64 {
    limit.max(1)
}

fn limit_usize(limit: i64) -> usize {
    usize::try_from(limit).unwrap_or(usize::MAX)
}

fn location_prefix_upper_bound(instance_id: &str) -> Option<String> {
    if !instance_id.starts_with("wrld_")
        || !instance_id.is_ascii()
        || instance_id.bytes().any(|byte| byte.is_ascii_uppercase())
    {
        return None;
    }
    let mut upper_bound = instance_id.to_owned();
    while let Some(last) = upper_bound.pop() {
        if last < '\x7f' {
            upper_bound.push(char::from(last as u8 + 1));
            return Some(upper_bound);
        }
    }
    None
}

fn location_filter_sql(instance_id: &str, db_params: &mut HashMap<String, Value>) -> &'static str {
    match location_prefix_upper_bound(instance_id) {
        Some(upper_bound) => {
            db_params.insert(
                "@location_lower".into(),
                Value::String(instance_id.to_owned()),
            );
            db_params.insert("@location_upper".into(), Value::String(upper_bound));
            "location >= @location_lower AND location < @location_upper"
        }
        None => {
            db_params.insert(
                "@location_like".into(),
                Value::String(format!("%{instance_id}%")),
            );
            "location LIKE @location_like"
        }
    }
}

fn game_log_search_page(
    db: &DatabaseService,
    selects: &[String],
    db_params: &HashMap<String, Value>,
    include_extra: bool,
    limit: i64,
) -> Result<GameLogQueryOutput, Error> {
    let limit = limit_usize(page_limit(limit));
    let mut rows = Vec::new();
    let mut ranks = Vec::new();
    if !selects.is_empty() {
        let rank_column = game_log_base_columns(include_extra).split(", ").count();
        for row in db.execute(
            &format!(
                "SELECT {}, source_rank FROM ({}) ORDER BY created_at DESC, source_rank DESC, id DESC LIMIT @limit",
                game_log_base_columns(include_extra),
                selects.join(" UNION ALL ")
            ),
            db_params,
        )? {
            ranks.push(strict_row_i64(&row, rank_column)?);
            rows.push(game_log_row_from_unified_row(&row)?);
        }
    }
    let next_cursor = (rows.len() > limit).then(|| {
        rows.truncate(limit);
        let last = &rows[limit - 1];
        GameLogRowCursor {
            created_at: last.created_at.clone(),
            source_rank: ranks[limit - 1],
            row_id: last.row_id,
        }
    });
    Ok(GameLogQueryOutput::SearchPage(GameLogSearchPageOutput {
        rows,
        next_cursor,
    }))
}

pub fn game_log_query(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    query: GameLogQuery,
) -> Result<GameLogQueryOutput, Error> {
    ensure_game_log_tables(db)?;
    let owner_id = owner_id_for_filter(db, owner_user_id)?;
    match query {
        GameLogQuery::RowsByLocation { .. }
        | GameLogQuery::LookupRows { .. }
        | GameLogQuery::SearchRows { .. }
        | GameLogQuery::SearchPage { .. } => {
            let mode = RowQueryMode::of(&query);
            let include_extra = mode != RowQueryMode::ByLocation;
            let filters = normalized_list(mode.filters(&query));
            let flags = game_log_filter_flags(&filters, include_extra);
            let vip_list = normalized_list(mode.vip_list(&query));
            let mut db_params = scoped_param_map(owner_id);
            let (requested_entries, requested_rows) = mode.limits(&query);
            let max_entries = non_negative_limit(requested_entries, 500);
            let max_rows = non_negative_limit(requested_rows, max_entries).min(max_entries);
            db_params.insert("@limit".into(), Value::from(max_rows));
            db_params.insert("@per_table".into(), Value::from(max_entries));
            let vip_placeholders = add_list_params(&mut db_params, &vip_list, "vip");
            let vip_query = if vip_placeholders.is_empty() {
                String::new()
            } else {
                format!("AND user_id IN ({})", vip_placeholders.join(", "))
            };
            let mut selects = Vec::new();

            if let GameLogQuery::RowsByLocation {
                instance_id,
                current_user_id,
                ..
            } = &query
            {
                let instance_id = instance_id.trim().to_string();
                let location_filter = location_filter_sql(&instance_id, &mut db_params);
                db_params.insert(
                    "@current_user_id".into(),
                    Value::String(current_user_id.trim().to_string()),
                );
                if flags.location {
                    selects.push(GameLogTable::Location.select(
                        location_filter,
                        include_extra,
                    ));
                }
                if flags.onplayerjoined || flags.onplayerleft {
                    let query = match (flags.onplayerjoined, flags.onplayerleft) {
                        (true, false) => "AND type = 'OnPlayerJoined'",
                        (false, true) => "AND type = 'OnPlayerLeft'",
                        _ => "",
                    };
                    selects.push(GameLogTable::JoinLeave.select(
                        &format!("({location_filter} AND user_id != @current_user_id) {vip_query} {query}"),
                        include_extra,
                    ));
                }
                if flags.portalspawn {
                    selects.push(GameLogTable::PortalSpawn.select(
                        &format!("{location_filter} {vip_query}"),
                        include_extra,
                    ));
                }
                if flags.videoplay {
                    selects.push(GameLogTable::VideoPlay.select(
                        &format!("{location_filter} {vip_query}"),
                        include_extra,
                    ));
                }
                if flags.stringload || flags.imageload {
                    let check_string = if flags.stringload {
                        ""
                    } else {
                        "AND resource_type != 'StringLoad'"
                    };
                    let check_image = if flags.imageload {
                        ""
                    } else {
                        "AND resource_type != 'ImageLoad'"
                    };
                    selects.push(GameLogTable::ResourceLoad.select(
                        &format!("{location_filter} {check_string} {check_image}"),
                        include_extra,
                    ));
                }
            } else if mode == RowQueryMode::Lookup {
                if flags.location {
                    selects.push(GameLogTable::Location.select("1=1", include_extra));
                }
                if flags.onplayerjoined || flags.onplayerleft {
                    let query = match (flags.onplayerjoined, flags.onplayerleft) {
                        (true, false) => "AND type = 'OnPlayerJoined'",
                        (false, true) => "AND type = 'OnPlayerLeft'",
                        _ => "",
                    };
                    selects.push(GameLogTable::JoinLeave.select(
                        &format!("1=1 {vip_query} {query}"),
                        include_extra,
                    ));
                }
                if flags.portalspawn {
                    selects.push(GameLogTable::PortalSpawn.select(
                        &format!("1=1 {vip_query}"),
                        include_extra,
                    ));
                }
                if flags.event {
                    selects.push(GameLogTable::Event.select("1=1", include_extra));
                }
                if flags.external {
                    selects.push(GameLogTable::External.select(
                        &format!("1=1 {vip_query}"),
                        include_extra,
                    ));
                }
                if flags.videoplay {
                    selects.push(GameLogTable::VideoPlay.select(
                        &format!("1=1 {vip_query}"),
                        include_extra,
                    ));
                }
                if flags.stringload || flags.imageload {
                    let check_string = if flags.stringload {
                        ""
                    } else {
                        "AND resource_type != 'StringLoad'"
                    };
                    let check_image = if flags.imageload {
                        ""
                    } else {
                        "AND resource_type != 'ImageLoad'"
                    };
                    selects.push(GameLogTable::ResourceLoad.select(
                        &format!("1=1 {check_string} {check_image}"),
                        include_extra,
                    ));
                }
            } else {
                let (search, current_user_id, cursor) = match &query {
                    GameLogQuery::SearchRows {
                        search,
                        current_user_id,
                        ..
                    } => (search, current_user_id, None),
                    GameLogQuery::SearchPage {
                        search,
                        current_user_id,
                        cursor,
                        ..
                    } => (search, current_user_id, cursor.as_ref()),
                    _ => unreachable!("row query mode is exhaustive"),
                };
                if let Some(cursor) = cursor {
                    db_params.insert(
                        "@cursor_created_at".into(),
                        Value::String(cursor.created_at.clone()),
                    );
                    db_params.insert("@cursor_row_id".into(), Value::from(cursor.row_id));
                }
                let cursor_rank = cursor.map(|cursor| cursor.source_rank);
                let table_select = |table: GameLogTable, where_sql: &str| {
                    if mode == RowQueryMode::SearchPage {
                        table.page_select(where_sql, include_extra, cursor_rank)
                    } else {
                        table.select(where_sql, include_extra)
                    }
                };
                let search = search.trim();
                db_params.insert("@search".into(), Value::String(search.to_lowercase()));
                db_params.insert(
                    "@current_user_id".into(),
                    Value::String(current_user_id.trim().to_string()),
                );
                if flags.location {
                    selects.push(table_select(GameLogTable::Location,
                        "(instr(vrcx_lower(world_name), @search) > 0 OR instr(vrcx_lower(group_name), @search) > 0)",
                    ));
                }
                if flags.onplayerjoined || flags.onplayerleft {
                    let query = match (flags.onplayerjoined, flags.onplayerleft) {
                        (true, false) => "AND type = 'OnPlayerJoined'",
                        (false, true) => "AND type = 'OnPlayerLeft'",
                        _ => "",
                    };
                    selects.push(table_select(GameLogTable::JoinLeave,
                        &format!("((instr(vrcx_lower(display_name), @search) > 0 OR instr(vrcx_lower(user_id), @search) > 0) AND user_id != @current_user_id) {vip_query} {query}"),
                    ));
                }
                if flags.portalspawn {
                    selects.push(table_select(GameLogTable::PortalSpawn,
                        &format!("(instr(vrcx_lower(display_name), @search) > 0 OR instr(vrcx_lower(user_id), @search) > 0 OR instr(vrcx_lower(world_name), @search) > 0) {vip_query}"),
                    ));
                }
                if flags.event {
                    selects.push(table_select(GameLogTable::Event,
                        "instr(vrcx_lower(data), @search) > 0",
                    ));
                }
                if flags.external {
                    selects.push(table_select(GameLogTable::External,
                        &format!("(instr(vrcx_lower(display_name), @search) > 0 OR instr(vrcx_lower(user_id), @search) > 0 OR instr(vrcx_lower(message), @search) > 0) {vip_query}"),
                    ));
                }
                if flags.videoplay {
                    selects.push(table_select(GameLogTable::VideoPlay,
                        &format!("(instr(vrcx_lower(video_url), @search) > 0 OR instr(vrcx_lower(video_name), @search) > 0 OR instr(vrcx_lower(display_name), @search) > 0 OR instr(vrcx_lower(user_id), @search) > 0) {vip_query}"),
                    ));
                }
                if flags.stringload || flags.imageload {
                    let check_string = if flags.stringload {
                        ""
                    } else {
                        "AND resource_type != 'StringLoad'"
                    };
                    let check_image = if flags.imageload {
                        ""
                    } else {
                        "AND resource_type != 'ImageLoad'"
                    };
                    selects.push(table_select(GameLogTable::ResourceLoad,
                        &format!("instr(vrcx_lower(resource_url), @search) > 0 {check_string} {check_image}"),
                    ));
                }
            }

            if let GameLogQuery::SearchPage { limit, .. } = &query {
                return game_log_search_page(db, &selects, &db_params, include_extra, *limit);
            }
            let rows = if selects.is_empty() {
                Vec::new()
            } else {
                db.execute(
                    &format!(
                        "SELECT {} FROM ({}) ORDER BY created_at DESC, id DESC LIMIT @limit",
                        game_log_base_columns(include_extra),
                        selects.join(" UNION ALL ")
                    ),
                    &db_params,
                )?
                .into_iter()
                .map(|row| game_log_row_from_unified_row(&row))
                .collect::<Result<Vec<_>, _>>()?
            };
            Ok(mode.output(rows))
        }
        GameLogQuery::JoinCount {
            user_id,
            display_name,
        } => {
            let user_id = user_id.trim().to_string();
            let display_name = display_name.trim().to_string();
            let count = db
                .execute(
                    "SELECT COUNT(DISTINCT location) FROM gamelog_join_leave WHERE owner_id IN (0, @owner_id) AND (type = 'OnPlayerJoined') AND (user_id = @user_id OR display_name = @display_name)",
                    &scoped_params(owner_id)
                        .set("user_id", user_id.clone())
                        .set("display_name", display_name)
                        .build(),
                )?
                .first()
                .map(|row| row_i64(row, 0))
                .unwrap_or(0);
            Ok(GameLogQueryOutput::JoinCount(GameLogJoinCountOutput {
                join_count: count,
                user_id,
            }))
        }
        GameLogQuery::UserStats {
            user_id,
            display_name,
            in_current_world,
        } => {
            let user_id = user_id.trim().to_string();
            let display_name = display_name.trim().to_string();
            let count = if in_current_world { 2 } else { 1 };
            let last_seen = db
                .execute(
                    "SELECT created_at FROM (
                         SELECT created_at, id FROM (
                             SELECT created_at, id FROM gamelog_join_leave
                             WHERE owner_id IN (0, @owner_id) AND user_id = @user_id
                             ORDER BY created_at DESC, id DESC LIMIT @count
                         )
                         UNION
                         SELECT created_at, id FROM (
                             SELECT created_at, id FROM gamelog_join_leave
                             WHERE owner_id IN (0, @owner_id)
                               AND (user_id IS NULL OR user_id = '')
                               AND display_name = @display_name
                             ORDER BY created_at DESC, id DESC LIMIT @count
                         )
                     )
                     ORDER BY created_at DESC, id DESC LIMIT @count",
                    &scoped_params(owner_id)
                        .set("user_id", user_id.clone())
                        .set("display_name", display_name.clone())
                        .set("count", count)
                        .build(),
                )?
                .last()
                .map(|row| row_string(row, 0))
                .unwrap_or_default();
            let stats = db
                .execute(
                    "SELECT
                        COALESCE(SUM(CASE WHEN type = 'OnPlayerLeft' THEN time ELSE 0 END), 0),
                        COUNT(DISTINCT NULLIF(location, ''))
                     FROM gamelog_join_leave
                     WHERE owner_id IN (0, @owner_id)
                       AND (user_id = @user_id
                            OR ((user_id IS NULL OR user_id = '') AND display_name = @display_name))",
                    &scoped_params(owner_id)
                        .set("user_id", user_id.clone())
                        .set("display_name", display_name.clone())
                        .build(),
                )?
                .first()
                .cloned();
            let mut previous_names = Vec::new();
            for row in db.execute(
                "SELECT display_name, MAX(created_at)
                 FROM gamelog_join_leave
                 WHERE owner_id IN (0, @owner_id)
                   AND user_id = @user_id
                   AND display_name != ''
                   AND display_name != @display_name
                 GROUP BY display_name
                 ORDER BY MAX(created_at) DESC",
                &scoped_params(owner_id)
                    .set("user_id", user_id.clone())
                    .set("display_name", display_name)
                    .build(),
            )? {
                previous_names.push(GameLogPreviousDisplayNameOutput {
                    display_name: row_string(&row, 0),
                    created_at: row_string(&row, 1),
                });
            }
            Ok(GameLogQueryOutput::UserStats(GameLogUserStatsOutput {
                time_spent: stats.as_ref().map(|row| row_i64(row, 0)).unwrap_or(0),
                last_seen,
                join_count: stats.as_ref().map(|row| row_i64(row, 1)).unwrap_or(0),
                user_id,
                previous_display_names: previous_names,
            }))
        }
        GameLogQuery::AllUserStats {
            user_ids,
            display_names,
        } => {
            let user_ids = normalized_list(&user_ids);
            let display_names = normalized_list(&display_names);
            if user_ids.is_empty() && display_names.is_empty() {
                return Ok(GameLogQueryOutput::AllUserStats(Vec::new()));
            }
            let mut db_params = scoped_param_map(owner_id);
            let mut clauses = Vec::new();
            let user_placeholders = add_list_params(&mut db_params, &user_ids, "stat_user_id");
            if !user_placeholders.is_empty() {
                clauses.push(format!("g.user_id IN ({})", user_placeholders.join(", ")));
            }
            let name_placeholders =
                add_list_params(&mut db_params, &display_names, "stat_display_name");
            if !name_placeholders.is_empty() {
                clauses.push(format!(
                    "((g.user_id IS NULL OR g.user_id = '') AND g.display_name IN ({}))",
                    name_placeholders.join(", ")
                ));
            }
            Ok(GameLogQueryOutput::AllUserStats(
                db.execute(
                    &format!(
                        "SELECT
                                MAX(g.created_at) AS lastSeen,
                                g.user_id,
                                SUM(g.time) AS timeSpent,
                                COUNT(DISTINCT g.location) AS joinCount,
                                g.display_name
                            FROM
                                gamelog_join_leave g
                            WHERE
                                g.owner_id IN (0, @owner_id)
                                AND ({})
                            GROUP BY
                                g.user_id,
                                g.display_name
                            ORDER BY
                                g.user_id DESC",
                        clauses.join("\n                OR ")
                    ),
                    &db_params,
                )?
                .into_iter()
                .map(|row| GameLogAllUserStatsOutput {
                    last_seen: row_string(&row, 0),
                    user_id: row_string(&row, 1),
                    time_spent: row_i64(&row, 2),
                    join_count: row_i64(&row, 3),
                    display_name: row_string(&row, 4),
                })
                .collect(),
            ))
        }
        GameLogQuery::PlayersFromInstanceRows { location } => {
            Ok(GameLogQueryOutput::PlayersFromInstanceRows(
                db
                    .execute(
                        "SELECT id, created_at, display_name, user_id, time, type FROM gamelog_join_leave WHERE owner_id IN (0, @owner_id) AND location = @location ORDER BY id ASC",
                        &scoped_params(owner_id).set("location", location.trim()).build(),
                    )?
                    .into_iter()
                    .map(|row| GameLogInstancePlayerEventOutput {
                        row_id: row_i64(&row, 0),
                        created_at: row_string(&row, 1),
                        display_name: row_string(&row, 2),
                        user_id: row_string(&row, 3),
                        time: row_i64(&row, 4),
                        r#type: row_string(&row, 5),
                    })
                    .collect(),
            ))
        }
        GameLogQuery::PlayerDetailFromInstance { location } => {
            let location = location.trim().to_string();
            Ok(GameLogQueryOutput::PlayerDetailFromInstance(
                db.execute(
                    "SELECT created_at, display_name, user_id, time
                         FROM gamelog_join_leave
                         WHERE owner_id IN (0, @owner_id)
                           AND location = @location AND type = 'OnPlayerLeft'
                         ORDER BY created_at ASC",
                    &scoped_params(owner_id).set("location", location).build(),
                )?
                .into_iter()
                .map(|row| GameLogPlayerDetailOutput {
                    created_at: row_string(&row, 0),
                    display_name: row_string(&row, 1),
                    user_id: row_string(&row, 2),
                    time: row_i64(&row, 3),
                })
                .collect(),
            ))
        }
        GameLogQuery::InstanceJoinHistory {
            user_id,
            created_at,
        } => {
            Ok(GameLogQueryOutput::InstanceJoinHistory(
                db
                    .execute(
                        "SELECT created_at, location FROM gamelog_join_leave WHERE owner_id IN (0, @owner_id) AND user_id = @user_id AND created_at > @created_at ORDER BY created_at DESC",
                        &scoped_params(owner_id)
                            .set("user_id", user_id.trim())
                            .set("created_at", created_at.trim())
                            .build(),
                    )?
                    .into_iter()
                    .map(|row| GameLogInstanceJoinOutput {
                        created_at: row_string(&row, 0),
                        location: row_string(&row, 1),
                    })
                    .collect(),
            ))
        }
        GameLogQuery::WorldNameByWorldId { world_id } => {
            let world_name = db
                .execute(
                    "SELECT world_name FROM gamelog_location WHERE owner_id IN (0, @owner_id) AND world_id = @world_id AND trim(world_name) <> '' ORDER BY created_at DESC LIMIT 1",
                    &scoped_params(owner_id).set("world_id", world_id.trim()).build(),
                )?
                .first()
                .map(|row| row_string(row, 0))
                .unwrap_or_default();
            Ok(GameLogQueryOutput::WorldNameByWorldId(world_name))
        }
        GameLogQuery::UserIdFromDisplayName { display_name } => {
            let user_id = db
                .execute(
                    "SELECT user_id FROM gamelog_join_leave WHERE owner_id IN (0, @owner_id) AND display_name = @display_name AND user_id != '' ORDER BY created_at DESC LIMIT 1",
                    &scoped_params(owner_id).set("display_name", display_name.trim()).build(),
                )?
                .first()
                .map(|row| row_string(row, 0))
                .unwrap_or_default();
            Ok(GameLogQueryOutput::UserIdFromDisplayName(user_id))
        }
    }
}
