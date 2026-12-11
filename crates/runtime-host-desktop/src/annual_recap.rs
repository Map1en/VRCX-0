use std::cell::OnceCell;
use std::collections::HashSet;
use std::path::Path;

use vrcx_0_application_activity::annual_recap::{
    annual_recap_reuses_snapshot, annual_recap_view_build, annual_recap_year, AnnualRecapStore,
};
use vrcx_0_contracts::annual_recap::{
    AnnualRecapFirstMet, AnnualRecapFriendAdd, AnnualRecapFriendLog, AnnualRecapGroupVisit,
    AnnualRecapInput, AnnualRecapPhoto, AnnualRecapPhotoWorld, AnnualRecapPlace,
    AnnualRecapPresence, AnnualRecapScreenshotWindow, AnnualRecapVideoPlay, AnnualRecapView,
    CachedAnnualRecap,
};
use vrcx_0_core::screenshots::{ScreenshotLibraryImage, ScreenshotTimeWindow};
use vrcx_0_core::OwnerId;
use vrcx_0_host_desktop::host_capabilities::{require_host_capability, HostCapability};
use vrcx_0_outbound_adapters::{screenshots::path_starts_with, LocalActivityPageStore};
use vrcx_0_persistence::{annual_recap, DatabaseService};

use crate::local_data::LocalDataRuntime;
use crate::screenshot::DesktopScreenshotRuntime;
use crate::Result;

struct DesktopAnnualRecapStore<'a> {
    db: &'a DatabaseService,
    screenshots: Option<&'a DesktopScreenshotRuntime>,
    screenshot_roots: OnceCell<Vec<String>>,
    owner: &'a OwnerId,
    home_world_id: Option<String>,
    friend_ids: Option<HashSet<String>>,
    cancelled: &'a dyn Fn() -> bool,
}

impl DesktopAnnualRecapStore<'_> {
    fn reachable_screenshot_roots(&self, screenshots: &DesktopScreenshotRuntime) -> &[String] {
        self.screenshot_roots.get_or_init(|| {
            let directories = screenshots.directories();
            std::iter::once(directories.primary().to_owned())
                .chain(
                    directories
                        .external()
                        .into_iter()
                        .filter(|directory| directory.online && !directory.overlaps_primary)
                        .map(|directory| directory.path),
                )
                .collect()
        })
    }
}

fn taken_ms(image: &ScreenshotLibraryImage) -> i64 {
    if image.captured_at_ms > 0 {
        image.captured_at_ms
    } else {
        image.created_at.unwrap_or(image.modified_at)
    }
}

fn taken_by(image: &ScreenshotLibraryImage, owner: &OwnerId) -> bool {
    image.metadata.as_ref().is_none_or(|metadata| {
        metadata.author.id.is_empty() || metadata.author.id == owner.as_str()
    })
}

