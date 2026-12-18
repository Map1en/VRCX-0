use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::Result;
use vrcx_0_outbound_adapters::screenshots::{path_starts_with, ScreenshotDirectories};
use vrcx_0_platform::app_paths::AppPaths;

#[derive(Clone, Default)]
pub struct HostFileAccess {
    registered_paths: Arc<Mutex<HashSet<PathBuf>>>,
    screenshot_directories: Option<ScreenshotDirectories>,
}

impl HostFileAccess {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn with_screenshot_directories(directories: ScreenshotDirectories) -> Self {
        Self {
            screenshot_directories: Some(directories),
            ..Self::default()
        }
    }

    pub fn register_path(&self, path: impl AsRef<Path>) {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return;
        }

        match normalize_existing_or_creatable(path) {
            Ok(path) => {
                if let Ok(mut registered) = self.registered_paths.lock() {
                    registered.insert(path);
                }
            }
            Err(error) => {
                tracing::warn!(path = %path.display(), "skipping inaccessible file access grant: {error}");
            }
        }
    }

    pub fn ensure_read_allowed(&self, path: impl AsRef<Path>, app_paths: &AppPaths) -> Result<()> {
        let requested = path.as_ref();
        let requested = canonicalize_existing(requested).map_err(|error| {
            vrcx_0_application_core::Error::Custom(format!(
                "File access denied for '{}': {error}",
                requested.display()
            ))
        })?;

        if self.is_registered(&requested) || self.is_under_known_read_root(&requested, app_paths) {
            return Ok(());
        }

        Err(vrcx_0_application_core::Error::Custom(format!(
            "File access denied for '{}'. Select the file first or use an application/VRChat data path.",
            requested.display()
        )).into())
    }

    pub fn ensure_write_allowed(&self, path: impl AsRef<Path>, app_paths: &AppPaths) -> Result<()> {
        let path = path.as_ref();
        let requested = normalize_existing_or_creatable(path).map_err(|error| {
            vrcx_0_application_core::Error::Custom(format!(
                "File access denied for '{}': {error}",
                path.display()
            ))
        })?;

        if self.is_external_screenshot_path(path, &requested) {
            return Err(vrcx_0_application_core::Error::Custom(
                "External screenshot folders are read-only.".into(),
            )
            .into());
        }

        if self.is_registered(&requested) || self.is_under_known_write_root(&requested, app_paths) {
            return Ok(());
        }

        Err(vrcx_0_application_core::Error::Custom(format!(
            "File access denied for '{}'. Select the folder first or use an application/VRChat data path.",
            requested.display()
        )).into())
    }

    pub(crate) fn is_external_screenshot(&self, path: &Path) -> bool {
        let canonical = normalize_existing_or_creatable(path).ok();
        self.is_external_screenshot_path(path, canonical.as_deref().unwrap_or(path))
    }

    fn is_external_screenshot_path(&self, path: &Path, canonical: &Path) -> bool {
        self.screenshot_directories
            .as_ref()
            .is_some_and(|directories| directories.is_external_path(path, canonical))
    }

    pub(crate) fn is_known_root_path(&self, path: &Path, app_paths: &AppPaths) -> bool {
        path.canonicalize()
            .is_ok_and(|path| self.is_under_known_read_root(&path, app_paths))
    }

    fn is_under_known_read_root(&self, path: &Path, app_paths: &AppPaths) -> bool {
        self.is_under_known_write_root(path, app_paths)
            || self
                .screenshot_directories
                .as_ref()
                .is_some_and(|directories| directories.is_external_read_path(path))
    }

    fn is_under_known_write_root(&self, path: &Path, app_paths: &AppPaths) -> bool {
        known_roots(app_paths)
            .into_iter()
            .chain(
                self.screenshot_directories
                    .as_ref()
                    .map(|directories| PathBuf::from(directories.primary())),
            )
            .filter(|root| !root.as_os_str().is_empty())
            .filter_map(|root| normalize_existing_or_creatable(&root).ok())
            .any(|root| path_starts_with(path, &root))
    }

    fn is_registered(&self, requested: &Path) -> bool {
        let Ok(registered) = self.registered_paths.lock() else {
            return false;
        };

        registered
            .iter()
            .any(|allowed| requested == allowed || requested.starts_with(allowed))
    }
}

