use super::model::*;
use std::collections::{BTreeSet, HashSet};

use super::*;
use vrcx_0_contracts::activity_page::{ActivityLocationSpan, ActivityPageAccessSlice};
use vrcx_0_contracts::annual_recap::{
    AnnualRecapComeback, AnnualRecapCompanionDay, AnnualRecapDiscovery, AnnualRecapFirstVisit,
    AnnualRecapFriendBurst, AnnualRecapGathering, AnnualRecapGroupVisit, AnnualRecapPage,
    AnnualRecapPerson, AnnualRecapPhotoMonths, AnnualRecapPlace, AnnualRecapQuarterKind,
    AnnualRecapQuarters, AnnualRecapReunion, AnnualRecapRooms, AnnualRecapStay,
    AnnualRecapVideoPlay, AnnualRecapVideos, AnnualRecapWorldDay,
};

const HOUR: i64 = 3_600_000;
const JST: i64 = 9 * HOUR;

fn span(world: &str, start_ms: i64, end_ms: i64) -> ActivityLocationSpan {
    ActivityLocationSpan {
        start_ms,
        end_ms,
        world_id: world.into(),
        world_name: world.to_uppercase(),
        access_bucket: "public".into(),
    }
}

fn year_start() -> i64 {
    local_year_start_ms(2026, JST).unwrap()
}

fn days_with(minutes: &[i64], screenshots: &[i64]) -> Vec<AnnualRecapDay> {
    minutes
        .iter()
        .enumerate()
        .map(|(index, minutes)| AnnualRecapDay {
            start_ms: year_start() + index as i64 * DAY_MS,
            minutes: *minutes,
            screenshot_count: screenshots.get(index).copied().unwrap_or(0),
        })
        .collect()
}

#[test]
fn local_year_starts_at_local_midnight() {
    assert_eq!(
        local_year_start_ms(2026, JST).unwrap(),
        chrono::DateTime::parse_from_rfc3339("2025-12-31T15:00:00Z")
            .unwrap()
            .timestamp_millis()
    );
}

#[test]
fn overlapping_spans_are_counted_once_and_split_at_local_midnight() {
    let start = year_start();
    let spans = [
        span("wrld_a", start + 23 * HOUR, start + 25 * HOUR),
        span("wrld_b", start + 24 * HOUR, start + 26 * HOUR),
    ];
    let minutes = daily_minutes(&merge_intervals(&spans), start, 3);

    assert_eq!(minutes, vec![60, 120, 0]);
}

#[test]
fn time_before_new_year_is_left_out_of_the_year() {
    let start = year_start();
    let spans = [span("wrld_a", start - HOUR, start + 2 * HOUR)];

    assert_eq!(daily_minutes(&merge_intervals(&spans), start, 1), vec![120]);
    let visit = first_visit(&spans, start, start + 365 * DAY_MS).unwrap();
    assert_eq!(visit.world.world_id, "wrld_a");
    assert_eq!(visit.start_ms, start);
}

#[test]
fn first_visit_is_the_first_world_after_new_year_when_offline_at_midnight() {
    let start = year_start();
    let spans = [
        span("wrld_last_year", start - 3 * HOUR, start - HOUR),
        span(
            "wrld_late",
            start + 3 * DAY_MS + 2 * HOUR,
            start + 3 * DAY_MS + 4 * HOUR,
        ),
        span(
            "wrld_first",
            start + 2 * DAY_MS + 20 * HOUR,
            start + 2 * DAY_MS + 22 * HOUR,
        ),
    ];

    let visit = first_visit(&spans, start, start + 365 * DAY_MS).unwrap();
    assert_eq!(visit.world.world_id, "wrld_first");
    assert_eq!(visit.start_ms, start + 2 * DAY_MS + 20 * HOUR);
}

#[test]
fn longest_streak_keeps_the_first_of_equal_runs() {
    let days = days_with(&[10, 10, 0, 5, 5, 5, 0, 1, 1, 1], &[]);
    let streak = longest_streak(&days).unwrap();

    assert_eq!(streak.days, 3);
    assert_eq!(streak.start_ms, days[3].start_ms);
    assert_eq!(streak.end_ms, days[5].start_ms);
}

#[test]
fn highlight_is_the_longest_day_even_without_screenshots() {
    let days = days_with(&[600, 200, 100], &[0, 3, 5]);

    assert_eq!(
        pick_highlight_day(&days).unwrap().start_ms,
        days[0].start_ms
    );
    assert!(pick_highlight_day(&days_with(&[0, 0], &[1, 0])).is_none());
}

#[test]
fn dominant_world_is_the_one_with_most_time_that_day() {
    let start = year_start();
    let spans = [
        span("wrld_a", start + 10 * HOUR, start + 11 * HOUR),
        span("wrld_b", start + 12 * HOUR, start + 15 * HOUR),
        span("wrld_a", start + 20 * HOUR, start + 21 * HOUR),
    ];

    assert_eq!(dominant_place(&spans, start).unwrap().world_id, "wrld_b");
}

#[test]
fn reel_budget_grows_with_the_square_root_of_the_photo_count() {
    assert_eq!(reel_budget(5), 0);
    assert_eq!(reel_budget(6), 6);
    assert_eq!(reel_budget(110), 21);
    assert_eq!(reel_budget(5_000), 48);
}

#[test]
fn reel_shares_follow_monthly_counts_and_give_every_month_one() {
    let counts = [80, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 20];
    let shares = reel_month_shares(&counts, 21);

    assert_eq!(shares.iter().sum::<usize>(), 21);
    assert_eq!((shares[0], shares[1], shares[2], shares[11]), (15, 0, 2, 4));
    assert_eq!(
        reel_month_shares(&[1, 0, 9, 4, 0, 0, 0, 0, 0, 0, 0, 0], 2),
        [0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        reel_month_shares(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4], 6)[0],
        2
    );
}

