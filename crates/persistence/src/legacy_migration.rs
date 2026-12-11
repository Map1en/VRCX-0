use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use crate::config::{read_preserved_config, write_preserved_config};
use crate::database::{backup_connection_to_path, remove_sidecars};
use crate::legacy_vrcx::{LegacyVrcxDiscovery, LegacyVrcxSource};
use crate::Error;
pub use vrcx_0_contracts::{LegacyMigrationPaths, LegacyMigrationProgress};

const PENDING_MIGRATION_FILE: &str = "pending_vrcx_migration";
const STAGED_FLAG_CONTENTS: &[u8] = b"staged-v1";
const STAGING_DIRECTORY: &str = "legacy-migration-staging";
const STAGED_DATABASE_FILE: &str = "VRCX-0.sqlite3";
const STAGED_CONFIG_FILE: &str = "VRCX-0.json";

pub fn cleanup_legacy_updater_files(app_data: &Path) {
    for file_name in ["update.exe", "VRCX-0_Setup.exe", "tempDownload"] {
        let _ = std::fs::remove_file(app_data.join(file_name));
    }

    if let Ok(entries) = std::fs::read_dir(app_data) {
        for entry in entries.flatten() {
            let path = entry.path();
            let file_name = path.file_name().and_then(|name| name.to_str());
            if file_name.is_some_and(|name| name.starts_with("tempDownload-")) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

pub fn consume_pending_legacy_migration(paths: &LegacyMigrationPaths) -> Result<(), Error> {
    consume_pending_legacy_migration_with_discovery(
        paths,
        crate::legacy_vrcx::discover_supported_legacy_source,
    )
}

pub fn request_legacy_migration(paths: &LegacyMigrationPaths) -> Result<(), Error> {
    let flag_path = paths.app_data.join(PENDING_MIGRATION_FILE);
    let temporary = paths.app_data.join(format!("{PENDING_MIGRATION_FILE}.tmp"));
    step(
        "write migration flag",
        std::fs::write(&temporary, STAGED_FLAG_CONTENTS)
            .and_then(|()| std::fs::OpenOptions::new().write(true).open(&temporary))
            .and_then(|file| file.sync_all()),
    )?;
    step(
        "replace migration flag",
        crate::profile_backup::replace_file_atomically(&temporary, &flag_path),
    )?;
    step(
        "sync app data directory",
        crate::profile_backup::sync_directory_durable(&paths.app_data),
    )?;
    Ok(())
}

fn step<T, E: Into<Error>>(name: &str, result: Result<T, E>) -> Result<T, Error> {
    result.map_err(|error| match error.into() {
        Error::Io(error) => Error::Io(std::io::Error::new(
            error.kind(),
            format!("{name}: {error}"),
        )),
        error => error,
    })
}

pub fn prepare_legacy_migration(
    paths: &LegacyMigrationPaths,
    source: &LegacyVrcxSource,
    mut on_progress: impl FnMut(LegacyMigrationProgress),
) -> Result<(), Error> {
    let staging_dir = paths.app_data.join(STAGING_DIRECTORY);
    let pending_flag = paths.app_data.join(PENDING_MIGRATION_FILE);
    let _ = std::fs::remove_file(&pending_flag);
    if staging_dir.exists() {
        step(
            "remove staging directory",
            std::fs::remove_dir_all(&staging_dir),
        )?;
    }
    step(
        "create staging directory",
        std::fs::create_dir_all(&staging_dir),
    )?;

    let result = (|| {
        let staged_database = staging_dir.join(STAGED_DATABASE_FILE);
        copy_database_snapshot(
            &source.db_path,
            &staged_database,
            |completed_pages, total_pages| {
                on_progress(LegacyMigrationProgress::DatabaseCopy {
                    completed_pages,
                    total_pages,
                });
            },
        )?;
        ensure_snapshot_passes_quick_check(&staged_database)?;
        on_progress(LegacyMigrationProgress::Configuration);
        if let Some(config_path) = source.config_path.as_ref() {
            copy_replace(config_path.clone(), staging_dir.join(STAGED_CONFIG_FILE))?;
        }
        on_progress(LegacyMigrationProgress::Finalizing);
        request_legacy_migration(paths)
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&pending_flag);
        let _ = std::fs::remove_dir_all(&staging_dir);
    }
    result
}

fn consume_pending_legacy_migration_with_discovery<F>(
    paths: &LegacyMigrationPaths,
    discover_legacy_source: F,
) -> Result<(), Error>
where
    F: FnOnce() -> LegacyVrcxDiscovery,
{
    let migration_flag = paths.app_data.join(PENDING_MIGRATION_FILE);
    if !migration_flag.exists() {
        return Ok(());
    }

    let staging_dir = paths.app_data.join(STAGING_DIRECTORY);
    if staging_dir.join(STAGED_DATABASE_FILE).is_file() {
        install_staged_legacy_vrcx_data(paths, &staging_dir)?;
        remove_migration_flag_best_effort(&migration_flag);
        if let Err(error) = std::fs::remove_dir_all(&staging_dir) {
            tracing::warn!(error = %error, "failed to remove completed legacy migration staging directory");
        }
        tracing::info!("Legacy VRCX data migration completed from a consistent staged snapshot");
        return Ok(());
    }

    if std::fs::read(&migration_flag).is_ok_and(|contents| contents == STAGED_FLAG_CONTENTS) {
        tracing::warn!(
            "Legacy VRCX migration flag has no staged snapshot; discarding the stale flag"
        );
        remove_migration_flag_best_effort(&migration_flag);
        return Ok(());
    }

    let LegacyVrcxDiscovery {
        importable_source,
        status,
    } = discover_legacy_source();
    if let Some(source) = importable_source.as_ref() {
        if paths.db_file.exists() || paths.config_file.exists() {
            tracing::warn!(
                "Legacy VRCX data migration replacing pre-created VRCX-0 database or config"
            );
        }
        copy_legacy_vrcx_data(paths, source)?;
        tracing::info!("Legacy VRCX data migration completed");
    } else if let Some(reason) = status.reason {
        tracing::warn!(reason, "Legacy VRCX data migration skipped");
    } else {
        tracing::warn!("Legacy VRCX data migration skipped: no legacy source found");
    }
    remove_migration_flag_best_effort(&migration_flag);
    Ok(())
}

fn remove_migration_flag_best_effort(migration_flag: &Path) {
    if let Err(error) = std::fs::remove_file(migration_flag) {
        tracing::warn!(error = %error, "failed to remove the legacy migration flag");
    }
}

fn copy_legacy_vrcx_data(
    paths: &LegacyMigrationPaths,
    source: &LegacyVrcxSource,
) -> Result<(), Error> {
    let preserved = read_preserved_config(&paths.db_file);
    copy_database_snapshot(&source.db_path, &paths.db_file, |_, _| {})?;
    write_preserved_config(&paths.db_file, &preserved);

    if let Some(config_path) = source.config_path.as_ref() {
        copy_replace(config_path.clone(), paths.config_file.clone())?;
    } else if paths.config_file.exists() {
        std::fs::remove_file(&paths.config_file)?;
    }

    Ok(())
}

fn install_staged_legacy_vrcx_data(
    paths: &LegacyMigrationPaths,
    staging_dir: &Path,
) -> Result<(), Error> {
    let staged_config = staging_dir.join(STAGED_CONFIG_FILE);
    if staged_config.is_file() {
        copy_replace(staged_config, paths.config_file.clone())?;
    } else if paths.config_file.exists() {
        std::fs::remove_file(&paths.config_file)?;
    }

    let staged_database = staging_dir.join(STAGED_DATABASE_FILE);
    write_preserved_config(&staged_database, &read_preserved_config(&paths.db_file));
    remove_sidecars(&paths.db_file)?;
    crate::profile_backup::replace_file_atomically(&staged_database, &paths.db_file)?;
    crate::profile_backup::sync_directory_durable(&paths.app_data)?;
    Ok(())
}

fn ensure_snapshot_passes_quick_check(db_path: &Path) -> Result<(), Error> {
    let detail = match snapshot_quick_check(db_path) {
        Ok(()) => return Ok(()),
        Err(detail) => detail,
    };
    tracing::warn!(
        detail,
        "legacy VRCX snapshot failed quick_check; rebuilding indexes"
    );
    let detail = match Connection::open(db_path)
        .and_then(|connection| connection.execute_batch("REINDEX"))
        .map_err(|error| error.to_string())
        .and_then(|()| snapshot_quick_check(db_path))
    {
        Ok(()) => {
            tracing::info!("legacy VRCX snapshot repaired by rebuilding indexes");
            return Ok(());
        }
        Err(reindex_detail) => format!("{detail}; {reindex_detail}"),
    };
    Err(Error::InvalidData(format!(
        "The VRCX database is corrupted and cannot be migrated. Your VRCX data was not changed. You can keep using VRCX-0 without migrating, or migrate again after the VRCX database is repaired.\n\
         原版 VRCX 的数据库已损坏，无法迁移。原版数据没有被改动。可以不迁移直接使用 VRCX-0，或在原版数据库修复后再迁移。\n\
         VRCX のデータベースが破損しているため、移行できません。VRCX のデータは変更されていません。移行せずにそのまま VRCX-0 を使うか、データベースを修復してから改めて移行してください。\n\
         ({detail})"
    )))
}

fn snapshot_quick_check(db_path: &Path) -> Result<(), String> {
    let status = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|connection| {
            connection.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0))
        })
        .map_err(|error| error.to_string())?;
    if status == "ok" {
        Ok(())
    } else {
        Err(status)
    }
}

