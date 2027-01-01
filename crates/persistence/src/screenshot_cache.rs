use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OptionalExtension};
use vrcx_0_core::screenshots::{
    ScreenshotFolderInfo, ScreenshotFolderTree, ScreenshotLibraryImage,
    ScreenshotLibraryScanStatus, ScreenshotMetadata, ScreenshotTimeWindow, ScreenshotWindowImages,
    ScreenshotWorldCount,
};
use vrcx_0_core::time::now_unix_seconds;

use crate::database::functions::register_functions;
use crate::{Error, Result};

const TAKEN_BY: &str = "(CASE WHEN json_valid(metadata_json)
    THEN COALESCE(json_extract(metadata_json, '$.author.id'), '') ELSE '' END)";

pub const SCREENSHOT_LIBRARY_INDEX_VERSION: i64 = 2;

#[derive(Clone, Debug)]
pub struct ScreenshotLibraryEntry {
    pub scan_root: String,
    pub path: String,
    pub folder_path: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub modified_at: i64,
    pub created_at: Option<i64>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub world_id: Option<String>,
    pub world_name: Option<String>,
    pub captured_at: Option<String>,
    pub captured_at_ms: i64,
    pub metadata_json: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct ScreenshotLibraryCachedState {
    pub size_bytes: i64,
    pub modified_at: i64,
    pub index_version: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScreenshotLibraryNeighbor {
    pub path: String,
    pub folder_path: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScreenshotLibraryNavigation {
    pub previous: Option<ScreenshotLibraryNeighbor>,
    pub next: Option<ScreenshotLibraryNeighbor>,
}

pub struct ScreenshotThumbnailCacheEntry {
    pub thumb_path: String,
    pub source_path: String,
    pub cache_key: String,
    pub size_bytes: i64,
    pub modified_at: i64,
    pub last_used_at: i64,
}

#[derive(Clone)]
pub struct MetadataCacheDb {
    inner: Arc<MetadataCacheDbInner>,
}

struct MetadataCacheDbInner {
    db_path: PathBuf,
    conn: Mutex<Connection>,
    scan_status: Mutex<ScreenshotLibraryScanStatus>,
    scan_running: AtomicBool,
}

impl MetadataCacheDb {
    pub fn new(db_path: &Path) -> Result<Self> {
        let conn = match open_cache_connection(db_path) {
            Err(error) if is_corrupt(&error) => {
                tracing::warn!(error = %error, "screenshot cache is corrupted; rebuilding it");
                remove_cache_files(db_path)?;
                open_cache_connection(db_path)?
            }
            result => result?,
        };
        Ok(Self {
            inner: Arc::new(MetadataCacheDbInner {
                db_path: db_path.to_path_buf(),
                conn: Mutex::new(conn),
                scan_status: Mutex::new(ScreenshotLibraryScanStatus::default()),
                scan_running: AtomicBool::new(false),
            }),
        })
    }

    fn with_conn<T>(&self, mut op: impl FnMut(&Connection) -> Result<T>) -> Result<T> {
        let mut conn = self.inner.conn.lock().unwrap();
        match op(&conn) {
            Err(error) if is_corrupt(&error) => {
                tracing::warn!(error = %error, "screenshot cache is corrupted; rebuilding it");
                if let Err(rebuild_error) = rebuild_cache(&mut conn, &self.inner.db_path) {
                    tracing::warn!(error = %rebuild_error, "failed to rebuild screenshot cache");
                    return Err(error);
                }
                op(&conn)
            }
            result => result,
        }
    }

    pub fn is_cached(&self, file_path: &str) -> bool {
        let conn = self.inner.conn.lock().unwrap();
        conn.query_row(
            "SELECT 1 FROM cache WHERE file_path = ?1 LIMIT 1",
            [file_path],
            |_| Ok(()),
        )
        .is_ok()
    }

    pub fn get_metadata(&self, file_path: &str) -> Option<String> {
        let conn = self.inner.conn.lock().unwrap();
        conn.query_row(
            "SELECT metadata FROM cache WHERE file_path = ?1 LIMIT 1",
            [file_path],
            |row| row.get::<_, Option<String>>(0),
        )
        .ok()
        .flatten()
    }

    pub fn bulk_add(&self, entries: &[(String, Option<String>)]) -> Result<()> {
        self.with_conn(|conn| {
        let tx = conn.unchecked_transaction().map_err(|error| {
            Error::sqlite_with_context("start screenshot metadata cache transaction", error)
        })?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT OR IGNORE INTO cache (file_path, metadata, cached_at) VALUES (?1, ?2, ?3)",
                )
                .map_err(|error| {
                    Error::sqlite_with_context("prepare screenshot metadata cache insert", error)
                })?;
            let now = now_unix_seconds();
            for (path, meta) in entries {
                stmt.execute(rusqlite::params![path, meta.as_deref(), now])
                    .map_err(|error| {
                        Error::sqlite_with_context("insert screenshot metadata cache row", error)
                    })?;
            }
        }
        tx.commit().map_err(|error| {
            Error::sqlite_with_context("commit screenshot metadata cache transaction", error)
        })
        })
    }

    pub fn scan_status(&self) -> ScreenshotLibraryScanStatus {
        self.inner.scan_status.lock().unwrap().clone()
    }

    pub fn set_scan_status(&self, status: ScreenshotLibraryScanStatus) {
        *self.inner.scan_status.lock().unwrap() = status;
    }

    pub fn try_begin_scan(&self) -> bool {
        self.inner
            .scan_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    pub fn finish_scan(&self, status: ScreenshotLibraryScanStatus) {
        self.set_scan_status(status);
        self.inner.scan_running.store(false, Ordering::SeqCst);
    }

    pub fn library_file_states(&self, root: &str) -> HashMap<String, ScreenshotLibraryCachedState> {
        let conn = self.inner.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT path, size_bytes, modified_at, index_version
             FROM screenshot_files
             WHERE scan_root = ?1",
        ) {
            Ok(stmt) => stmt,
            Err(_) => return HashMap::new(),
        };
        let rows = match stmt.query_map([root], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        }) {
            Ok(rows) => rows,
            Err(_) => return HashMap::new(),
        };
        rows.filter_map(|row| row.ok())
            .map(|(path, size_bytes, modified_at, index_version)| {
                (
                    path,
                    ScreenshotLibraryCachedState {
                        size_bytes,
                        modified_at,
                        index_version,
                    },
                )
            })
            .collect()
    }

