use super::*;
use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::AtomicU32;
use vrcx_0_application_core::RuntimeAuthIdentity;
use vrcx_0_application_game::historical_screenshot_metadata;
use vrcx_0_core::OwnerId;
use vrcx_0_media::screenshot_backfill::{Candidate, Skip};
use vrcx_0_persistence::game_log;

#[derive(Clone, Default, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotBackfillReport {
    id: u32,
    directory: String,
    eligible: u32,
    unsupported: u32,
    damaged: u32,
    has_players: u32,
    missing_time: u32,
    unknown_author: u32,
    no_history: u32,
    written: u32,
    failed: u32,
    skipped: u32,
    remaining: u32,
}

struct Plan {
    report: ScreenshotBackfillReport,
    files: Vec<(PathBuf, Candidate, serde_json::Value)>,
}

#[derive(Default)]
pub(super) struct Batch {
    next: AtomicU32,
    pending: Mutex<Option<Plan>>,
    running: Mutex<Option<(u32, Arc<AtomicBool>)>>,
}

impl Plan {
    fn execute(mut self, cancelled: &AtomicBool) -> ScreenshotBackfillReport {
        for (path, candidate, metadata) in self.files {
            if cancelled.load(Ordering::Acquire) {
                break;
            }
            if candidate.write(&path, metadata).is_ok() {
                self.report.written += 1;
            } else {
                self.report.failed += 1;
            }
        }
        self.report.remaining = self.report.eligible - self.report.written - self.report.failed;
        self.report
    }
}

impl DesktopScreenshotRuntime {
    pub fn backfill_accounts(&self) -> Result<BTreeMap<String, String>> {
        Ok(game_log::screenshot_history_accounts(&self.db)?
            .into_iter()
            .collect())
    }

    fn backfill_metadata(
        db: &DatabaseService,
        captured_at: i64,
        id: &str,
        name: &str,
    ) -> Result<Option<serde_json::Value>> {
        let owner = OwnerId::new(id);
        let Some(time) = chrono::DateTime::from_timestamp_millis(captured_at) else {
            return Ok(None);
        };
        let at = time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        // The latest location at capture excludes all earlier sessions. A recorded
        // duration also closes the session on game shutdown, before any next visit.
        let Some(span) = game_log::get_visit_span_at(db, &owner, &at)? else {
            return Ok(None);
        };
        let Ok(start) = chrono::DateTime::parse_from_rfc3339(&span.created_at) else {
            return Ok(None);
        };
        let elapsed = captured_at - start.timestamp_millis();
        if elapsed < 0 || (span.time_ms > 0 && elapsed >= span.time_ms) {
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
        let author = RuntimeAuthIdentity {
            user_id: id.into(),
            display_name: name.into(),
        };
        Ok(historical_screenshot_metadata(&author, location, events))
    }

    pub fn preview_backfill(
        &self,
        folder: Option<String>,
        picked: Option<PathBuf>,
        account: String,
    ) -> Result<ScreenshotBackfillReport> {
        let directory = match (folder, picked) {
            (Some(folder), None) => {
                let tree = self.folder_tree()?;
                if folder != tree.root_path && !tree.folders.iter().any(|f| f.path == folder) {
                    return Err(io::Error::other("Unknown screenshot folder").into());
                }
                PathBuf::from(folder)
            }
            (None, Some(path)) => path,
            _ => return Err(io::Error::other("Missing screenshot folder").into()),
        };
        let accounts = self.backfill_accounts()?;
        if !accounts.contains_key(&account) {
            return Err(io::Error::other("Unknown account").into());
        }
        let plan = Self::plan_backfill(
            &self.db,
            directory,
            accounts,
            account,
            self.backfill.next.fetch_add(1, Ordering::Relaxed) + 1,
        )?;
        let report = plan.report.clone();
        *self.backfill.pending.lock().unwrap() = Some(plan);
        Ok(report)
    }

    fn plan_backfill(
        db: &DatabaseService,
        directory: PathBuf,
        accounts: BTreeMap<String, String>,
        account: String,
        id: u32,
    ) -> Result<Plan> {
        let mut report = ScreenshotBackfillReport {
            directory: directory.to_string_lossy().into_owned(),
            id,
            ..Default::default()
        };
        let mut files = Vec::new();
        for entry in std::fs::read_dir(directory)? {
            let Ok(entry) = entry else {
                report.damaged += 1;
                continue;
            };
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let path = entry.path();
            match Candidate::inspect(&path) {
                Err(Skip::Unsupported) => report.unsupported += 1,
                Err(Skip::Damaged) => report.damaged += 1,
                Err(Skip::HasPlayers) => report.has_players += 1,
                Err(Skip::MissingTime) => report.missing_time += 1,
                Ok(candidate) => {
                    let id = if candidate.author_id.is_empty() {
                        &account
                    } else {
                        &candidate.author_id
                    };
                    let Some(name) = accounts.get(id) else {
                        report.unknown_author += 1;
                        continue;
                    };
                    if let Some(metadata) =
                        Self::backfill_metadata(db, candidate.captured_at, id, name)?
                    {
                        files.push((path, candidate, metadata));
                    } else {
                        report.no_history += 1;
                    }
                }
            }
        }
        report.eligible = files.len() as u32;
        report.skipped = report.unsupported
            + report.damaged
            + report.has_players
            + report.missing_time
            + report.unknown_author
            + report.no_history;
        Ok(Plan { report, files })
    }

    pub fn should_scan_after_backfill(&self, report: &ScreenshotBackfillReport) -> bool {
        report.written > 0 && self.folder_root(&report.directory).is_some()
    }

    pub fn run_backfill(&self, id: u32) -> Result<ScreenshotBackfillReport> {
        let cancelled = Arc::new(AtomicBool::new(false));
        let plan = {
            let mut running = self.backfill.running.lock().unwrap();
            if running.is_some() {
                return Err(io::Error::other("Backfill already running").into());
            }
            let plan = self
                .backfill
                .pending
                .lock()
                .unwrap()
                .take_if(|p| p.report.id == id)
                .ok_or_else(|| io::Error::other("Preview expired"))?;
            *running = Some((id, cancelled.clone()));
            plan
        };
        let report = plan.execute(&cancelled);
        *self.backfill.running.lock().unwrap() = None;
        Ok(report)
    }

    pub fn cancel_backfill(&self, id: u32) {
        let running = self.backfill.running.lock().unwrap();
        if let Some((active, cancelled)) = running.as_ref() {
            if *active == id {
                cancelled.store(true, Ordering::Release);
            }
        }
        self.backfill
            .pending
            .lock()
            .unwrap()
            .take_if(|p| p.report.id == id);
    }
}

#[cfg(test)]
mod tests;
