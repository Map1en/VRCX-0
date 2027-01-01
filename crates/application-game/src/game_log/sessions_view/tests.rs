use crate::ports::TestGameStateStore;
use crate::{GameLogSessionQueries, GameLogWriter};
use vrcx_0_contracts::game_log::{
    GameLogJoinLeaveEntry, GameLogLocationEntry, GameLogVideoPlayEntry, GameLogWriteBatch,
};

use super::*;

fn test_store(_name: &str) -> TestGameStateStore {
    TestGameStateStore::default()
}

fn location(
    created_at: &str,
    location: &str,
    world_id: &str,
    world_name: &str,
) -> GameLogLocationEntry {
    GameLogLocationEntry {
        created_at: created_at.to_string(),
        location: location.to_string(),
        world_id: world_id.to_string(),
        world_name: world_name.to_string(),
        time: 0,
        group_name: String::new(),
    }
}

fn join(
    created_at: &str,
    display_name: &str,
    location: &str,
    user_id: &str,
) -> GameLogJoinLeaveEntry {
    GameLogJoinLeaveEntry {
        created_at: created_at.to_string(),
        event_type: "OnPlayerJoined".to_string(),
        display_name: display_name.to_string(),
        location: location.to_string(),
        user_id: user_id.to_string(),
        world_name: String::new(),
        time: 0,
    }
}

fn leave(
    created_at: &str,
    display_name: &str,
    location: &str,
    user_id: &str,
    time: i64,
) -> GameLogJoinLeaveEntry {
    GameLogJoinLeaveEntry {
        created_at: created_at.to_string(),
        event_type: "OnPlayerLeft".to_string(),
        display_name: display_name.to_string(),
        location: location.to_string(),
        user_id: user_id.to_string(),
        world_name: String::new(),
        time,
    }
}

fn video(created_at: &str, url: &str, location: &str) -> GameLogVideoPlayEntry {
    GameLogVideoPlayEntry {
        created_at: created_at.to_string(),
        video_url: url.to_string(),
        video_name: "Clip".to_string(),
        video_id: String::new(),
        location: location.to_string(),
        display_name: String::new(),
        user_id: String::new(),
    }
}

fn write_rows(
    store: &TestGameStateStore,
    locations: Vec<GameLogLocationEntry>,
    join_leave: Vec<GameLogJoinLeaveEntry>,
    video_plays: Vec<GameLogVideoPlayEntry>,
) {
    let batch = GameLogWriteBatch {
        locations,
        join_leave,
        video_plays,
        ..Default::default()
    };
    store.write_game_log(&OwnerId::new(""), &batch).unwrap();
}

fn query(store: &TestGameStateStore, input: GameLogSessionsQueryInput) -> Vec<GameLogSessionDto> {
    game_log_sessions_query(store, &OwnerId::new(""), input).unwrap()
}

#[test]
fn returns_sessions_newest_first_with_video_merge() {
    let store = test_store("sessions-newest-first");
    write_rows(
        &store,
        vec![
            location("2026-01-01T10:00:00.000Z", "wrld_old:1", "wrld_old", "Old"),
            location("2026-01-01T11:00:00.000Z", "wrld_new:1", "wrld_new", "New"),
        ],
        vec![join("2026-01-01T10:00:01.000Z", "A", "wrld_old:1", "usr_a")],
        vec![
            video("2026-01-01T11:00:01.000Z", "https://v.test/a", "wrld_new:1"),
            video("2026-01-01T11:00:02.000Z", "https://v.test/a", "wrld_new:1"),
        ],
    );

    let sessions = query(&store, GameLogSessionsQueryInput::default());

    assert_eq!(
        sessions
            .iter()
            .map(|s| s.world_id.as_str())
            .collect::<Vec<_>>(),
        vec!["wrld_new", "wrld_old"]
    );
    assert_eq!(sessions[0].events.len(), 1);
    assert_eq!(sessions[0].events[0].type_, "VideoPlay");
    assert_eq!(sessions[0].events[0].play_count, Some(2));
    assert_eq!(sessions[1].events[0].user_id.as_deref(), Some("usr_a"));
}