#[test]
fn photo_months_count_each_month_and_pick_the_earliest_busiest() {
    let mut screenshots = vec![0; 70];
    screenshots[2] = 30;
    screenshots[33] = 20;
    screenshots[40] = 10;
    let days = days_with(&[0; 70], &screenshots);

    let months = photo_months(&days, 2026, JST).unwrap();

    assert_eq!(months.counts[..3], [30, 30, 0]);
    assert_eq!(months.counts.len(), 12);
    assert_eq!(months.busiest, 0);
    assert!(photo_months(&days_with(&[0; 10], &[]), 2026, JST).is_none());
}

#[test]
fn busiest_photo_days_keep_the_fullest_days_in_time_order() {
    let mut screenshots = vec![0; 31];
    screenshots[3] = 5;
    screenshots[9] = 40;
    screenshots[20] = 12;
    screenshots[27] = 30;
    let days = days_with(&[0; 31], &screenshots);

    assert_eq!(busiest_photo_days(&days, 2026, JST, 0, 3), [9, 20, 27]);
    assert!(busiest_photo_days(&days, 2026, JST, 1, 3).is_empty());
}

#[test]
fn reel_picks_spread_evenly_through_each_month() {
    let start = local_year_start_ms(2026, JST).unwrap();
    let mut screenshots = vec![0; 40];
    screenshots[2] = 30;
    screenshots[5] = 10;
    screenshots[33] = 6;
    let days = days_with(&[0; 40], &screenshots);

    let picks = reel_picks(&days, 2026, JST);

    assert_eq!(picks.len(), reel_budget(46));
    assert!(picks.iter().all(|pick| days[pick.day].start_ms >= start));
    let january: Vec<(usize, i64)> = picks
        .iter()
        .filter(|pick| pick.month == 0)
        .map(|pick| (pick.day, pick.offset))
        .collect();
    assert_eq!(
        january,
        [
            (2, 0),
            (2, 5),
            (2, 8),
            (2, 11),
            (2, 15),
            (2, 18),
            (2, 21),
            (2, 25),
            (2, 28),
            (5, 1),
            (5, 5),
            (5, 8)
        ]
    );
    let february: Vec<(usize, i64)> = picks
        .iter()
        .filter(|pick| pick.month == 1)
        .map(|pick| (pick.day, pick.offset))
        .collect();
    assert_eq!(february, [(33, 1), (33, 4)]);
}

#[test]
fn world_wall_orders_worlds_by_time_inside_the_year() {
    let start = year_start();
    let spans = [
        span("wrld_old", start - 9 * HOUR, start - HOUR),
        span("wrld_a", start + HOUR, start + 2 * HOUR),
        span("wrld_b", start + 3 * HOUR, start + 6 * HOUR),
        span("wrld_a", start + 7 * HOUR, start + 8 * HOUR),
        span("wrld_c", start + 9 * HOUR, start + 9 * HOUR + 1),
    ];

    assert_eq!(
        world_wall(&spans, start, start + DAY_MS, 2),
        vec!["wrld_b".to_string(), "wrld_a".to_string()]
    );
}

#[test]
fn only_listed_years_open_and_the_notice_ends_with_january() {
    let at = |year: i32, month0: u32| local_month_start_ms(year, month0, JST).unwrap() + HOUR;
    let input = |now_ms: i64| AnnualRecapInput {
        owner_user_id: OwnerId::new("usr_me"),
        utc_offset_minutes: JST / MINUTE_MS,
        now_ms,
        regenerate: false,
    };

    assert_eq!(annual_recap_year(&input(at(2025, 11))), None);
    assert_eq!(annual_recap_year(&input(at(2026, 11))), Some(2026));
    assert_eq!(annual_recap_year(&input(at(2027, 4))), Some(2026));
    assert!(recap_in_season(2026, at(2026, 11), JST));
    assert!(recap_in_season(2026, at(2027, 0), JST));
    assert!(!recap_in_season(2026, at(2027, 1), JST));
}

#[test]
fn a_built_recap_is_reused_only_at_its_year_payload_version() {
    let current = payload_version(2026).unwrap();
    assert!(annual_recap_payload_is_current(2026, current));
    assert!(!annual_recap_payload_is_current(2026, current - 1));
    assert!(!annual_recap_payload_is_current(2027, current));
}

#[test]
fn regenerating_ignores_a_current_snapshot() {
    let cached = CachedAnnualRecap {
        view: AnnualRecapView::default(),
        payload_version: payload_version(2026).unwrap(),
    };
    let input = |regenerate: bool| AnnualRecapInput {
        owner_user_id: OwnerId::new("usr_me"),
        utc_offset_minutes: JST / MINUTE_MS,
        now_ms: local_month_start_ms(2027, 0, JST).unwrap() + HOUR,
        regenerate,
    };

    assert!(annual_recap_reuses_snapshot(&input(false), 2026, &cached));
    assert!(!annual_recap_reuses_snapshot(&input(true), 2026, &cached));
}

fn stay(user_id: &str, start_ms: i64, end_ms: i64, is_friend: bool) -> AnnualRecapPresence {
    AnnualRecapPresence {
        user_id: user_id.into(),
        display_name: user_id.to_uppercase(),
        start_ms,
        end_ms,
        is_friend,
    }
}

#[test]
fn world_day_counts_distinct_worlds_in_visit_order() {
    let start = year_start();
    let mut spans: Vec<ActivityLocationSpan> = ["wrld_e", "wrld_d", "wrld_c", "wrld_b", "wrld_a"]
        .iter()
        .enumerate()
        .map(|(index, world)| {
            let at = start + DAY_MS + index as i64 * HOUR;
            span(world, at, at + HOUR)
        })
        .collect();
    spans.push(span(
        "wrld_e",
        start + DAY_MS + 8 * HOUR,
        start + DAY_MS + 9 * HOUR,
    ));
    spans.push(span("wrld_x", start + 2 * HOUR, start + 3 * HOUR));

    let day = moments::world_day(&spans, start, start + 3 * DAY_MS).unwrap();

    assert_eq!(day.start_ms, start + DAY_MS);
    assert_eq!(day.count, 5);
    assert_eq!(
        day.worlds,
        ["wrld_e", "wrld_d", "wrld_c", "wrld_b", "wrld_a"]
    );
    assert!(moments::world_day(&spans[..4], start, start + 3 * DAY_MS).is_none());
}

