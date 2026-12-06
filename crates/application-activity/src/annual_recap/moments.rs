use std::collections::{BTreeMap, BTreeSet, HashMap};

use vrcx_0_contracts::activity_page::ActivityLocationSpan;
use vrcx_0_contracts::annual_recap::{
    AnnualRecapComeback, AnnualRecapCompanionDay, AnnualRecapCrowdedDay, AnnualRecapDay,
    AnnualRecapDiscovery, AnnualRecapDuoDay, AnnualRecapFriendAdd, AnnualRecapFriendBurst,
    AnnualRecapGathering, AnnualRecapGroupVisit, AnnualRecapLateNight, AnnualRecapPerson,
    AnnualRecapPlace, AnnualRecapPresence, AnnualRecapReunion, AnnualRecapStay, AnnualRecapVideo,
    AnnualRecapVideoPlay, AnnualRecapVideos, AnnualRecapWorldDay, AnnualRecapWorldReturn,
    AnnualRecapWorldShift,
};

use super::model::{dominant_place, place_of, span_at, DAY_MS, HOUR_MS, MINUTE_MS};

pub(super) const MIN_WORLD_DAY: i64 = 5;
const WORLD_DAY_LIMIT: usize = 24;
const MIN_CROWDED_DAY: i64 = 20;
pub(super) const MIN_STAY_MS: i64 = 3 * HOUR_MS;
const LATE_NIGHT_FROM_MS: i64 = HOUR_MS;
const LATE_NIGHT_UNTIL_MS: i64 = 6 * HOUR_MS;
const MIN_DUO_ONLINE_MS: i64 = 3 * HOUR_MS;
const DUO_LEAD_PERCENT: i64 = 70;
const DUO_OTHERS_PERCENT: i64 = 15;
pub(super) const MIN_FRIEND_BURST: i64 = 3;
pub(super) const MIN_VIDEOS: i64 = 5;
const VIDEO_LIMIT: usize = 3;
pub(super) const MIN_GATHERING_MS: i64 = 2 * HOUR_MS;
pub(super) const MIN_DISCOVERY_VISITS: i64 = 5;
pub(super) const MIN_COMEBACK_DAYS: i64 = 7;
const GATHERING_LIMIT: usize = 4;
const MIN_OTHER_GATHERING_MS: i64 = HOUR_MS;
const MIN_REGULAR_WEEKS: usize = 6;
const REGULAR_WEEKDAY_PERCENT: usize = 60;
pub(super) const MIN_COMPANION_DAY_MS: i64 = 3 * HOUR_MS;
pub(super) const MIN_AWAY_DAYS: i64 = 60;
const MIN_RETURN_VISIT_MS: i64 = 10 * MINUTE_MS;
const MIN_REUNION_STAY_MS: i64 = 15 * MINUTE_MS;
const MIN_REUNION_TOTAL_MS: i64 = 3 * HOUR_MS;
const MIN_SHIFT_WORLD_MS: i64 = 5 * HOUR_MS;

fn day_index(ms: i64, from_ms: i64) -> i64 {
    (ms - from_ms).div_euclid(DAY_MS)
}

fn in_window(ms: i64, from_ms: i64, to_ms: i64) -> bool {
    ms >= from_ms && ms < to_ms
}

fn person_of(presence: &AnnualRecapPresence) -> AnnualRecapPerson {
    AnnualRecapPerson {
        user_id: presence.user_id.clone(),
        display_name: presence.display_name.clone(),
    }
}

fn busiest<K: Ord + Copy>(counts: &BTreeMap<K, i64>, minimum: i64) -> Option<(K, i64)> {
    let (key, count) = counts
        .iter()
        .max_by_key(|(key, count)| (**count, std::cmp::Reverse(**key)))?;
    (*count >= minimum).then_some((*key, *count))
}

