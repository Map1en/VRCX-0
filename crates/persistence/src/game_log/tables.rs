use sea_query::{ColumnDef, Index, SqliteQueryBuilder, Table};

use crate::common::{ident, DbWriteTarget};
use crate::database::schema::add_column_if_missing;
use crate::database::DatabaseService;
use crate::ownership::ensure_owner_table_on;
use crate::Error;

use super::schema::*;

pub fn ensure_game_log_tables(db: &DatabaseService) -> Result<(), Error> {
    db.ensure_schema_once("game_log", || {
        ensure_game_log_tables_on(db)?;
        for table in [
            TABLE_LOCATION,
            TABLE_JOIN_LEAVE,
            TABLE_PORTAL_SPAWN,
            TABLE_VIDEO_PLAY,
            TABLE_RESOURCE_LOAD,
            TABLE_EVENT,
            TABLE_EXTERNAL,
        ] {
            add_column_if_missing(db, table, COL_OWNER_ID, "INTEGER NOT NULL DEFAULT 0")?;
        }
        for sql in RETIRED_INDEXES {
            db.execute_non_query(sql, &Default::default())?;
        }
        db.execute_non_query(
            "CREATE INDEX IF NOT EXISTS idx_gamelog_jl_anonymous_display_created
             ON gamelog_join_leave (display_name, created_at)
             WHERE user_id IS NULL OR user_id = ''",
            &Default::default(),
        )?;
        ensure_revision_triggers(db)?;
        Ok(())
    })
}

pub(crate) const TABLE_REVISION: &str = "gamelog_revision";

pub(crate) const REVISED_TABLES: [&str; 5] = [
    TABLE_LOCATION,
    TABLE_JOIN_LEAVE,
    TABLE_VIDEO_PLAY,
    TABLE_PORTAL_SPAWN,
    TABLE_RESOURCE_LOAD,
];

fn ensure_revision_triggers(db: &DatabaseService) -> Result<(), Error> {
    db.execute_non_query(
        &format!(
            "CREATE TABLE IF NOT EXISTS {TABLE_REVISION}
             (id INTEGER PRIMARY KEY CHECK (id = 1), value INTEGER NOT NULL)"
        ),
        &Default::default(),
    )?;
    db.execute_non_query(
        &format!("INSERT OR IGNORE INTO {TABLE_REVISION} (id, value) VALUES (1, 0)"),
        &Default::default(),
    )?;
    for table in REVISED_TABLES {
        for (suffix, event) in [("update", "UPDATE"), ("delete", "DELETE")] {
            db.execute_non_query(
                &format!(
                    "CREATE TRIGGER IF NOT EXISTS {table}_revision_{suffix}
                     AFTER {event} ON {table}
                     BEGIN
                         UPDATE {TABLE_REVISION} SET value = value + 1 WHERE id = 1;
                     END"
                ),
                &Default::default(),
            )?;
        }
    }
    Ok(())
}

/// Indexes that existed in an earlier build and are no longer created. `idx_gamelog_jl_location`
/// is a strict prefix of `idx_gamelog_jl_location_id`, so SQLite never picked it.
const RETIRED_INDEXES: [&str; 1] = ["DROP INDEX IF EXISTS idx_gamelog_jl_location"];

pub(super) fn ensure_game_log_tables_on(target: &impl DbWriteTarget) -> Result<(), Error> {
    ensure_owner_table_on(target)?;
    for sql in create_table_sqls() {
        target.execute_non_query(&sql, &Default::default())?;
    }
    Ok(())
}

fn create_table_sqls() -> [String; 7] {
    [
        create_location_table_sql(),
        create_join_leave_table_sql(),
        create_portal_spawn_table_sql(),
        create_video_play_table_sql(),
        create_resource_load_table_sql(),
        create_event_table_sql(),
        create_external_table_sql(),
    ]
}

fn id_column() -> ColumnDef {
    let mut column = ColumnDef::new(ident(COL_ID));
    column.integer().primary_key();
    column
}

fn text_column(name: &'static str) -> ColumnDef {
    let mut column = ColumnDef::new(ident(name));
    column.text();
    column
}

fn integer_column(name: &'static str) -> ColumnDef {
    let mut column = ColumnDef::new(ident(name));
    column.integer();
    column
}

fn owner_column() -> ColumnDef {
    let mut column = ColumnDef::new(ident(COL_OWNER_ID));
    column.integer().not_null().default(0);
    column
}