#[test]
fn returns_duration_rows_within_the_session_visit() {
    let store = test_store("session-player-duration-rows");
    let session_location = "wrld_test:1";
    write_rows(
        &store,
        vec![location(
            "2026-01-01T10:00:00.000Z",
            session_location,
            "wrld_test",
            "Test",
        )],
        vec![
            leave(
                "2025-01-01T10:01:00.000Z",
                "Alice",
                session_location,
                "usr_alice",
                60_000,
            ),
            leave(
                "2026-01-01T10:01:00.000Z",
                "Renamed Alice",
                session_location,
                "usr_alice",
                90_000,
            ),
            leave(
                "2026-01-01T10:02:00.000Z",
                "Ignored by duration calculation",
                session_location,
                "",
                0,
            ),
        ],
        Vec::new(),
    );

    let sessions = query(&store, GameLogSessionsQueryInput::default());

    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].player_duration_rows.len(), 2);
    assert_eq!(
        sessions[0].player_duration_rows[0].display_name,
        "Renamed Alice"
    );
    assert_eq!(sessions[0].player_duration_rows[0].user_id, "usr_alice");
    assert_eq!(sessions[0].player_duration_rows[0].time, 90_000);
    assert_eq!(sessions[0].player_duration_rows[1].time, 0);
}

#[test]
fn splits_duration_rows_between_visits_to_the_same_instance() {
    let store = test_store("session-player-duration-revisit");
    let revisited = "wrld_home:1";
    let mut first_visit = location("2026-01-01T00:41:00.000Z", revisited, "wrld_home", "Home");
    first_visit.time = 9_720_000;
    let mut detour = location(
        "2026-01-01T03:23:00.000Z",
        "wrld_away:1",
        "wrld_away",
        "Away",
    );
    detour.time = 360_000;
    let mut second_visit = location("2026-01-01T03:44:00.000Z", revisited, "wrld_home", "Home");
    second_visit.time = 360_000;
    write_rows(
        &store,
        vec![first_visit, detour, second_visit],
        vec![
            leave(
                "2026-01-01T03:23:00.000Z",
                "Alice",
                revisited,
                "usr_alice",
                10_080_000,
            ),
            leave(
                "2026-01-01T03:50:00.000Z",
                "Alice",
                revisited,
                "usr_alice",
                360_000,
            ),
            leave(
                "2026-01-01T09:00:00.000Z",
                "Bob",
                revisited,
                "usr_bob",
                18_000_000,
            ),
        ],
        Vec::new(),
    );

    let sessions = query(&store, GameLogSessionsQueryInput::default());

    assert_eq!(
        sessions
            .iter()
            .map(|s| (s.location.as_str(), s.player_duration_rows.len()))
            .collect::<Vec<_>>(),
        vec![(revisited, 1), ("wrld_away:1", 0), (revisited, 1)]
    );
    assert_eq!(sessions[0].player_duration_rows[0].time, 360_000);
    assert_eq!(sessions[2].player_duration_rows[0].time, 10_080_000);
}

#[test]
fn filters_sessions_by_favorite_user() {
    let store = test_store("sessions-favorite");
    write_rows(
        &store,
        vec![
            location("2026-01-01T10:00:00.000Z", "wrld_a:1", "wrld_a", "A"),
            location("2026-01-01T11:00:00.000Z", "wrld_b:1", "wrld_b", "B"),
        ],
        vec![
            join("2026-01-01T10:00:01.000Z", "A", "wrld_a:1", "usr_a"),
            join("2026-01-01T11:00:01.000Z", "B", "wrld_b:1", "usr_b"),
        ],
        Vec::new(),
    );

    let sessions = query(
        &store,
        GameLogSessionsQueryInput {
            favorite_user_ids: vec!["usr_b".to_string()],
            ..Default::default()
        },
    );

    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].world_id, "wrld_b");
    assert_eq!(sessions[0].events[0].is_favorite, Some(true));
}