pub(super) fn world_day(
    spans: &[ActivityLocationSpan],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapWorldDay> {
    let mut days: BTreeMap<i64, Vec<&str>> = BTreeMap::new();
    let mut sorted: Vec<&ActivityLocationSpan> = spans
        .iter()
        .filter(|span| !span.world_id.is_empty() && in_window(span.start_ms, from_ms, to_ms))
        .collect();
    sorted.sort_by_key(|span| span.start_ms);
    for span in sorted {
        let worlds = days.entry(day_index(span.start_ms, from_ms)).or_default();
        if !worlds.contains(&span.world_id.as_str()) {
            worlds.push(&span.world_id);
        }
    }
    let counts: BTreeMap<i64, i64> = days
        .iter()
        .map(|(day, worlds)| (*day, worlds.len() as i64))
        .collect();
    let (day, count) = busiest(&counts, MIN_WORLD_DAY)?;
    Some(AnnualRecapWorldDay {
        start_ms: from_ms + day * DAY_MS,
        count,
        worlds: days[&day]
            .iter()
            .take(WORLD_DAY_LIMIT)
            .map(|world_id| (*world_id).to_string())
            .collect(),
    })
}

pub(super) fn crowded_day(
    presence: &[AnnualRecapPresence],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapCrowdedDay> {
    let mut days: BTreeMap<i64, BTreeSet<&str>> = BTreeMap::new();
    for stay in presence
        .iter()
        .filter(|stay| in_window(stay.start_ms, from_ms, to_ms))
    {
        days.entry(day_index(stay.start_ms, from_ms))
            .or_default()
            .insert(&stay.user_id);
    }
    let counts: BTreeMap<i64, i64> = days
        .iter()
        .map(|(day, people)| (*day, people.len() as i64))
        .collect();
    let (day, count) = busiest(&counts, MIN_CROWDED_DAY)?;
    Some(AnnualRecapCrowdedDay {
        start_ms: from_ms + day * DAY_MS,
        count,
    })
}

pub(super) fn longest_stay(
    spans: &[ActivityLocationSpan],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapStay> {
    spans
        .iter()
        .filter(|span| !span.world_id.is_empty())
        .map(|span| {
            let start = span.start_ms.max(from_ms);
            (span, start, span.end_ms.min(to_ms) - start)
        })
        .filter(|(_, _, length)| *length >= MIN_STAY_MS)
        .max_by_key(|(_, start, length)| (*length, std::cmp::Reverse(*start)))
        .map(|(span, start, length)| AnnualRecapStay {
            start_ms: start,
            minutes: length / MINUTE_MS,
            world: place_of(span),
        })
}

pub(super) fn late_night(
    spans: &[ActivityLocationSpan],
    from_ms: i64,
    to_ms: i64,
    offset_ms: i64,
) -> Option<AnnualRecapLateNight> {
    spans
        .iter()
        .filter(|span| !span.world_id.is_empty() && in_window(span.start_ms, from_ms, to_ms))
        .map(|span| (span, (span.start_ms + offset_ms).rem_euclid(DAY_MS)))
        .filter(|(_, clock)| (LATE_NIGHT_FROM_MS..LATE_NIGHT_UNTIL_MS).contains(clock))
        .max_by_key(|(span, clock)| (*clock, std::cmp::Reverse(span.start_ms)))
        .map(|(span, _)| AnnualRecapLateNight {
            at_ms: span.start_ms,
            world: place_of(span),
        })
}

fn add_day_slices(totals: &mut HashMap<i64, i64>, start: i64, end: i64, from_ms: i64, to_ms: i64) {
    let mut cursor = start.max(from_ms);
    let end = end.min(to_ms);
    while cursor < end {
        let day = day_index(cursor, from_ms);
        let slice_end = end.min(from_ms + (day + 1) * DAY_MS);
        *totals.entry(day).or_default() += slice_end - cursor;
        cursor = slice_end;
    }
}

pub(super) fn duo_day(
    spans: &[ActivityLocationSpan],
    intervals: &[(i64, i64)],
    presence: &[AnnualRecapPresence],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapDuoDay> {
    let mut online: HashMap<i64, i64> = HashMap::new();
    for &(start, end) in intervals {
        add_day_slices(&mut online, start, end, from_ms, to_ms);
    }
    let mut together: HashMap<&str, HashMap<i64, i64>> = HashMap::new();
    let mut names: HashMap<&str, &AnnualRecapPresence> = HashMap::new();
    for stay in presence.iter().filter(|stay| stay.is_friend) {
        add_day_slices(
            together.entry(&stay.user_id).or_default(),
            stay.start_ms,
            stay.end_ms,
            from_ms,
            to_ms,
        );
        names.insert(&stay.user_id, stay);
    }
    let mut by_day: BTreeMap<i64, Vec<(&str, i64)>> = BTreeMap::new();
    for (user_id, days) in &together {
        for (day, ms) in days {
            by_day.entry(*day).or_default().push((user_id, *ms));
        }
    }
    let mut best: Option<(i64, &str, i64, i64)> = None;
    for (day, mut friends) in by_day {
        let online_ms = online.get(&day).copied().unwrap_or(0);
        if online_ms < MIN_DUO_ONLINE_MS {
            continue;
        }
        friends.sort_by_key(|(user_id, ms)| (std::cmp::Reverse(*ms), *user_id));
        let lead_ms = friends[0].1.min(online_ms);
        let others_ms = friends.get(1).map_or(0, |(_, ms)| *ms);
        if lead_ms * 100 < online_ms * DUO_LEAD_PERCENT
            || others_ms * 100 > online_ms * DUO_OTHERS_PERCENT
        {
            continue;
        }
        if best.is_none_or(|(_, _, best_ms, _)| lead_ms > best_ms) {
            best = Some((day, friends[0].0, lead_ms, online_ms));
        }
    }
    let (day, user_id, lead_ms, online_ms) = best?;
    let start_ms = from_ms + day * DAY_MS;
    Some(AnnualRecapDuoDay {
        start_ms,
        person: person_of(names[user_id]),
        minutes: lead_ms / MINUTE_MS,
        online_minutes: online_ms / MINUTE_MS,
        world: dominant_place(spans, start_ms),
    })
}

pub(super) fn friend_burst(
    adds: &[AnnualRecapFriendAdd],
    spans: &[ActivityLocationSpan],
    presence: &[AnnualRecapPresence],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapFriendBurst> {
    let mut counts: BTreeMap<i64, i64> = BTreeMap::new();
    for add in adds
        .iter()
        .filter(|add| in_window(add.added_ms, from_ms, to_ms))
    {
        *counts.entry(day_index(add.added_ms, from_ms)).or_default() += 1;
    }
    let (day, count) = busiest(&counts, MIN_FRIEND_BURST)?;
    let day_start = from_ms + day * DAY_MS;
    let added: BTreeSet<&str> = adds
        .iter()
        .filter(|add| day_index(add.added_ms, from_ms) == day)
        .map(|add| add.person.user_id.as_str())
        .collect();
    let mut met: BTreeMap<&str, &ActivityLocationSpan> = BTreeMap::new();
    for stay in presence.iter().filter(|stay| {
        added.contains(stay.user_id.as_str())
            && in_window(stay.start_ms, day_start, day_start + DAY_MS)
    }) {
        if let Some(span) = span_at(spans, stay.start_ms) {
            met.entry(&stay.user_id).or_insert(span);
        }
    }
    let mut worlds: BTreeMap<&str, (i64, &ActivityLocationSpan)> = BTreeMap::new();
    for span in met.values() {
        worlds.entry(&span.world_id).or_insert((0, span)).0 += 1;
    }
    let mut people: Vec<&AnnualRecapFriendAdd> = adds
        .iter()
        .filter(|add| day_index(add.added_ms, from_ms) == day)
        .collect();
    people.sort_by_key(|add| add.added_ms);
    let world_count = spans
        .iter()
        .filter(|span| {
            !span.world_id.is_empty() && in_window(span.start_ms, day_start, day_start + DAY_MS)
        })
        .map(|span| span.world_id.as_str())
        .collect::<BTreeSet<_>>()
        .len() as i64;
    Some(AnnualRecapFriendBurst {
        start_ms: day_start,
        count,
        met_count: met.len() as i64,
        met_world: worlds
            .values()
            .max_by_key(|(people, span)| (*people, std::cmp::Reverse(span.start_ms)))
            .map(|(_, span)| place_of(span)),
        people: people.iter().map(|add| add.person.clone()).collect(),
        world_count,
    })
}

pub(super) fn videos(
    plays: &[AnnualRecapVideoPlay],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapVideos> {
    let mut by_url: HashMap<&str, (BTreeSet<i64>, i64, &AnnualRecapVideoPlay)> = HashMap::new();
    for play in plays
        .iter()
        .filter(|play| !play.url.trim().is_empty() && in_window(play.at_ms, from_ms, to_ms))
    {
        let entry = by_url
            .entry(play.url.as_str())
            .or_insert_with(|| (BTreeSet::new(), 0, play));
        entry.0.insert(day_index(play.at_ms, from_ms));
        entry.1 += 1;
        if !play.title.trim().is_empty()
            && (entry.2.title.trim().is_empty() || play.at_ms >= entry.2.at_ms)
        {
            entry.2 = play;
        }
    }
    let distinct_count = by_url.len() as i64;
    if distinct_count < MIN_VIDEOS {
        return None;
    }
    let mut top: Vec<AnnualRecapVideo> = by_url
        .into_values()
        .map(|(days, plays, named)| AnnualRecapVideo {
            title: if named.title.trim().is_empty() {
                named.url.clone()
            } else {
                named.title.clone()
            },
            days: days.len() as i64,
            plays,
        })
        .collect();
    top.sort_by(|a, b| {
        (b.days, b.plays)
            .cmp(&(a.days, a.plays))
            .then_with(|| a.title.cmp(&b.title))
    });
    top.truncate(VIDEO_LIMIT);
    Some(AnnualRecapVideos {
        distinct_count,
        top,
    })
}

#[derive(Default)]
struct GroupTotal<'a> {
    ms: i64,
    visits: i64,
    worlds: HashMap<&'a str, (i64, &'a AnnualRecapPlace)>,
    days: BTreeSet<i64>,
}

fn regular_weekday(days: &BTreeSet<i64>) -> Option<i64> {
    let weeks: BTreeSet<i64> = days.iter().map(|day| (day + 3).div_euclid(7)).collect();
    if weeks.len() < MIN_REGULAR_WEEKS {
        return None;
    }
    let mut weekdays = [0_usize; 7];
    for day in days {
        weekdays[(day + 4).rem_euclid(7) as usize] += 1;
    }
    let (weekday, count) = weekdays
        .iter()
        .enumerate()
        .max_by_key(|(weekday, count)| (**count, std::cmp::Reverse(*weekday)))?;
    (count * 100 >= days.len() * REGULAR_WEEKDAY_PERCENT).then_some(weekday as i64)
}

pub(super) fn gatherings(
    visits: &[AnnualRecapGroupVisit],
    from_ms: i64,
    to_ms: i64,
    offset_ms: i64,
) -> Vec<AnnualRecapGathering> {
    let mut groups: BTreeMap<&str, GroupTotal> = BTreeMap::new();
    for visit in visits.iter().filter(|visit| {
        !visit.group_name.trim().is_empty()
            && visit.duration_ms > 0
            && in_window(visit.at_ms, from_ms, to_ms)
    }) {
        let group = groups.entry(visit.group_name.as_str()).or_default();
        group.ms += visit.duration_ms;
        group.visits += 1;
        group
            .days
            .insert((visit.at_ms + offset_ms).div_euclid(DAY_MS));
        if !visit.world.world_id.is_empty() {
            group
                .worlds
                .entry(visit.world.world_id.as_str())
                .or_insert((0, &visit.world))
                .0 += visit.duration_ms;
        }
    }
    let mut ranked: Vec<(&str, GroupTotal)> = groups.into_iter().collect();
    ranked.sort_by(|(a_name, a), (b_name, b)| b.ms.cmp(&a.ms).then(a_name.cmp(b_name)));
    if ranked
        .first()
        .is_none_or(|(_, group)| group.ms < MIN_GATHERING_MS)
    {
        return Vec::new();
    }
    ranked
        .iter()
        .take(GATHERING_LIMIT)
        .enumerate()
        .filter(|(index, (_, group))| *index == 0 || group.ms >= MIN_OTHER_GATHERING_MS)
        .map(|(index, (name, group))| AnnualRecapGathering {
            group_name: (*name).to_string(),
            minutes: group.ms / MINUTE_MS,
            visits: group.visits,
            world: group
                .worlds
                .iter()
                .max_by_key(|(world_id, (ms, _))| (*ms, std::cmp::Reverse(*world_id)))
                .map(|(_, (_, place))| (*place).clone()),
            weekday: if index == 0 {
                regular_weekday(&group.days)
            } else {
                None
            },
        })
        .collect()
}

pub(super) fn regulars(
    presence: &[AnnualRecapPresence],
    from_ms: i64,
    to_ms: i64,
    limit: usize,
) -> Vec<AnnualRecapPerson> {
    let mut totals: HashMap<&str, (i64, &AnnualRecapPresence)> = HashMap::new();
    for stay in presence
        .iter()
        .filter(|stay| in_window(stay.start_ms, from_ms, to_ms))
    {
        totals.entry(&stay.user_id).or_insert((0, stay)).0 += stay.end_ms - stay.start_ms;
    }
    let mut ranked: Vec<(i64, &AnnualRecapPresence)> = totals.into_values().collect();
    ranked.sort_by(|(a_ms, a), (b_ms, b)| b_ms.cmp(a_ms).then(a.user_id.cmp(&b.user_id)));
    ranked
        .iter()
        .take(limit)
        .map(|(_, stay)| person_of(stay))
        .collect()
}

pub(super) fn discovery(
    spans: &[ActivityLocationSpan],
    earlier_world_ids: &BTreeSet<String>,
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapDiscovery> {
    let mut worlds: BTreeMap<&str, (i64, i64, &ActivityLocationSpan)> = BTreeMap::new();
    for span in spans.iter().filter(|span| {
        !span.world_id.is_empty()
            && in_window(span.start_ms, from_ms, to_ms)
            && !earlier_world_ids.contains(&span.world_id)
    }) {
        let entry = worlds.entry(&span.world_id).or_insert((0, 0, span));
        entry.0 += 1;
        entry.1 += span.end_ms.min(to_ms) - span.start_ms;
        if span.start_ms < entry.2.start_ms {
            entry.2 = span;
        }
    }
    let (visits, ms, first) = worlds
        .into_values()
        .max_by_key(|(visits, ms, first)| (*visits, *ms, std::cmp::Reverse(first.start_ms)))?;
    (visits >= MIN_DISCOVERY_VISITS).then(|| AnnualRecapDiscovery {
        world: place_of(first),
        first_ms: first.start_ms,
        visits,
        minutes: ms / MINUTE_MS,
    })
}

pub(super) fn comeback(
    days: &[AnnualRecapDay],
    spans: &[ActivityLocationSpan],
) -> Option<AnnualRecapComeback> {
    let active: Vec<usize> = (0..days.len())
        .filter(|index| days[*index].minutes > 0)
        .collect();
    let (before, after) = active
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .max_by_key(|(before, after)| (after - before, std::cmp::Reverse(*before)))?;
    let gap = (after - before - 1) as i64;
    if gap < MIN_COMEBACK_DAYS {
        return None;
    }
    let return_ms = days[after].start_ms;
    Some(AnnualRecapComeback {
        days: gap,
        return_ms,
        world: spans
            .iter()
            .filter(|span| !span.world_id.is_empty() && span.end_ms > return_ms)
            .min_by_key(|span| span.start_ms)
            .map(place_of),
    })
}

pub(super) fn companion_day(
    person: &AnnualRecapPerson,
    spans: &[ActivityLocationSpan],
    presence: &[AnnualRecapPresence],
    adds: &[AnnualRecapFriendAdd],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapCompanionDay> {
    let stays: Vec<&AnnualRecapPresence> = presence
        .iter()
        .filter(|stay| stay.user_id == person.user_id)
        .collect();
    let mut totals: HashMap<i64, i64> = HashMap::new();
    for stay in &stays {
        add_day_slices(&mut totals, stay.start_ms, stay.end_ms, from_ms, to_ms);
    }
    let (day, ms) = totals
        .into_iter()
        .max_by_key(|(day, ms)| (*ms, std::cmp::Reverse(*day)))?;
    if ms < MIN_COMPANION_DAY_MS {
        return None;
    }
    let day_start = from_ms + day * DAY_MS;
    let day_end = day_start + DAY_MS;
    let mut shared: BTreeMap<&str, (i64, &ActivityLocationSpan)> = BTreeMap::new();
    for stay in stays
        .iter()
        .filter(|stay| stay.start_ms < day_end && stay.end_ms > day_start)
    {
        let (start, end) = (stay.start_ms.max(day_start), stay.end_ms.min(day_end));
        for span in spans.iter().filter(|span| !span.world_id.is_empty()) {
            let overlap = end.min(span.end_ms) - start.max(span.start_ms);
            if overlap > 0 {
                shared.entry(&span.world_id).or_insert((0, span)).0 += overlap;
            }
        }
    }
    Some(AnnualRecapCompanionDay {
        user_id: person.user_id.clone(),
        display_name: person.display_name.clone(),
        start_ms: day_start,
        minutes: ms / MINUTE_MS,
        world: shared
            .into_values()
            .max_by_key(|(overlap, span)| (*overlap, std::cmp::Reverse(span.start_ms)))
            .map(|(_, span)| place_of(span)),
        added_ms: adds
            .iter()
            .find(|add| add.person.user_id == person.user_id)
            .map(|add| add.added_ms),
    })
}

pub(super) fn world_return(
    spans: &[ActivityLocationSpan],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapWorldReturn> {
    let mut visits: BTreeMap<&str, Vec<&ActivityLocationSpan>> = BTreeMap::new();
    for span in spans.iter().filter(|span| {
        !span.world_id.is_empty()
            && in_window(span.start_ms, from_ms, to_ms)
            && span.end_ms - span.start_ms >= MIN_RETURN_VISIT_MS
    }) {
        visits.entry(&span.world_id).or_default().push(span);
    }
    let mut best: Option<(i64, &ActivityLocationSpan, &ActivityLocationSpan)> = None;
    for list in visits.values_mut() {
        list.sort_by_key(|span| span.start_ms);
        for pair in list.windows(2) {
            let gap = pair[1].start_ms - pair[0].end_ms;
            if best.is_none_or(|(widest, _, back)| {
                gap > widest || (gap == widest && pair[1].start_ms < back.start_ms)
            }) {
                best = Some((gap, pair[0], pair[1]));
            }
        }
    }
    let (gap, left, back) = best?;
    let days = gap / DAY_MS;
    (days >= MIN_AWAY_DAYS).then(|| AnnualRecapWorldReturn {
        world: place_of(back),
        days,
        left_ms: left.end_ms,
        return_ms: back.start_ms,
    })
}

pub(super) fn reunion(
    spans: &[ActivityLocationSpan],
    presence: &[AnnualRecapPresence],
    from_ms: i64,
    to_ms: i64,
) -> Option<AnnualRecapReunion> {
    let mut stays: BTreeMap<&str, Vec<&AnnualRecapPresence>> = BTreeMap::new();
    for stay in presence
        .iter()
        .filter(|stay| stay.is_friend && in_window(stay.start_ms, from_ms, to_ms))
    {
        stays.entry(&stay.user_id).or_default().push(stay);
    }
    let mut best: Option<(i64, &AnnualRecapPresence)> = None;
    for list in stays.values_mut() {
        let total: i64 = list.iter().map(|stay| stay.end_ms - stay.start_ms).sum();
        if total < MIN_REUNION_TOTAL_MS {
            continue;
        }
        list.retain(|stay| stay.end_ms - stay.start_ms >= MIN_REUNION_STAY_MS);
        list.sort_by_key(|stay| stay.start_ms);
        for pair in list.windows(2) {
            let gap = pair[1].start_ms - pair[0].end_ms;
            if best.is_none_or(|(widest, back)| {
                gap > widest || (gap == widest && pair[1].start_ms < back.start_ms)
            }) {
                best = Some((gap, pair[1]));
            }
        }
    }
    let (gap, back) = best?;
    let days = gap / DAY_MS;
    (days >= MIN_AWAY_DAYS).then(|| AnnualRecapReunion {
        user_id: back.user_id.clone(),
        display_name: back.display_name.clone(),
        days,
        return_ms: back.start_ms,
        world: span_at(spans, back.start_ms).map(place_of),
    })
}

fn top_world_between(
    spans: &[ActivityLocationSpan],
    from_ms: i64,
    to_ms: i64,
) -> Option<(i64, &ActivityLocationSpan)> {
    let mut worlds: BTreeMap<&str, (i64, &ActivityLocationSpan)> = BTreeMap::new();
    for span in spans.iter().filter(|span| !span.world_id.is_empty()) {
        let ms = span.end_ms.min(to_ms) - span.start_ms.max(from_ms);
        if ms > 0 {
            worlds.entry(&span.world_id).or_insert((0, span)).0 += ms;
        }
    }
    worlds
        .into_values()
        .max_by_key(|(ms, span)| (*ms, std::cmp::Reverse(span.start_ms)))
}

pub(super) fn world_shift(
    spans: &[ActivityLocationSpan],
    early: (i64, i64),
    late: (i64, i64),
) -> Option<AnnualRecapWorldShift> {
    let (early_ms, early_span) = top_world_between(spans, early.0, early.1)?;
    let (late_ms, late_span) = top_world_between(spans, late.0, late.1)?;
    (early_ms >= MIN_SHIFT_WORLD_MS
        && late_ms >= MIN_SHIFT_WORLD_MS
        && early_span.world_id != late_span.world_id)
        .then(|| AnnualRecapWorldShift {
            early: place_of(early_span),
            late: place_of(late_span),
        })
}
