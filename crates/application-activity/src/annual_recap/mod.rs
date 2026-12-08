mod model;
mod moments;
mod pages;
mod rhythm;
#[cfg(test)]
mod tests;
mod wash;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use vrcx_0_application_core::{Error, Result};
use vrcx_0_contracts::activity_page::{
    ActivityCompanionOrder, ActivityLocationSpan, ActivityPageBuildInput,
};
use vrcx_0_contracts::annual_recap::{
    AnnualRecapCompanion, AnnualRecapDay, AnnualRecapFirstMet, AnnualRecapFriendAdd,
    AnnualRecapFriendCount, AnnualRecapFriendLog, AnnualRecapGroupVisit, AnnualRecapHighlightDay,
    AnnualRecapInput, AnnualRecapMoments, AnnualRecapMonthPhoto, AnnualRecapPeople,
    AnnualRecapPerson, AnnualRecapPhoto, AnnualRecapPhotoWorld, AnnualRecapPresence,
    AnnualRecapScreenshotWindow, AnnualRecapVideoPlay, AnnualRecapView, AnnualRecapWorld,
    AnnualRecapWorlds, CachedAnnualRecap,
};
use vrcx_0_core::OwnerId;

use vrcx_0_contracts::social_aggregates::{
    CopresenceAudience, CopresenceGroupBy, CopresenceOrderBy, CopresenceSummaryInput, TimeWindow,
};

use crate::activity_page::{activity_iso_from_ms, activity_page_view_build, ActivityPageStore};
use model::{
    busiest_photo_days, daily_minutes, day_starts, first_visit, local_month_start_ms,
    local_year_start_ms, longest_streak, merge_intervals, photo_months, pick_highlight_day,
    reel_picks, room_split, world_at, world_wall, DAY_MS, MINUTE_MS,
};

const RECAP_YEARS: &[(i32, i64)] = &[(2026, 2)];
const COMPANION_LIMIT: usize = 5;
const NEW_FRIEND_LIMIT: usize = 40;
const TOP_WORLD_LIMIT: usize = 5;
const WORLD_WALL_LIMIT: usize = 64;
const HIGHLIGHT_PHOTO_LIMIT: i64 = 8;
const MIN_PHOTO_WORLD: i64 = 10;
const MONTH_PHOTO_LIMIT: usize = 3;
const MONTH_PHOTO_SCAN_LIMIT: i64 = 40;
const FIRST_MET_LOG_MARGIN_MS: i64 = 7 * DAY_MS;
const REGULAR_LIMIT: usize = 24;

