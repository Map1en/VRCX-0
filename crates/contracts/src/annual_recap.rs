use serde::{Deserialize, Serialize};

use vrcx_0_core::OwnerId;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapInput {
    pub owner_user_id: OwnerId,
    pub utc_offset_minutes: i64,
    pub now_ms: i64,
    pub regenerate: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapDay {
    pub start_ms: i64,
    pub minutes: i64,
    pub screenshot_count: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapStreak {
    pub days: i64,
    pub start_ms: i64,
    pub end_ms: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapPlace {
    pub world_id: String,
    pub world_name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapRooms {
    pub public_minutes: i64,
    pub friends_minutes: i64,
    pub invite_minutes: i64,
    pub group_minutes: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapFirstVisit {
    pub world: AnnualRecapPlace,
    pub start_ms: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapWorld {
    pub world_id: String,
    pub world_name: String,
    pub minutes: i64,
    pub visit_count: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapWorlds {
    pub distinct_count: i64,
    pub top: Vec<AnnualRecapWorld>,
    pub wall: Vec<String>,
    pub shift: Option<AnnualRecapWorldShift>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapWorldShift {
    pub early: AnnualRecapPlace,
    pub late: AnnualRecapPlace,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapWorldReturn {
    pub world: AnnualRecapPlace,
    pub days: i64,
    pub left_ms: i64,
    pub return_ms: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapReunion {
    pub user_id: String,
    pub display_name: String,
    pub days: i64,
    pub return_ms: i64,
    pub world: Option<AnnualRecapPlace>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapPeople {
    pub encountered: i64,
    pub new_faces: Option<i64>,
    pub new_friends: i64,
    pub new_friend_people: Vec<AnnualRecapPerson>,
    pub companions: Vec<AnnualRecapCompanion>,
    pub frequent: Vec<AnnualRecapCompanion>,
    pub regulars: Vec<AnnualRecapPerson>,
    pub first_met: Option<AnnualRecapFirstMet>,
    pub friend_count: AnnualRecapFriendCount,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapFirstMet {
    pub user_id: String,
    pub at_ms: i64,
    pub world: Option<AnnualRecapPlace>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapFriendCount {
    pub year_start: Option<i64>,
    pub year_end: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapPerson {
    pub user_id: String,
    pub display_name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapCompanion {
    pub user_id: String,
    pub display_name: String,
    pub minutes: i64,
    pub co_days: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapWorldDay {
    pub start_ms: i64,
    pub count: i64,
    pub worlds: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapCrowdedDay {
    pub start_ms: i64,
    pub count: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapStay {
    pub start_ms: i64,
    pub minutes: i64,
    pub world: AnnualRecapPlace,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapLateNight {
    pub at_ms: i64,
    pub world: AnnualRecapPlace,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapDuoDay {
    pub start_ms: i64,
    pub person: AnnualRecapPerson,
    pub minutes: i64,
    pub online_minutes: i64,
    pub world: Option<AnnualRecapPlace>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapFriendBurst {
    pub start_ms: i64,
    pub count: i64,
    pub met_count: i64,
    pub met_world: Option<AnnualRecapPlace>,
    pub people: Vec<AnnualRecapPerson>,
    pub world_count: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapGathering {
    pub group_name: String,
    pub minutes: i64,
    pub visits: i64,
    pub world: Option<AnnualRecapPlace>,
    pub weekday: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapPhotoWorld {
    pub world: AnnualRecapPlace,
    pub count: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapClock {
    pub slot_minutes: Vec<i64>,
    pub peak_start_hour: i64,
    pub peak_hours: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapPhotoMonths {
    pub counts: Vec<i64>,
    pub busiest: i64,
    pub photos: Vec<AnnualRecapPhoto>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapMoments {
    pub world_day: Option<AnnualRecapWorldDay>,
    pub crowded_day: Option<AnnualRecapCrowdedDay>,
    pub longest_stay: Option<AnnualRecapStay>,
    pub late_night: Option<AnnualRecapLateNight>,
    pub duo_day: Option<AnnualRecapDuoDay>,
    pub friend_burst: Option<AnnualRecapFriendBurst>,
    pub gatherings: Vec<AnnualRecapGathering>,
    pub photo_world: Option<AnnualRecapPhotoWorld>,
    pub discovery: Option<AnnualRecapDiscovery>,
    pub comeback: Option<AnnualRecapComeback>,
    pub companion_day: Option<AnnualRecapCompanionDay>,
    pub world_return: Option<AnnualRecapWorldReturn>,
    pub reunion: Option<AnnualRecapReunion>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapDiscovery {
    pub world: AnnualRecapPlace,
    pub first_ms: i64,
    pub visits: i64,
    pub minutes: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapComeback {
    pub days: i64,
    pub return_ms: i64,
    pub world: Option<AnnualRecapPlace>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapCompanionDay {
    pub user_id: String,
    pub display_name: String,
    pub start_ms: i64,
    pub minutes: i64,
    pub world: Option<AnnualRecapPlace>,
    pub added_ms: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapQuarter {
    pub covered_days: i64,
    pub minutes: i64,
    pub sessions: i64,
    pub start_hour: Option<i64>,
    pub end_hour: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AnnualRecapQuarterKind {
    #[default]
    Quiet,
    Busiest,
    StartShift,
    EndShift,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapQuarterHeadline {
    pub kind: AnnualRecapQuarterKind,
    pub first: i64,
    pub second: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapQuarters {
    pub quarters: Vec<AnnualRecapQuarter>,
    pub headline: AnnualRecapQuarterHeadline,
}

#[derive(
    Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord, specta::Type,
)]
#[serde(rename_all = "camelCase")]
pub enum AnnualRecapPage {
    Intro,
    Hours,
    Calendar,
    Quarters,
    BridgeTravel,
    NewYear,
    Worlds,
    Discovery,
    WorldDay,
    Stay,
    Comeback,
    WorldReturn,
    Videos,
    BridgePeople,
    People,
    Rooms,
    FriendDay,
    Companions,
    CompanionDay,
    Reunion,
    Gathering,
    Friends,
    BridgePhotos,
    Reel,
    PhotoStats,
    Summary,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapVideo {
    pub title: String,
    pub days: i64,
    pub plays: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapVideos {
    pub distinct_count: i64,
    pub top: Vec<AnnualRecapVideo>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapMonthPhoto {
    pub month: i64,
    pub path: String,
    pub player_ids: Vec<String>,
    pub taken_ms: i64,
    pub world: Option<AnnualRecapPlace>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapPhoto {
    pub path: String,
    pub player_ids: Vec<String>,
    pub taken_ms: i64,
    pub world: Option<AnnualRecapPlace>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapHighlightDay {
    pub start_ms: i64,
    pub photos: Vec<AnnualRecapPhoto>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapView {
    pub year: i32,
    pub from_ms: i64,
    pub to_ms: i64,
    pub coverage_start_ms: Option<i64>,
    pub covers_whole_year: bool,
    pub total_minutes: i64,
    pub active_days: i64,
    pub clock: Option<AnnualRecapClock>,
    pub until_ms: i64,
    pub pages: Vec<AnnualRecapPage>,
    pub days: Vec<AnnualRecapDay>,
    pub longest_streak: Option<AnnualRecapStreak>,
    pub worlds: AnnualRecapWorlds,
    pub people: AnnualRecapPeople,
    pub highlight_day: Option<AnnualRecapHighlightDay>,
    pub new_year: Option<AnnualRecapFirstVisit>,
    pub rooms: Option<AnnualRecapRooms>,
    pub last_year_minutes: Option<i64>,
    pub start_hour: Option<i64>,
    pub quarters: Option<AnnualRecapQuarters>,
    pub first_photo: Option<AnnualRecapPhoto>,
    pub total_screenshots: i64,
    pub photo_months: Option<AnnualRecapPhotoMonths>,
    pub photo_reel: Vec<AnnualRecapMonthPhoto>,
    pub favorite_photos: Vec<AnnualRecapPhoto>,
    pub videos: Option<AnnualRecapVideos>,
    pub moments: AnnualRecapMoments,
    pub built_at: String,
    pub notified: bool,
    pub announce: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedAnnualRecap {
    pub view: AnnualRecapView,
    pub payload_version: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnualRecapPresence {
    pub user_id: String,
    pub display_name: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub is_friend: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnualRecapFriendAdd {
    pub added_ms: i64,
    pub person: AnnualRecapPerson,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnnualRecapScreenshotWindow {
    pub total: i64,
    pub photos: Vec<AnnualRecapPhoto>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnualRecapVideoPlay {
    pub at_ms: i64,
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnualRecapGroupVisit {
    pub at_ms: i64,
    pub group_name: String,
    pub world: AnnualRecapPlace,
    pub duration_ms: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnnualRecapFriendLog {
    pub current: i64,
    pub added: i64,
    pub removed: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapAudioTrack {
    pub section: String,
    pub loops: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnualRecapAudio {
    pub tracks: Vec<AnnualRecapAudioTrack>,
    pub complete: bool,
}
