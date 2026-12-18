#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaSessionInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position_seconds: Option<u64>,
    pub duration_seconds: Option<u64>,
}

#[derive(Default)]
pub struct MediaSessionReader {
    #[cfg(windows)]
    session: Option<windows_impl::Session>,
    #[cfg(target_os = "macos")]
    session: macos_impl::Session,
}

impl MediaSessionReader {
    #[cfg(windows)]
    pub fn read(&mut self) -> Option<MediaSessionInfo> {
        if self.session.is_none() {
            self.session = windows_impl::Session::open().ok();
        }
        match self.session.as_ref()?.read() {
            Ok(info) => info,
            Err(_) => {
                self.session = None;
                None
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub fn read(&mut self) -> Option<MediaSessionInfo> {
        self.session.read()
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    pub fn read(&mut self) -> Option<MediaSessionInfo> {
        None
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::time::{SystemTime, UNIX_EPOCH};

    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as SessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    };
    use windows::Win32::System::Com::{
        CoDecrementMTAUsage, CoIncrementMTAUsage, CO_MTA_USAGE_COOKIE,
    };

    use super::MediaSessionInfo;

    const TICKS_PER_SECOND: i64 = 10_000_000;
    const UNIX_EPOCH_AS_FILETIME_SECONDS: i64 = 11_644_473_600;

    struct MtaUsage(CO_MTA_USAGE_COOKIE);

    // SAFETY: the cookie is an opaque token for the process-wide MTA and may be released from any
    // thread.
    unsafe impl Send for MtaUsage {}

    impl Drop for MtaUsage {
        fn drop(&mut self) {
            if let Err(error) = unsafe { CoDecrementMTAUsage(self.0) } {
                tracing::debug!(error = %error, "media session MTA release failed");
            }
        }
    }

    pub(super) struct Session {
        manager: SessionManager,
        _mta: MtaUsage,
    }

    impl Session {
        pub(super) fn open() -> windows::core::Result<Self> {
            let mta = MtaUsage(unsafe { CoIncrementMTAUsage() }?);
            Ok(Self {
                manager: SessionManager::RequestAsync()?.join()?,
                _mta: mta,
            })
        }

        pub(super) fn read(&self) -> windows::core::Result<Option<MediaSessionInfo>> {
            read(&self.manager)
        }
    }

    fn read(manager: &SessionManager) -> windows::core::Result<Option<MediaSessionInfo>> {
        let Ok(session) = manager.GetCurrentSession() else {
            return Ok(None);
        };
        if session.GetPlaybackInfo()?.PlaybackStatus()? != PlaybackStatus::Playing {
            return Ok(None);
        }
        let properties = session.TryGetMediaPropertiesAsync()?.join()?;
        let title = properties.Title()?.to_string_lossy();
        if title.trim().is_empty() {
            return Ok(None);
        }
        let artist = properties
            .Artist()
            .map(|artist| artist.to_string_lossy())
            .unwrap_or_default();
        let album = properties
            .AlbumTitle()
            .map(|album| album.to_string_lossy())
            .unwrap_or_default();
        let (position_seconds, duration_seconds) = session
            .GetTimelineProperties()
            .ok()
            .and_then(|timeline| {
                let start = timeline.StartTime().ok()?.Duration;
                let end = timeline.EndTime().ok()?.Duration;
                let position = timeline.Position().ok()?.Duration;
                let updated = timeline.LastUpdatedTime().ok()?.UniversalTime;
                let duration = end - start;
                if duration <= 0 {
                    return None;
                }
                let drift = now_filetime_ticks()
                    .map(|now| (now - updated).max(0))
                    .unwrap_or(0);
                let position = (position - start + drift).clamp(0, duration);
                Some((
                    Some((position / TICKS_PER_SECOND) as u64),
                    Some((duration / TICKS_PER_SECOND) as u64),
                ))
            })
            .unwrap_or((None, None));
        Ok(Some(MediaSessionInfo {
            title,
            artist,
            album,
            position_seconds,
            duration_seconds,
        }))
    }

    fn now_filetime_ticks() -> Option<i64> {
        let since_unix = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let seconds = i64::try_from(since_unix.as_secs()).ok()? + UNIX_EPOCH_AS_FILETIME_SECONDS;
        Some(seconds * TICKS_PER_SECOND + i64::from(since_unix.subsec_nanos() / 100))
    }
}

#[cfg(target_os = "macos")]
mod macos_impl {
    use std::collections::HashSet;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

    use super::MediaSessionInfo;

    const POLL_INTERVAL: Duration = Duration::from_secs(2);
    const FIELD_SEPARATOR: char = '\x1f';

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub(super) enum Player {
        Music,
        Spotify,
        Vlc,
    }

    impl Player {
        const ALL: [Self; 3] = [Self::Music, Self::Spotify, Self::Vlc];

        fn process_name(self) -> &'static str {
            match self {
                Self::Music => "Music",
                Self::Spotify => "Spotify",
                Self::Vlc => "VLC",
            }
        }

        fn duration_in_millis(self) -> bool {
            matches!(self, Self::Spotify)
        }

        fn script(self) -> &'static str {
            match self {
                Self::Music => concat!(
                    "set sep to ASCII character 31\n",
                    "tell application \"Music\"\n",
                    "if player state is not playing then return \"stopped\"\n",
                    "set t to current track\n",
                    "return \"playing\" & sep & (name of t as text) & sep & (artist of t as text) & sep & (album of t as text) & sep & (player position as text) & sep & (duration of t as text)\n",
                    "end tell"
                ),
                Self::Spotify => concat!(
                    "set sep to ASCII character 31\n",
                    "tell application \"Spotify\"\n",
                    "if player state is not playing then return \"stopped\"\n",
                    "set t to current track\n",
                    "return \"playing\" & sep & (name of t as text) & sep & (artist of t as text) & sep & (album of t as text) & sep & (player position as text) & sep & (duration of t as text)\n",
                    "end tell"
                ),
                Self::Vlc => concat!(
                    "set sep to ASCII character 31\n",
                    "tell application \"VLC\"\n",
                    "if not playing then return \"stopped\"\n",
                    "return \"playing\" & sep & (name of current item as text) & sep & \"\" & sep & \"\" & sep & (current time as text) & sep & (duration of current item as text)\n",
                    "end tell"
                ),
            }
        }
    }

    #[derive(Default)]
    pub(super) struct Session {
        system: Option<System>,
        denied_players: HashSet<Player>,
        cached: Option<(Instant, Option<MediaSessionInfo>)>,
    }

    impl Session {
        pub(super) fn read(&mut self) -> Option<MediaSessionInfo> {
            if let Some((sampled_at, cached_info)) = &self.cached {
                let elapsed = sampled_at.elapsed();
                if elapsed < POLL_INTERVAL {
                    return cached_info
                        .clone()
                        .map(|info| interpolate_position(info, elapsed));
                }
            }

            let sampled = self.poll_running_players();
            self.cached = Some((Instant::now(), sampled.clone()));
            sampled
        }

        fn poll_running_players(&mut self) -> Option<MediaSessionInfo> {
            let running = self.running_players();
            for player in running {
                if self.denied_players.contains(&player) {
                    continue;
                }
                match query_player(player) {
                    PlayerQuery::Playing(info) => return Some(info),
                    PlayerQuery::Idle => {}
                    PlayerQuery::AutomationDenied => {
                        tracing::debug!(
                            player = player.process_name(),
                            "macOS Automation permission denied for media player"
                        );
                        self.denied_players.insert(player);
                    }
                }
            }
            None
        }

        fn running_players(&mut self) -> Vec<Player> {
            if self.system.is_none() {
                self.system = System::new().ok();
            }
            let Some(system) = self.system.as_mut() else {
                return Vec::new();
            };
            system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            Player::ALL
                .into_iter()
                .filter(|player| {
                    let target = player.process_name();
                    system
                        .processes()
                        .values()
                        .any(|process| process.name().to_string_lossy() == target)
                })
                .collect()
        }
    }

    enum PlayerQuery {
        Playing(MediaSessionInfo),
        Idle,
        AutomationDenied,
    }

    fn query_player(player: Player) -> PlayerQuery {
        let Ok(output) = Command::new("/usr/bin/osascript")
            .args(["-e", player.script()])
            .output()
        else {
            return PlayerQuery::Idle;
        };
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if is_automation_denied(&stderr) {
                return PlayerQuery::AutomationDenied;
            }
            return PlayerQuery::Idle;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        match parse_media_output(&stdout, player.duration_in_millis()) {
            Some(info) => PlayerQuery::Playing(info),
            None => PlayerQuery::Idle,
        }
    }

    pub(super) fn is_automation_denied(stderr: &str) -> bool {
        stderr.contains("-1743")
            || stderr
                .to_ascii_lowercase()
                .contains("not authorized to send apple events")
    }

    pub(super) fn parse_media_output(
        raw: &str,
        duration_in_millis: bool,
    ) -> Option<MediaSessionInfo> {
        let trimmed = raw.trim_end_matches(['\r', '\n']);
        let mut parts = trimmed.split(FIELD_SEPARATOR);
        if parts.next()? != "playing" {
            return None;
        }
        let title = parts.next()?.trim().to_string();
        if title.is_empty() {
            return None;
        }
        let artist = parts.next().unwrap_or_default().trim().to_string();
        let album = parts.next().unwrap_or_default().trim().to_string();
        let raw_position = parse_seconds(parts.next().unwrap_or_default());
        let raw_duration = parse_seconds(parts.next().unwrap_or_default()).map(|value| {
            if duration_in_millis {
                value / 1000.0
            } else {
                value
            }
        });
        let duration_seconds = raw_duration
            .filter(|value| *value > 0.0)
            .map(|value| value.round() as u64);
        let position_seconds = raw_position.map(|value| {
            let secs = value.max(0.0).round() as u64;
            match duration_seconds {
                Some(duration) => secs.min(duration),
                None => secs,
            }
        });
        Some(MediaSessionInfo {
            title,
            artist,
            album,
            position_seconds,
            duration_seconds,
        })
    }

    fn parse_seconds(raw: &str) -> Option<f64> {
        let normalized = raw.trim().replace(',', ".");
        let value = normalized.parse::<f64>().ok()?;
        value.is_finite().then_some(value)
    }

    pub(super) fn interpolate_position(
        mut info: MediaSessionInfo,
        elapsed: Duration,
    ) -> MediaSessionInfo {
        if let Some(position) = info.position_seconds {
            let advanced = position.saturating_add(elapsed.as_secs());
            info.position_seconds = Some(match info.duration_seconds {
                Some(duration) => advanced.min(duration),
                None => advanced,
            });
        }
        info
    }
}

#[cfg(all(test, target_os = "macos"))]
mod macos_tests {
    use std::time::Duration;

    use super::macos_impl::{interpolate_position, is_automation_denied, parse_media_output};
    use super::MediaSessionInfo;

    #[test]
    fn parses_music_and_spotify_applescript_payloads() {
        let music = parse_media_output(
            "playing\x1fplaces to be\x1fFred again..\x1ften days\x1f159.5\x1f224.125\n",
            false,
        )
        .unwrap();
        assert_eq!(
            music,
            MediaSessionInfo {
                title: "places to be".into(),
                artist: "Fred again..".into(),
                album: "ten days".into(),
                position_seconds: Some(160),
                duration_seconds: Some(224),
            }
        );

        let spotify = parse_media_output(
            "playing\x1fIdol\x1fYOASOBI\x1fTHE BOOK 3\x1f106,2\x1f213000\n",
            true,
        )
        .unwrap();
        assert_eq!(
            spotify,
            MediaSessionInfo {
                title: "Idol".into(),
                artist: "YOASOBI".into(),
                album: "THE BOOK 3".into(),
                position_seconds: Some(106),
                duration_seconds: Some(213),
            }
        );
    }

    #[test]
    fn ignores_stopped_or_empty_media_payloads() {
        assert_eq!(parse_media_output("stopped\n", false), None);
        assert_eq!(
            parse_media_output("playing\x1f   \x1fArtist\x1fAlbum\x1f1\x1f10", false),
            None
        );
    }

    #[test]
    fn clamps_interpolated_position_and_detects_automation_denial() {
        let info = MediaSessionInfo {
            title: "Song".into(),
            artist: String::new(),
            album: String::new(),
            position_seconds: Some(98),
            duration_seconds: Some(100),
        };
        assert_eq!(
            interpolate_position(info, Duration::from_secs(5)).position_seconds,
            Some(100)
        );
        assert!(is_automation_denied(
            "execution error: Not authorized to send Apple events to Music. (-1743)"
        ));
        assert!(!is_automation_denied(
            "Music got an error: Can't get current track."
        ));
    }
}