#[test]
fn world_day_keeps_every_world_of_a_busy_day() {
    let start = year_start();
    let worlds: Vec<String> = (0..41).map(|index| format!("wrld_{index}")).collect();
    let spans: Vec<ActivityLocationSpan> = worlds
        .iter()
        .enumerate()
        .map(|(index, world)| {
            let at = start + index as i64 * 60_000;
            span(world, at, at + 60_000)
        })
        .collect();

    let day = moments::world_day(&spans, start, start + DAY_MS).unwrap();

    assert_eq!(day.count, 41);
    assert_eq!(day.worlds, worlds);
}

#[test]
fn crowded_day_counts_each_person_once_per_local_day() {
    let start = year_start();
    let mut presence: Vec<AnnualRecapPresence> = (0..20)
        .map(|index| {
            stay(
                &format!("usr_{index}"),
                start + HOUR,
                start + 2 * HOUR,
                false,
            )
        })
        .collect();
    presence.push(stay("usr_0", start + 3 * HOUR, start + 4 * HOUR, false));
    presence.push(stay("usr_late", start - HOUR, start - 1, false));

    let day = moments::crowded_day(&presence, start, start + DAY_MS).unwrap();

    assert_eq!((day.start_ms, day.count), (start, 20));
    assert!(moments::crowded_day(&presence[1..20], start, start + DAY_MS).is_none());
}

#[test]
fn longest_stay_needs_three_hours_and_is_clipped_to_the_year() {
    let start = year_start();
    let spans = [
        span("wrld_new_year", start - 5 * HOUR, start + 2 * HOUR),
        span("wrld_long", start + 10 * HOUR, start + 14 * HOUR),
    ];

    let stay = moments::longest_stay(&spans, start, start + DAY_MS).unwrap();
    assert_eq!(
        (stay.world.world_id.as_str(), stay.minutes),
        ("wrld_long", 240)
    );
    assert!(moments::longest_stay(&spans[..1], start, start + DAY_MS).is_none());
}

#[test]
fn late_night_is_the_latest_world_entry_between_one_and_six_local_time() {
    let start = year_start();
    let spans = [
        span("wrld_midnight", start + 30 * 60_000, start + HOUR),
        span(
            "wrld_three",
            start + DAY_MS + 3 * HOUR,
            start + DAY_MS + 4 * HOUR,
        ),
        span(
            "wrld_five",
            start + 2 * DAY_MS + 5 * HOUR,
            start + 2 * DAY_MS + 6 * HOUR,
        ),
        span(
            "wrld_morning",
            start + 3 * DAY_MS + 7 * HOUR,
            start + 3 * DAY_MS + 8 * HOUR,
        ),
    ];

    let night = moments::late_night(&spans, start, start + 4 * DAY_MS, JST).unwrap();
    assert_eq!(night.world.world_id, "wrld_five");
    assert_eq!(night.at_ms, start + 2 * DAY_MS + 5 * HOUR);
    assert!(moments::late_night(&spans[..1], start, start + 4 * DAY_MS, JST).is_none());
}

#[test]
fn videos_rank_by_days_played_and_keep_the_latest_title() {
    let start = year_start();
    let play = |url: &str, title: &str, at_ms: i64| AnnualRecapVideoPlay {
        at_ms,
        url: url.into(),
        title: title.into(),
    };
    let mut plays = vec![
        play("https://a", "", start + HOUR),
        play("https://a", "Old A", start + DAY_MS + HOUR),
        play("https://a", "New A", start + 2 * DAY_MS + HOUR),
        play("https://a", "", start + 3 * DAY_MS + HOUR),
        play("https://loop", "Loop", start + HOUR),
        play("https://loop", "Loop", start + 2 * HOUR),
        play("https://loop", "Loop", start + 3 * HOUR),
        play("https://untitled", "", start + HOUR),
        play("https://untitled", "", start + DAY_MS + HOUR),
        play("", "No url", start + HOUR),
        play("https://last-year", "Old", start - HOUR),
    ];
    for index in 0..3 {
        plays.push(play(&format!("https://x{index}"), "X", start + HOUR));
    }

    let videos = moments::videos(&plays, start, start + 10 * DAY_MS).unwrap();

    assert_eq!(videos.distinct_count, 6);
    let top: Vec<(&str, i64, i64)> = videos
        .top
        .iter()
        .map(|video| (video.title.as_str(), video.days, video.plays))
        .collect();
    assert_eq!(
        top,
        [("New A", 4, 4), ("https://untitled", 2, 2), ("Loop", 1, 3)]
    );
    assert!(moments::videos(&plays[..9], start, start + 10 * DAY_MS).is_none());
}