    pub fn indexed_thumbnail_sources(&self, root: &str) -> HashSet<String> {
        let conn = self.inner.conn.lock().unwrap();
        let Ok(mut stmt) = conn.prepare(
            "SELECT f.path FROM screenshot_files f
             WHERE f.scan_root = ?1
               AND EXISTS(SELECT 1 FROM screenshot_thumbnail_cache t
                          WHERE t.source_path = f.path AND t.size_bytes = f.size_bytes
                            AND t.modified_at = f.modified_at)",
        ) else {
            return HashSet::new();
        };
        let Ok(rows) = stmt.query_map([root], |row| row.get::<_, String>(0)) else {
            return HashSet::new();
        };
        rows.filter_map(|row| row.ok()).collect()
    }

    pub fn replace_library_entries(
        &self,
        root: &str,
        seen: &HashSet<String>,
        entries: &[ScreenshotLibraryEntry],
        prune_missing: bool,
    ) -> Result<usize> {
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction().map_err(|error| {
                Error::sqlite_with_context("start screenshot index transaction", error)
            })?;
            let now = now_unix_seconds();

            {
                let mut stmt = tx
                    .prepare(
                        "INSERT INTO screenshot_files (
                    path, scan_root, folder_path, file_name, size_bytes, modified_at, created_at,
                    width, height, world_id, world_name, captured_at, captured_at_ms,
                    metadata_json, index_version, indexed_at, error
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
                 ON CONFLICT(path) DO UPDATE SET
                    scan_root = excluded.scan_root,
                    folder_path = excluded.folder_path,
                    file_name = excluded.file_name,
                    size_bytes = excluded.size_bytes,
                    modified_at = excluded.modified_at,
                    created_at = excluded.created_at,
                    width = excluded.width,
                    height = excluded.height,
                    world_id = excluded.world_id,
                    world_name = excluded.world_name,
                    captured_at = excluded.captured_at,
                    captured_at_ms = excluded.captured_at_ms,
                    metadata_json = excluded.metadata_json,
                    index_version = excluded.index_version,
                    indexed_at = excluded.indexed_at,
                    error = excluded.error",
                    )
                    .map_err(|error| {
                        Error::sqlite_with_context("prepare screenshot index upsert", error)
                    })?;

                for entry in entries {
                    stmt.execute(rusqlite::params![
                        entry.path.as_str(),
                        entry.scan_root.as_str(),
                        entry.folder_path.as_str(),
                        entry.file_name.as_str(),
                        entry.size_bytes,
                        entry.modified_at,
                        entry.created_at,
                        entry.width,
                        entry.height,
                        entry.world_id.as_deref(),
                        entry.world_name.as_deref(),
                        entry.captured_at.as_deref(),
                        entry.captured_at_ms,
                        entry.metadata_json.as_deref(),
                        SCREENSHOT_LIBRARY_INDEX_VERSION,
                        now,
                        entry.error.as_deref(),
                    ])
                    .map_err(|error| {
                        Error::sqlite_with_context("write screenshot index row", error)
                    })?;
                }
            }

            let mut deleted = 0;
            if prune_missing {
                let existing_paths = {
                    let mut stmt = tx
                        .prepare("SELECT path FROM screenshot_files WHERE scan_root = ?1")
                        .map_err(|error| {
                            Error::sqlite_with_context("prepare screenshot index prune", error)
                        })?;
                    let rows = stmt
                        .query_map([root], |row| row.get::<_, String>(0))
                        .map_err(|error| {
                            Error::sqlite_with_context("read screenshot index prune set", error)
                        })?;
                    rows.filter_map(|row| row.ok()).collect::<Vec<_>>()
                };

                for path in existing_paths {
                    if !seen.contains(&path) {
                        tx.execute("DELETE FROM screenshot_files WHERE path = ?1", [&path])
                            .map_err(|error| {
                                Error::sqlite_with_context(
                                    "delete stale screenshot index row",
                                    error,
                                )
                            })?;
                        deleted += 1;
                    }
                }
            }

            tx.commit().map_err(|error| {
                Error::sqlite_with_context("commit screenshot index transaction", error)
            })?;
            Ok(deleted)
        })
    }

    #[doc(hidden)]
    pub fn mark_library_entry_stale_for_test(&self, path: &str) -> Result<()> {
        self.with_conn(|conn| {
            conn.execute(
            "UPDATE screenshot_files SET index_version = 0, metadata_json = NULL WHERE path = ?1",
            [path],
        )
        .map_err(|error| Error::sqlite_with_context("mark screenshot row stale", error))?;
            Ok(())
        })
    }

    pub fn screenshot_folder_tree_for_root(&self, root_path: &str) -> Result<ScreenshotFolderTree> {
        self.with_conn(|conn| {
            let mut direct_counts: HashMap<String, usize> = HashMap::new();
            let mut latest_modified_by_folder: HashMap<String, i64> = HashMap::new();
            let mut stmt = conn
                .prepare(
                    "SELECT folder_path, COUNT(*), MAX(modified_at)
             FROM screenshot_files
             WHERE scan_root = ?1
             GROUP BY folder_path",
                )
                .map_err(|error| {
                    Error::sqlite_with_context("prepare screenshot folder tree", error)
                })?;
            let rows = stmt
                .query_map([root_path], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, Option<i64>>(2)?,
                    ))
                })
                .map_err(|error| {
                    Error::sqlite_with_context("read screenshot folder tree", error)
                })?;
            for row in rows {
                let (folder_path, count, latest_modified_at) = row.map_err(|error| {
                    Error::sqlite_with_context("read screenshot folder row", error)
                })?;
                if let Some(latest_modified_at) = latest_modified_at {
                    latest_modified_by_folder.insert(folder_path.clone(), latest_modified_at);
                }
                direct_counts.insert(folder_path, count.max(0) as usize);
            }

            if root_path.is_empty() {
                return Ok(ScreenshotFolderTree {
                    root_path: root_path.to_string(),
                    folders: Vec::new(),
                });
            }

            let root = PathBuf::from(root_path);
            let mut folder_paths = HashSet::new();
            folder_paths.insert(root_path.to_string());
            for folder in direct_counts.keys() {
                let mut current = PathBuf::from(folder);
                loop {
                    folder_paths.insert(path_string(&current));
                    if current == root {
                        break;
                    }
                    let Some(parent) = current.parent() else {
                        break;
                    };
                    current = parent.to_path_buf();
                }
            }

            let mut children_by_parent: HashMap<String, Vec<String>> = HashMap::new();
            for folder in &folder_paths {
                let path = PathBuf::from(folder);
                let parent_path = path.parent().map(path_string);
                if let Some(parent_path) = parent_path {
                    if folder_paths.contains(&parent_path) {
                        children_by_parent
                            .entry(parent_path)
                            .or_default()
                            .push(folder.clone());
                    }
                }
            }

            fn total_count(
                path: &str,
                direct_counts: &HashMap<String, usize>,
                children_by_parent: &HashMap<String, Vec<String>>,
            ) -> usize {
                let own = direct_counts.get(path).copied().unwrap_or(0);
                own + children_by_parent
                    .get(path)
                    .into_iter()
                    .flatten()
                    .map(|child| total_count(child, direct_counts, children_by_parent))
                    .sum::<usize>()
            }

            let mut folders: Vec<ScreenshotFolderInfo> = folder_paths
                .into_iter()
                .map(|folder| {
                    let path = PathBuf::from(&folder);
                    let parent_path = path.parent().map(path_string).filter(|parent| {
                        parent == root_path || children_by_parent.contains_key(parent)
                    });
                    let name = if folder == root_path {
                        path.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .filter(|name| !name.is_empty())
                            .unwrap_or_else(|| folder.clone())
                    } else {
                        path.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| folder.clone())
                    };
                    ScreenshotFolderInfo {
                        latest_modified_at: latest_modified_by_folder.get(&folder).copied(),
                        image_count: u32::try_from(
                            direct_counts.get(&folder).copied().unwrap_or(0),
                        )
                        .unwrap_or(u32::MAX),
                        total_image_count: u32::try_from(total_count(
                            &folder,
                            &direct_counts,
                            &children_by_parent,
                        ))
                        .unwrap_or(u32::MAX),
                        path: folder,
                        parent_path,
                        name,
                    }
                })
                .collect();
            folders.sort_by(|left, right| {
                left.path
                    .to_lowercase()
                    .cmp(&right.path.to_lowercase())
                    .then_with(|| left.path.cmp(&right.path))
            });

            Ok(ScreenshotFolderTree {
                root_path: root_path.to_string(),
                folders,
            })
        })
    }

    pub fn list_screenshot_folder_images_for_root(
        &self,
        root_path: &str,
        folder_path: &str,
    ) -> Result<Vec<ScreenshotLibraryImage>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT path, folder_path, file_name, size_bytes, modified_at, created_at,
                    width, height, world_id, world_name, captured_at, error, metadata_json,
                    captured_at_ms
             FROM screenshot_files
             WHERE scan_root = ?1 AND folder_path = ?2
              ORDER BY file_name ASC, modified_at ASC",
                )
                .map_err(|error| {
                    Error::sqlite_with_context("prepare screenshot folder images", error)
                })?;
            let rows = stmt
                .query_map([root_path, folder_path], Self::map_library_image_row)
                .map_err(|error| {
                    Error::sqlite_with_context("read screenshot folder images", error)
                })?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|error| {
                Error::sqlite_with_context("read screenshot folder image row", error)
            })
        })
    }

    pub fn random_screenshot_path_in_folder_tree_for_root(
        &self,
        root_path: &str,
        folder_path: &str,
    ) -> Result<Option<String>> {
        let mut descendant_prefix = folder_path.to_string();
        if !descendant_prefix.ends_with(std::path::MAIN_SEPARATOR) {
            descendant_prefix.push(std::path::MAIN_SEPARATOR);
        }
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT path
             FROM screenshot_files
             WHERE scan_root = ?1
               AND (folder_path = ?2 OR substr(folder_path, 1, length(?3)) = ?3)
             ORDER BY random()
             LIMIT 1",
                [root_path, folder_path, descendant_prefix.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                Error::sqlite_with_context("pick random screenshot in folder tree", error)
            })
        })
    }

    pub fn screenshot_library_navigation_for_roots(
        &self,
        root_paths: &[String],
        current_path: &str,
    ) -> Result<Option<ScreenshotLibraryNavigation>> {
        let roots = serde_json::to_string(root_paths)?;
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "WITH ordered AS (
                    SELECT path,
                        LAG(path) OVER library_order AS previous_path,
                        LAG(folder_path) OVER library_order AS previous_folder_path,
                        LEAD(path) OVER library_order AS next_path,
                        LEAD(folder_path) OVER library_order AS next_folder_path
                    FROM screenshot_files
                    WHERE scan_root IN (SELECT value FROM json_each(?1))
                    WINDOW library_order AS (
                        ORDER BY lower(folder_path), folder_path, file_name, modified_at, path
                    )
                 )
                 SELECT previous_path, previous_folder_path, next_path, next_folder_path
                 FROM ordered
                 WHERE path = ?2",
                )
                .map_err(|error| {
                    Error::sqlite_with_context("prepare screenshot library navigation", error)
                })?;
            let navigation = stmt
                .query_row([roots.as_str(), current_path], |row| {
                    Ok((
                        row.get::<_, Option<String>>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                })
                .optional()
                .map_err(|error| {
                    Error::sqlite_with_context("read screenshot library navigation", error)
                })?;
            let Some((previous_path, previous_folder_path, next_path, next_folder_path)) =
                navigation
            else {
                return Ok(None);
            };

            Ok(Some(ScreenshotLibraryNavigation {
                previous: previous_path
                    .zip(previous_folder_path)
                    .map(|(path, folder_path)| ScreenshotLibraryNeighbor { path, folder_path }),
                next: next_path
                    .zip(next_folder_path)
                    .map(|(path, folder_path)| ScreenshotLibraryNeighbor { path, folder_path }),
            }))
        })
    }

    pub fn list_world_screenshots_for_roots(
        &self,
        root_paths: &[String],
        world_id: &str,
    ) -> Result<Vec<ScreenshotLibraryImage>> {
        let roots = serde_json::to_string(root_paths)?;
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT path, folder_path, file_name, size_bytes, modified_at, created_at,
                    width, height, world_id, world_name, captured_at, error, metadata_json,
                    captured_at_ms
             FROM screenshot_files
             WHERE scan_root IN (SELECT value FROM json_each(?1)) AND world_id = ?2
              ORDER BY file_name ASC, modified_at ASC",
                )
                .map_err(|error| Error::sqlite_with_context("prepare world screenshots", error))?;
            let rows = stmt
                .query_map([roots.as_str(), world_id], Self::map_library_image_row)
                .map_err(|error| Error::sqlite_with_context("read world screenshots", error))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| Error::sqlite_with_context("read world screenshot row", error))
        })
    }

    pub fn list_screenshots_in_windows_for_roots(
        &self,
        root_paths: &[String],
        windows: &[ScreenshotTimeWindow],
        limit_per_window: i64,
        vrchat_only: bool,
        author_id: &str,
    ) -> Result<Vec<ScreenshotWindowImages>> {
        let roots = serde_json::to_string(root_paths)?;
        self.with_conn(|conn| {
            let mut count_stmt = conn
                .prepare(&format!(
                    "SELECT COUNT(*) FROM screenshot_files
             WHERE scan_root IN (SELECT value FROM json_each(?1)) AND captured_at_ms >= ?2 AND captured_at_ms <= ?3
               AND (?4 = 0 OR lower(substr(file_name, 1, 7)) = 'vrchat_')
               AND (?5 = '' OR {TAKEN_BY} IN ('', ?5))"
                ))
                .map_err(|error| {
                    Error::sqlite_with_context("prepare window screenshot count", error)
                })?;
            let mut image_stmt = conn
                .prepare(&format!(
                    "SELECT path, folder_path, file_name, size_bytes, modified_at, created_at,
                    width, height, world_id, world_name, captured_at, error, metadata_json,
                    captured_at_ms
             FROM screenshot_files
             WHERE scan_root IN (SELECT value FROM json_each(?1)) AND captured_at_ms >= ?2 AND captured_at_ms <= ?3
               AND (?5 = 0 OR lower(substr(file_name, 1, 7)) = 'vrchat_')
               AND (?6 = '' OR {TAKEN_BY} IN ('', ?6))
             ORDER BY captured_at_ms ASC, path ASC
             LIMIT ?4"
                ))
                .map_err(|error| Error::sqlite_with_context("prepare window screenshots", error))?;
            windows
                .iter()
                .map(|window| {
                    let total = count_stmt
                        .query_row(
                            rusqlite::params![
                                roots.as_str(),
                                window.from_ms,
                                window.to_ms,
                                vrchat_only,
                                author_id
                            ],
                            |row| row.get::<_, i64>(0),
                        )
                        .map_err(|error| {
                            Error::sqlite_with_context("count window screenshots", error)
                        })?;
                    let images = image_stmt
                        .query_map(
                            rusqlite::params![
                                roots.as_str(),
                                window.from_ms,
                                window.to_ms,
                                limit_per_window,
                                vrchat_only,
                                author_id
                            ],
                            Self::map_library_image_row,
                        )
                        .map_err(|error| {
                            Error::sqlite_with_context("read window screenshots", error)
                        })?
                        .collect::<rusqlite::Result<Vec<_>>>()
                        .map_err(|error| {
                            Error::sqlite_with_context("read window screenshot row", error)
                        })?;
                    Ok(ScreenshotWindowImages { total, images })
                })
                .collect()
        })
    }

    pub fn top_screenshot_world_for_roots(
        &self,
        root_paths: &[String],
        window: ScreenshotTimeWindow,
        author_id: &str,
    ) -> Result<Option<ScreenshotWorldCount>> {
        let roots = serde_json::to_string(root_paths)?;
        self.with_conn(|conn| {
            conn.query_row(
                &format!(
                    "SELECT world_id, MAX(COALESCE(world_name, '')), COUNT(*) FROM screenshot_files
             WHERE scan_root IN (SELECT value FROM json_each(?1)) AND captured_at_ms >= ?2 AND captured_at_ms <= ?3
               AND trim(COALESCE(world_id, '')) <> ''
               AND lower(substr(file_name, 1, 7)) = 'vrchat_'
               AND (?4 = '' OR {TAKEN_BY} IN ('', ?4))
             GROUP BY world_id
             ORDER BY COUNT(*) DESC, world_id ASC
             LIMIT 1"
                ),
                rusqlite::params![roots.as_str(), window.from_ms, window.to_ms, author_id],
                |row| {
                    Ok(ScreenshotWorldCount {
                        world_id: row.get(0)?,
                        world_name: row.get(1)?,
                        count: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(|error| Error::sqlite_with_context("read top screenshot world", error))
        })
    }

    pub fn record_thumbnail_cache(
        &self,
        source_path: &str,
        thumb_path: &str,
        cache_key: &str,
        size_bytes: i64,
        modified_at: i64,
    ) {
        let conn = self.inner.conn.lock().unwrap();
        let now = now_unix_seconds();
        let _ = conn.execute(
            "INSERT INTO screenshot_thumbnail_cache (
                thumb_path, source_path, cache_key, size_bytes, modified_at, created_at, last_used_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
             ON CONFLICT(thumb_path) DO UPDATE SET
                source_path = excluded.source_path,
                cache_key = excluded.cache_key,
                size_bytes = excluded.size_bytes,
                modified_at = excluded.modified_at,
                last_used_at = excluded.last_used_at",
            rusqlite::params![thumb_path, source_path, cache_key, size_bytes, modified_at, now],
        );
    }

    pub fn thumbnail_cache_entries(&self) -> Vec<ScreenshotThumbnailCacheEntry> {
        let conn = self.inner.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT thumb_path, source_path, cache_key, size_bytes, modified_at, last_used_at
             FROM screenshot_thumbnail_cache",
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };
        let entries = match stmt.query_map([], |row| {
            Ok(ScreenshotThumbnailCacheEntry {
                thumb_path: row.get(0)?,
                source_path: row.get(1)?,
                cache_key: row.get(2)?,
                size_bytes: row.get(3)?,
                modified_at: row.get(4)?,
                last_used_at: row.get(5)?,
            })
        }) {
            Ok(rows) => rows.filter_map(|row| row.ok()).collect(),
            Err(_) => Vec::new(),
        };
        entries
    }

    pub fn thumbnail_cache_entries_for_source(
        &self,
        source_path: &str,
    ) -> Vec<ScreenshotThumbnailCacheEntry> {
        let conn = self.inner.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT thumb_path, source_path, cache_key, size_bytes, modified_at, last_used_at
             FROM screenshot_thumbnail_cache
             WHERE source_path = ?1",
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };
        let entries = match stmt.query_map([source_path], |row| {
            Ok(ScreenshotThumbnailCacheEntry {
                thumb_path: row.get(0)?,
                source_path: row.get(1)?,
                cache_key: row.get(2)?,
                size_bytes: row.get(3)?,
                modified_at: row.get(4)?,
                last_used_at: row.get(5)?,
            })
        }) {
            Ok(rows) => rows.filter_map(|row| row.ok()).collect(),
            Err(_) => Vec::new(),
        };
        entries
    }

    pub fn indexed_thumbnail(
        &self,
        source_path: &str,
        root_path: &str,
    ) -> Result<Option<ScreenshotThumbnailCacheEntry>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT t.thumb_path, t.source_path, t.cache_key, t.size_bytes, t.modified_at,
                        t.last_used_at
                 FROM screenshot_thumbnail_cache t
                 JOIN screenshot_files f ON f.path = t.source_path
                    AND f.size_bytes = t.size_bytes AND f.modified_at = t.modified_at
                 WHERE f.path = ?1 AND f.scan_root = ?2
                 ORDER BY t.last_used_at DESC LIMIT 1",
                [source_path, root_path],
                |row| {
                    Ok(ScreenshotThumbnailCacheEntry {
                        thumb_path: row.get(0)?,
                        source_path: row.get(1)?,
                        cache_key: row.get(2)?,
                        size_bytes: row.get(3)?,
                        modified_at: row.get(4)?,
                        last_used_at: row.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(|error| Error::sqlite_with_context("read indexed screenshot thumbnail", error))
        })
    }

    pub fn delete_thumbnail_cache_record(&self, thumb_path: &str) {
        let conn = self.inner.conn.lock().unwrap();
        let _ = conn.execute(
            "DELETE FROM screenshot_thumbnail_cache WHERE thumb_path = ?1",
            [thumb_path],
        );
    }

    pub fn list_library_images_by_paths_for_roots(
        &self,
        root_paths: &[String],
        paths: &[String],
    ) -> Result<Vec<ScreenshotLibraryImage>> {
        let roots = serde_json::to_string(root_paths)?;
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT path, folder_path, file_name, size_bytes, modified_at, created_at,
                    width, height, world_id, world_name, captured_at, error, metadata_json,
                    captured_at_ms
             FROM screenshot_files
             WHERE scan_root IN (SELECT value FROM json_each(?1)) AND path = ?2",
                )
                .map_err(|error| {
                    Error::sqlite_with_context("prepare screenshot images by path", error)
                })?;
            let mut images = Vec::new();
            for path in paths {
                if let Some(image) = stmt
                    .query_row([roots.as_str(), path.as_str()], Self::map_library_image_row)
                    .optional()
                    .map_err(|error| {
                        Error::sqlite_with_context("read screenshot image by path", error)
                    })?
                {
                    images.push(image);
                }
            }
            Ok(images)
        })
    }

    pub fn list_library_paths_with_size_for_roots(
        &self,
        root_paths: &[String],
        size_bytes: i64,
    ) -> Result<Vec<String>> {
        let roots = serde_json::to_string(root_paths)?;
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT path FROM screenshot_files WHERE scan_root IN (SELECT value FROM json_each(?1)) AND size_bytes = ?2",
                )
                .map_err(|error| {
                    Error::sqlite_with_context("prepare screenshot paths by size", error)
                })?;
            let rows = stmt
                .query_map(rusqlite::params![roots.as_str(), size_bytes], |row| {
                    row.get::<_, String>(0)
                })
                .map_err(|error| {
                    Error::sqlite_with_context("read screenshot paths by size", error)
                })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| Error::sqlite_with_context("read screenshot path by size", error))
        })
    }

    pub fn delete_screenshot_root(&self, root: &str) -> Result<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM screenshot_files WHERE scan_root = ?1", [root])
                .map_err(|error| {
                    Error::sqlite_with_context("delete screenshot directory index", error)
                })?;
            Ok(())
        })
    }

    pub fn delete_screenshot_entry(&self, path: &str) -> Result<()> {
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction().map_err(|error| {
                Error::sqlite_with_context("start screenshot entry delete transaction", error)
            })?;
            tx.execute("DELETE FROM screenshot_files WHERE path = ?1", [path])
                .map_err(|error| {
                    Error::sqlite_with_context("delete screenshot index row", error)
                })?;
            tx.execute("DELETE FROM cache WHERE file_path = ?1", [path])
                .map_err(|error| {
                    Error::sqlite_with_context("delete screenshot cache row", error)
                })?;
            tx.commit().map_err(|error| {
                Error::sqlite_with_context("commit screenshot entry delete transaction", error)
            })?;
            Ok(())
        })
    }

    pub fn clear_all(&self) -> Result<()> {
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction().map_err(|error| {
                Error::sqlite_with_context("start screenshot cache clear transaction", error)
            })?;
            tx.execute_batch(
                "DELETE FROM cache;
             DELETE FROM screenshot_files;
             DELETE FROM screenshot_thumbnail_cache;",
            )
            .map_err(|error| Error::sqlite_with_context("clear screenshot cache", error))?;
            tx.commit().map_err(|error| {
                Error::sqlite_with_context("commit screenshot cache clear transaction", error)
            })
        })
    }

    fn map_library_image_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScreenshotLibraryImage> {
        let metadata_json = row.get::<_, Option<String>>(12)?;
        let metadata = metadata_json
            .as_deref()
            .and_then(|value| serde_json::from_str::<ScreenshotMetadata>(value).ok());
        Ok(ScreenshotLibraryImage {
            path: row.get(0)?,
            folder_path: row.get(1)?,
            file_name: row.get(2)?,
            size_bytes: row.get(3)?,
            modified_at: row.get(4)?,
            created_at: row.get(5)?,
            width: row.get(6)?,
            height: row.get(7)?,
            world_id: row.get(8)?,
            world_name: row.get(9)?,
            captured_at: row.get(10)?,
            captured_at_ms: row.get(13)?,
            error: row.get(11)?,
            metadata,
        })
    }
}