pub trait AnnualRecapStore {
    fn read_cached_recap(&self, owner: &OwnerId, year: i32) -> Result<Option<CachedAnnualRecap>>;
    fn write_cached_recap(&self, owner: &OwnerId, recap: &CachedAnnualRecap) -> Result<()>;
    fn screenshot_windows(
        &self,
        windows: &[(i64, i64)],
        limit_per_window: i64,
    ) -> Result<Vec<AnnualRecapScreenshotWindow>>;
    fn friend_adds(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> Result<Vec<AnnualRecapFriendAdd>>;
    fn presence(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> Result<Vec<AnnualRecapPresence>>;
    fn video_plays(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> Result<Vec<AnnualRecapVideoPlay>>;
    fn group_visits(
        &self,
        owner: &OwnerId,
        from_ms: i64,
        to_ms: i64,
    ) -> Result<Vec<AnnualRecapGroupVisit>>;
    fn top_photo_world(&self, from_ms: i64, to_ms: i64) -> Result<Option<AnnualRecapPhotoWorld>>;
    fn first_photo(&self, from_ms: i64, to_ms: i64) -> Result<Option<AnnualRecapPhoto>>;
    fn first_meeting(&self, owner: &OwnerId, user_id: &str) -> Result<Option<AnnualRecapFirstMet>>;
    fn presence_log_start(&self, owner: &OwnerId) -> Result<Option<i64>>;
    fn friend_log(&self, owner: &OwnerId, from_ms: i64, to_ms: i64)
        -> Result<AnnualRecapFriendLog>;
    fn home_world_id(&self) -> Option<String>;
    fn former_friend_ids(&self, owner: &OwnerId) -> Result<HashSet<String>>;
    fn favorite_photos(&self, from_ms: i64, to_ms: i64) -> Result<Vec<AnnualRecapPhoto>>;
    fn photo_readable(&self, path: &str) -> bool;
    fn cancelled(&self) -> bool {
        false
    }
}

fn ensure_wanted(recap_store: &impl AnnualRecapStore) -> Result<()> {
    if recap_store.cancelled() {
        return Err(Error::Custom("annual recap build cancelled".into()));
    }
    Ok(())
}

fn payload_version(year: i32) -> Option<i64> {
    RECAP_YEARS
        .iter()
        .find(|(listed, _)| *listed == year)
        .map(|(_, version)| *version)
}

pub fn annual_recap_payload_is_current(year: i32, payload_version: i64) -> bool {
    self::payload_version(year) == Some(payload_version)
}

pub fn annual_recap_reuses_snapshot(
    input: &AnnualRecapInput,
    year: i32,
    cached: &CachedAnnualRecap,
) -> bool {
    !input.regenerate && annual_recap_payload_is_current(year, cached.payload_version)
}

pub fn annual_recap_year(input: &AnnualRecapInput) -> Option<i32> {
    let offset_ms = input.utc_offset_minutes * MINUTE_MS;
    RECAP_YEARS
        .iter()
        .map(|(year, _)| *year)
        .filter(|year| {
            local_year_start_ms(*year, offset_ms).is_some_and(|start| input.now_ms > start)
        })
        .max()
}

fn recap_in_season(year: i32, now_ms: i64, offset_ms: i64) -> bool {
    local_month_start_ms(year + 1, 1, offset_ms).is_some_and(|end| now_ms < end)
}

pub fn annual_recap_view_build(
    page_store: &impl ActivityPageStore,
    recap_store: &impl AnnualRecapStore,
    input: AnnualRecapInput,
) -> Result<Option<AnnualRecapView>> {
    if input.owner_user_id.as_str().trim().is_empty() {
        return Err(Error::Custom("annual recap needs an owner".into()));
    }
    let Some(year) = annual_recap_year(&input) else {
        return Ok(None);
    };
    let offset_ms = input.utc_offset_minutes * MINUTE_MS;
    let (Some(from_ms), Some(year_end_ms)) = (
        local_year_start_ms(year, offset_ms),
        local_year_start_ms(year + 1, offset_ms),
    ) else {
        return Err(Error::Custom(format!("invalid recap year {year}")));
    };
    let owner = &input.owner_user_id;
    let cached = recap_store.read_cached_recap(owner, year)?;
    let notified = cached.as_ref().is_some_and(|cached| cached.view.notified);
    let cached = cached.filter(|cached| annual_recap_reuses_snapshot(&input, year, cached));
    let view = match cached {
        Some(cached) => Some(cached.view),
        None => {
            let view = build_fresh(page_store, recap_store, &input, year, from_ms, year_end_ms)?
                .map(|mut view| {
                    view.pages = pages::recap_pages(&view);
                    view
                });
            if let (Some(view), Some(payload_version)) = (&view, payload_version(year)) {
                recap_store.write_cached_recap(
                    owner,
                    &CachedAnnualRecap {
                        view: view.clone(),
                        payload_version,
                    },
                )?;
            }
            view
        }
    };
    let Some(mut view) = view else {
        return Ok(None);
    };
    view.notified = notified;
    view.announce = recap_in_season(year, input.now_ms, offset_ms);
    view.favorite_photos = recap_store.favorite_photos(view.from_ms, view.to_ms)?;
    wash::hide_former_friends(&mut view, &recap_store.former_friend_ids(owner)?);
    wash::hide_unreadable_photos(&mut view, |path| recap_store.photo_readable(path));
    view.people.new_friend_people.truncate(NEW_FRIEND_LIMIT);
    pages::keep_present_pages(&mut view);
    Ok(Some(view))
}

fn day_photos(
    recap_store: &impl AnnualRecapStore,
    day_start: i64,
    to_ms: i64,
    limit: i64,
) -> Result<Vec<AnnualRecapPhoto>> {
    Ok(recap_store
        .screenshot_windows(&[(day_start, (day_start + DAY_MS).min(to_ms))], limit)?
        .into_iter()
        .next()
        .map(|window| window.photos)
        .unwrap_or_default())
}

fn parse_coverage_start(value: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|date| date.timestamp_millis())
        .filter(|ms| *ms > 0)
}

fn build_fresh(
    page_store: &impl ActivityPageStore,
    recap_store: &impl AnnualRecapStore,
    input: &AnnualRecapInput,
    year: i32,
    from_ms: i64,
    year_end_ms: i64,
) -> Result<Option<AnnualRecapView>> {
    let owner = &input.owner_user_id;
    let to_ms = input.now_ms.min(year_end_ms);
    let offset_ms = input.utc_offset_minutes * MINUTE_MS;
    let starts = day_starts(from_ms, to_ms);
    let spans = page_store.read_instance_spans(owner, Some(from_ms - DAY_MS), to_ms)?;
    if !spans
        .iter()
        .any(|span| span.end_ms > from_ms && span.start_ms < to_ms)
    {
        return Ok(None);
    }
    let page = activity_page_view_build(
        page_store,
        ActivityPageBuildInput {
            owner_user_id: owner.clone(),
            range_days: starts.len() as i64,
            utc_offset_minutes: input.utc_offset_minutes,
            now_ms: input.now_ms,
            window_to_ms: Some(to_ms),
            companion_order: ActivityCompanionOrder::Minutes,
            force_refresh: false,
        },
    )?;
    if page.summary.total_minutes <= 0 {
        return Ok(None);
    }
    ensure_wanted(recap_store)?;

    let intervals = merge_intervals(&spans);
    let windows: Vec<(i64, i64)> = starts
        .iter()
        .map(|start| (*start, (*start + DAY_MS).min(to_ms)))
        .collect();
    let screenshots = recap_store.screenshot_windows(&windows, 0)?;
    ensure_wanted(recap_store)?;
    let minutes = daily_minutes(&intervals, from_ms, starts.len());
    let days: Vec<AnnualRecapDay> = starts
        .iter()
        .enumerate()
        .map(|(index, start)| AnnualRecapDay {
            start_ms: *start,
            minutes: minutes[index],
            screenshot_count: screenshots.get(index).map_or(0, |window| window.total),
        })
        .collect();

    let coverage_start_ms = parse_coverage_start(&page.coverage.first_source_at);
    let covers_whole_year = coverage_start_ms.is_some_and(|start| start < from_ms);

    let highlight_day = match pick_highlight_day(&days) {
        Some(day) => {
            let photos = if day.screenshot_count > 0 {
                day_photos(recap_store, day.start_ms, to_ms, HIGHLIGHT_PHOTO_LIMIT)?
            } else {
                Vec::new()
            };
            Some(AnnualRecapHighlightDay {
                start_ms: day.start_ms,
                photos,
            })
        }
        None => None,
    };

    let home_world_id = recap_store.home_world_id().unwrap_or_default();
    let away_spans: Vec<ActivityLocationSpan> = spans
        .iter()
        .filter(|span| home_world_id.is_empty() || span.world_id != home_world_id)
        .cloned()
        .collect();
    let top: Vec<AnnualRecapWorld> = page
        .worlds
        .top
        .iter()
        .filter(|row| home_world_id.is_empty() || row.world_id != home_world_id)
        .take(TOP_WORLD_LIMIT)
        .map(|row| AnnualRecapWorld {
            world_id: row.world_id.clone(),
            world_name: row.world_name.clone(),
            minutes: row.minutes,
            visit_count: row.visit_count,
        })
        .collect();
    let total_screenshots = screenshots.iter().map(|window| window.total).sum();
    let picks = reel_picks(&days, year, offset_ms);
    let mut reel_days: BTreeMap<usize, Vec<AnnualRecapPhoto>> = BTreeMap::new();
    for pick in &picks {
        if reel_days.contains_key(&pick.day) {
            continue;
        }
        let limit = picks
            .iter()
            .filter(|other| other.day == pick.day)
            .map(|other| other.offset + 1)
            .max()
            .unwrap_or(1);
        let photos = day_photos(recap_store, days[pick.day].start_ms, to_ms, limit)?;
        reel_days.insert(pick.day, photos);
    }
    let photo_reel = picks
        .iter()
        .filter_map(|pick| {
            let photo = reel_days.get(&pick.day)?.get(pick.offset as usize)?;
            Some(AnnualRecapMonthPhoto {
                month: pick.month,
                path: photo.path.clone(),
                player_ids: photo.player_ids.clone(),
                taken_ms: photo.taken_ms,
                world: photo
                    .world
                    .clone()
                    .or_else(|| world_at(&spans, photo.taken_ms)),
            })
        })
        .collect();
    let mut photo_months = photo_months(&days, year, offset_ms);
    if let Some(months) = photo_months.as_mut() {
        for day in busiest_photo_days(
            &days,
            year,
            offset_ms,
            months.busiest as usize,
            MONTH_PHOTO_LIMIT,
        ) {
            let middle = (days[day].screenshot_count / 2).min(MONTH_PHOTO_SCAN_LIMIT - 1);
            let photo = day_photos(recap_store, days[day].start_ms, to_ms, middle + 1)?
                .into_iter()
                .nth(middle as usize);
            if let Some(mut photo) = photo {
                photo.world = photo.world.or_else(|| world_at(&spans, photo.taken_ms));
                months.photos.push(photo);
            }
        }
    }
    ensure_wanted(recap_store)?;
    let friend_adds = recap_store.friend_adds(owner, from_ms, to_ms)?;
    let presence = recap_store.presence(owner, from_ms, to_ms + DAY_MS)?;
    let companions: Vec<AnnualRecapCompanion> = page
        .people
        .companions
        .iter()
        .take(COMPANION_LIMIT)
        .map(|row| AnnualRecapCompanion {
            user_id: row.user_id.clone(),
            display_name: row.display_name.clone(),
            minutes: row.minutes,
            co_days: row.co_days,
        })
        .collect();
    let frequent: Vec<AnnualRecapCompanion> = page_store
        .copresence_summary(CopresenceSummaryInput {
            time_window: TimeWindow {
                from: Some(activity_iso_from_ms(from_ms)),
                to: Some(activity_iso_from_ms(to_ms)),
            },
            group_by: CopresenceGroupBy::Friend,
            order_by: CopresenceOrderBy::CoDays,
            min_minutes: None,
            limit: Some(COMPANION_LIMIT as i64),
            owner_user_id: Some(owner.clone()),
            audience: CopresenceAudience::Friends,
            utc_offset_minutes: Some(input.utc_offset_minutes),
            world_id: None,
            target_user_id: None,
        })?
        .rows
        .into_iter()
        .map(|row| AnnualRecapCompanion {
            user_id: row.user_id,
            display_name: row.display_name,
            minutes: row.total_minutes,
            co_days: i64::try_from(row.co_days).unwrap_or(i64::MAX),
        })
        .collect();
    let lead_companion = companions.first().map(|companion| AnnualRecapPerson {
        user_id: companion.user_id.clone(),
        display_name: companion.display_name.clone(),
    });
    let first_met = match &lead_companion {
        Some(person) => {
            let log_start = recap_store.presence_log_start(owner)?;
            recap_store
                .first_meeting(owner, &person.user_id)?
                .filter(|met| {
                    log_start.is_some_and(|start| met.at_ms >= start + FIRST_MET_LOG_MARGIN_MS)
                })
        }
        None => None,
    };
    ensure_wanted(recap_store)?;
    let friend_log = recap_store.friend_log(owner, from_ms, to_ms)?;
    let earlier_world_ids = if covers_whole_year {
        page_store.world_ids_before(owner, from_ms)?
    } else {
        BTreeSet::new()
    };
    let longest_stay = moments::longest_stay(&away_spans, from_ms, to_ms);
    let duo_day = moments::duo_day(&spans, &intervals, &presence, from_ms, to_ms).filter(|duo| {
        longest_stay.as_ref().is_some_and(|stay| {
            duo.start_ms < stay.start_ms + stay.minutes * MINUTE_MS
                && stay.start_ms < duo.start_ms + DAY_MS
        })
    });
    let moments = AnnualRecapMoments {
        world_day: moments::world_day(&spans, from_ms, to_ms),
        crowded_day: moments::crowded_day(&presence, from_ms, to_ms),
        longest_stay,
        late_night: moments::late_night(&spans, from_ms, to_ms, offset_ms),
        duo_day,
        discovery: covers_whole_year
            .then(|| moments::discovery(&away_spans, &earlier_world_ids, from_ms, to_ms))
            .flatten(),
        comeback: moments::comeback(&days, &away_spans),
        world_return: moments::world_return(&away_spans, from_ms, to_ms),
        reunion: moments::reunion(&spans, &presence, from_ms, to_ms),
        companion_day: lead_companion.as_ref().and_then(|person| {
            moments::companion_day(person, &spans, &presence, &friend_adds, from_ms, to_ms)
        }),
        friend_burst: moments::friend_burst(&friend_adds, &spans, &presence, from_ms, to_ms),
        gatherings: moments::gatherings(
            &recap_store.group_visits(owner, from_ms, to_ms)?,
            from_ms,
            to_ms,
            offset_ms,
        ),
        photo_world: recap_store
            .top_photo_world(from_ms, to_ms)?
            .filter(|photo_world| photo_world.count >= MIN_PHOTO_WORLD),
    };
    let videos = moments::videos(
        &recap_store.video_plays(owner, from_ms, to_ms)?,
        from_ms,
        to_ms,
    );
    let last_year_minutes = match (local_year_start_ms(year - 1, offset_ms), coverage_start_ms) {
        (Some(last_from), Some(coverage)) if coverage < last_from => {
            let last_to = last_from + (to_ms - from_ms);
            let last_spans = page_store.read_instance_spans(owner, Some(last_from), last_to)?;
            Some(
                merge_intervals(&last_spans)
                    .iter()
                    .map(|(start, end)| (end.min(&last_to) - start.max(&last_from)).max(0))
                    .sum::<i64>()
                    / MINUTE_MS,
            )
        }
        _ => None,
    };
    ensure_wanted(recap_store)?;
    let sessions = rhythm::play_sessions(&intervals);
    let first_photo = recap_store.first_photo(from_ms, to_ms)?.map(|mut photo| {
        if photo.world.is_none() {
            photo.world = world_at(&spans, photo.taken_ms);
        }
        photo
    });

    let view = AnnualRecapView {
        year,
        from_ms,
        to_ms,
        coverage_start_ms,
        covers_whole_year,
        total_minutes: page.summary.total_minutes,
        active_days: page.summary.active_days,
        until_ms: from_ms + page.summary.total_minutes * MINUTE_MS,
        longest_streak: longest_streak(&days),
        worlds: AnnualRecapWorlds {
            distinct_count: page.worlds.distinct_count,
            top,
            wall: world_wall(&spans, from_ms, to_ms, WORLD_WALL_LIMIT),
            shift: match (
                local_month_start_ms(year, 3, offset_ms),
                local_month_start_ms(year, 9, offset_ms),
            ) {
                (Some(april), Some(october)) if to_ms > october => {
                    moments::world_shift(&away_spans, (from_ms, april), (october, to_ms))
                }
                _ => None,
            },
        },
        people: AnnualRecapPeople {
            encountered: page.people.encountered_count,
            new_faces: covers_whole_year.then_some(page.people.new_face_count),
            new_friends: friend_adds.len() as i64,
            new_friend_people: friend_adds.into_iter().map(|add| add.person).collect(),
            companions,
            frequent,
            regulars: moments::regulars(&presence, from_ms, to_ms, REGULAR_LIMIT),
            first_met,
            friend_count: AnnualRecapFriendCount {
                year_start: covers_whole_year
                    .then(|| friend_log.current - friend_log.added + friend_log.removed),
                year_end: friend_log.current,
            },
        },
        highlight_day,
        new_year: first_visit(&spans, from_ms, to_ms),
        rooms: room_split(&page.access_split),
        last_year_minutes,
        start_hour: rhythm::steady_start_hour(&sessions, from_ms, to_ms, offset_ms),
        clock: rhythm::clock(&intervals, from_ms, to_ms, offset_ms),
        quarters: rhythm::quarters(
            &intervals,
            coverage_start_ms,
            year,
            from_ms,
            to_ms,
            offset_ms,
        ),
        first_photo,
        total_screenshots,
        photo_months,
        photo_reel,
        favorite_photos: Vec::new(),
        videos,
        moments,
        pages: Vec::new(),
        days,
        built_at: page.built_at,
        notified: false,
        announce: false,
    };
    Ok(Some(view))
}
