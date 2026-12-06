use vrcx_0_contracts::annual_recap::{
    AnnualRecapClock, AnnualRecapQuarter, AnnualRecapQuarterHeadline, AnnualRecapQuarterKind,
    AnnualRecapQuarters,
};

use super::model::{local_month_start_ms, local_year_start_ms, DAY_MS, HOUR_MS, MINUTE_MS};

const SESSION_GAP_MS: i64 = 30 * MINUTE_MS;
const MIN_QUARTER_DAYS: i64 = 30;
const MIN_QUARTER_SESSIONS: i64 = 10;
const MIN_QUARTER_STEADINESS: f64 = 0.4;
const QUIET_SHARE: f64 = 0.25;
const BUSIEST_RATIO: f64 = 1.8;
const MIN_SHIFT_HOURS: f64 = 2.0;
const MIN_YEAR_SESSIONS: usize = 20;
const MIN_YEAR_STEADINESS: f64 = 0.5;
const PEAK_HOURS: usize = 4;
const CLOCK_SLOT_MS: i64 = 10 * MINUTE_MS;
const CLOCK_SLOTS: usize = (DAY_MS / CLOCK_SLOT_MS) as usize;
const SLOTS_PER_HOUR: usize = (HOUR_MS / CLOCK_SLOT_MS) as usize;
const MIN_CLOCK_MINUTES: i64 = 600;

pub(super) fn play_sessions(intervals: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut sessions: Vec<(i64, i64)> = Vec::new();
    for &(start, end) in intervals {
        match sessions.last_mut() {
            Some(last) if start - last.1 <= SESSION_GAP_MS => last.1 = last.1.max(end),
            _ => sessions.push((start, end)),
        }
    }
    sessions
}

pub(super) fn clock(
    intervals: &[(i64, i64)],
    from_ms: i64,
    to_ms: i64,
    offset_ms: i64,
) -> Option<AnnualRecapClock> {
    let mut slot_ms = [0_i64; CLOCK_SLOTS];
    for &(start, end) in intervals {
        let mut cursor = start.max(from_ms);
        let end = end.min(to_ms);
        while cursor < end {
            let local = (cursor + offset_ms).rem_euclid(DAY_MS);
            let slice_end = end.min(cursor + CLOCK_SLOT_MS - local % CLOCK_SLOT_MS);
            slot_ms[(local / CLOCK_SLOT_MS) as usize] += slice_end - cursor;
            cursor = slice_end;
        }
    }
    let slot_minutes: Vec<i64> = slot_ms.iter().map(|ms| ms / MINUTE_MS).collect();
    if slot_minutes.iter().sum::<i64>() < MIN_CLOCK_MINUTES {
        return None;
    }
    let hour_minutes: Vec<i64> = slot_minutes
        .chunks(SLOTS_PER_HOUR)
        .map(|hour| hour.iter().sum())
        .collect();
    let stretch = |start: usize| -> i64 {
        (0..PEAK_HOURS)
            .map(|step| hour_minutes[(start + step) % 24])
            .sum()
    };
    let peak_start_hour = (0..24).rev().max_by_key(|start| stretch(*start))?;
    Some(AnnualRecapClock {
        slot_minutes,
        peak_start_hour: peak_start_hour as i64,
        peak_hours: PEAK_HOURS as i64,
    })
}

fn local_hour(ms: i64, offset_ms: i64) -> f64 {
    (ms + offset_ms).rem_euclid(DAY_MS) as f64 / HOUR_MS as f64
}

fn clock_mean(hours: &[f64]) -> Option<(f64, f64)> {
    if hours.is_empty() {
        return None;
    }
    let angle = |hour: f64| hour / 24.0 * std::f64::consts::TAU;
    let x: f64 = hours.iter().map(|hour| angle(*hour).cos()).sum();
    let y: f64 = hours.iter().map(|hour| angle(*hour).sin()).sum();
    let steadiness = x.hypot(y) / hours.len() as f64;
    let mean = (y.atan2(x) / std::f64::consts::TAU * 24.0).rem_euclid(24.0);
    Some((mean, steadiness))
}

fn clock_gap(a: f64, b: f64) -> f64 {
    let gap = (a - b).abs() % 24.0;
    gap.min(24.0 - gap)
}

fn round_hour(hour: f64) -> i64 {
    (hour.round() as i64).rem_euclid(24)
}

pub(super) fn steady_start_hour(
    sessions: &[(i64, i64)],
    from_ms: i64,
    to_ms: i64,
    offset_ms: i64,
) -> Option<i64> {
    let hours: Vec<f64> = sessions
        .iter()
        .filter(|(start, _)| *start >= from_ms && *start < to_ms)
        .map(|(start, _)| local_hour(*start, offset_ms))
        .collect();
    if hours.len() < MIN_YEAR_SESSIONS {
        return None;
    }
    let (mean, steadiness) = clock_mean(&hours)?;
    (steadiness >= MIN_YEAR_STEADINESS).then(|| round_hour(mean))
}

struct QuarterStats {
    quarter: AnnualRecapQuarter,
    start: Option<f64>,
    end: Option<f64>,
}

fn steady_hour(hours: &[f64], sessions: i64) -> Option<f64> {
    if sessions < MIN_QUARTER_SESSIONS {
        return None;
    }
    clock_mean(hours)
        .filter(|(_, steadiness)| *steadiness >= MIN_QUARTER_STEADINESS)
        .map(|(mean, _)| mean)
}