#[test]
fn filtered_live_head_rebuilds_only_the_latest_rows_and_omits_the_window_edge() {
    let store = test_store("sessions-filtered-live-head");
    write_rows(
        &store,
        vec![
            location("2026-01-01T10:00:00.000Z", "wrld_a:1", "wrld_a", "A"),
            location("2026-01-01T11:00:00.000Z", "wrld_b:1", "wrld_b", "B"),
            location("2026-01-01T12:00:00.000Z", "wrld_c:1", "wrld_c", "C"),
            location("2026-01-01T13:00:00.000Z", "wrld_d:1", "wrld_d", "D"),
        ],
        vec![
            join("2026-01-01T10:00:01.000Z", "Fav", "wrld_a:1", "usr_fav"),
            join("2026-01-01T11:00:01.000Z", "Fav", "wrld_b:1", "usr_fav"),
            join("2026-01-01T12:00:01.000Z", "Other", "wrld_c:1", "usr_other"),
            join("2026-01-01T13:00:01.000Z", "Fav", "wrld_d:1", "usr_fav"),
        ],
        Vec::new(),
    );
    let input = GameLogSessionsQueryInput {
        favorite_user_ids: vec!["usr_fav".to_string()],
        limit: 3,
        ..Default::default()
    };
    let world_ids = |sessions: Vec<GameLogSessionDto>| {
        sessions
            .into_iter()
            .map(|session| session.world_id)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        world_ids(query(&store, input.clone())),
        vec!["wrld_d", "wrld_b", "wrld_a"]
    );
    assert_eq!(
        world_ids(query(
            &store,
            GameLogSessionsQueryInput {
                live_head: true,
                ..input
            }
        )),
        vec!["wrld_d"]
    );
}

fn write_recent_then_older_import(store: &TestGameStateStore) {
    write_rows(
        store,
        vec![
            location("2026-01-01T11:00:00.000Z", "wrld_b:1", "wrld_b", "B"),
            location("2026-01-01T12:00:00.000Z", "wrld_c:1", "wrld_c", "C"),
        ],
        vec![
            join("2026-01-01T11:00:01.000Z", "Fav", "wrld_b:1", "usr_fav"),
            join("2026-01-01T12:00:01.000Z", "Fav", "wrld_c:1", "usr_fav"),
        ],
        Vec::new(),
    );
    write_rows(
        store,
        vec![
            location("2025-01-01T10:00:00.000Z", "wrld_x:1", "wrld_x", "X"),
            location("2025-01-01T11:00:00.000Z", "wrld_y:1", "wrld_y", "Y"),
        ],
        vec![
            join("2025-01-01T10:00:01.000Z", "Fav", "wrld_x:1", "usr_fav"),
            join("2025-01-01T11:00:01.000Z", "Fav", "wrld_y:1", "usr_fav"),
        ],
        Vec::new(),
    );
}

#[test]
fn filtered_live_head_omits_the_oldest_visit_after_importing_an_older_log() {
    let store = test_store("sessions-live-head-import");
    write_recent_then_older_import(&store);

    let sessions = query(
        &store,
        GameLogSessionsQueryInput {
            favorite_user_ids: vec!["usr_fav".to_string()],
            limit: 3,
            live_head: true,
            ..Default::default()
        },
    );

    assert_eq!(
        sessions
            .iter()
            .map(|session| session.world_id.as_str())
            .collect::<Vec<_>>(),
        vec!["wrld_c", "wrld_b"]
    );
}

#[test]
fn batched_search_returns_the_newest_matches_after_importing_an_older_log() {
    let store = test_store("sessions-batched-import");
    write_recent_then_older_import(&store);
    let no_favorites = HashSet::new();
    let search = |limit| {
        search_sessions_by_batches(
            &store,
            &OwnerId::new(""),
            SessionSearch {
                batch_size: 1,
                limit,
                search_limit: 50_000,
                filters: &[],
                favorite_user_ids: &no_favorites,
                search: "fav",
            },
        )
        .unwrap()
        .into_iter()
        .map(|session| session.world_id)
        .collect::<Vec<_>>()
    };

    assert_eq!(search(2), vec!["wrld_c", "wrld_b"]);
    assert_eq!(search(10), vec!["wrld_c", "wrld_b", "wrld_y", "wrld_x"]);
}