fn player_ids(image: &ScreenshotLibraryImage, owner: &OwnerId) -> Vec<String> {
    image
        .metadata
        .as_ref()
        .map(|metadata| {
            metadata
                .players
                .iter()
                .filter(|player| !player.id.is_empty() && player.id != owner.as_str())
                .map(|player| player.id.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn recap_photo(image: ScreenshotLibraryImage, owner: &OwnerId) -> AnnualRecapPhoto {
    AnnualRecapPhoto {
        player_ids: player_ids(&image, owner),
        taken_ms: taken_ms(&image),
        world: image
            .world_id
            .filter(|id| !id.is_empty())
            .map(|world_id| AnnualRecapPlace {
                world_id,
                world_name: image.world_name.unwrap_or_default(),
            }),
        path: image.path,
    }
}

fn inclusive_window(from_ms: i64, to_ms: i64) -> ScreenshotTimeWindow {
    ScreenshotTimeWindow {
        from_ms,
        to_ms: to_ms - 1,
    }
}

fn iso_from_ms(ms: i64) -> String {
    vrcx_0_core::time::iso_millis(chrono::DateTime::from_timestamp_millis(ms).unwrap_or_default())
}

impl AnnualRecapStore for DesktopAnnualRecapStore<'_> {
    fn cancelled(&self) -> bool {
        (self.cancelled)()
    }

    fn read_cached_recap(
        &self,
        owner: &OwnerId,
        year: i32,
    ) -> vrcx_0_application_core::Result<Option<CachedAnnualRecap>> {
        Ok(annual_recap::read_cached_recap(self.db, owner, year)?)
    }

    fn write_cached_recap(
        &self,
        owner: &OwnerId,
        recap: &CachedAnnualRecap,
    ) -> vrcx_0_application_core::Result<()> {
        Ok(annual_recap::write_cached_recap(self.db, owner, recap)?)
    }

    fn screenshot_windows(
        &self,
        windows: &[(i64, i64)],
        limit_per_window: i64,
    ) -> vrcx_0_application_core::Result<Vec<AnnualRecapScreenshotWindow>> {
        let Some(screenshots) = self.screenshots else {
            return Ok(vec![AnnualRecapScreenshotWindow::default(); windows.len()]);
        };
        let windows: Vec<ScreenshotTimeWindow> = windows
            .iter()
            .map(|(from_ms, to_ms)| inclusive_window(*from_ms, *to_ms))
            .collect();
        Ok(screenshots
            .recap_screenshots_in_windows(
                self.reachable_screenshot_roots(screenshots),
                &windows,
                limit_per_window,
                self.owner.as_str(),
            )
            .map_err(|error| vrcx_0_application_core::Error::Custom(error.to_string()))?
            .into_iter()
            .map(|window| AnnualRecapScreenshotWindow {
                total: window.total,
                photos: window
                    .images
                    .into_iter()
                    .map(|image| recap_photo(image, self.owner))
                    .collect(),
            })
            .collect())
    }

    fn friend_adds(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> vrcx_0_application_core::Result<Vec<AnnualRecapFriendAdd>> {
        Ok(annual_recap::list_friend_adds(
            self.db,
            owner,
            &iso_from_ms(from_ms),
            &iso_from_ms(to_ms),
        )?)
    }

    fn presence(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> vrcx_0_application_core::Result<Vec<AnnualRecapPresence>> {
        Ok(annual_recap::list_presence(
            self.db,
            owner,
            &iso_from_ms(from_ms),
            &iso_from_ms(to_ms),
        )?)
    }

    fn video_plays(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> vrcx_0_application_core::Result<Vec<AnnualRecapVideoPlay>> {
        Ok(annual_recap::list_video_plays(
            self.db,
            owner,
            &iso_from_ms(from_ms),
            &iso_from_ms(to_ms),
        )?)
    }

    fn group_visits(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> vrcx_0_application_core::Result<Vec<AnnualRecapGroupVisit>> {
        Ok(annual_recap::list_group_visits(
            self.db,
            owner,
            &iso_from_ms(from_ms),
            &iso_from_ms(to_ms),
        )?)
    }

    fn top_photo_world(
        &self,
        from_ms: i64,
        to_ms: i64,
    ) -> vrcx_0_application_core::Result<Option<AnnualRecapPhotoWorld>> {
        let Some(screenshots) = self.screenshots else {
            return Ok(None);
        };
        Ok(screenshots
            .top_screenshot_world(
                self.reachable_screenshot_roots(screenshots),
                inclusive_window(from_ms, to_ms),
                self.owner.as_str(),
            )
            .map_err(|error| vrcx_0_application_core::Error::Custom(error.to_string()))?
            .map(|world| AnnualRecapPhotoWorld {
                world: AnnualRecapPlace {
                    world_id: world.world_id,
                    world_name: world.world_name,
                },
                count: world.count,
            }))
    }

    fn first_photo(
        &self,
        from_ms: i64,
        to_ms: i64,
    ) -> vrcx_0_application_core::Result<Option<AnnualRecapPhoto>> {
        let Some(screenshots) = self.screenshots else {
            return Ok(None);
        };
        let first = screenshots
            .recap_screenshots_in_windows(
                self.reachable_screenshot_roots(screenshots),
                &[inclusive_window(from_ms, to_ms)],
                1,
                self.owner.as_str(),
            )
            .map_err(|error| vrcx_0_application_core::Error::Custom(error.to_string()))?
            .into_iter()
            .next()
            .and_then(|window| window.images.into_iter().next());
        Ok(first.map(|image| recap_photo(image, self.owner)))
    }

    fn first_meeting(
        &self,
        owner: &OwnerId,
        user_id: &str,
    ) -> vrcx_0_application_core::Result<Option<AnnualRecapFirstMet>> {
        Ok(annual_recap::first_meeting(self.db, owner, user_id)?)
    }

    fn presence_log_start(&self, owner: &OwnerId) -> vrcx_0_application_core::Result<Option<i64>> {
        Ok(annual_recap::presence_log_start(self.db, owner)?)
    }

    fn home_world_id(&self) -> Option<String> {
        self.home_world_id.clone()
    }

    fn former_friend_ids(
        &self,
        owner: &OwnerId,
    ) -> vrcx_0_application_core::Result<HashSet<String>> {
        let ever = annual_recap::list_ever_friend_ids(self.db, owner)?;
        let current = match &self.friend_ids {
            Some(ids) if !ids.is_empty() => ids.clone(),
            _ => annual_recap::list_current_friend_ids(self.db, owner)?,
        };
        Ok(ever.difference(&current).cloned().collect())
    }

    fn photo_readable(&self, path: &str) -> bool {
        self.screenshots.is_some_and(|screenshots| {
            self.reachable_screenshot_roots(screenshots)
                .iter()
                .any(|root| !root.is_empty() && path_starts_with(Path::new(path), Path::new(root)))
                && std::fs::File::open(path).is_ok()
        })
    }

    fn favorite_photos(
        &self,
        from_ms: i64,
        to_ms: i64,
    ) -> vrcx_0_application_core::Result<Vec<AnnualRecapPhoto>> {
        let Some(screenshots) = self.screenshots else {
            return Ok(Vec::new());
        };
        let mut images: Vec<ScreenshotLibraryImage> = screenshots
            .recap_favorite_images(self.reachable_screenshot_roots(screenshots))
            .map_err(|error| vrcx_0_application_core::Error::Custom(error.to_string()))?
            .into_iter()
            .filter(|image| {
                image.file_name.to_ascii_lowercase().starts_with("vrchat_")
                    && (from_ms..to_ms).contains(&taken_ms(image))
                    && taken_by(image, self.owner)
            })
            .collect();
        images.sort_by_key(taken_ms);
        Ok(images
            .into_iter()
            .map(|image| recap_photo(image, self.owner))
            .collect())
    }

    fn friend_log(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> vrcx_0_application_core::Result<AnnualRecapFriendLog> {
        Ok(annual_recap::friend_log(
            self.db,
            owner,
            &iso_from_ms(from_ms),
            &iso_from_ms(to_ms),
        )?)
    }
}

pub fn annual_recap_view(
    local_data: &LocalDataRuntime,
    screenshots: &DesktopScreenshotRuntime,
    home_world_id: Option<String>,
    friend_ids: Option<HashSet<String>>,
    input: AnnualRecapInput,
    cancelled: &dyn Fn() -> bool,
) -> Result<Option<AnnualRecapView>> {
    let db = local_data.db.as_ref();
    let screenshots = require_host_capability(HostCapability::ScreenshotCache)
        .is_ok()
        .then_some(screenshots);
    let owner = input.owner_user_id.clone();
    Ok(annual_recap_view_build(
        &LocalActivityPageStore::new(db),
        &DesktopAnnualRecapStore {
            db,
            screenshots,
            screenshot_roots: OnceCell::new(),
            owner: &owner,
            home_world_id,
            friend_ids,
            cancelled,
        },
        input,
    )?)
}

pub fn annual_recap_mark_notified(
    local_data: &LocalDataRuntime,
    owner: &OwnerId,
    year: i32,
) -> Result<()> {
    Ok(annual_recap::mark_recap_notified(
        local_data.db.as_ref(),
        owner,
        year,
    )?)
}

pub fn annual_recap_snapshot_exists(
    local_data: &LocalDataRuntime,
    input: &AnnualRecapInput,
) -> Result<bool> {
    let Some(year) = annual_recap_year(input) else {
        return Ok(true);
    };
    Ok(
        annual_recap::read_cached_recap(local_data.db.as_ref(), &input.owner_user_id, year)?
            .is_some_and(|cached| annual_recap_reuses_snapshot(input, year, &cached)),
    )
}
