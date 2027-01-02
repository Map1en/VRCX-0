pub const VIDEO_ERROR_EVENT_PREFIX: &str = "VideoError:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameLogEvent {
    pub file_name: String,
    pub created_at: String,
    pub kind: GameLogEventKind,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LogLocationSnapshot {
    pub location: String,
    pub world_name: String,
    pub created_at: String,
    pub file_name: String,
}

const LOG_TIMESTAMP_LEN: usize = 19;
const LOG_TIME_FORMAT: &str = "%Y.%m.%d %H:%M:%S";

pub fn convert_log_time_to_iso8601(line: &str) -> String {
    let date_str = match line.get(..LOG_TIMESTAMP_LEN) {
        Some(value) => value,
        None => return crate::time::now_iso(),
    };

    match chrono::NaiveDateTime::parse_from_str(date_str, LOG_TIME_FORMAT) {
        Ok(local_dt) => crate::time::iso_millis(log_time_to_utc(&chrono::Local, local_dt)),
        Err(_) => crate::time::now_iso(),
    }
}

pub(crate) fn log_time_to_utc<Tz: chrono::TimeZone>(
    tz: &Tz,
    local: chrono::NaiveDateTime,
) -> chrono::DateTime<chrono::Utc> {
    if let Some(dt) = tz.from_local_datetime(&local).latest() {
        return dt.with_timezone(&chrono::Utc);
    }
    let offset_before_gap = tz
        .from_local_datetime(&(local - chrono::TimeDelta::hours(1)))
        .latest()
        .map(|dt| chrono::Offset::fix(dt.offset()).local_minus_utc())
        .unwrap_or(0);
    (local - chrono::TimeDelta::seconds(i64::from(offset_before_gap))).and_utc()
}

pub fn clean_location(value: &str) -> String {
    value.replace('/', "")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceLoadType {
    String,
    Image,
}

impl ResourceLoadType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::String => "StringLoad",
            Self::Image => "ImageLoad",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameLogEventKind {
    Location {
        location: String,
        world_name: String,
    },
    LocationDestination {
        location: String,
    },
    PlayerJoined {
        display_name: String,
        user_id: String,
    },
    PlayerLeft {
        display_name: String,
        user_id: String,
    },
    PortalSpawn,
    Notification {
        data: String,
    },
    AvatarChange {
        display_name: String,
        avatar_name: String,
    },
    ResourceLoad {
        resource_type: ResourceLoadType,
        resource_url: String,
    },
    VideoPlay {
        video_url: String,
        display_name: String,
    },
    VideoSync {
        timestamp: String,
    },
    NowPlaying {
        data: String,
    },
    Vrcx {
        data: String,
    },
    ApiRequest {
        url: String,
    },
    Screenshot {
        path: String,
    },
    StickerSpawn {
        user_id: String,
        display_name: String,
        inventory_id: String,
    },
    VrcQuit,
    OpenVrInit,
    DesktopMode,
    UdonException {
        data: String,
    },
    Event {
        data: String,
    },
    External {
        data: String,
    },
}

impl GameLogEvent {
    pub fn compat_type(&self) -> &'static str {
        self.kind.compat_type()
    }

    pub fn to_compat_row(&self) -> Vec<String> {
        let mut row = vec![
            self.file_name.clone(),
            self.created_at.clone(),
            self.compat_type().to_string(),
        ];
        row.extend(self.kind.compat_args());
        row
    }
}