fn quarter_stats(
    intervals: &[(i64, i64)],
    sessions: &[(i64, i64)],
    range: (i64, i64),
    covered_from_ms: i64,
    to_ms: i64,
    offset_ms: i64,
) -> QuarterStats {
    let (start, end) = (range.0, range.1.min(to_ms));
    let covered_start = start.max(covered_from_ms);
    let covered_days = if end > covered_start {
        (end - covered_start + DAY_MS - 1) / DAY_MS
    } else {
        0
    };
    let minutes = intervals
        .iter()
        .map(|(from, to)| (to.min(&end) - from.max(&start)).max(0))
        .sum::<i64>()
        / MINUTE_MS;
    let inside: Vec<&(i64, i64)> = sessions
        .iter()
        .filter(|(session_start, _)| *session_start >= start && *session_start < end)
        .collect();
    let count = inside.len() as i64;
    let starts: Vec<f64> = inside
        .iter()
        .map(|(session_start, _)| local_hour(*session_start, offset_ms))
        .collect();
    let ends: Vec<f64> = inside
        .iter()
        .map(|(_, session_end)| local_hour(*session_end, offset_ms))
        .collect();
    let start_hour = steady_hour(&starts, count);
    let end_hour = steady_hour(&ends, count);
    QuarterStats {
        quarter: AnnualRecapQuarter {
            covered_days,
            minutes,
            sessions: count,
            start_hour: start_hour.map(round_hour),
            end_hour: end_hour.map(round_hour),
        },
        start: start_hour,
        end: end_hour,
    }
}

fn per_day(quarter: &AnnualRecapQuarter) -> f64 {
    quarter.minutes as f64 / quarter.covered_days.max(1) as f64
}

fn widest_shift(
    stats: &[QuarterStats],
    pick: impl Fn(&QuarterStats) -> Option<f64>,
) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for first in 0..stats.len() {
        for second in first + 1..stats.len() {
            let (Some(a), Some(b)) = (pick(&stats[first]), pick(&stats[second])) else {
                continue;
            };
            let gap = clock_gap(a, b);
            if gap >= MIN_SHIFT_HOURS && best.is_none_or(|(widest, _, _)| gap > widest) {
                best = Some((gap, first, second));
            }
        }
    }
    best.map(|(_, first, second)| (first, second))
}

fn headline(stats: &[QuarterStats]) -> Option<AnnualRecapQuarterHeadline> {
    let covered: Vec<usize> = (0..stats.len())
        .filter(|index| stats[*index].quarter.covered_days >= MIN_QUARTER_DAYS)
        .collect();
    if covered.len() >= 2 {
        let by_volume = |index: &usize| per_day(&stats[*index].quarter);
        let busiest = *covered
            .iter()
            .max_by(|a, b| by_volume(a).total_cmp(&by_volume(b)).then(b.cmp(a)))?;
        let quietest = *covered
            .iter()
            .min_by(|a, b| by_volume(a).total_cmp(&by_volume(b)).then(a.cmp(b)))?;
        let (high, low) = (by_volume(&busiest), by_volume(&quietest));
        if high > 0.0 && low < high * QUIET_SHARE {
            return Some(AnnualRecapQuarterHeadline {
                kind: AnnualRecapQuarterKind::Quiet,
                first: quietest as i64,
                second: busiest as i64,
            });
        }
        if low > 0.0 && high / low >= BUSIEST_RATIO {
            return Some(AnnualRecapQuarterHeadline {
                kind: AnnualRecapQuarterKind::Busiest,
                first: busiest as i64,
                second: quietest as i64,
            });
        }
    }
    for (kind, pick) in [
        (
            AnnualRecapQuarterKind::StartShift,
            (|stats: &QuarterStats| stats.start) as fn(&QuarterStats) -> Option<f64>,
        ),
        (AnnualRecapQuarterKind::EndShift, |stats: &QuarterStats| {
            stats.end
        }),
    ] {
        if let Some((first, second)) = widest_shift(stats, pick) {
            return Some(AnnualRecapQuarterHeadline {
                kind,
                first: first as i64,
                second: second as i64,
            });
        }
    }
    None
}

pub(super) fn quarters(
    intervals: &[(i64, i64)],
    coverage_start_ms: Option<i64>,
    year: i32,
    from_ms: i64,
    to_ms: i64,
    offset_ms: i64,
) -> Option<AnnualRecapQuarters> {
    let sessions = play_sessions(intervals);
    let covered_from_ms = coverage_start_ms.unwrap_or(from_ms).max(from_ms);
    let stats: Vec<QuarterStats> = (0..4_u32)
        .filter_map(|quarter| {
            let start = local_month_start_ms(year, quarter * 3, offset_ms)?;
            let end = if quarter == 3 {
                local_year_start_ms(year + 1, offset_ms)?
            } else {
                local_month_start_ms(year, quarter * 3 + 3, offset_ms)?
            };
            (start < to_ms).then(|| {
                quarter_stats(
                    intervals,
                    &sessions,
                    (start, end),
                    covered_from_ms,
                    to_ms,
                    offset_ms,
                )
            })
        })
        .collect();
    let headline = headline(&stats)?;
    Some(AnnualRecapQuarters {
        quarters: stats.into_iter().map(|stats| stats.quarter).collect(),
        headline,
    })
}
