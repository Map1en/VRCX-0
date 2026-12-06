use vrcx_0_host_desktop::host_capabilities::{require_host_capability, HostCapability};

use crate::{AnnualRecapReadiness, ScreenshotIndex};

use super::DesktopRuntimeHostState;

impl AnnualRecapReadiness for DesktopRuntimeHostState {
    fn database_available(&self) -> bool {
        self.local_data.db.is_main_mode()
    }

    fn screenshot_index(&self) -> ScreenshotIndex {
        if require_host_capability(HostCapability::ScreenshotCache).is_err() {
            return ScreenshotIndex::Settled;
        }
        let status = self.game.screenshot_cache.scan_status();
        if status.running {
            return ScreenshotIndex::Scanning;
        }
        if status.last_scan_at.is_none() {
            self.start_screenshot_library_scan(false);
            return ScreenshotIndex::Scanning;
        }
        if self.screenshots.photos_folder_missing().unwrap_or(false) {
            ScreenshotIndex::Unreachable
        } else {
            ScreenshotIndex::Settled
        }
    }

    fn rescan_screenshots(&self) {
        self.start_screenshot_library_scan(false);
    }
}