pub fn ensure_vrchat_launch_path_allowed(
    _file_access: &HostFileAccess,
    _app_paths: &AppPaths,
    path: &str,
) -> Result<String> {
    let root = normalize_vrchat_launch_root(path)?;
    let launch_file = if cfg!(target_os = "linux") {
        root.join("steam.sh")
    } else if cfg!(target_os = "macos") {
        root.join("VRChat.exe")
    } else {
        root.join("launch.exe")
    };
    if !is_supported_vrchat_launch_file(&launch_file) {
        return Err(vrcx_0_application_core::Error::Custom(
            "VRChat launch path does not contain a supported launcher.".into(),
        )
        .into());
    }

    Ok(root.to_string_lossy().into_owned())
}

fn is_supported_vrchat_launch_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|meta| meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

fn normalize_vrchat_launch_root(path: &str) -> Result<PathBuf> {
    let path = PathBuf::from(path.trim());
    if path.as_os_str().is_empty() {
        return Err(
            vrcx_0_application_core::Error::Custom("VRChat launch path is empty.".into()).into(),
        );
    }
    let is_launcher_file_name = |name: &str| {
        if cfg!(target_os = "linux") {
            name == "steam.sh"
        } else if cfg!(target_os = "macos") {
            name.eq_ignore_ascii_case("VRChat.exe")
        } else {
            name.eq_ignore_ascii_case("launch.exe")
        }
    };
    let root = if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(is_launcher_file_name)
    {
        path.parent().map(Path::to_path_buf).ok_or_else(|| {
            vrcx_0_application_core::Error::Custom("VRChat launch path has no parent.".into())
        })?
    } else {
        path
    };
    root.canonicalize().map_err(|error| {
        vrcx_0_application_core::Error::Custom(format!(
            "VRChat launch path is not accessible: {error}"
        ))
        .into()
    })
}

fn canonicalize_existing(path: &Path) -> std::io::Result<PathBuf> {
    path.canonicalize()
}

fn known_roots(app_paths: &AppPaths) -> Vec<PathBuf> {
    vec![
        app_paths.app_data.clone(),
        app_paths.image_cache.clone(),
        app_paths.screenshot_thumbs.clone(),
        vrcx_0_host_desktop::vrchat_paths::vrchat_app_data(),
        PathBuf::from(vrcx_0_host_desktop::vrchat_paths::vrchat_cache_location()),
        PathBuf::from(vrcx_0_host_desktop::vrchat_paths::vrchat_screenshots_location()),
    ]
}

fn normalize_existing_or_creatable(path: &Path) -> std::io::Result<PathBuf> {
    if path.exists() {
        return path.canonicalize();
    }

    if path.components().any(|component| {
        matches!(
            component,
            std::path::Component::ParentDir
                | std::path::Component::Prefix(_)
                | std::path::Component::RootDir
        )
    }) && !path.is_absolute()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "relative parent paths are not allowed",
        ));
    }

    let mut suffix = Vec::new();
    let mut current = path;
    while !current.exists() {
        let Some(name) = current.file_name() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no existing parent directory",
            ));
        };
        suffix.push(name.to_owned());
        current = current.parent().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "no existing parent directory")
        })?;
    }

    let mut normalized = current.canonicalize()?;
    for component in suffix.into_iter().rev() {
        normalized.push(component);
    }
    Ok(normalized)
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(name: &str) -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path =
                std::env::temp_dir().join(format!("vrcx-0-{name}-{}-{nonce}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn persisted_launch_exe_path_does_not_require_registered_file_access() {
        let dir = TestDir::new("host-file-access-launch-path");
        let app_data = dir.path.join("app-data");
        let vrchat_root = dir.path.join("steamapps").join("common").join("VRChat");
        std::fs::create_dir_all(&app_data).unwrap();
        std::fs::create_dir_all(&vrchat_root).unwrap();
        std::fs::write(vrchat_root.join("launch.exe"), b"").unwrap();

        let path = ensure_vrchat_launch_path_allowed(
            &HostFileAccess::new(),
            &AppPaths::from_app_data(app_data),
            &vrchat_root.join("launch.exe").to_string_lossy(),
        )
        .unwrap();

        assert_eq!(PathBuf::from(path), vrchat_root.canonicalize().unwrap());
    }

    #[test]
    fn external_screenshot_directory_grants_read_access_even_when_write_is_registered() {
        use vrcx_0_application_core::MemoryConfigStore;
        use vrcx_0_core::screenshots::ScreenshotExternalDirectoryChange;

        let dir = TestDir::new("external-screenshot-access");
        let primary = dir.path.join("photos");
        let nested = primary.join("child");
        let archive = dir.path.join("archive");
        let archive_child = archive.join("child");
        let app_paths = AppPaths::from_app_data(dir.path.join("appData"));
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::create_dir_all(&archive_child).unwrap();
        let config = Arc::new(MemoryConfigStore::default());
        let primary_path = primary.to_string_lossy().into_owned();
        let directories = ScreenshotDirectories::new(primary_path.clone(), config.clone()).unwrap();

        for path in [&dir.path, &primary, &nested] {
            assert_eq!(
                directories.add(path).unwrap(),
                ScreenshotExternalDirectoryChange::Overlaps
            );
        }
        assert_eq!(
            directories.add(&archive).unwrap(),
            ScreenshotExternalDirectoryChange::Updated
        );
        assert_eq!(
            directories.add(&archive_child).unwrap(),
            ScreenshotExternalDirectoryChange::Overlaps
        );

        let restored = ScreenshotDirectories::new(primary_path, config).unwrap();
        let access = HostFileAccess::with_screenshot_directories(restored);
        let local = primary.join("VRChat_local.png");
        let external = archive_child.join("VRChat_archive.png");
        std::fs::write(&local, b"local").unwrap();
        std::fs::write(&external, b"archive").unwrap();
        access.register_path(&archive);
        assert!(access.ensure_read_allowed(&external, &app_paths).is_ok());
        assert!(access.is_known_root_path(&external, &app_paths));
        assert!(access.ensure_write_allowed(&external, &app_paths).is_err());
        assert!(access
            .ensure_write_allowed(archive_child.join("new.png"), &app_paths)
            .is_err());
        assert!(access.ensure_write_allowed(local, &app_paths).is_ok());
    }
}

