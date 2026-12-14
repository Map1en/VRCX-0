use std::fs;

use serde_json::Value;

use crate::Error;

use super::schema::select_table_names;
use super::DatabaseService;

const FRIEND_CURRENT_TABLE_SUFFIX: &str = "friend_log_current";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DatabaseScaleEstimate {
    pub db_bytes: u64,
    pub friend_count: Option<i64>,
}

pub fn database_scale_estimate(db: &DatabaseService) -> Result<DatabaseScaleEstimate, Error> {
    let db_bytes = fs::metadata(db.db_path())
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    Ok(DatabaseScaleEstimate {
        db_bytes,
        friend_count: largest_friend_count(db)?,
    })
}

fn largest_friend_count(db: &DatabaseService) -> Result<Option<i64>, Error> {
    let mut largest = None;
    for table in select_table_names(
        db,
        &format!("name GLOB 'usr*_{FRIEND_CURRENT_TABLE_SUFFIX}'"),
    )? {
        let rows = db.execute(
            &format!("SELECT COUNT(*) FROM {table}"),
            &Default::default(),
        )?;
        let count = rows
            .first()
            .and_then(|row| row.first())
            .and_then(Value::as_i64);
        largest = larger(largest, count);
    }
    Ok(largest)
}

fn larger(current: Option<i64>, candidate: Option<i64>) -> Option<i64> {
    match (current, candidate) {
        (Some(current), Some(candidate)) => Some(current.max(candidate)),
        (Some(current), None) => Some(current),
        (None, candidate) => candidate,
    }
}

#[cfg(test)]
#[path = "scale/tests.rs"]
mod tests;