impl GameLogEventKind {
    fn compat_type(&self) -> &'static str {
        match self {
            Self::Location { .. } => "location",
            Self::LocationDestination { .. } => "location-destination",
            Self::PlayerJoined { .. } => "player-joined",
            Self::PlayerLeft { .. } => "player-left",
            Self::PortalSpawn => "portal-spawn",
            Self::Notification { .. } => "notification",
            Self::AvatarChange { .. } => "avatar-change",
            Self::ResourceLoad { resource_type, .. } => match resource_type {
                ResourceLoadType::Image => "resource-load-image",
                ResourceLoadType::String => "resource-load-string",
            },
            Self::VideoPlay { .. } => "video-play",
            Self::VideoSync { .. } => "video-sync",
            Self::NowPlaying { .. } => "nowplaying",
            Self::Vrcx { .. } => "vrcx",
            Self::ApiRequest { .. } => "api-request",
            Self::Screenshot { .. } => "screenshot",
            Self::StickerSpawn { .. } => "sticker-spawn",
            Self::VrcQuit => "vrc-quit",
            Self::OpenVrInit => "openvr-init",
            Self::DesktopMode => "desktop-mode",
            Self::UdonException { .. } => "udon-exception",
            Self::Event { .. } => "event",
            Self::External { .. } => "external",
        }
    }

    fn compat_args(&self) -> Vec<String> {
        match self {
            Self::Location {
                location,
                world_name,
            } => vec![location.clone(), world_name.clone()],
            Self::LocationDestination { location } => vec![location.clone()],
            Self::PlayerJoined {
                display_name,
                user_id,
            }
            | Self::PlayerLeft {
                display_name,
                user_id,
            } => vec![display_name.clone(), user_id.clone()],
            Self::PortalSpawn | Self::VrcQuit | Self::OpenVrInit | Self::DesktopMode => Vec::new(),
            Self::Notification { data }
            | Self::NowPlaying { data }
            | Self::Vrcx { data }
            | Self::UdonException { data }
            | Self::Event { data }
            | Self::External { data } => vec![data.clone()],
            Self::AvatarChange {
                display_name,
                avatar_name,
            } => vec![display_name.clone(), avatar_name.clone()],
            Self::ResourceLoad { resource_url, .. } => vec![resource_url.clone()],
            Self::VideoPlay {
                video_url,
                display_name,
            } => vec![video_url.clone(), display_name.clone()],
            Self::VideoSync { timestamp } => vec![timestamp.clone()],
            Self::ApiRequest { url } => vec![url.clone()],
            Self::Screenshot { path } => vec![path.clone()],
            Self::StickerSpawn {
                user_id,
                display_name,
                inventory_id,
            } => vec![user_id.clone(), display_name.clone(), inventory_id.clone()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GameLogEvent, GameLogEventKind, ResourceLoadType};

    #[test]
    fn typed_events_generate_compatible_raw_rows() {
        let cases: [(GameLogEventKind, &[&str]); 6] = [
            (
                GameLogEventKind::Location {
                    location: "wrld_test:123".into(),
                    world_name: "测试世界".into(),
                },
                &["location", "wrld_test:123", "测试世界"],
            ),
            (
                GameLogEventKind::PlayerJoined {
                    display_name: "做鳄梦small-fry".into(),
                    user_id: "usr_1".into(),
                },
                &["player-joined", "做鳄梦small-fry", "usr_1"],
            ),
            (
                GameLogEventKind::ResourceLoad {
                    resource_type: ResourceLoadType::Image,
                    resource_url: "https://example.test/image.png".into(),
                },
                &["resource-load-image", "https://example.test/image.png"],
            ),
            (
                GameLogEventKind::VideoPlay {
                    video_url: "https://youtu.be/dQw4w9WgXcQ".into(),
                    display_name: "做鳄梦small-fry".into(),
                },
                &[
                    "video-play",
                    "https://youtu.be/dQw4w9WgXcQ",
                    "做鳄梦small-fry",
                ],
            ),
            (
                GameLogEventKind::StickerSpawn {
                    user_id: "usr_1".into(),
                    display_name: "做鳄梦small-fry".into(),
                    inventory_id: "inv_123".into(),
                },
                &["sticker-spawn", "usr_1", "做鳄梦small-fry", "inv_123"],
            ),
            (
                GameLogEventKind::Vrcx {
                    data: "VideoPlay(PyPyDance) \"https://example.test\"".into(),
                },
                &["vrcx", "VideoPlay(PyPyDance) \"https://example.test\""],
            ),
        ];

        for (kind, fields) in cases {
            let event = GameLogEvent {
                file_name: "output_log.txt".into(),
                created_at: "2026-05-14T01:00:00.000Z".into(),
                kind,
            };
            let row = event.to_compat_row();
            assert_eq!(row[..2], ["output_log.txt", "2026-05-14T01:00:00.000Z"]);
            assert_eq!(row[2..], *fields);
        }
    }

    #[derive(Clone, Copy)]
    struct UsEasternZone2026;

    impl UsEasternZone2026 {
        fn offset_at_utc(utc: &chrono::NaiveDateTime) -> chrono::FixedOffset {
            let dst_start = chrono::NaiveDate::from_ymd_opt(2026, 3, 8)
                .unwrap()
                .and_hms_opt(7, 0, 0)
                .unwrap();
            let dst_end = chrono::NaiveDate::from_ymd_opt(2026, 11, 1)
                .unwrap()
                .and_hms_opt(6, 0, 0)
                .unwrap();
            let hours = if (dst_start..dst_end).contains(utc) {
                -4
            } else {
                -5
            };
            chrono::FixedOffset::east_opt(hours * 3600).unwrap()
        }
    }

    impl chrono::TimeZone for UsEasternZone2026 {
        type Offset = chrono::FixedOffset;

        fn from_offset(_offset: &chrono::FixedOffset) -> Self {
            Self
        }

        fn offset_from_local_date(
            &self,
            local: &chrono::NaiveDate,
        ) -> chrono::MappedLocalTime<chrono::FixedOffset> {
            self.offset_from_local_datetime(&local.and_hms_opt(12, 0, 0).unwrap())
        }

        fn offset_from_local_datetime(
            &self,
            local: &chrono::NaiveDateTime,
        ) -> chrono::MappedLocalTime<chrono::FixedOffset> {
            let valid = [-4, -5]
                .into_iter()
                .map(|hours| chrono::FixedOffset::east_opt(hours * 3600).unwrap())
                .filter(|offset| Self::offset_at_utc(&(*local - *offset)) == *offset)
                .collect::<Vec<_>>();
            match valid.as_slice() {
                [] => chrono::MappedLocalTime::None,
                [offset] => chrono::MappedLocalTime::Single(*offset),
                [earliest, latest, ..] => chrono::MappedLocalTime::Ambiguous(*earliest, *latest),
            }
        }

        fn offset_from_utc_date(&self, utc: &chrono::NaiveDate) -> chrono::FixedOffset {
            Self::offset_at_utc(&utc.and_hms_opt(12, 0, 0).unwrap())
        }

        fn offset_from_utc_datetime(&self, utc: &chrono::NaiveDateTime) -> chrono::FixedOffset {
            Self::offset_at_utc(utc)
        }
    }

    fn utc_log_time(local: &str) -> String {
        let local = chrono::NaiveDateTime::parse_from_str(local, super::LOG_TIME_FORMAT).unwrap();
        crate::time::iso_millis(super::log_time_to_utc(&UsEasternZone2026, local))
    }

    #[test]
    fn converts_unambiguous_local_log_times_to_utc() {
        assert_eq!(
            utc_log_time("2026.06.21 22:10:00"),
            "2026-06-22T02:10:00.000Z"
        );
    }

    #[test]
    fn ambiguous_fall_back_log_times_use_standard_time() {
        assert_eq!(
            utc_log_time("2026.11.01 01:30:00"),
            "2026-11-01T06:30:00.000Z"
        );
    }

    #[test]
    fn skipped_spring_forward_log_times_use_the_offset_before_the_gap() {
        assert_eq!(
            utc_log_time("2026.03.08 02:30:00"),
            "2026-03-08T07:30:00.000Z"
        );
    }
}
