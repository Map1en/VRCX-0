use std::collections::HashMap;

use serde_json::Value;

use crate::common::{
    add_list_params, normalize_text, object_field, object_field_string, row_i64, row_string,
    strict_row_i64, strict_row_optional_i64, strict_row_optional_string, strict_row_string,
    value_as_i64, ParamsBuilder,
};
use crate::database::DatabaseService;
use crate::ownership::owner_id_for_filter;
use crate::Error;
use vrcx_0_contracts::game_log_query::{
    GameLogAllUserStatsOutput, GameLogInstanceJoinOutput, GameLogInstancePlayerEventOutput,
    GameLogInstanceTimeOutput, GameLogJoinCountOutput, GameLogJoinLeaveRangeOutput,
    GameLogLastGroupVisitOutput, GameLogLastSeenOutput, GameLogLastVisitOutput,
    GameLogLocationBeforeOutput, GameLogOnlineSessionOutput, GameLogPlayerDetailOutput,
    GameLogPreviousDisplayNameOutput, GameLogQuery, GameLogQueryOutput, GameLogRowCursor,
    GameLogRowOutput, GameLogSearchPageOutput, GameLogUserStatsOutput, GameLogUserTimeSpentOutput,
    GameLogVisitCountOutput, GameLogWorldTimeSpentOutput,
};

use super::{
    ensure_game_log_tables, get_previous_instances_by_group_id, get_previous_instances_by_world_id,
    write_batch as write_game_log_batch, GameLogEntryDeleteKind, GameLogEventEntry,
    GameLogExternalEntry, GameLogJoinLeaveEntry, GameLogLocationEntry, GameLogLocationTimeUpdate,
    GameLogPortalSpawnEntry, GameLogResourceLoadEntry, GameLogVideoPlayEntry, GameLogWriteBatch,
    GameLogWriteKind,
};

mod mutations;
mod params;
mod query;
mod rows;
mod sql;

#[cfg(test)]
mod aggregate_stats_tests;
#[cfg(test)]
mod recent_lookup_tests;
#[cfg(test)]
mod test_support;

use params::{scoped_param_map, scoped_params};
use rows::{
    game_log_base_columns, game_log_batch_for_kind, game_log_filter_flags,
    game_log_row_from_unified_row,
};
use sql::{
    append_i64_in_params, game_log_recent_select_sql, GameLogTable, GAME_LOG_RECENT_DESCRIPTORS,
};

pub use mutations::{
    game_log_entries_add, game_log_entry_delete, game_log_instance_delete,
    game_log_instance_delete_by_location,
};
pub use query::game_log_query;
