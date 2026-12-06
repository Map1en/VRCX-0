use vrcx_0_contracts::annual_recap::{AnnualRecapPage, AnnualRecapView};

use super::model::MINUTE_MS;
use super::moments::{
    MIN_AWAY_DAYS, MIN_COMEBACK_DAYS, MIN_COMPANION_DAY_MS, MIN_DISCOVERY_VISITS, MIN_FRIEND_BURST,
    MIN_GATHERING_MS, MIN_STAY_MS, MIN_VIDEOS, MIN_WORLD_DAY,
};

const MIN_REEL_PHOTOS: usize = 6;
const MIN_CALENDAR_DAYS: i64 = 14;
const MAX_OPTIONAL_PAGES: usize = 7;
const TIME_PAGES: usize = 1;
const TRAVEL_PAGES: usize = 4;
const PEOPLE_PAGES: usize = 3;
const MAX_STRENGTH: f64 = 4.0;
const ALWAYS: f64 = 100.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Chapter {
    Time,
    Travel,
    People,
}

struct Candidate {
    page: AnnualRecapPage,
    chapter: Chapter,
    strength: f64,
}

fn strength(value: i64, threshold: i64) -> f64 {
    (value as f64 / threshold.max(1) as f64).min(MAX_STRENGTH)
}

fn candidates(view: &AnnualRecapView) -> Vec<Candidate> {
    let moments = &view.moments;
    let lead_world = view.worlds.top.first().map(|world| world.world_id.as_str());
    let options: [(AnnualRecapPage, Chapter, Option<f64>); 12] = [
        (
            AnnualRecapPage::Quarters,
            Chapter::Time,
            view.quarters.as_ref().map(|_| ALWAYS),
        ),
        (
            AnnualRecapPage::NewYear,
            Chapter::Travel,
            view.new_year.as_ref().map(|_| ALWAYS),
        ),
        (
            AnnualRecapPage::Discovery,
            Chapter::Travel,
            moments
                .discovery
                .as_ref()
                .filter(|discovery| Some(discovery.world.world_id.as_str()) != lead_world)
                .map(|discovery| strength(discovery.visits, MIN_DISCOVERY_VISITS)),
        ),
        (
            AnnualRecapPage::WorldDay,
            Chapter::Travel,
            moments
                .world_day
                .as_ref()
                .map(|day| strength(day.count, MIN_WORLD_DAY)),
        ),
        (
            AnnualRecapPage::Stay,
            Chapter::Travel,
            match (&moments.longest_stay, &moments.late_night) {
                (Some(stay), _) => Some(strength(stay.minutes, MIN_STAY_MS / MINUTE_MS)),
                (None, Some(_)) => Some(1.0),
                (None, None) => None,
            },
        ),
        (
            AnnualRecapPage::Comeback,
            Chapter::Travel,
            moments
                .comeback
                .as_ref()
                .map(|comeback| strength(comeback.days, MIN_COMEBACK_DAYS)),
        ),
        (
            AnnualRecapPage::WorldReturn,
            Chapter::Travel,
            moments
                .world_return
                .as_ref()
                .map(|back| strength(back.days, MIN_AWAY_DAYS)),
        ),
        (
            AnnualRecapPage::Reunion,
            Chapter::People,
            moments
                .reunion
                .as_ref()
                .map(|reunion| strength(reunion.days, MIN_AWAY_DAYS)),
        ),
        (
            AnnualRecapPage::Videos,
            Chapter::Travel,
            view.videos
                .as_ref()
                .map(|videos| strength(videos.distinct_count, MIN_VIDEOS)),
        ),
        (
            AnnualRecapPage::FriendDay,
            Chapter::People,
            moments
                .friend_burst
                .as_ref()
                .map(|burst| strength(burst.count, MIN_FRIEND_BURST)),
        ),
        (
            AnnualRecapPage::CompanionDay,
            Chapter::People,
            moments
                .companion_day
                .as_ref()
                .map(|day| strength(day.minutes, MIN_COMPANION_DAY_MS / MINUTE_MS)),
        ),
        (
            AnnualRecapPage::Gathering,
            Chapter::Travel,
            moments
                .gatherings
                .first()
                .map(|gathering| strength(gathering.minutes, MIN_GATHERING_MS / MINUTE_MS)),
        ),
    ];
    options
        .into_iter()
        .filter_map(|(page, chapter, strength)| {
            strength.map(|strength| Candidate {
                page,
                chapter,
                strength,
            })
        })
        .collect()
}

fn chosen_optional_pages(view: &AnnualRecapView) -> Vec<AnnualRecapPage> {
    let mut ranked = candidates(view);
    ranked.sort_by(|a, b| b.strength.total_cmp(&a.strength).then(a.page.cmp(&b.page)));
    let mut taken: Vec<&Candidate> = Vec::new();
    for candidate in &ranked {
        let limit = match candidate.chapter {
            Chapter::Time => TIME_PAGES,
            Chapter::Travel => TRAVEL_PAGES,
            Chapter::People => PEOPLE_PAGES,
        };
        let in_chapter = taken
            .iter()
            .filter(|other| other.chapter == candidate.chapter)
            .count();
        if in_chapter < limit && taken.len() < MAX_OPTIONAL_PAGES {
            taken.push(candidate);
        }
    }
    taken.iter().map(|candidate| candidate.page).collect()
}

