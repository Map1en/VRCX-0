use super::*;
use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::AtomicU32;
use vrcx_0_application_core::RuntimeAuthIdentity;
use vrcx_0_application_game::historical_screenshot_metadata;
use vrcx_0_media::screenshot_backfill::{Candidate, Skip};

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
        Ok(screenshot::backfill_accounts(&self.db)?)
    }

    fn backfill_metadata(
        db: &DatabaseService,
        captured_at: i64,
        id: &str,
        name: &str,
        xmp_world_id: &str,
    ) -> Result<Option<serde_json::Value>> {
        let Some(history) = screenshot::backfill_history(db, captured_at, id, xmp_world_id)? else {
            return Ok(None);
        };
        let author = RuntimeAuthIdentity {
            user_id: id.into(),
            display_name: name.into(),
        };
        Ok(historical_screenshot_metadata(
            &author,
            history.location,
            history.events,
        ))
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
                    if let Some(metadata) = Self::backfill_metadata(
                        db,
                        candidate.captured_at,
                        id,
                        name,
                        &candidate.xmp_world_id,
                    )? {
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

    pub fn should_scan_after_backfill(&self, report: &ScreenshotBackfillReport) -> bool {
        report.written > 0 && self.folder_root(&report.directory).is_some()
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