fn open_cache_connection(db_path: &Path) -> Result<Connection> {
    let mut conn = Connection::open(db_path)
        .map_err(|error| Error::sqlite_with_context("open cache db", error))?;
    register_functions(&conn)?;
    conn.execute_batch(
        "PRAGMA locking_mode=NORMAL;
         PRAGMA busy_timeout=5000;
         PRAGMA journal_mode=WAL;
         CREATE TABLE IF NOT EXISTS cache (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             file_path TEXT NOT NULL UNIQUE,
             metadata TEXT,
             cached_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS screenshot_files (
             path TEXT PRIMARY KEY,
             scan_root TEXT NOT NULL DEFAULT '',
             folder_path TEXT NOT NULL,
             file_name TEXT NOT NULL,
             size_bytes INTEGER NOT NULL,
             modified_at INTEGER NOT NULL,
             created_at INTEGER,
             width INTEGER,
             height INTEGER,
             world_id TEXT,
             world_name TEXT,
             captured_at TEXT,
             metadata_json TEXT,
             index_version INTEGER NOT NULL DEFAULT 0,
             indexed_at INTEGER NOT NULL,
             error TEXT
         );
         CREATE TABLE IF NOT EXISTS screenshot_thumbnail_cache (
             thumb_path TEXT PRIMARY KEY,
             source_path TEXT NOT NULL,
             cache_key TEXT NOT NULL,
             size_bytes INTEGER NOT NULL,
             modified_at INTEGER NOT NULL,
             created_at INTEGER NOT NULL,
             last_used_at INTEGER NOT NULL
         );",
    )
    .map_err(|error| Error::sqlite_with_context("init cache db", error))?;
    for (table, column, definition) in [
        ("screenshot_files", "scan_root", "TEXT NOT NULL DEFAULT ''"),
        (
            "screenshot_thumbnail_cache",
            "cache_key",
            "TEXT NOT NULL DEFAULT ''",
        ),
        (
            "screenshot_files",
            "index_version",
            "INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "screenshot_files",
            "captured_at_ms",
            "INTEGER NOT NULL DEFAULT 0",
        ),
    ] {
        add_column_if_missing(&conn, table, column, definition)?;
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_screenshot_files_folder_path
             ON screenshot_files(scan_root, folder_path);
         CREATE INDEX IF NOT EXISTS idx_screenshot_files_world_id
             ON screenshot_files(scan_root, world_id);
         CREATE INDEX IF NOT EXISTS idx_screenshot_files_modified_at
             ON screenshot_files(scan_root, modified_at);
         CREATE INDEX IF NOT EXISTS idx_screenshot_files_captured_at_ms
             ON screenshot_files(scan_root, captured_at_ms);
         CREATE INDEX IF NOT EXISTS idx_screenshot_thumbnail_cache_source
             ON screenshot_thumbnail_cache(source_path);",
    )
    .map_err(|error| Error::sqlite_with_context("init screenshot db indexes", error))?;
    let thumbnail_dir = db_path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join("ScreenshotThumbs");
    normalize_thumbnail_cache_paths(&mut conn, &thumbnail_dir)?;
    Ok(conn)
}

fn is_corrupt(error: &Error) -> bool {
    error.sqlite_category() == Some(crate::SqliteErrorCategory::Malformed)
}

fn rebuild_cache(conn: &mut Connection, db_path: &Path) -> Result<()> {
    *conn = Connection::open_in_memory().map_err(Error::sqlite)?;
    let removed = remove_cache_files(db_path);
    *conn = open_cache_connection(db_path)?;
    removed
}

fn remove_cache_files(db_path: &Path) -> Result<()> {
    std::fs::remove_file(db_path)?;
    for suffix in ["-wal", "-shm"] {
        let mut sidecar = db_path.as_os_str().to_owned();
        sidecar.push(suffix);
        match std::fs::remove_file(PathBuf::from(sidecar)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}

fn add_column_if_missing(
    conn: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<()> {
    let context = format!("add column {table}.{column}");
    let exists = conn
        .query_row(
            "SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2",
            [table, column],
            |_| Ok(()),
        )
        .optional()
        .map_err(|error| Error::sqlite_with_context(&context, error))?
        .is_some();
    if !exists {
        conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
            [],
        )
        .map_err(|error| Error::sqlite_with_context(&context, error))?;
    }
    Ok(())
}

fn normalize_thumbnail_cache_paths(conn: &mut Connection, thumbnail_dir: &Path) -> Result<()> {
    let absolute_paths = {
        let mut stmt = conn
            .prepare("SELECT thumb_path FROM screenshot_thumbnail_cache")
            .map_err(|error| {
                Error::sqlite_with_context("prepare thumbnail path normalization", error)
            })?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| {
                Error::sqlite_with_context("read thumbnail paths for normalization", error)
            })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| Error::sqlite_with_context("read thumbnail path row", error))?
            .into_iter()
            .filter(|path| Path::new(path).is_absolute())
            .collect::<Vec<_>>()
    };
    if absolute_paths.is_empty() {
        return Ok(());
    }

    let transaction = conn
        .transaction()
        .map_err(|error| Error::sqlite_with_context("begin thumbnail path normalization", error))?;
    for absolute_path in absolute_paths {
        let path = Path::new(&absolute_path);
        let Some(relative_path) = path
            .strip_prefix(thumbnail_dir)
            .ok()
            .filter(|relative| !relative.as_os_str().is_empty())
        else {
            transaction
                .execute(
                    "DELETE FROM screenshot_thumbnail_cache WHERE thumb_path = ?1",
                    [&absolute_path],
                )
                .map_err(|error| {
                    Error::sqlite_with_context("remove stale thumbnail path", error)
                })?;
            continue;
        };
        let relative_path = path_string(relative_path);
        let relative_exists = transaction
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM screenshot_thumbnail_cache WHERE thumb_path = ?1
                 )",
                [&relative_path],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|error| {
                Error::sqlite_with_context("check normalized thumbnail path", error)
            })?;
        if relative_exists {
            transaction
                .execute(
                    "UPDATE screenshot_thumbnail_cache
                     SET last_used_at = MAX(
                         last_used_at,
                         (SELECT last_used_at
                          FROM screenshot_thumbnail_cache
                          WHERE thumb_path = ?2)
                     )
                     WHERE thumb_path = ?1",
                    rusqlite::params![relative_path, absolute_path],
                )
                .map_err(|error| {
                    Error::sqlite_with_context("merge normalized thumbnail path", error)
                })?;
            transaction
                .execute(
                    "DELETE FROM screenshot_thumbnail_cache WHERE thumb_path = ?1",
                    [&absolute_path],
                )
                .map_err(|error| {
                    Error::sqlite_with_context("remove duplicate thumbnail path", error)
                })?;
        } else {
            transaction
                .execute(
                    "UPDATE screenshot_thumbnail_cache
                     SET thumb_path = ?1
                     WHERE thumb_path = ?2",
                    rusqlite::params![relative_path, absolute_path],
                )
                .map_err(|error| Error::sqlite_with_context("normalize thumbnail path", error))?;
        }
    }
    transaction
        .commit()
        .map_err(|error| Error::sqlite_with_context("commit thumbnail path normalization", error))
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

mod filter;

#[cfg(test)]
mod tests;