#[test]
fn gathering_is_the_group_with_most_time_and_its_main_world() {
    let start = year_start();
    let visit = |group: &str, world: &str, at_ms: i64, hours: i64| AnnualRecapGroupVisit {
        at_ms,
        group_name: group.into(),
        world: AnnualRecapPlace {
            world_id: world.into(),
            world_name: world.into(),
        },
        duration_ms: hours * HOUR,
    };
    let visits = [
        visit("Night Club", "wrld_bar", start + HOUR, 1),
        visit("Night Club", "wrld_stage", start + DAY_MS, 2),
        visit("Night Club", "wrld_bar", start + 2 * DAY_MS, 0),
        visit("Tea Room", "wrld_tea", start + HOUR, 2),
        visit("", "wrld_public", start + HOUR, 9),
        visit("Old Group", "wrld_old", start - DAY_MS, 9),
    ];

    let gatherings = moments::gatherings(&visits, start, start + 10 * DAY_MS, JST);

    let ranked: Vec<(&str, i64, i64)> = gatherings
        .iter()
        .map(|gathering| {
            (
                gathering.group_name.as_str(),
                gathering.minutes,
                gathering.visits,
            )
        })
        .collect();
    assert_eq!(ranked, [("Night Club", 180, 2), ("Tea Room", 120, 1)]);
    assert_eq!(gatherings[0].world.as_ref().unwrap().world_id, "wrld_stage");
    assert_eq!(gatherings[0].weekday, None);
    assert_eq!(
        moments::gatherings(&visits[3..4], start, start + 10 * DAY_MS, JST).len(),
        1
    );
    assert!(moments::gatherings(&visits[..1], start, start + 10 * DAY_MS, JST).is_empty());
}

#[test]
fn gathering_weekday_needs_enough_weeks_on_the_same_day() {
    let start = year_start();
    let saturday = start + 2 * DAY_MS + 14 * HOUR;
    let visit = |at_ms: i64| AnnualRecapGroupVisit {
        at_ms,
        group_name: "Club".into(),
        world: AnnualRecapPlace::default(),
        duration_ms: HOUR,
    };
    let mut visits: Vec<AnnualRecapGroupVisit> = (0..6)
        .map(|week| visit(saturday + week * 7 * DAY_MS))
        .collect();
    visits.push(visit(start + 5 * DAY_MS + 14 * HOUR));
    let to_ms = start + 60 * DAY_MS;

    assert_eq!(
        moments::gatherings(&visits, start, to_ms, JST)[0].weekday,
        Some(6)
    );
    assert_eq!(
        moments::gatherings(&visits[1..], start, to_ms, JST)[0].weekday,
        None
    );
}

#[test]
fn regulars_rank_people_by_time_together() {
    let start = year_start();
    let presence = [
        stay("usr_short", start + HOUR, start + 2 * HOUR, false),
        stay("usr_long", start + HOUR, start + 4 * HOUR, true),
        stay("usr_short", start + 5 * HOUR, start + 6 * HOUR, false),
        stay("usr_old", start - 9 * HOUR, start - HOUR, true),
    ];

    let people: Vec<String> = moments::regulars(&presence, start, start + DAY_MS, 5)
        .into_iter()
        .map(|person| person.user_id)
        .collect();

    assert_eq!(people, ["usr_long", "usr_short"]);
}

#[test]
fn duo_day_needs_one_friend_for_most_of_a_long_day() {
    let start = year_start();
    let spans = [span("wrld_home", start + 10 * HOUR, start + 14 * HOUR)];
    let intervals = merge_intervals(&spans);
    let alone_with_alice = [
        stay(
            "usr_alice",
            start + 10 * HOUR,
            start + 13 * HOUR + 30 * 60_000,
            true,
        ),
        stay(
            "usr_bob",
            start + 10 * HOUR,
            start + 10 * HOUR + 20 * 60_000,
            true,
        ),
        stay("usr_stranger", start + 10 * HOUR, start + 14 * HOUR, false),
    ];

    let duo =
        moments::duo_day(&spans, &intervals, &alone_with_alice, start, start + DAY_MS).unwrap();
    assert_eq!(duo.person.user_id, "usr_alice");
    assert_eq!((duo.minutes, duo.online_minutes), (210, 240));
    assert_eq!(duo.world.unwrap().world_id, "wrld_home");

    let crowded = [
        alone_with_alice[0].clone(),
        stay("usr_bob", start + 10 * HOUR, start + 12 * HOUR, true),
    ];
    assert!(moments::duo_day(&spans, &intervals, &crowded, start, start + DAY_MS).is_none());
}

#[test]
fn friend_burst_reports_where_the_new_friends_were_met() {
    let start = year_start();
    let spans = [
        span(
            "wrld_club",
            start + DAY_MS + 20 * HOUR,
            start + DAY_MS + 23 * HOUR,
        ),
        span("wrld_home", start + DAY_MS + 23 * HOUR, start + 2 * DAY_MS),
    ];
    let adds: Vec<AnnualRecapFriendAdd> = ["usr_a", "usr_b", "usr_c"]
        .iter()
        .map(|user_id| AnnualRecapFriendAdd {
            added_ms: start + DAY_MS + 23 * HOUR,
            person: AnnualRecapPerson {
                user_id: (*user_id).into(),
                display_name: user_id.to_uppercase(),
            },
        })
        .collect();
    let presence = [
        stay(
            "usr_a",
            start + DAY_MS + 21 * HOUR,
            start + DAY_MS + 22 * HOUR,
            true,
        ),
        stay(
            "usr_b",
            start + DAY_MS + 21 * HOUR,
            start + DAY_MS + 22 * HOUR,
            true,
        ),
    ];

    let burst = moments::friend_burst(&adds, &spans, &presence, start, start + 3 * DAY_MS).unwrap();

    assert_eq!(
        (burst.start_ms, burst.count, burst.met_count),
        (start + DAY_MS, 3, 2)
    );
    assert_eq!(burst.met_world.unwrap().world_id, "wrld_club");
    assert_eq!(burst.world_count, 2);
    let people: Vec<&str> = burst
        .people
        .iter()
        .map(|person| person.user_id.as_str())
        .collect();
    assert_eq!(people, ["usr_a", "usr_b", "usr_c"]);
    assert!(
        moments::friend_burst(&adds[..2], &spans, &presence, start, start + 3 * DAY_MS).is_none()
    );
}

fn daily(from_ms: i64, to_ms: i64, hour: i64, minutes: i64) -> Vec<(i64, i64)> {
    (0..)
        .map(|day| from_ms + day * DAY_MS + hour * HOUR)
        .take_while(|start| *start < to_ms)
        .map(|start| (start, start + minutes * MINUTE_MS))
        .collect()
}