#[cfg(all(test, target_os = "macos"))]
mod macos_tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(name: &str) -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path =
                std::env::temp_dir().join(format!("vrcx-0-{name}-{}-{nonce}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn macos_launch_path_allows_only_executable_vrchat_launcher_shim() {
        let dir = TestDir::new("host-file-access-macos-launch-path");
        let app_data = dir.path.join("app-data");
        let sdk_dir = dir.path.join("vrchat-sdk");
        let app_bundle = dir.path.join("Arbitrary.app");
        let arbitrary_bin = dir.path.join("arbitrary-tool");
        let non_exec_dir = dir.path.join("windows-game");
        std::fs::create_dir_all(&app_data).unwrap();
        std::fs::create_dir_all(&sdk_dir).unwrap();
        std::fs::create_dir_all(&app_bundle).unwrap();
        std::fs::create_dir_all(&non_exec_dir).unwrap();

        let shim = sdk_dir.join("VRChat.exe");
        std::fs::write(&shim, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();

        std::fs::write(&arbitrary_bin, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&arbitrary_bin, std::fs::Permissions::from_mode(0o755)).unwrap();

        let non_exec_exe = non_exec_dir.join("VRChat.exe");
        std::fs::write(&non_exec_exe, b"MZ").unwrap();
        std::fs::set_permissions(&non_exec_exe, std::fs::Permissions::from_mode(0o644)).unwrap();

        let access = HostFileAccess::new();
        let app_paths = AppPaths::from_app_data(app_data);

        let canonical_sdk = sdk_dir.canonicalize().unwrap();
        assert_eq!(
            PathBuf::from(
                ensure_vrchat_launch_path_allowed(&access, &app_paths, &shim.to_string_lossy())
                    .unwrap()
            ),
            canonical_sdk
        );
        assert_eq!(
            PathBuf::from(
                ensure_vrchat_launch_path_allowed(&access, &app_paths, &sdk_dir.to_string_lossy())
                    .unwrap()
            ),
            canonical_sdk
        );
        assert!(ensure_vrchat_launch_path_allowed(
            &access,
            &app_paths,
            &app_bundle.to_string_lossy()
        )
        .is_err());
        assert!(ensure_vrchat_launch_path_allowed(
            &access,
            &app_paths,
            &arbitrary_bin.to_string_lossy()
        )
        .is_err());
        assert!(ensure_vrchat_launch_path_allowed(
            &access,
            &app_paths,
            &non_exec_exe.to_string_lossy()
        )
        .is_err());
    }
}