fn copy_database_snapshot(
    from: &Path,
    to: &Path,
    on_progress: impl FnMut(u64, u64),
) -> Result<(), Error> {
    let source = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(Error::sqlite)?;
    source
        .busy_timeout(Duration::from_secs(5))
        .map_err(Error::sqlite)?;
    let file_name = to.file_name().ok_or_else(|| {
        Error::InvalidData(format!(
            "Legacy migration destination has no file name: {}",
            to.display()
        ))
    })?;
    let temporary = to.with_file_name(format!(
        "{}.legacy-migration.tmp",
        file_name.to_string_lossy()
    ));
    if temporary.exists() {
        step(
            "remove database temporary file",
            std::fs::remove_file(&temporary),
        )?;
    }
    step(
        "copy database",
        backup_connection_to_path(&source, &temporary, on_progress),
    )?;
    step("remove database sidecars", remove_sidecars(to))?;
    let replace_result = step(
        "replace database",
        crate::profile_backup::replace_file_atomically(&temporary, to),
    );
    if replace_result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    replace_result?;
    if let Some(parent) = to.parent() {
        step(
            "sync database directory",
            crate::profile_backup::sync_directory_durable(parent),
        )?;
    }
    Ok(())
}

fn copy_replace(from: PathBuf, to: PathBuf) -> Result<(), Error> {
    if !from.exists() {
        return Ok(());
    }

    let file_name = to.file_name().ok_or_else(|| {
        Error::InvalidData(format!(
            "Legacy migration destination has no file name: {}",
            to.display()
        ))
    })?;
    let temporary = to.with_file_name(format!(
        "{}.legacy-migration.tmp",
        file_name.to_string_lossy()
    ));
    if temporary.exists() {
        step(
            "remove config temporary file",
            std::fs::remove_file(&temporary),
        )?;
    }
    let result = (|| {
        let contents = step("read config", std::fs::read(&from))?;
        step(
            "write config",
            std::fs::File::create(&temporary).and_then(|mut file| {
                file.write_all(&contents)?;
                file.sync_all()
            }),
        )?;
        step(
            "replace config",
            crate::profile_backup::replace_file_atomically(&temporary, &to),
        )?;
        if let Some(parent) = to.parent() {
            step(
                "sync config directory",
                crate::profile_backup::sync_directory_durable(parent),
            )?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests;