fn half_year(first: (i64, i64), second: (i64, i64)) -> Option<AnnualRecapQuarters> {
    let (start, april) = (year_start(), local_month_start_ms(2026, 3, JST).unwrap());
    let july = local_month_start_ms(2026, 6, JST).unwrap();
    let mut intervals = daily(start, april, first.0, first.1);
    intervals.extend(daily(april, july, second.0, second.1));
    rhythm::quarters(&intervals, Some(start - DAY_MS), 2026, start, july, JST)
}

#[test]
fn quarters_tell_the_biggest_difference_first() {
    let quiet = half_year((21, 120), (21, 20)).unwrap();
    assert_eq!(quiet.quarters.len(), 2);
    assert_eq!(quiet.quarters[0].covered_days, 90);
    assert_eq!(quiet.quarters[0].start_hour, Some(21));
    assert_eq!(
        (
            quiet.headline.kind,
            quiet.headline.first,
            quiet.headline.second
        ),
        (AnnualRecapQuarterKind::Quiet, 1, 0)
    );

    let busiest = half_year((21, 120), (21, 60)).unwrap().headline;
    assert_eq!(
        (busiest.kind, busiest.first, busiest.second),
        (AnnualRecapQuarterKind::Busiest, 0, 1)
    );

    let shifted = half_year((21, 60), (1, 60)).unwrap().headline;
    assert_eq!(
        (shifted.kind, shifted.first, shifted.second),
        (AnnualRecapQuarterKind::StartShift, 0, 1)
    );

    assert!(half_year((21, 60), (22, 50)).is_none());
}

#[test]
fn quarters_do_not_count_days_before_records_began() {
    let (start, april) = (year_start(), local_month_start_ms(2026, 3, JST).unwrap());
    let july = local_month_start_ms(2026, 6, JST).unwrap();
    let late_start = april - 10 * DAY_MS;
    let mut intervals = daily(late_start, april, 21, 120);
    intervals.extend(daily(april, july, 21, 120));

    assert!(rhythm::quarters(&intervals, Some(late_start), 2026, start, july, JST).is_none());
}

#[test]
fn steady_start_hour_needs_enough_steady_sessions() {
    let start = year_start();
    let steady = daily(start, start + 25 * DAY_MS, 21, 60);
    assert_eq!(
        rhythm::steady_start_hour(&steady, start, start + 30 * DAY_MS, JST),
        Some(21)
    );
    assert_eq!(
        rhythm::steady_start_hour(&steady[..19], start, start + 30 * DAY_MS, JST),
        None
    );
    let scattered: Vec<(i64, i64)> = steady
        .iter()
        .enumerate()
        .map(|(index, (from, to))| {
            let shift = if index % 2 == 0 { 12 * HOUR } else { 0 };
            (from - shift, to - shift)
        })
        .collect();
    assert_eq!(
        rhythm::steady_start_hour(&scattered, start - DAY_MS, start + 30 * DAY_MS, JST),
        None
    );
}

#[test]
fn play_sessions_join_short_breaks() {
    assert_eq!(
        rhythm::play_sessions(&[
            (0, 10 * MINUTE_MS),
            (30 * MINUTE_MS, HOUR),
            (2 * HOUR, 3 * HOUR)
        ]),
        [(0, HOUR), (2 * HOUR, 3 * HOUR)]
    );
}

#[test]
fn discovery_is_the_new_world_visited_most() {
    let start = year_start();
    let visits = |world: &str, count: i64| -> Vec<ActivityLocationSpan> {
        (0..count)
            .map(|day| {
                span(
                    world,
                    start + (day + 1) * DAY_MS,
                    start + (day + 1) * DAY_MS + HOUR,
                )
            })
            .collect()
    };
    let mut spans = visits("wrld_new", 5);
    spans.extend(visits("wrld_known", 8));
    spans.extend(visits("wrld_few", 4));
    let earlier = BTreeSet::from(["wrld_known".to_string()]);

    let discovery = moments::discovery(&spans, &earlier, start, start + 30 * DAY_MS).unwrap();

    assert_eq!(discovery.world.world_id, "wrld_new");
    assert_eq!(
        (discovery.first_ms, discovery.visits, discovery.minutes),
        (start + DAY_MS, 5, 300)
    );
    assert!(moments::discovery(&spans[4..], &earlier, start, start + 30 * DAY_MS).is_none());
}

#[test]
fn comeback_is_the_longest_break_and_the_first_world_after_it() {
    let mut minutes = vec![0; 14];
    for day in [0, 9, 13] {
        minutes[day] = 10;
    }
    let days = days_with(&minutes, &[]);
    let spans = [
        span("wrld_before", days[0].start_ms, days[0].start_ms + HOUR),
        span(
            "wrld_back",
            days[9].start_ms + 2 * HOUR,
            days[9].start_ms + 3 * HOUR,
        ),
        span("wrld_later", days[13].start_ms, days[13].start_ms + HOUR),
    ];

    let comeback = moments::comeback(&days, &spans).unwrap();

    assert_eq!((comeback.days, comeback.return_ms), (8, days[9].start_ms));
    assert_eq!(comeback.world.unwrap().world_id, "wrld_back");
    assert!(moments::comeback(&days[..9], &spans).is_none());
    assert!(moments::comeback(&days_with(&[10, 0, 0, 0, 0, 0, 0, 10], &[]), &spans).is_none());
}

