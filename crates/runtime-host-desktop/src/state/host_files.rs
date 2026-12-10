use vrcx_0_composition::Result;

use super::DesktopRuntimeHostState;

impl DesktopRuntimeHostState {
    pub fn register_host_file_access(&self, path: impl AsRef<std::path::Path>) {
        self.desktop.host_file_access.register_path(path);
    }

    pub fn ensure_host_read_allowed(&self, path: impl AsRef<std::path::Path>) -> Result<()> {
        self.desktop
            .host_file_access
            .ensure_read_allowed(path, self.runtime.paths())
    }

    pub fn is_known_runtime_root_path(&self, path: impl AsRef<std::path::Path>) -> bool {
        self.desktop
            .host_file_access
            .is_known_root_path(path.as_ref(), self.runtime.paths())
    }

    pub fn screenshot_image_content_type(&self, path: &std::path::Path) -> Option<&'static str> {
        vrcx_0_outbound_adapters::screenshots::screenshot_image_content_type(path)
    }

    pub fn is_screenshot_thumbnail_path(&self, path: impl AsRef<std::path::Path>) -> bool {
        vrcx_0_platform::path_utils::is_path_inside_directory(
            path.as_ref(),
            &self.runtime.paths().screenshot_thumbs,
        )
    }

    pub fn app_data_path(&self) -> &std::path::Path {
        &self.runtime.paths().app_data
    }

    pub fn start_screenshot_library_scan(
        &self,
        force: bool,
    ) -> vrcx_0_core::screenshots::ScreenshotLibraryScanStatus {
        self.screenshots
            .start_scan(self.runtime.desktop_assembly().tasks(), force)
    }

    pub fn screenshot_external_directories(
        &self,
    ) -> Vec<vrcx_0_core::screenshots::ScreenshotExternalDirectory> {
        self.screenshots
            .external_directories(self.runtime.desktop_assembly().tasks())
    }

    pub fn add_screenshot_external_directory(
        &self,
        path: &std::path::Path,
    ) -> Result<vrcx_0_core::screenshots::ScreenshotExternalDirectoryChange> {
        self.screenshots
            .add_external_directory(path, self.runtime.desktop_assembly().tasks())
    }

    pub fn remove_screenshot_external_directory(
        &self,
        path: &str,
    ) -> Result<vrcx_0_core::screenshots::ScreenshotExternalDirectoryChange> {
        self.screenshots
            .remove_external_directory(path, self.runtime.desktop_assembly().tasks())
    }

    pub fn append_error_log(&self, entry: &str) {
        vrcx_0_platform::error_log::append_error_log_entry(&self.runtime.paths().app_data, entry);
    }
}
