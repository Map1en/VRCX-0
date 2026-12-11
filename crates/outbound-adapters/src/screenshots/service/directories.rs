use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use vrcx_0_application_core::{ConfigStore, Error, Result};
use vrcx_0_core::screenshots::{ScreenshotExternalDirectory, ScreenshotExternalDirectoryChange};

const EXTERNAL_DIRECTORIES_KEY: &str = "screenshotExternalDirectories";

#[derive(Clone)]
pub struct ScreenshotDirectories {
    primary: String,
    primary_forms: Arc<Vec<PathBuf>>,
    external: Arc<Mutex<Vec<String>>>,
    config: Arc<dyn ConfigStore>,
}

impl ScreenshotDirectories {
    pub fn new(primary: String, config: Arc<dyn ConfigStore>) -> Result<Self> {
        let external = serde_json::from_value(
            config.get_json(EXTERNAL_DIRECTORIES_KEY, serde_json::json!([]))?,
        )
        .map_err(Error::Json)?;
        let primary_forms = if primary.is_empty() {
            Vec::new()
        } else {
            let path = Path::new(&primary);
            std::iter::once(display_path(path))
                .chain(canonicalize_existing_prefix(path))
                .collect()
        };
        Ok(Self {
            primary,
            primary_forms: Arc::new(primary_forms),
            external: Arc::new(Mutex::new(external)),
            config,
        })
    }

    pub fn primary(&self) -> &str {
        &self.primary
    }

    pub fn paths(&self) -> Vec<String> {
        std::iter::once(self.primary.clone())
            .chain(self.active_external())
            .collect()
    }

    fn overlaps_primary(&self, root: &str) -> bool {
        let root = Path::new(root);
        self.primary_forms
            .iter()
            .any(|primary| paths_overlap(primary, root))
    }

    fn active_external(&self) -> Vec<String> {
        self.external
            .lock()
            .unwrap()
            .iter()
            .filter(|root| !self.overlaps_primary(root))
            .cloned()
            .collect()
    }

    pub(super) fn with_external_root<T>(
        &self,
        root: &str,
        operation: impl FnOnce() -> T,
    ) -> Option<T> {
        let external = self.external.lock().unwrap();
        (external.iter().any(|path| path == root) && !self.overlaps_primary(root)).then(operation)
    }

    pub fn external(&self) -> Vec<ScreenshotExternalDirectory> {
        let paths = self.external.lock().unwrap().clone();
        paths
            .into_iter()
            .map(|path| ScreenshotExternalDirectory {
                online: std::fs::read_dir(&path).is_ok(),
                overlaps_primary: self.overlaps_primary(&path),
                path,
            })
            .collect()
    }

    pub fn external_containing(&self, path: &Path) -> Option<String> {
        self.active_external()
            .into_iter()
            .find(|root| path_starts_with(path, Path::new(root)))
    }

    pub fn is_external_read_path(&self, canonical: &Path) -> bool {
        self.external_containing(&display_path(canonical)).is_some()
    }

    pub fn is_external_path(&self, requested: &Path, canonical: &Path) -> bool {
        let requested = display_path(requested);
        let canonical = display_path(canonical);
        self.active_external().iter().any(|root| {
            let root = Path::new(root);
            path_starts_with(&requested, root) || path_starts_with(&canonical, root)
        })
    }

    pub fn add(&self, selected: &Path) -> Result<ScreenshotExternalDirectoryChange> {
        if !selected.is_dir() {
            return Ok(ScreenshotExternalDirectoryChange::Unavailable);
        }
        let selected = display_path(&selected.canonicalize().map_err(Error::Io)?);
        let path = selected
            .to_str()
            .ok_or_else(|| {
                Error::Custom("Screenshot directory must be a valid Unicode path.".into())
            })?
            .to_owned();
        let mut external = self.external.lock().unwrap();
        let overlaps = self.overlaps_primary(&path)
            || external.iter().any(|root| {
                let root = Path::new(root);
                paths_overlap(&selected, root)
                    || root
                        .canonicalize()
                        .is_ok_and(|canonical| paths_overlap(&selected, &display_path(&canonical)))
            });
        if overlaps {
            return Ok(ScreenshotExternalDirectoryChange::Overlaps);
        }
        let mut updated = external.clone();
        updated.push(path);
        self.config
            .set_json(EXTERNAL_DIRECTORIES_KEY, &serde_json::json!(updated))?;
        *external = updated;
        Ok(ScreenshotExternalDirectoryChange::Updated)
    }

    pub fn remove(&self, path: &str) -> Result<bool> {
        let mut external = self.external.lock().unwrap();
        let mut updated = external.clone();
        updated.retain(|root| root != path);
        if updated.len() == external.len() {
            return Ok(false);
        }
        self.config
            .set_json(EXTERNAL_DIRECTORIES_KEY, &serde_json::json!(updated))?;
        *external = updated;
        Ok(true)
    }
}

fn paths_overlap(a: &Path, b: &Path) -> bool {
    path_starts_with(a, b) || path_starts_with(b, a)
}

pub fn path_starts_with(path: &Path, root: &Path) -> bool {
    #[cfg(windows)]
    {
        let mut components = path.components();
        root.components().all(|root_component| {
            components.next().is_some_and(|component| {
                component.as_os_str().to_string_lossy().to_lowercase()
                    == root_component.as_os_str().to_string_lossy().to_lowercase()
            })
        })
    }
    #[cfg(not(windows))]
    {
        path.starts_with(root)
    }
}

fn canonicalize_existing_prefix(path: &Path) -> Option<PathBuf> {
    let mut missing = Vec::new();
    let mut existing = path;
    loop {
        if let Ok(canonical) = existing.canonicalize() {
            let mut canonical = display_path(&canonical);
            canonical.extend(missing.iter().rev());
            return Some(canonical);
        }
        missing.push(existing.file_name()?);
        existing = existing.parent()?;
    }
}

fn display_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    if let Some(path) = path.to_str() {
        if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(disk) = path.strip_prefix(r"\\?\") {
            if disk.as_bytes().get(1) == Some(&b':') {
                return PathBuf::from(disk);
            }
        }
    }
    path.to_path_buf()
}
