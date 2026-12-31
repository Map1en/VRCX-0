use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use vrcx_0_application::media::ScreenshotFavorites;
use vrcx_0_application_core::{RuntimeEventBus, TaskSupervisor};
use vrcx_0_core::screenshots::{
    plan_screenshot_zip_entries, screenshot_export_file_name, ScreenshotZipEntry,
};
use vrcx_0_core::screenshots::{
    FavoriteScreenshots, ScreenshotExportProgress, ScreenshotExportStatus,
    ScreenshotExternalDirectory, ScreenshotExternalDirectoryChange, ScreenshotFacet,
    ScreenshotFilter, ScreenshotImageExport, ScreenshotPrintInput, ScreenshotQueryResult,
    ScreenshotShareFacts, ScreenshotShareMessage, ScreenshotShareProgress, ScreenshotShareRecord,
    ScreenshotShareSendResult, ScreenshotShareTarget, ScreenshotShareTargetInput,
};
use vrcx_0_media::screenshot_print::compose_screenshot_print;
use vrcx_0_media::screenshot_share::encode_screenshot_export;
use vrcx_0_outbound_adapters::screenshots::{
    self as screenshot, path_starts_with, print_file_stem, LocalScreenshotFavoriteStore,
    LocalScreenshotLibraryAdapter, ScreenshotDirectories, ScreenshotExportOutcome,
    ScreenshotFolderTree, ScreenshotLibraryImage, ScreenshotLibraryScanStatus,
    ScreenshotShareService, ScreenshotTimeWindow, ScreenshotWindowImages,
};
use vrcx_0_persistence::screenshot_cache::MetadataCacheDb;
use vrcx_0_persistence::DatabaseService;
use vrcx_0_platform::app_paths::AppPaths;

use vrcx_0_application_core::WebClient;

use crate::{HostFileAccess, Result};

mod backfill;
pub use backfill::ScreenshotBackfillReport;

pub struct ScreenshotExportPlan {
    pub entries: Vec<ScreenshotZipEntry>,
    pub file_name: String,
    pub total_bytes: u64,
}

const EXPORT_PROGRESS_THROTTLE: Duration = Duration::from_millis(120);
const ANNUAL_RECAP_PHOTO_DIR: &str = "AnnualRecap";

fn export_timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M").to_string()
}

fn ensure_export_space(output_path: &Path, required_bytes: u64) -> Result<()> {
    let Some(parent) = output_path.parent() else {
        return Ok(());
    };
    let Ok(available) = fs4::available_space(parent) else {
        return Ok(());
    };
    if available < required_bytes {
        return Err(vrcx_0_application_core::Error::Custom(format!(
            "Not enough free space at the destination: {required_bytes} bytes needed, {available} bytes available."
        )).into());
    }
    Ok(())
}

#[derive(Clone)]
pub struct DesktopScreenshotRuntime {
    db: Arc<DatabaseService>,
    backfill: Arc<backfill::Batch>,
    cache: MetadataCacheDb,
    favorites: ScreenshotFavorites,
    host_file_access: HostFileAccess,
    paths: AppPaths,
    directories: ScreenshotDirectories,
    event_bus: RuntimeEventBus,
    export_cancelled: Arc<AtomicBool>,
    directory_changes: Arc<Mutex<()>>,
    offline_directories: Arc<Mutex<HashSet<String>>>,
    share: ScreenshotShareService,
}

impl DesktopScreenshotRuntime {
    pub(crate) fn new(
        cache: MetadataCacheDb,
        db: Arc<DatabaseService>,
        host_file_access: HostFileAccess,
        paths: AppPaths,
        directories: ScreenshotDirectories,
        event_bus: RuntimeEventBus,
        web: Arc<WebClient>,
    ) -> Self {
        let share =
            ScreenshotShareService::new(Arc::clone(&db), cache.clone(), directories.clone(), web);
        let favorites = ScreenshotFavorites::new(
            Arc::new(LocalScreenshotFavoriteStore::new(db.clone())),
            Arc::new(LocalScreenshotLibraryAdapter::new(
                cache.clone(),
                paths.screenshot_thumbs.clone(),
            )),
        );
        Self {
            db,
            backfill: Default::default(),
            cache,
            favorites,
            host_file_access,
            paths,
            directories,
            event_bus,
            export_cancelled: Arc::new(AtomicBool::new(false)),
            directory_changes: Arc::new(Mutex::new(())),
            offline_directories: Arc::new(Mutex::new(HashSet::new())),
            share,
        }
    }