#[test]
fn global_search_matches_world_name_header() {
    let store = test_store("sessions-search");
    write_rows(
        &store,
        vec![
            location(
                "2026-01-01T10:00:00.000Z",
                "wrld_a:1",
                "wrld_a",
                "Alpha World",
            ),
            location(
                "2026-01-01T11:00:00.000Z",
                "wrld_b:1",
                "wrld_b",
                "Beta World",
            ),
        ],
        vec![
            join("2026-01-01T10:00:01.000Z", "A", "wrld_a:1", "usr_a"),
            join("2026-01-01T11:00:01.000Z", "B", "wrld_b:1", "usr_b"),
        ],
        Vec::new(),
    );

    let sessions = query(
        &store,
        GameLogSessionsQueryInput {
            search: "alpha".to_string(),
            ..Default::default()
        },
    );

    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].world_name, "Alpha World");
}

#[test]
fn marks_sessions_without_local_log_events_as_remote() {
    let store = test_store("sessions-remote");
    write_rows(
        &store,
        vec![
            location("2026-01-01T10:00:00.000Z", "wrld_pc:1", "wrld_pc", "PC"),
            location(
                "2026-01-01T11:00:00.000Z",
                "wrld_quest:1",
                "wrld_quest",
                "Quest",
            ),
        ],
        vec![join(
            "2026-01-01T10:00:01.000Z",
            "Me",
            "wrld_pc:1",
            "usr_me",
        )],
        Vec::new(),
    );

    let sessions = query(
        &store,
        GameLogSessionsQueryInput {
            filters: vec!["Location".to_string(), "VideoPlay".to_string()],
            ..Default::default()
        },
    );

    assert_eq!(
        sessions
            .iter()
            .map(|s| (s.world_id.as_str(), s.events.len(), s.remote))
            .collect::<Vec<_>>(),
        vec![("wrld_quest", 0, true), ("wrld_pc", 0, false)]
    );
}

fn rebuild_every_batch(
    store: &TestGameStateStore,
    search: &SessionSearch<'_>,
) -> Vec<SessionSegmentOut> {
    let owner = OwnerId::new("");
    let fetch_count = search.batch_size + 1;
    let mut all_locations: Vec<SessionLocationInput> = Vec::new();
    let mut all_events: Vec<SessionEventInput> = Vec::new();
    let mut before: Option<(String, i64)> = None;
    let mut has_more = true;
    let mut accumulated_locations: i64 = 0;
    let mut latest: Vec<SessionSegmentOut> = Vec::new();
    while has_more
        && (latest.len() as i64) < search.limit
        && accumulated_locations < search.search_limit
    {
        let batch = store
            .session_location_segments(
                &owner,
                before
                    .as_ref()
                    .map(|(created_at, id)| (created_at.as_str(), *id)),
                fetch_count,
            )
            .unwrap();
        let has_extra_tail = batch.len() as i64 >= fetch_count;
        let effective = if has_extra_tail {
            &batch[..batch.len() - 1]
        } else {
            &batch[..]
        };
        if effective.is_empty() {
            break;
        }
        let location_inputs = build_location_inputs(effective);
        let batch_events =
            load_session_events(store, &owner, &location_inputs, search.favorite_user_ids).unwrap();
        before = effective.last().map(|row| (row.created_at.clone(), row.id));
        accumulated_locations += effective.len() as i64;
        all_locations.extend(location_inputs);
        all_events.extend(batch_events);
        has_more = has_extra_tail && accumulated_locations < search.search_limit;
        let built = build_game_log_sessions(&all_locations, &all_events);
        latest = filter_sessions(
            built,
            search.filters,
            search.favorite_user_ids,
            search.search,
        );
        latest.truncate(search.limit as usize);
    }
    latest
}

