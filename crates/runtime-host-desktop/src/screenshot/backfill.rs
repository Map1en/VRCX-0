use super::*;
use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::AtomicU32;
use vrcx_0_application_game::{
    screenshot_history_backfill, GameLogLocationQueries, ScreenshotHistoryBackfill,
};
use vrcx_0_core::screenshots::ScreenshotBackfillProgress;
use vrcx_0_media::screenshot_backfill::{Candidate, Skip};

use crate::game_state_store::PersistenceGameStateStore;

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
    picked: Mutex<Option<PathBuf>>,
    checking: Mutex<Option<Arc<AtomicBool>>>,
    running: Mutex<Option<(u32, Arc<AtomicBool>)>>,
}

impl Plan {
    fn execute(
        mut self,
        cancelled: &AtomicBool,
        on_progress: impl Fn(u32),
    ) -> ScreenshotBackfillReport {
        for (path, candidate, metadata) in self.files {
            if cancelled.load(Ordering::Acquire) {
                break;
            }
            if candidate.write(&path, metadata).is_ok() {
                self.report.written += 1;
            } else {
                self.report.failed += 1;
            }
            on_progress(self.report.written + self.report.failed);
        }
        self.report.remaining = self.report.eligible - self.report.written - self.report.failed;
        self.report
    }
}

impl DesktopScreenshotRuntime {
    pub fn backfill_accounts(&self) -> Result<BTreeMap<String, String>> {
        Ok(PersistenceGameStateStore::new(Arc::clone(&self.db)).screenshot_history_accounts()?)
    }

    pub fn grant_backfill_folder(&self, path: PathBuf) -> String {
        let display = path.to_string_lossy().into_owned();
        *self.backfill.picked.lock().unwrap() = Some(path);
        display
    }

    pub fn preview_backfill(
        &self,
        folder: String,
        include_subfolders: bool,
        account: String,
    ) -> Result<Option<ScreenshotBackfillReport>> {
        let directory = PathBuf::from(&folder);
        let picked = self.backfill.picked.lock().unwrap().as_ref() == Some(&directory);
        if !picked && !self.directories.paths().contains(&folder) {
            return Err(io::Error::other("Unknown screenshot folder").into());
        }
        let store = PersistenceGameStateStore::new(Arc::clone(&self.db));
        let accounts = store.screenshot_history_accounts()?;
        if !accounts.contains_key(&account) {
            return Err(io::Error::other("Unknown account").into());
        }
        let id = self.backfill.next.fetch_add(1, Ordering::Relaxed) + 1;
        let cancelled = Arc::new(AtomicBool::new(false));
        *self.backfill.checking.lock().unwrap() = Some(Arc::clone(&cancelled));
        let plan = Self::plan_backfill(
            &store,
            directory,
            include_subfolders,
            accounts,
            account,
            &cancelled,
            |processed, total| {
                self.event_bus.emit(ScreenshotBackfillProgress {
                    id,
                    processed,
                    total,
                });
            },
        );
        self.backfill
            .checking
            .lock()
            .unwrap()
            .take_if(|active| Arc::ptr_eq(active, &cancelled));
        let Some(mut plan) = plan? else {
            return Ok(None);
        };
        plan.report.id = id;
        let report = plan.report.clone();
        *self.backfill.pending.lock().unwrap() = Some(plan);
        Ok(Some(report))
    }

    pub fn cancel_backfill_check(&self) {
        if let Some(cancelled) = self.backfill.checking.lock().unwrap().as_ref() {
            cancelled.store(true, Ordering::Release);
        }
    }

    fn plan_backfill(
        store: &dyn GameLogLocationQueries,
        directory: PathBuf,
        include_subfolders: bool,
        accounts: BTreeMap<String, String>,
        account: String,
        cancelled: &AtomicBool,
        on_progress: impl Fn(u32, u32),
    ) -> Result<Option<Plan>> {
        let mut report = ScreenshotBackfillReport {
            directory: directory.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mut paths = Vec::new();
        let mut entries: Vec<_> = std::fs::read_dir(&directory)?.collect();
        while let Some(entry) = entries.pop() {
            if cancelled.load(Ordering::Acquire) {
                return Ok(None);
            }
            let Ok(entry) = entry else {
                report.damaged += 1;
                continue;
            };
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                if include_subfolders {
                    match std::fs::read_dir(&path) {
                        Ok(children) => entries.extend(children),
                        Err(_) => report.damaged += 1,
                    }
                }
                continue;
            }
            paths.push(path);
        }
        let total = paths.len() as u32;
        let mut files = Vec::new();
        for (index, path) in paths.into_iter().enumerate() {
            if cancelled.load(Ordering::Acquire) {
                return Ok(None);
            }
            let processed = index as u32 + 1;
            if processed.is_multiple_of(50) || processed == total {
                on_progress(processed, total);
            }
            match Candidate::inspect(&path) {
                Err(Skip::Unsupported) => report.unsupported += 1,
                Err(Skip::Damaged) => report.damaged += 1,
                Err(Skip::HasPlayers) => report.has_players += 1,
                Err(Skip::MissingTime) => report.missing_time += 1,
                Ok(candidate) => match screenshot_history_backfill(
                    store,
                    &accounts,
                    &account,
                    &candidate.author_id,
                    candidate.captured_at,
                    &candidate.xmp_world_id,
                )? {
                    ScreenshotHistoryBackfill::Metadata(metadata) => {
                        files.push((path, candidate, metadata))
                    }
                    ScreenshotHistoryBackfill::UnknownAuthor => report.unknown_author += 1,
                    ScreenshotHistoryBackfill::NoHistory => report.no_history += 1,
                },
            }
        }
        report.eligible = files.len() as u32;
        report.skipped = report.unsupported
            + report.damaged
            + report.has_players
            + report.missing_time
            + report.unknown_author
            + report.no_history;
        Ok(Some(Plan { report, files }))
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
        let total = plan.report.eligible;
        let report = plan.execute(&cancelled, |processed| {
            self.event_bus.emit(ScreenshotBackfillProgress {
                id,
                processed,
                total,
            });
        });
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