    pub fn share_targets(&self) -> Result<Vec<ScreenshotShareTarget>> {
        Ok(self.share.targets()?)
    }

    pub async fn save_share_target(
        &self,
        input: ScreenshotShareTargetInput,
    ) -> Result<ScreenshotShareTarget> {
        Ok(self.share.save_target(input).await?)
    }

    pub fn delete_share_target(&self, id: &str) -> Result<()> {
        Ok(self.share.delete_target(id)?)
    }

    pub fn share_facts(&self, paths: &[String]) -> Result<Vec<ScreenshotShareFacts>> {
        Ok(self.share.facts(paths)?)
    }

    pub async fn share(
        &self,
        target_id: &str,
        messages: Vec<ScreenshotShareMessage>,
    ) -> Result<ScreenshotShareSendResult> {
        for path in messages.iter().flat_map(|message| &message.paths) {
            self.ensure_read_allowed(path)?;
        }
        Ok(self.share.send(target_id, messages).await?)
    }

    fn render_print(&self, input: &ScreenshotPrintInput) -> Result<Vec<u8>> {
        self.ensure_read_allowed(&input.path)?;
        let source = std::fs::read(&input.path)?;
        Ok(compose_screenshot_print(&source, &input.caption)?)
    }

    pub fn copy_print(&self, input: &ScreenshotPrintInput) -> Result<()> {
        let print = self.render_print(input)?;
        let dir = self.paths.app_data.join("ScreenshotPrints");
        self.host_file_access
            .ensure_write_allowed(&dir, &self.paths)?;
        std::fs::create_dir_all(&dir)?;
        for entry in std::fs::read_dir(&dir)?.flatten() {
            if entry.path().extension().is_some_and(|ext| ext == "png") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        let file = dir.join(format!("{}.png", print_file_stem(&input.path)));
        std::fs::write(&file, print)?;
        Ok(vrcx_0_host_desktop::clipboard::copy_image_to_clipboard(
            &file.to_string_lossy(),
        )?)
    }

    pub fn print_file_name(&self, source: &str) -> String {
        format!("{}.png", print_file_stem(source))
    }

    pub fn save_print(&self, item: &ScreenshotPrintInput, target: &Path) -> Result<()> {
        self.host_file_access
            .ensure_write_allowed(target, &self.paths)?;
        std::fs::write(target, self.render_print(item)?)?;
        Ok(())
    }

    pub fn save_prints_to_folder(
        &self,
        items: &[ScreenshotPrintInput],
        dir: &Path,
    ) -> Result<Vec<PathBuf>> {
        let mut saved = Vec::with_capacity(items.len());
        for item in items {
            let target = unused_print_path(dir, &item.path);
            self.save_print(item, &target)?;
            saved.push(target);
        }
        Ok(saved)
    }

    pub fn export_image_name(&self, source: &str, format: ScreenshotImageExport) -> String {
        let stem = Path::new(source)
            .file_stem()
            .map_or_else(|| "screenshot".into(), |stem| stem.to_string_lossy());
        let suffix = format
            .long_edge()
            .map_or_else(|| "export".to_owned(), |edge| edge.to_string());
        format!("{stem}_{suffix}.{}", format.extension())
    }

    pub fn export_image(
        &self,
        source: &str,
        format: ScreenshotImageExport,
        target: &Path,
    ) -> Result<()> {
        self.ensure_read_allowed(source)?;
        self.host_file_access
            .ensure_write_allowed(target, &self.paths)?;
        let image = encode_screenshot_export(std::fs::read(source)?, format)?;
        std::fs::write(target, image)?;
        Ok(())
    }

    pub fn share_progress(&self) -> ScreenshotShareProgress {
        self.share.progress()
    }

    pub fn share_history(&self) -> Result<Vec<ScreenshotShareRecord>> {
        Ok(self.share.history()?)
    }

    pub async fn delete_share_record(&self, id: &str) -> Result<()> {
        Ok(self.share.delete_record(id).await?)
    }

    pub fn ensure_read_allowed(&self, path: &str) -> Result<()> {
        self.host_file_access
            .ensure_read_allowed(path, &self.paths)?;
        self.ensure_managed_screenshot(path)
    }

    pub fn ensure_delete_allowed(&self, path: &str) -> Result<()> {
        self.host_file_access
            .ensure_write_allowed(path, &self.paths)?;
        self.ensure_managed_screenshot(path)
    }

    fn ensure_managed_screenshot(&self, path: &str) -> Result<()> {
        let file = Path::new(path);
        if !screenshot::is_managed_screenshot_file_path(file, self.directories.primary())
            && !(screenshot::screenshot_image_content_type(file).is_some()
                && file
                    .canonicalize()
                    .is_ok_and(|canonical| self.directories.is_external_read_path(&canonical)))
        {
            return Err(vrcx_0_application_core::Error::Custom(
                "Screenshot metadata commands require a VRChat screenshot or screenshot library image."
                    .into(),
            )
            .into());
        }
        Ok(())
    }

    pub fn ensure_write_allowed(&self, path: &str) -> Result<()> {
        self.host_file_access
            .ensure_write_allowed(path, &self.paths)?;
        if !screenshot::is_vrchat_screenshot_file_path(Path::new(path)) {
            return Err(vrcx_0_application_core::Error::Custom(
                "Screenshot metadata commands require a VRChat PNG screenshot path.".into(),
            )
            .into());
        }
        Ok(())
    }

    pub fn extra_data(&self, path: &str, carousel_cache: bool) -> Result<String> {
        self.ensure_indexed_or_read_allowed(path)?;
        Ok(screenshot::extra_screenshot_data(
            path,
            carousel_cache,
            &self.cache,
            &self.directories.paths(),
        )?)
    }

    pub fn metadata_json(&self, path: &str) -> Result<String> {
        if let Some(image) = self.indexed_external_image(path)? {
            let mut metadata = image.metadata.unwrap_or_else(|| {
                vrcx_0_core::screenshots::ScreenshotMetadata::just_error(
                    path,
                    "Screenshot contains no metadata.",
                )
            });
            metadata.source_file = Some(path.to_owned());
            return Ok(
                serde_json::to_string(&metadata).map_err(vrcx_0_application_core::Error::Json)?
            );
        }
        self.ensure_read_allowed(path)?;
        Ok(screenshot::screenshot_metadata_json(path)?)
    }

    fn indexed_external_image(&self, path: &str) -> Result<Option<ScreenshotLibraryImage>> {
        let file = Path::new(path);
        let Some(root) = self.directories.external_containing(file) else {
            return Ok(None);
        };
        if file.is_file() {
            return Ok(None);
        }
        Ok(self
            .cache
            .list_library_images_by_paths_for_roots(&[root], &[path.to_owned()])?
            .pop())
    }

    fn ensure_indexed_or_read_allowed(&self, path: &str) -> Result<()> {
        if self.indexed_external_image(path)?.is_some() {
            return Ok(());
        }
        self.ensure_read_allowed(path)
    }

    pub fn last(&self) -> String {
        screenshot::last_screenshot(self.directories.primary())
    }

    pub fn delete_metadata(&self, path: &str) -> Result<bool> {
        let _change = self.directory_changes.lock().unwrap();
        self.ensure_write_allowed(path)?;
        Ok(self.favorites.delete_metadata(path))
    }

    pub fn delete_file(&self, path: &str) -> Result<()> {
        let _change = self.directory_changes.lock().unwrap();
        self.ensure_delete_allowed(path)?;
        vrcx_0_host_desktop::shell_actions::move_to_trash(Path::new(path))?;
        screenshot::forget_screenshot_file(&self.cache, &self.paths.screenshot_thumbs, path)?;
        self.favorites.forget(path)?;
        Ok(())
    }

    pub fn set_favorite(&self, path: &str, favorite: bool) -> Result<()> {
        if favorite {
            self.ensure_read_allowed(path)?;
        }
        Ok(self.favorites.set_favorite(path, favorite)?)
    }

    pub fn forget_missing_favorites(&self) -> Result<u32> {
        Ok(self.favorites.forget_missing(&self.directories.paths())?)
    }

    pub fn favorites(&self) -> Result<FavoriteScreenshots> {
        Ok(self.favorites.list(&self.directories.paths())?)
    }

    pub fn add_metadata(
        &self,
        path: &str,
        metadata: &str,
        world_id: &str,
        change_filename: bool,
    ) -> Result<String> {
        let _change = self.directory_changes.lock().unwrap();
        self.ensure_write_allowed(path)?;
        Ok(screenshot::add_screenshot_metadata(
            path,
            metadata,
            world_id,
            change_filename,
        ))
    }

    pub fn scan_status(&self) -> ScreenshotLibraryScanStatus {
        self.cache.scan_status()
    }

    pub(crate) fn directories(&self) -> &ScreenshotDirectories {
        &self.directories
    }

    pub(crate) fn external_directories(
        &self,
        tasks: &TaskSupervisor,
    ) -> Vec<ScreenshotExternalDirectory> {
        let directories = self.directories.external();
        let active: Vec<_> = directories
            .iter()
            .filter(|directory| !directory.overlaps_primary)
            .collect();
        let _change = self.directory_changes.lock().unwrap();
        let mut offline = self.offline_directories.lock().unwrap();
        let resumed = active
            .iter()
            .any(|directory| directory.online && offline.contains(&directory.path));
        let scanning = self.scan_status().running;
        offline.retain(|path| {
            active
                .iter()
                .any(|directory| directory.path == *path && (!directory.online || scanning))
        });
        offline.extend(
            active
                .iter()
                .filter(|directory| !directory.online)
                .map(|directory| directory.path.clone()),
        );
        if resumed && !scanning {
            self.start_scan_with_directories(tasks, false);
        }
        directories
    }

    pub(crate) fn add_external_directory(
        &self,
        path: &Path,
        tasks: &TaskSupervisor,
    ) -> Result<ScreenshotExternalDirectoryChange> {
        let _change = self.directory_changes.lock().unwrap();
        if self.scan_status().running {
            return Ok(ScreenshotExternalDirectoryChange::ScanRunning);
        }
        let result = self.directories.add(path)?;
        if result == ScreenshotExternalDirectoryChange::Updated {
            self.start_scan_with_directories(tasks, false);
        }
        Ok(result)
    }

    pub(crate) fn remove_external_directory(
        &self,
        path: &str,
    ) -> Result<ScreenshotExternalDirectoryChange> {
        let _change = self.directory_changes.lock().unwrap();
        if self.directories.remove(path)? {
            self.offline_directories.lock().unwrap().remove(path);
            if path != self.directories.primary() {
                if let Err(error) = self.cache.delete_screenshot_root(path) {
                    tracing::warn!(%error, path, "failed to clear removed screenshot directory index");
                }
            }
        }
        Ok(ScreenshotExternalDirectoryChange::Updated)
    }

    pub(crate) fn start_scan(
        &self,
        tasks: &TaskSupervisor,
        force: bool,
    ) -> ScreenshotLibraryScanStatus {
        let _change = self.directory_changes.lock().unwrap();
        self.start_scan_with_directories(tasks, force)
    }

    fn start_scan_with_directories(
        &self,
        tasks: &TaskSupervisor,
        force: bool,
    ) -> ScreenshotLibraryScanStatus {
        screenshot::start_screenshot_library_scan(
            &self.cache,
            self.favorites.clone(),
            self.paths.screenshot_thumbs.clone(),
            self.event_bus.clone(),
            tasks.clone(),
            force,
            self.directories.clone(),
        )
    }

    pub fn folder_tree(&self) -> Result<ScreenshotFolderTree> {
        let mut roots = self.directories.paths().into_iter();
        let mut tree =
            screenshot::screenshot_folder_tree(&self.cache, &roots.next().unwrap_or_default())?;
        for root in roots {
            tree.folders
                .extend(screenshot::screenshot_folder_tree(&self.cache, &root)?.folders);
        }
        Ok(tree)
    }

    fn folder_root(&self, folder_path: &str) -> Option<String> {
        let folder = Path::new(folder_path);
        self.directories.external_containing(folder).or_else(|| {
            let primary = self.directories.primary();
            (!primary.is_empty() && path_starts_with(folder, Path::new(primary)))
                .then(|| primary.to_owned())
        })
    }

    pub fn folder_images(&self, folder_path: &str) -> Result<Vec<ScreenshotLibraryImage>> {
        let Some(root) = self.folder_root(folder_path) else {
            return Ok(Vec::new());
        };
        Ok(screenshot::list_screenshot_folder_images(
            &self.cache,
            folder_path,
            &root,
        )?)
    }

    pub fn random_path_in_folder_tree(&self, folder_path: &str) -> Result<Option<String>> {
        let Some(root) = self.folder_root(folder_path) else {
            return Ok(None);
        };
        Ok(screenshot::random_screenshot_path_in_folder_tree(
            &self.cache,
            folder_path,
            &root,
        )?)
    }

    pub fn world_screenshots(&self, world_id: &str) -> Result<Vec<ScreenshotLibraryImage>> {
        Ok(screenshot::list_world_screenshots(
            &self.cache,
            world_id,
            &self.directories.paths(),
        )?)
    }

    pub fn query(
        &self,
        filter: &ScreenshotFilter,
        limit: Option<i64>,
    ) -> Result<ScreenshotQueryResult> {
        Ok(self
            .cache
            .query_screenshots_for_roots(&self.directories.paths(), filter, limit)?)
    }

    pub fn people(&self, filter: &ScreenshotFilter, limit: i64) -> Result<Vec<ScreenshotFacet>> {
        Ok(self
            .cache
            .screenshot_people_for_roots(&self.directories.paths(), filter, limit)?)
    }

    pub fn worlds(&self, filter: &ScreenshotFilter, limit: i64) -> Result<Vec<ScreenshotFacet>> {
        Ok(self
            .cache
            .screenshot_worlds_for_roots(&self.directories.paths(), filter, limit)?)
    }

    pub fn months(
        &self,
        filter: &ScreenshotFilter,
        utc_offset_minutes: i64,
        limit: i64,
    ) -> Result<Vec<ScreenshotFacet>> {
        Ok(self.cache.screenshot_months_for_roots(
            &self.directories.paths(),
            filter,
            utc_offset_minutes,
            limit,
        )?)
    }

    pub fn by_file_names(&self, file_names: &[String]) -> Result<Vec<ScreenshotLibraryImage>> {
        Ok(self
            .cache
            .screenshots_by_file_names_for_roots(&self.directories.paths(), file_names)?)
    }

    pub fn screenshots_in_windows(
        &self,
        windows: &[ScreenshotTimeWindow],
        limit_per_window: i64,
        vrchat_only: bool,
        author_id: &str,
    ) -> Result<Vec<ScreenshotWindowImages>> {
        Ok(screenshot::list_screenshots_in_windows(
            &self.cache,
            windows,
            limit_per_window,
            vrchat_only,
            &self.directories.paths(),
            author_id,
        )?)
    }

    pub fn photos_folder_missing(&self) -> Result<bool> {
        if Path::new(self.directories.primary()).is_dir() {
            return Ok(false);
        }
        let everything = ScreenshotTimeWindow {
            from_ms: i64::MIN,
            to_ms: i64::MAX,
        };
        Ok(self
            .cache
            .list_screenshots_in_windows_for_roots(
                &[self.directories.primary().to_owned()],
                &[everything],
                0,
                false,
                "",
            )?
            .first()
            .is_some_and(|window| window.total > 0))
    }

    pub(crate) fn recap_screenshots_in_windows(
        &self,
        roots: &[String],
        windows: &[ScreenshotTimeWindow],
        limit_per_window: i64,
        author_id: &str,
    ) -> Result<Vec<ScreenshotWindowImages>> {
        Ok(self.cache.list_screenshots_in_windows_for_roots(
            roots,
            windows,
            limit_per_window,
            true,
            author_id,
        )?)
    }

    pub(crate) fn top_screenshot_world(
        &self,
        roots: &[String],
        window: ScreenshotTimeWindow,
        author_id: &str,
    ) -> Result<Option<vrcx_0_core::screenshots::ScreenshotWorldCount>> {
        Ok(screenshot::top_screenshot_world(
            &self.cache,
            window,
            roots,
            author_id,
        )?)
    }

    pub(crate) fn recap_favorite_images(
        &self,
        roots: &[String],
    ) -> Result<Vec<ScreenshotLibraryImage>> {
        Ok(self.favorites.indexed_images(roots)?)
    }

    fn image_root(&self, path: &Path) -> Result<String> {
        self.directories
            .paths()
            .into_iter()
            .filter(|root| !root.is_empty())
            .find(|root| screenshot::is_path_inside_directory(path, Path::new(root)))
            .ok_or_else(|| {
                vrcx_0_application_core::Error::Custom(
                    "Screenshot is outside the screenshot library.".into(),
                )
                .into()
            })
    }

    pub fn ensure_recap_photo(&self, path: &str) -> Result<String> {
        let root = self.image_root(Path::new(path))?;
        Ok(screenshot::ensure_screenshot_preview(
            path,
            &self.paths.screenshot_thumbs.join(ANNUAL_RECAP_PHOTO_DIR),
            &root,
        )?)
    }

    pub fn ensure_thumbnail(&self, path: &str) -> Result<String> {
        let file = Path::new(path);
        if let Some(root) = self.directories.external_containing(file) {
            if let Some(thumbnail) = screenshot::cached_screenshot_thumbnail(
                path,
                &self.paths.screenshot_thumbs,
                &self.cache,
                &root,
            )? {
                return Ok(thumbnail);
            }
        }
        let root = self.image_root(file)?;
        self.ensure_read_allowed(path)?;
        Ok(screenshot::ensure_screenshot_thumbnail(
            path,
            &self.paths.screenshot_thumbs,
            &self.cache,
            &root,
        )?)
    }

    pub fn plan_export(
        &self,
        paths: &[String],
        group_by_folder: bool,
    ) -> Result<ScreenshotExportPlan> {
        self.export_cancelled.store(false, Ordering::Release);
        if paths.is_empty() {
            return Err(vrcx_0_application_core::Error::Custom(
                "Select at least one screenshot to export.".into(),
            )
            .into());
        }
        for path in paths {
            self.ensure_indexed_or_read_allowed(path)?;
        }

        let entries = plan_screenshot_zip_entries(paths, group_by_folder);
        if entries.is_empty() {
            return Err(vrcx_0_application_core::Error::Custom(
                "None of the selected screenshots have a usable file name.".into(),
            )
            .into());
        }

        let total_bytes = screenshot::total_screenshot_export_bytes(&entries);
        Ok(ScreenshotExportPlan {
            file_name: screenshot_export_file_name(&export_timestamp(), entries.len()),
            total_bytes,
            entries,
        })
    }

    pub fn request_export_cancel(&self) {
        self.export_cancelled.store(true, Ordering::Release);
    }

    pub fn export_zip(
        &self,
        plan: &ScreenshotExportPlan,
        output_path: &Path,
    ) -> Result<ScreenshotExportOutcome> {
        self.host_file_access
            .ensure_write_allowed(output_path, &self.paths)?;
        ensure_export_space(output_path, plan.total_bytes)?;

        let total_files = plan.entries.len() as u32;
        let total_bytes = plan.total_bytes;
        let last_emit = Mutex::new(Instant::now());

        let outcome = screenshot::write_screenshots_zip(
            &plan.entries,
            output_path,
            &|written_bytes, written_files| {
                let mut last = last_emit.lock().unwrap();
                if last.elapsed() < EXPORT_PROGRESS_THROTTLE {
                    return;
                }
                *last = Instant::now();
                self.event_bus.emit(ScreenshotExportProgress {
                    status: ScreenshotExportStatus::Writing,
                    total_files,
                    written_files,
                    total_bytes,
                    written_bytes,
                    ..Default::default()
                });
            },
            &|| {
                self.event_bus.emit(ScreenshotExportProgress {
                    status: ScreenshotExportStatus::Finalizing,
                    total_files,
                    written_files: total_files,
                    total_bytes,
                    written_bytes: total_bytes,
                    ..Default::default()
                });
            },
            Some(&|| self.export_cancelled.load(Ordering::Acquire)),
        );
        self.export_cancelled.store(false, Ordering::Release);
        Ok(outcome?)
    }

    pub fn emit_export_progress(&self, progress: ScreenshotExportProgress) {
        self.event_bus.emit(progress);
    }

    pub fn delete_all_metadata(&self) -> Result<()> {
        let _change = self.directory_changes.lock().unwrap();
        if self.scan_status().running {
            return Err(vrcx_0_application_core::Error::Custom(
                "Wait for the screenshot library scan to finish.".into(),
            )
            .into());
        }
        Ok(self
            .favorites
            .delete_all_metadata(self.directories.primary())?)
    }
}

fn unused_print_path(dir: &Path, source: &str) -> PathBuf {
    let stem = print_file_stem(source);
    let mut candidate = dir.join(format!("{stem}.png"));
    let mut suffix = 1;
    while candidate.exists() {
        suffix += 1;
        candidate = dir.join(format!("{stem}_{suffix}.png"));
    }
    candidate
}