#[test]
fn companion_day_is_the_longest_day_together_and_its_main_world() {
    let start = year_start();
    let day = start + DAY_MS;
    let spans = [
        span("wrld_a", day + HOUR, day + 4 * HOUR),
        span("wrld_b", day + 4 * HOUR, day + 5 * HOUR),
    ];
    let alice = AnnualRecapPerson {
        user_id: "usr_alice".into(),
        display_name: "Alice".into(),
    };
    let presence = [
        stay("usr_alice", day + HOUR, day + 5 * HOUR, true),
        stay(
            "usr_alice",
            start + 2 * DAY_MS,
            start + 2 * DAY_MS + HOUR,
            true,
        ),
        stay("usr_bob", day + HOUR, day + 10 * HOUR, true),
    ];
    let adds = [AnnualRecapFriendAdd {
        added_ms: start + HOUR,
        person: alice.clone(),
    }];

    let together =
        moments::companion_day(&alice, &spans, &presence, &adds, start, start + 3 * DAY_MS)
            .unwrap();

    assert_eq!((together.start_ms, together.minutes), (day, 240));
    assert_eq!(together.world.unwrap().world_id, "wrld_a");
    assert_eq!(together.added_ms, Some(start + HOUR));
    assert!(moments::companion_day(
        &alice,
        &spans,
        &presence[1..],
        &adds,
        start,
        start + 3 * DAY_MS
    )
    .is_none());
}