fn unique_index(columns: &[&'static str]) -> sea_query::IndexCreateStatement {
    let mut index = Index::create();
    index.unique();
    for column in columns {
        index.col(ident(*column));
    }
    index.take()
}

fn create_location_table_sql() -> String {
    Table::create()
        .table(ident(TABLE_LOCATION))
        .if_not_exists()
        .col(id_column())
        .col(text_column(COL_CREATED_AT))
        .col(text_column(COL_LOCATION))
        .col(text_column(COL_WORLD_ID))
        .col(text_column(COL_WORLD_NAME))
        .col(integer_column(COL_TIME))
        .col(text_column(COL_GROUP_NAME))
        .col(owner_column())
        .index(&mut unique_index(&[COL_CREATED_AT, COL_LOCATION]))
        .to_string(SqliteQueryBuilder)
}

fn create_join_leave_table_sql() -> String {
    Table::create()
        .table(ident(TABLE_JOIN_LEAVE))
        .if_not_exists()
        .col(id_column())
        .col(text_column(COL_CREATED_AT))
        .col(text_column(COL_TYPE))
        .col(text_column(COL_DISPLAY_NAME))
        .col(text_column(COL_LOCATION))
        .col(text_column(COL_USER_ID))
        .col(integer_column(COL_TIME))
        .col(owner_column())
        .index(&mut unique_index(&[
            COL_CREATED_AT,
            COL_TYPE,
            COL_DISPLAY_NAME,
        ]))
        .to_string(SqliteQueryBuilder)
}

fn create_portal_spawn_table_sql() -> String {
    Table::create()
        .table(ident(TABLE_PORTAL_SPAWN))
        .if_not_exists()
        .col(id_column())
        .col(text_column(COL_CREATED_AT))
        .col(text_column(COL_DISPLAY_NAME))
        .col(text_column(COL_LOCATION))
        .col(text_column(COL_USER_ID))
        .col(text_column(COL_INSTANCE_ID))
        .col(text_column(COL_WORLD_NAME))
        .col(owner_column())
        .index(&mut unique_index(&[COL_CREATED_AT, COL_DISPLAY_NAME]))
        .to_string(SqliteQueryBuilder)
}

fn create_video_play_table_sql() -> String {
    Table::create()
        .table(ident(TABLE_VIDEO_PLAY))
        .if_not_exists()
        .col(id_column())
        .col(text_column(COL_CREATED_AT))
        .col(text_column(COL_VIDEO_URL))
        .col(text_column(COL_VIDEO_NAME))
        .col(text_column(COL_VIDEO_ID))
        .col(text_column(COL_LOCATION))
        .col(text_column(COL_DISPLAY_NAME))
        .col(text_column(COL_USER_ID))
        .col(owner_column())
        .index(&mut unique_index(&[COL_CREATED_AT, COL_VIDEO_URL]))
        .to_string(SqliteQueryBuilder)
}

fn create_resource_load_table_sql() -> String {
    Table::create()
        .table(ident(TABLE_RESOURCE_LOAD))
        .if_not_exists()
        .col(id_column())
        .col(text_column(COL_CREATED_AT))
        .col(text_column(COL_RESOURCE_URL))
        .col(text_column(COL_RESOURCE_TYPE))
        .col(text_column(COL_LOCATION))
        .col(owner_column())
        .index(&mut unique_index(&[COL_CREATED_AT, COL_RESOURCE_URL]))
        .to_string(SqliteQueryBuilder)
}

fn create_event_table_sql() -> String {
    Table::create()
        .table(ident(TABLE_EVENT))
        .if_not_exists()
        .col(id_column())
        .col(text_column(COL_CREATED_AT))
        .col(text_column(COL_DATA))
        .col(owner_column())
        .index(&mut unique_index(&[COL_CREATED_AT, COL_DATA]))
        .to_string(SqliteQueryBuilder)
}

fn create_external_table_sql() -> String {
    Table::create()
        .table(ident(TABLE_EXTERNAL))
        .if_not_exists()
        .col(id_column())
        .col(text_column(COL_CREATED_AT))
        .col(text_column(COL_MESSAGE))
        .col(text_column(COL_DISPLAY_NAME))
        .col(text_column(COL_USER_ID))
        .col(text_column(COL_LOCATION))
        .col(owner_column())
        .index(&mut unique_index(&[COL_CREATED_AT, COL_MESSAGE]))
        .to_string(SqliteQueryBuilder)
}