fn page_present(view: &AnnualRecapView, page: AnnualRecapPage) -> bool {
    let moments = &view.moments;
    match page {
        AnnualRecapPage::Intro
        | AnnualRecapPage::Hours
        | AnnualRecapPage::BridgeTravel
        | AnnualRecapPage::BridgePeople
        | AnnualRecapPage::Summary => true,
        AnnualRecapPage::Calendar => view.active_days >= MIN_CALENDAR_DAYS,
        AnnualRecapPage::Quarters => view.quarters.is_some(),
        AnnualRecapPage::NewYear => view.new_year.is_some(),
        AnnualRecapPage::Worlds => !view.worlds.top.is_empty(),
        AnnualRecapPage::Discovery => moments.discovery.is_some(),
        AnnualRecapPage::WorldDay => moments.world_day.is_some(),
        AnnualRecapPage::Stay => moments.longest_stay.is_some() || moments.late_night.is_some(),
        AnnualRecapPage::Comeback => moments.comeback.is_some(),
        AnnualRecapPage::WorldReturn => moments.world_return.is_some(),
        AnnualRecapPage::Gathering => !moments.gatherings.is_empty(),
        AnnualRecapPage::Videos => view.videos.is_some(),
        AnnualRecapPage::People => view.people.encountered > 0,
        AnnualRecapPage::Rooms => view.rooms.is_some(),
        AnnualRecapPage::FriendDay => moments.friend_burst.is_some(),
        AnnualRecapPage::Companions => !view.people.companions.is_empty(),
        AnnualRecapPage::CompanionDay => moments.companion_day.is_some(),
        AnnualRecapPage::Reunion => moments.reunion.is_some(),
        AnnualRecapPage::Friends => view.people.new_friends > 0,
        AnnualRecapPage::BridgePhotos | AnnualRecapPage::Reel => {
            view.photo_reel.len() >= MIN_REEL_PHOTOS
        }
        AnnualRecapPage::PhotoStats => {
            view.photo_reel.len() >= MIN_REEL_PHOTOS && view.photo_months.is_some()
        }
    }
}

pub(super) fn keep_present_pages(view: &mut AnnualRecapView) {
    let pages = std::mem::take(&mut view.pages);
    view.pages = pages
        .into_iter()
        .filter(|page| page_present(view, *page))
        .collect();
}

pub(super) fn recap_pages(view: &AnnualRecapView) -> Vec<AnnualRecapPage> {
    let optional = chosen_optional_pages(view);
    let has = |page: AnnualRecapPage| optional.contains(&page);
    let mut pages = vec![AnnualRecapPage::Intro, AnnualRecapPage::Hours];
    if page_present(view, AnnualRecapPage::Calendar) {
        pages.push(AnnualRecapPage::Calendar);
    }
    if has(AnnualRecapPage::Quarters) {
        pages.push(AnnualRecapPage::Quarters);
    }
    pages.push(AnnualRecapPage::BridgeTravel);
    for page in [
        AnnualRecapPage::NewYear,
        AnnualRecapPage::Worlds,
        AnnualRecapPage::Discovery,
        AnnualRecapPage::WorldDay,
        AnnualRecapPage::Stay,
        AnnualRecapPage::Comeback,
        AnnualRecapPage::WorldReturn,
        AnnualRecapPage::Gathering,
        AnnualRecapPage::Videos,
    ] {
        let shown = match page {
            AnnualRecapPage::Worlds => page_present(view, page),
            page => has(page),
        };
        if shown {
            pages.push(page);
        }
    }
    pages.push(AnnualRecapPage::BridgePeople);
    for page in [
        AnnualRecapPage::People,
        AnnualRecapPage::Rooms,
        AnnualRecapPage::FriendDay,
        AnnualRecapPage::Companions,
        AnnualRecapPage::CompanionDay,
        AnnualRecapPage::Reunion,
        AnnualRecapPage::Friends,
    ] {
        let shown = match page {
            AnnualRecapPage::People
            | AnnualRecapPage::Rooms
            | AnnualRecapPage::Companions
            | AnnualRecapPage::Friends => page_present(view, page),
            page => has(page),
        };
        if shown {
            pages.push(page);
        }
    }
    if page_present(view, AnnualRecapPage::Reel) {
        pages.push(AnnualRecapPage::BridgePhotos);
        if page_present(view, AnnualRecapPage::PhotoStats) {
            pages.push(AnnualRecapPage::PhotoStats);
        }
        pages.push(AnnualRecapPage::Reel);
    }
    pages.push(AnnualRecapPage::Summary);
    pages
}