fn write_shuffled_history(store: &TestGameStateStore) {
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move |bound: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % bound
    };
    let base = 1_767_261_600_000_i64;
    let mut locations = Vec::new();
    let mut join_leave = Vec::new();
    let mut video_plays = Vec::new();
    let mut previous_location = String::new();
    let mut earlier_location = String::new();
    let mut previous_at = base;
    for index in 0..120_i64 {
        let at = match next(8) {
            0 => base + (index - 6) * 60_000,
            1 | 2 => previous_at,
            _ => base + index * 60_000,
        };
        let world = index % 5;
        let instance = format!("wrld_{world}:{index}");
        locations.push(location(
            &epoch_to_iso(at),
            &instance,
            &format!("wrld_{world}"),
            &format!("World {world}"),
        ));
        for _ in 0..next(6) {
            let event_at = epoch_to_iso(at + [0, 0, 5_000, 30_000, 59_000][next(5) as usize]);
            let event_location = match next(5) {
                0 => previous_location.clone(),
                1 => earlier_location.clone(),
                2 => String::new(),
                _ => instance.clone(),
            };
            let user = next(10);
            let user_id = format!("usr_{user}");
            let name = format!("Name {user}");
            match next(3) {
                0 => join_leave.push(join(&event_at, &name, &event_location, &user_id)),
                1 => join_leave.push(leave(&event_at, &name, &event_location, &user_id, 1_000)),
                _ => video_plays.push(video(
                    &event_at,
                    &format!("https://v.test/{}", next(4)),
                    &event_location,
                )),
            }
        }
        earlier_location = std::mem::replace(&mut previous_location, instance);
        previous_at = at;
    }
    write_rows(store, locations, join_leave, video_plays);
}

#[test]
fn batched_search_matches_rebuilding_every_accumulated_batch() {
    let store = test_store("sessions-batched-search");
    write_shuffled_history(&store);
    let owner = OwnerId::new("");
    let favorites: HashSet<String> = ["usr_3".to_string()].into_iter().collect();
    let no_favorites = HashSet::new();
    let filter_sets: [Vec<String>; 4] = [
        Vec::new(),
        vec!["OnPlayerJoined".to_string()],
        vec!["Location".to_string(), "VideoPlay".to_string()],
        vec!["PortalSpawn".to_string()],
    ];
    let mut compared = 0;
    for (batch_index, batch_size) in [2, 3, 7, 40, 500].into_iter().enumerate() {
        for (search_index, search) in ["a", "World 2", "usr_7", "name 3", "clip", "zzqxv"]
            .into_iter()
            .enumerate()
        {
            for variant in 0..4 {
                let rotation = batch_index + search_index + variant;
                let input = SessionSearch {
                    batch_size,
                    limit: [1, 3, 10, 1000][rotation % 4],
                    search_limit: if variant == 3 { 9 } else { 50_000 },
                    filters: &filter_sets[rotation % filter_sets.len()],
                    favorite_user_ids: if variant % 2 == 0 {
                        &no_favorites
                    } else {
                        &favorites
                    },
                    search,
                };
                let expected = rebuild_every_batch(&store, &input);
                let actual = search_sessions_by_batches(&store, &owner, input).unwrap();
                assert_eq!(
                    actual, expected,
                    "batch {batch_size}, search {search:?}, variant {variant}"
                );
                compared += usize::from(!expected.is_empty());
            }
        }
    }
    assert!(compared > 40);
}

#[test]
fn batched_search_keeps_events_of_a_same_second_neighbour_out_of_the_rebuilt_sessions() {
    let store = test_store("sessions-batched-same-second");
    let at = |minute: i64| epoch_to_iso(1_767_261_600_000 + minute * 60_000);
    let fillers = (0..6)
        .map(|index| join(&at(0), "Filler", "wrld_0:0", &format!("usr_f{index}")))
        .collect::<Vec<_>>();
    write_rows(
        &store,
        [(0, 0), (1, 1), (2, 2), (3, 3), (4, 3), (5, 4)]
            .into_iter()
            .map(|(index, minute)| {
                location(
                    &at(minute),
                    &format!("wrld_{index}:{index}"),
                    &format!("wrld_{index}"),
                    &format!("World {index}"),
                )
            })
            .collect(),
        fillers
            .into_iter()
            .chain([join(&at(3), "Late", "wrld_2:2", "usr_late")])
            .collect(),
        Vec::new(),
    );
    let no_favorites = HashSet::new();
    let input = SessionSearch {
        batch_size: 1,
        limit: 1000,
        search_limit: 50_000,
        filters: &[],
        favorite_user_ids: &no_favorites,
        search: "world",
    };

    let expected = rebuild_every_batch(&store, &input);
    let actual = search_sessions_by_batches(&store, &OwnerId::new(""), input).unwrap();

    assert_eq!(actual, expected);
}