fn busy_view() -> AnnualRecapView {
    let place = |world_id: &str| AnnualRecapPlace {
        world_id: world_id.into(),
        world_name: world_id.into(),
    };
    AnnualRecapView {
        worlds: AnnualRecapWorlds {
            top: vec![AnnualRecapWorld {
                world_id: "wrld_top".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        people: AnnualRecapPeople {
            encountered: 300,
            new_friends: 10,
            companions: vec![AnnualRecapCompanion::default()],
            ..Default::default()
        },
        quarters: Some(AnnualRecapQuarters::default()),
        rooms: Some(AnnualRecapRooms::default()),
        new_year: Some(AnnualRecapFirstVisit {
            world: place("wrld_new_year"),
            start_ms: 0,
        }),
        photo_reel: vec![AnnualRecapMonthPhoto::default(); 6],
        videos: Some(AnnualRecapVideos {
            distinct_count: 40,
            ..Default::default()
        }),
        moments: AnnualRecapMoments {
            discovery: Some(AnnualRecapDiscovery {
                world: place("wrld_found"),
                visits: 40,
                ..Default::default()
            }),
            world_day: Some(AnnualRecapWorldDay {
                count: 40,
                ..Default::default()
            }),
            longest_stay: Some(AnnualRecapStay {
                minutes: 900,
                ..Default::default()
            }),
            comeback: Some(AnnualRecapComeback {
                days: 60,
                ..Default::default()
            }),
            friend_burst: Some(AnnualRecapFriendBurst {
                count: 12,
                ..Default::default()
            }),
            companion_day: Some(AnnualRecapCompanionDay {
                minutes: 900,
                ..Default::default()
            }),
            gatherings: vec![AnnualRecapGathering {
                minutes: 900,
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn world_at_finds_the_room_a_photo_was_taken_in() {
    let start = year_start();
    let spans = [
        span("wrld_a", start, start + HOUR),
        span("wrld_b", start + 2 * HOUR, start + 3 * HOUR),
    ];
    assert_eq!(
        world_at(&spans, start + 2 * HOUR).unwrap().world_id,
        "wrld_b"
    );
    assert!(world_at(&spans, start + HOUR + 1).is_none());
}

#[test]
fn room_split_merges_plus_variants_and_needs_enough_time() {
    let slice = |access: &str, minutes: i64| ActivityPageAccessSlice {
        access: access.into(),
        minutes,
    };
    let rooms = room_split(&[
        slice("invite", 300),
        slice("invitePlus", 100),
        slice("friendsPlus", 200),
        slice("public", 50),
        slice("group", 90),
        slice("unknown", 1_000),
    ])
    .unwrap();
    assert_eq!(rooms.invite_minutes, 400);
    assert_eq!(rooms.friends_minutes, 200);
    assert_eq!(rooms.public_minutes, 50);
    assert_eq!(rooms.group_minutes, 90);

    assert!(room_split(&[slice("public", 100), slice("group", 5_000)]).is_none());
}

#[test]
fn recap_pages_keep_the_fixed_pages_for_a_quiet_year() {
    assert_eq!(
        pages::recap_pages(&AnnualRecapView::default()),
        [
            AnnualRecapPage::Intro,
            AnnualRecapPage::Hours,
            AnnualRecapPage::BridgeTravel,
            AnnualRecapPage::BridgePeople,
            AnnualRecapPage::Summary,
        ]
    );
}

#[test]
fn recap_pages_cap_each_chapter_and_the_optional_total() {
    use AnnualRecapPage::*;
    assert_eq!(
        pages::recap_pages(&busy_view()),
        [
            Intro,
            Hours,
            Quarters,
            BridgeTravel,
            NewYear,
            Worlds,
            Discovery,
            WorldDay,
            Stay,
            BridgePeople,
            People,
            Rooms,
            FriendDay,
            Companions,
            CompanionDay,
            Friends,
            BridgePhotos,
            Reel,
            Summary,
        ]
    );
}

#[test]
fn recap_pages_tell_group_rooms_with_the_places() {
    let mut view = busy_view();
    view.moments = AnnualRecapMoments {
        gatherings: view.moments.gatherings,
        ..Default::default()
    };

    let pages = pages::recap_pages(&view);
    let at = |page| pages.iter().position(|other| *other == page).unwrap();

    assert!(at(AnnualRecapPage::Gathering) > at(AnnualRecapPage::BridgeTravel));
    assert!(at(AnnualRecapPage::Gathering) < at(AnnualRecapPage::BridgePeople));
}

#[test]
fn recap_pages_add_photo_stats_only_with_the_photo_chapter() {
    let mut view = busy_view();
    view.photo_months = Some(AnnualRecapPhotoMonths::default());

    let pages = pages::recap_pages(&view);
    assert_eq!(
        pages[pages.len() - 4..],
        [
            AnnualRecapPage::BridgePhotos,
            AnnualRecapPage::PhotoStats,
            AnnualRecapPage::Reel,
            AnnualRecapPage::Summary
        ]
    );

    view.photo_reel.clear();
    assert!(!pages::recap_pages(&view).contains(&AnnualRecapPage::PhotoStats));
}

#[test]
fn recap_pages_show_the_calendar_after_enough_days() {
    let mut view = AnnualRecapView {
        active_days: 13,
        ..Default::default()
    };
    assert!(!pages::recap_pages(&view).contains(&AnnualRecapPage::Calendar));

    view.active_days = 14;
    assert_eq!(
        pages::recap_pages(&view)[..3],
        [
            AnnualRecapPage::Intro,
            AnnualRecapPage::Hours,
            AnnualRecapPage::Calendar
        ]
    );
}

#[test]
fn clock_counts_local_hours_and_finds_the_busiest_stretch_across_midnight() {
    let start = year_start();
    let day = |n: i64| start + n * DAY_MS;
    let intervals = [
        (day(1) + 22 * HOUR, day(2) + 2 * HOUR),
        (day(3) + 23 * HOUR, day(4) + HOUR),
        (day(5) + 9 * HOUR, day(5) + 12 * HOUR),
        (day(6) + 9 * HOUR, day(6) + 10 * HOUR),
    ];

    let clock = rhythm::clock(&intervals, start, day(30), JST).unwrap();

    let hour = |hour: usize| {
        clock.slot_minutes[hour * 6..hour * 6 + 6]
            .iter()
            .sum::<i64>()
    };
    assert_eq!(clock.slot_minutes.len(), 144);
    assert_eq!(clock.slot_minutes[22 * 6], 10);
    assert_eq!(hour(22), 60);
    assert_eq!(hour(23), 120);
    assert_eq!(hour(0), 120);
    assert_eq!(hour(9), 120);
    assert_eq!(clock.peak_start_hour, 22);
    assert!(rhythm::clock(&intervals[2..3], start, day(30), JST).is_none());
}

#[test]
fn recap_pages_skip_a_discovery_that_is_already_the_top_world() {
    let mut view = busy_view();
    view.moments.discovery.as_mut().unwrap().world.world_id = "wrld_top".into();

    let pages = pages::recap_pages(&view);

    assert!(!pages.contains(&AnnualRecapPage::Discovery));
    assert!(pages.contains(&AnnualRecapPage::Comeback));
}

#[test]
fn world_return_is_the_longest_time_away_from_one_world() {
    let start = year_start();
    let visit = |world: &str, day: i64, minutes: i64| {
        let at = start + day * DAY_MS + 10 * HOUR;
        span(world, at, at + minutes * MINUTE_MS)
    };
    let spans = [
        visit("wrld_lake", 3, 60),
        visit("wrld_lake", 90, 60),
        visit("wrld_lake", 100, 60),
        visit("wrld_park", 5, 30),
        visit("wrld_park", 40, 30),
        visit("wrld_blink", 1, 5),
        visit("wrld_blink", 200, 5),
    ];

    let back = moments::world_return(&spans, start, start + 365 * DAY_MS).unwrap();

    assert_eq!(back.world.world_id, "wrld_lake");
    assert_eq!(back.days, 86);
    assert_eq!(back.return_ms, start + 90 * DAY_MS + 10 * HOUR);
    assert!(moments::world_return(&spans[3..], start, start + 365 * DAY_MS).is_none());
}

#[test]
fn reunion_needs_a_friend_with_real_time_on_both_sides() {
    let start = year_start();
    let at = |day: i64, hours: i64| start + day * DAY_MS + hours * HOUR;
    let spans = [span("wrld_cafe", at(150, 0), at(150, 6))];
    let presence = [
        stay("usr_old_friend", at(10, 1), at(10, 3), true),
        stay("usr_old_friend", at(150, 1), at(150, 3), true),
        stay("usr_stranger", at(5, 1), at(5, 4), false),
        stay("usr_stranger", at(200, 1), at(200, 4), false),
        stay("usr_brief", at(20, 1), at(20, 1) + 5 * MINUTE_MS, true),
        stay("usr_brief", at(300, 1), at(300, 4), true),
    ];

    let reunion = moments::reunion(&spans, &presence, start, start + 365 * DAY_MS).unwrap();

    assert_eq!(reunion.user_id, "usr_old_friend");
    assert_eq!((reunion.days, reunion.return_ms), (139, at(150, 1)));
    assert_eq!(reunion.world.unwrap().world_id, "wrld_cafe");
    assert!(moments::reunion(&spans, &presence[2..], start, start + 365 * DAY_MS).is_none());
}

#[test]
fn world_shift_needs_a_different_world_with_real_time_at_each_end() {
    let start = year_start();
    let april = start + 90 * DAY_MS;
    let october = start + 273 * DAY_MS;
    let end = start + 365 * DAY_MS;
    let spans = [
        span("wrld_spring", start + DAY_MS, start + DAY_MS + 6 * HOUR),
        span("wrld_autumn", october + DAY_MS, october + DAY_MS + 6 * HOUR),
        span(
            "wrld_spring",
            october + 2 * DAY_MS,
            october + 2 * DAY_MS + HOUR,
        ),
    ];

    let shift = moments::world_shift(&spans, (start, april), (october, end)).unwrap();

    assert_eq!(
        (shift.early.world_id.as_str(), shift.late.world_id.as_str()),
        ("wrld_spring", "wrld_autumn")
    );
    assert!(moments::world_shift(&spans[..1], (start, april), (october, end)).is_none());
    let same = [
        span("wrld_spring", start + DAY_MS, start + DAY_MS + 6 * HOUR),
        span("wrld_spring", october + DAY_MS, october + DAY_MS + 6 * HOUR),
    ];
    assert!(moments::world_shift(&same, (start, april), (october, end)).is_none());
}

#[test]
fn former_friends_and_their_photos_are_washed_out() {
    let person = |user_id: &str| AnnualRecapPerson {
        user_id: user_id.into(),
        display_name: user_id.into(),
    };
    let photo = |path: &str, players: &[&str]| AnnualRecapMonthPhoto {
        month: 0,
        path: path.into(),
        player_ids: players.iter().map(|id| (*id).to_string()).collect(),
        ..Default::default()
    };
    let mut view = AnnualRecapView {
        people: AnnualRecapPeople {
            new_friends: 45,
            new_friend_people: vec![person("usr_gone"), person("usr_kept")],
            companions: vec![
                AnnualRecapCompanion {
                    user_id: "usr_gone".into(),
                    ..Default::default()
                },
                AnnualRecapCompanion {
                    user_id: "usr_kept".into(),
                    ..Default::default()
                },
            ],
            frequent: vec![
                AnnualRecapCompanion {
                    user_id: "usr_gone".into(),
                    ..Default::default()
                },
                AnnualRecapCompanion {
                    user_id: "usr_daily".into(),
                    ..Default::default()
                },
            ],
            regulars: vec![person("usr_gone"), person("usr_stranger")],
            first_met: Some(AnnualRecapFirstMet {
                user_id: "usr_gone".into(),
                ..Default::default()
            }),
            ..Default::default()
        },
        photo_reel: vec![
            photo("a.png", &["usr_kept"]),
            photo("b.png", &["usr_gone", "usr_kept"]),
        ],
        photo_months: Some(AnnualRecapPhotoMonths {
            photos: vec![
                AnnualRecapPhoto {
                    path: "month_gone.png".into(),
                    player_ids: vec!["usr_gone".into()],
                    ..Default::default()
                },
                AnnualRecapPhoto {
                    path: "month_kept.png".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        favorite_photos: vec![
            AnnualRecapPhoto {
                path: "fav_gone.png".into(),
                player_ids: vec!["usr_gone".into()],
                ..Default::default()
            },
            AnnualRecapPhoto {
                path: "fav_alone.png".into(),
                ..Default::default()
            },
        ],
        moments: AnnualRecapMoments {
            friend_burst: Some(AnnualRecapFriendBurst {
                count: 3,
                met_count: 3,
                people: vec![person("usr_gone"), person("usr_a"), person("usr_b")],
                ..Default::default()
            }),
            reunion: Some(AnnualRecapReunion {
                user_id: "usr_gone".into(),
                ..Default::default()
            }),
            ..Default::default()
        },
        ..Default::default()
    };

    wash::hide_former_friends(&mut view, &HashSet::from(["usr_gone".to_string()]));

    assert_eq!(view.people.new_friends, 44);
    assert_eq!(view.people.new_friend_people, [person("usr_kept")]);
    assert_eq!(view.people.companions[0].user_id, "usr_kept");
    assert_eq!(view.people.frequent.len(), 1);
    assert_eq!(view.people.frequent[0].user_id, "usr_daily");
    assert_eq!(view.people.regulars, [person("usr_stranger")]);
    assert!(view.people.first_met.is_none());
    assert_eq!(view.photo_reel, [photo("a.png", &["usr_kept"])]);
    assert_eq!(view.favorite_photos.len(), 1);
    assert_eq!(view.favorite_photos[0].path, "fav_alone.png");
    let months = view.photo_months.unwrap();
    assert_eq!(months.photos.len(), 1);
    assert_eq!(months.photos[0].path, "month_kept.png");
    assert!(view.moments.friend_burst.is_none());
    assert!(view.moments.reunion.is_none());
}

#[test]
fn stored_pages_only_shrink_when_their_content_is_gone() {
    let mut view = AnnualRecapView {
        pages: vec![
            AnnualRecapPage::Intro,
            AnnualRecapPage::Hours,
            AnnualRecapPage::Rooms,
            AnnualRecapPage::FriendDay,
            AnnualRecapPage::Summary,
        ],
        rooms: Some(AnnualRecapRooms::default()),
        quarters: Some(AnnualRecapQuarters::default()),
        ..Default::default()
    };

    pages::keep_present_pages(&mut view);

    assert_eq!(
        view.pages,
        [
            AnnualRecapPage::Intro,
            AnnualRecapPage::Hours,
            AnnualRecapPage::Rooms,
            AnnualRecapPage::Summary,
        ]
    );
}

#[test]
fn photos_missing_on_this_machine_take_the_photo_chapter_with_them() {
    let photo = |path: &str| AnnualRecapMonthPhoto {
        path: path.into(),
        ..Default::default()
    };
    let copied = |index: usize| format!("C:/Users/old/Pictures/VRChat/{index}.png");
    let mut view = AnnualRecapView {
        photo_reel: (0..6).map(|index| photo(&copied(index))).collect(),
        photo_months: Some(AnnualRecapPhotoMonths {
            counts: vec![6],
            busiest: 0,
            photos: vec![AnnualRecapPhoto {
                path: copied(0),
                ..Default::default()
            }],
        }),
        first_photo: Some(AnnualRecapPhoto {
            path: copied(0),
            ..Default::default()
        }),
        favorite_photos: vec![AnnualRecapPhoto {
            path: "here/fav.png".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(pages::recap_pages(&view).contains(&AnnualRecapPage::Reel));

    wash::hide_unreadable_photos(&mut view, |path| path.starts_with("here/"));

    assert!(view.photo_reel.is_empty());
    assert!(view.photo_months.as_ref().unwrap().photos.is_empty());
    assert!(view.first_photo.is_none());
    assert_eq!(view.favorite_photos.len(), 1);
    let pages = pages::recap_pages(&view);
    assert!(!pages.contains(&AnnualRecapPage::BridgePhotos));
    assert!(!pages.contains(&AnnualRecapPage::Reel));
}
