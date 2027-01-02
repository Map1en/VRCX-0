use rusqlite::functions::FunctionFlags;
use rusqlite::Connection;

use crate::Error;

// SQLite's own LOWER only folds ASCII letters.
pub(crate) const UNICODE_LOWER: &str = "vrcx_lower";

pub(crate) fn register_functions(conn: &Connection) -> Result<(), Error> {
    conn.create_scalar_function(
        UNICODE_LOWER,
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            Ok(ctx
                .get::<Option<String>>(0)?
                .map(|value| value.to_lowercase()))
        },
    )
    .map_err(|error| Error::sqlite_with_context("register search functions", error))
}
