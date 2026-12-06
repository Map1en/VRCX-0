use std::collections::HashMap;

use chrono::NaiveDate;
use vrcx_0_contracts::activity_page::{ActivityLocationSpan, ActivityPageAccessSlice};
use vrcx_0_contracts::annual_recap::{
    AnnualRecapDay, AnnualRecapFirstVisit, AnnualRecapPhotoMonths, AnnualRecapPlace,
    AnnualRecapRooms, AnnualRecapStreak,
};

pub(super) const MINUTE_MS: i64 = 60_000;
pub(super) const HOUR_MS: i64 = 3_600_000;
pub(super) const DAY_MS: i64 = 86_400_000;

pub(super) fn local_year_start_ms(year: i32, offset_ms: i64) -> Option<i64> {
    local_month_start_ms(year, 0, offset_ms)
}

pub(super) fn day_starts(from_ms: i64, to_ms: i64) -> Vec<i64> {
    let mut starts = Vec::new();
    let mut start = from_ms;
    while start < to_ms {
        starts.push(start);
        start += DAY_MS;
    }
    starts
}

pub(super) fn merge_intervals(spans: &[ActivityLocationSpan]) -> Vec<(i64, i64)> {
    let mut intervals: Vec<(i64, i64)> = spans
        .iter()
        .filter(|span| span.end_ms > span.start_ms)
        .map(|span| (span.start_ms, span.end_ms))
        .collect();
    intervals.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::with_capacity(intervals.len());
    for (start, end) in intervals {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

pub(super) fn daily_minutes(intervals: &[(i64, i64)], from_ms: i64, days: usize) -> Vec<i64> {
    let mut totals = vec![0_i64; days];
    let to_ms = from_ms + days as i64 * DAY_MS;
    for &(start, end) in intervals {
        let mut cursor = start.max(from_ms);
        let end = end.min(to_ms);
        while cursor < end {
            let index = ((cursor - from_ms) / DAY_MS) as usize;
            let slice_end = end.min(from_ms + (index as i64 + 1) * DAY_MS);
            totals[index] += slice_end - cursor;
            cursor = slice_end;
        }
    }
    totals.into_iter().map(|ms| ms / MINUTE_MS).collect()
}

pub(super) fn longest_streak(days: &[AnnualRecapDay]) -> Option<AnnualRecapStreak> {
    let mut best: Option<AnnualRecapStreak> = None;
    let mut run_start: Option<usize> = None;
    for index in 0..=days.len() {
        let active = days.get(index).is_some_and(|day| day.minutes >= 1);
        match (active, run_start) {
            (true, None) => run_start = Some(index),
            (false, Some(start)) => {
                let length = (index - start) as i64;
                if best.as_ref().is_none_or(|streak| length > streak.days) {
                    best = Some(AnnualRecapStreak {
                        days: length,
                        start_ms: days[start].start_ms,
                        end_ms: days[index - 1].start_ms,
                    });
                }
                run_start = None;
            }
            _ => {}
        }
    }
    best
}

pub(super) fn local_month_start_ms(year: i32, month0: u32, offset_ms: i64) -> Option<i64> {
    let midnight = NaiveDate::from_ymd_opt(year, month0 + 1, 1)?.and_hms_opt(0, 0, 0)?;
    Some(midnight.and_utc().timestamp_millis() - offset_ms)
}

const MIN_REEL_PHOTOS: i64 = 6;
const MIN_ROOM_MINUTES: i64 = 600;
const MAX_REEL_PHOTOS: i64 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ReelPick {
    pub month: i64,
    pub day: usize,
    pub offset: i64,
}

pub(super) fn reel_budget(total: i64) -> usize {
    if total < MIN_REEL_PHOTOS {
        return 0;
    }
    let budget = (2.0 * (total as f64).sqrt()).round() as i64;
    budget.clamp(MIN_REEL_PHOTOS, MAX_REEL_PHOTOS).min(total) as usize
}

pub(super) fn reel_month_shares(counts: &[i64], budget: usize) -> Vec<usize> {
    let mut shares = vec![0_usize; counts.len()];
    let mut active: Vec<usize> = (0..counts.len())
        .filter(|month| counts[*month] > 0)
        .collect();
    if budget < active.len() {
        active.sort_by_key(|month| (std::cmp::Reverse(counts[*month]), *month));
        active.truncate(budget);
    }
    for month in &active {
        shares[*month] = 1;
    }
    let mut left = budget.saturating_sub(active.len());
    while left > 0 {
        let Some(month) = (0..counts.len())
            .filter(|month| (shares[*month] as i64) < counts[*month] && shares[*month] > 0)
            .max_by(|a, b| {
                let score = |month: usize| counts[month] as f64 / (2 * shares[month] + 1) as f64;
                score(*a).total_cmp(&score(*b)).then(b.cmp(a))
            })
        else {
            break;
        };
        shares[month] += 1;
        left -= 1;
    }
    shares
}

fn photo_days_by_month(days: &[AnnualRecapDay], year: i32, offset_ms: i64) -> Vec<Vec<usize>> {
    let month_starts: Vec<i64> = (0..12_u32)
        .filter_map(|month0| local_month_start_ms(year, month0, offset_ms))
        .collect();
    let month_of = |start_ms: i64| {
        month_starts
            .partition_point(|start| *start <= start_ms)
            .max(1)
            - 1
    };
    let mut months: Vec<Vec<usize>> = vec![Vec::new(); 12];
    for (index, day) in days.iter().enumerate() {
        if day.screenshot_count > 0 {
            months[month_of(day.start_ms)].push(index);
        }
    }
    months
}

fn month_photo_counts(days: &[AnnualRecapDay], months: &[Vec<usize>]) -> Vec<i64> {
    months
        .iter()
        .map(|indices| {
            indices
                .iter()
                .map(|index| days[*index].screenshot_count)
                .sum()
        })
        .collect()
}

pub(super) fn photo_months(
    days: &[AnnualRecapDay],
    year: i32,
    offset_ms: i64,
) -> Option<AnnualRecapPhotoMonths> {
    let counts = month_photo_counts(days, &photo_days_by_month(days, year, offset_ms));
    let busiest = (0..counts.len()).rev().max_by_key(|month| counts[*month])?;
    (counts[busiest] > 0).then_some(AnnualRecapPhotoMonths {
        counts,
        busiest: busiest as i64,
        photos: Vec::new(),
    })
}

pub(super) fn busiest_photo_days(
    days: &[AnnualRecapDay],
    year: i32,
    offset_ms: i64,
    month: usize,
    limit: usize,
) -> Vec<usize> {
    let mut picked = photo_days_by_month(days, year, offset_ms)
        .into_iter()
        .nth(month)
        .unwrap_or_default();
    picked.sort_by_key(|index| (std::cmp::Reverse(days[*index].screenshot_count), *index));
    picked.truncate(limit);
    picked.sort_unstable();
    picked
}

pub(super) fn reel_picks(days: &[AnnualRecapDay], year: i32, offset_ms: i64) -> Vec<ReelPick> {
    let months = photo_days_by_month(days, year, offset_ms);
    let counts = month_photo_counts(days, &months);
    let shares = reel_month_shares(&counts, reel_budget(counts.iter().sum()));
    let mut picks = Vec::new();
    for (month, indices) in months.iter().enumerate() {
        let share = shares[month] as i64;
        for slot in 0..share {
            let mut target = if picks.is_empty() {
                0
            } else {
                (2 * slot + 1) * counts[month] / (2 * share)
            };
            for index in indices {
                let count = days[*index].screenshot_count;
                if target < count {
                    picks.push(ReelPick {
                        month: month as i64,
                        day: *index,
                        offset: target,
                    });
                    break;
                }
                target -= count;
            }
        }
    }
    picks
}

pub(super) fn pick_highlight_day(days: &[AnnualRecapDay]) -> Option<&AnnualRecapDay> {
    days.iter()
        .filter(|day| day.minutes > 0)
        .max_by_key(|day| (day.minutes, std::cmp::Reverse(day.start_ms)))
}

pub(super) fn place_of(span: &ActivityLocationSpan) -> AnnualRecapPlace {
    AnnualRecapPlace {
        world_id: span.world_id.clone(),
        world_name: span.world_name.clone(),
    }
}

pub(super) fn dominant_place(
    spans: &[ActivityLocationSpan],
    day_start: i64,
) -> Option<AnnualRecapPlace> {
    let day_end = day_start + DAY_MS;
    let mut totals: Vec<(&ActivityLocationSpan, i64)> = Vec::new();
    for span in spans.iter().filter(|span| !span.world_id.is_empty()) {
        let overlap = span.end_ms.min(day_end) - span.start_ms.max(day_start);
        if overlap <= 0 {
            continue;
        }
        match totals
            .iter_mut()
            .find(|(existing, _)| existing.world_id == span.world_id)
        {
            Some((_, total)) => *total += overlap,
            None => totals.push((span, overlap)),
        }
    }
    totals
        .into_iter()
        .max_by_key(|(_, total)| *total)
        .map(|(span, _)| place_of(span))
}

pub(super) fn first_visit(
    spans: &[ActivityLocationSpan],
    year_start: i64,
    year_end: i64,
) -> Option<AnnualRecapFirstVisit> {
    spans
        .iter()
        .filter(|span| {
            !span.world_id.is_empty() && span.end_ms > year_start && span.start_ms < year_end
        })
        .map(|span| AnnualRecapFirstVisit {
            world: place_of(span),
            start_ms: span.start_ms.max(year_start),
        })
        .min_by_key(|visit| visit.start_ms)
}

pub(super) fn span_at(spans: &[ActivityLocationSpan], at_ms: i64) -> Option<&ActivityLocationSpan> {
    spans
        .iter()
        .find(|span| !span.world_id.is_empty() && span.start_ms <= at_ms && at_ms < span.end_ms)
}

pub(super) fn world_at(spans: &[ActivityLocationSpan], at_ms: i64) -> Option<AnnualRecapPlace> {
    span_at(spans, at_ms).map(place_of)
}

pub(super) fn room_split(slices: &[ActivityPageAccessSlice]) -> Option<AnnualRecapRooms> {
    let mut rooms = AnnualRecapRooms::default();
    for slice in slices {
        let bucket = match slice.access.as_str() {
            "public" => &mut rooms.public_minutes,
            "friends" | "friendsPlus" => &mut rooms.friends_minutes,
            "invite" | "invitePlus" => &mut rooms.invite_minutes,
            "group" => &mut rooms.group_minutes,
            _ => continue,
        };
        *bucket += slice.minutes;
    }
    (rooms.public_minutes + rooms.friends_minutes + rooms.invite_minutes >= MIN_ROOM_MINUTES)
        .then_some(rooms)
}

pub(super) fn world_wall(
    spans: &[ActivityLocationSpan],
    from_ms: i64,
    to_ms: i64,
    limit: usize,
) -> Vec<String> {
    let mut totals: Vec<(&str, i64)> = Vec::new();
    let mut positions: HashMap<&str, usize> = HashMap::new();
    for span in spans.iter().filter(|span| !span.world_id.is_empty()) {
        let overlap = span.end_ms.min(to_ms) - span.start_ms.max(from_ms);
        if overlap <= 0 {
            continue;
        }
        match positions.get(span.world_id.as_str()) {
            Some(&position) => totals[position].1 += overlap,
            None => {
                positions.insert(&span.world_id, totals.len());
                totals.push((&span.world_id, overlap));
            }
        }
    }
    totals.sort_by_key(|(_, total)| std::cmp::Reverse(*total));
    totals
        .into_iter()
        .take(limit)
        .map(|(world_id, _)| world_id.to_string())
        .collect()
}
