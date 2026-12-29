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
    #[cfg(target_os = "linux")]
    session: linux_impl::Session,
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

    #[cfg(target_os = "linux")]
    pub fn read(&mut self) -> Option<MediaSessionInfo> {
        self.session.read()
    }

    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    pub fn read(&mut self) -> Option<MediaSessionInfo> {
        None
    }
}

fn first_non_blank(candidates: impl IntoIterator<Item = String>) -> String {
    candidates
        .into_iter()
        .find(|candidate| !candidate.trim().is_empty())
        .unwrap_or_default()
}

#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod polling {
    use std::collections::HashMap;
    use std::hash::Hash;
    use std::time::{Duration, Instant};

    use super::MediaSessionInfo;

    pub(super) const TIMEOUT_BACKOFF: Duration = Duration::from_secs(15);

    pub(super) struct PlayerTimeouts<K> {
        last_playing: Option<(K, Instant, MediaSessionInfo)>,
        timed_out_until: HashMap<K, Instant>,
    }

    impl<K> Default for PlayerTimeouts<K> {
        fn default() -> Self {
            Self {
                last_playing: None,
                timed_out_until: HashMap::new(),
            }
        }
    }

    impl<K: Eq + Hash> PlayerTimeouts<K> {
        pub(super) fn is_backed_off(&self, player: &K, now: Instant) -> bool {
            self.timed_out_until
                .get(player)
                .is_some_and(|until| now < *until)
        }

        pub(super) fn playing(&mut self, player: K, info: MediaSessionInfo, now: Instant) {
            self.timed_out_until.remove(&player);
            self.last_playing = Some((player, now, info));
        }

        pub(super) fn idle(&mut self, player: &K) {
            self.timed_out_until.remove(player);
            self.last_playing.take_if(|(last, ..)| last == player);
        }

        pub(super) fn timed_out(&mut self, player: K, now: Instant) -> Option<MediaSessionInfo> {
            let reusable = self
                .last_playing
                .take_if(|(last, ..)| *last == player)
                .map(|(_, sampled_at, info)| (now.saturating_duration_since(sampled_at), info))
                .filter(|(elapsed, _)| *elapsed < TIMEOUT_BACKOFF)
                .map(|(elapsed, info)| interpolate_position(info, elapsed));
            if reusable.is_none() {
                self.timed_out_until.insert(player, now + TIMEOUT_BACKOFF);
            }
            reusable
        }

        pub(super) fn retain_present(&mut self, is_present: impl Fn(&K) -> bool) {
            self.timed_out_until.retain(|player, _| is_present(player));
            self.last_playing.take_if(|(last, ..)| !is_present(last));
        }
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

    use super::{first_non_blank, MediaSessionInfo};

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
        let artist = first_non_blank(
            [properties.Artist(), properties.AlbumArtist()]
                .into_iter()
                .flatten()
                .map(|artist| artist.to_string_lossy()),
        );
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
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

    use super::polling::{interpolate_position, PlayerTimeouts};
    use super::{first_non_blank, MediaSessionInfo};

    const POLL_INTERVAL: Duration = Duration::from_secs(2);
    const OSASCRIPT_TIMEOUT: Duration = Duration::from_millis(1500);
    const OSASCRIPT_POLL_STEP: Duration = Duration::from_millis(20);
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

        fn script(self) -> String {
            let body = match self {
                Self::Music | Self::Spotify => concat!(
                    "if player state is not playing then return \"stopped\"\n",
                    "set t to current track\n",
                    "set albumArtistName to \"\"\n",
                    "try\n",
                    "set albumArtistName to album artist of t\n",
                    "if albumArtistName is missing value then set albumArtistName to \"\"\n",
                    "end try\n",
                    "return \"playing\" & sep & (name of t as text) & sep & (artist of t as text) & sep & (album of t as text) & sep & (player position as text) & sep & (duration of t as text) & sep & (albumArtistName as text)\n",
                ),
                Self::Vlc => concat!(
                    "if not playing then return \"stopped\"\n",
                    "return \"playing\" & sep & (name of current item as text) & sep & \"\" & sep & \"\" & sep & (current time as text) & sep & (duration of current item as text)\n",
                ),
            };
            format!(
                "set sep to ASCII character 31\ntell application \"{}\"\n{body}end tell",
                self.process_name()
            )
        }
    }

    #[derive(Default)]
    pub(super) struct Session {
        system: Option<System>,
        denied_players: HashSet<Player>,
        timeouts: PlayerTimeouts<Player>,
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
            let now = Instant::now();
            let running = self.running_players();
            self.timeouts
                .retain_present(|player| running.contains(player));
            for player in running {
                if self.denied_players.contains(&player) {
                    continue;
                }
                if self.timeouts.is_backed_off(&player, now) {
                    continue;
                }
                match query_player(player) {
                    PlayerQuery::Playing(info) => {
                        self.timeouts.playing(player, info.clone(), Instant::now());
                        return Some(info);
                    }
                    PlayerQuery::Idle => self.timeouts.idle(&player),
                    PlayerQuery::TimedOut => {
                        if let Some(info) = self.timeouts.timed_out(player, Instant::now()) {
                            return Some(info);
                        }
                        tracing::debug!(
                            player = player.process_name(),
                            "osascript media query timed out; treating player as idle"
                        );
                    }
                    PlayerQuery::AutomationDenied => {
                        tracing::debug!(
                            player = player.process_name(),
                            "macOS Automation permission denied for media player"
                        );
                        self.timeouts.idle(&player);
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
        TimedOut,
        AutomationDenied,
    }

    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum CommandOutcome {
        Completed {
            success: bool,
            stdout: Vec<u8>,
            stderr: Vec<u8>,
        },
        TimedOut,
        SpawnFailed,
    }

    pub(super) fn run_command_with_timeout(
        program: &str,
        args: &[&str],
        timeout: Duration,
    ) -> CommandOutcome {
        let Ok(mut child) = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        else {
            return CommandOutcome::SpawnFailed;
        };

        let deadline = Instant::now() + timeout;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let mut stdout = Vec::new();
                    let mut stderr = Vec::new();
                    if let Some(mut out) = child.stdout.take() {
                        let _ = out.read_to_end(&mut stdout);
                    }
                    if let Some(mut err) = child.stderr.take() {
                        let _ = err.read_to_end(&mut stderr);
                    }
                    return CommandOutcome::Completed {
                        success: status.success(),
                        stdout,
                        stderr,
                    };
                }
                Ok(None) => {
                    let now = Instant::now();
                    if now >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return CommandOutcome::TimedOut;
                    }
                    std::thread::sleep(OSASCRIPT_POLL_STEP.min(deadline - now));
                }
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return CommandOutcome::SpawnFailed;
                }
            }
        }
    }

    fn query_player(player: Player) -> PlayerQuery {
        match run_command_with_timeout(
            "/usr/bin/osascript",
            &["-e", &player.script()],
            OSASCRIPT_TIMEOUT,
        ) {
            CommandOutcome::Completed {
                success: true,
                stdout,
                ..
            } => {
                let stdout = String::from_utf8_lossy(&stdout);
                match parse_media_output(&stdout, player.duration_in_millis()) {
                    Some(info) => PlayerQuery::Playing(info),
                    None => PlayerQuery::Idle,
                }
            }
            CommandOutcome::Completed {
                success: false,
                stderr,
                ..
            } => {
                let stderr = String::from_utf8_lossy(&stderr);
                if is_automation_denied(&stderr) {
                    PlayerQuery::AutomationDenied
                } else {
                    PlayerQuery::Idle
                }
            }
            CommandOutcome::TimedOut => PlayerQuery::TimedOut,
            CommandOutcome::SpawnFailed => PlayerQuery::Idle,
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
        let artist = parts.next().unwrap_or_default();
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
        let album_artist = parts.next().unwrap_or_default();
        let artist = first_non_blank([artist, album_artist].map(|name| name.trim().to_string()));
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
}

#[cfg(all(test, target_os = "macos"))]
mod macos_tests {
    use std::time::Duration;

    use super::macos_impl::{
        is_automation_denied, parse_media_output, run_command_with_timeout, CommandOutcome,
    };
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
    fn uses_album_artist_when_artist_is_blank() {
        let info = parse_media_output(
            "playing\x1fSong\x1f \x1fAlbum\x1f1\x1f10\x1fAlbum Artist\n",
            false,
        )
        .unwrap();
        assert_eq!(info.artist, "Album Artist");

        let info = parse_media_output(
            "playing\x1fSong\x1fArtist\x1fAlbum\x1f1\x1f10\x1fAlbum Artist\n",
            false,
        )
        .unwrap();
        assert_eq!(info.artist, "Artist");
    }

    #[test]
    fn detects_automation_denial() {
        assert!(is_automation_denied(
            "execution error: Not authorized to send Apple events to Music. (-1743)"
        ));
        assert!(!is_automation_denied(
            "Music got an error: Can't get current track."
        ));
    }

    #[test]
    fn command_timeout_kills_stalled_processes_and_reads_fast_output() {
        let completed = run_command_with_timeout("/bin/echo", &["ok"], Duration::from_secs(1));
        assert!(matches!(
            completed,
            CommandOutcome::Completed {
                success: true,
                ref stdout,
                ..
            } if stdout == b"ok\n"
        ));

        let started = std::time::Instant::now();
        let timed_out = run_command_with_timeout("/bin/sleep", &["5"], Duration::from_millis(100));
        assert_eq!(timed_out, CommandOutcome::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use zbus::blocking::connection::Builder;
    use zbus::blocking::fdo::{DBusProxy, PropertiesProxy};
    use zbus::blocking::Connection;
    use zbus::names::{BusName, InterfaceName};
    use zbus::zvariant::{OwnedValue, Value};

    use super::polling::{interpolate_position, PlayerTimeouts};
    use super::{first_non_blank, MediaSessionInfo};

    const POLL_INTERVAL: Duration = Duration::from_secs(2);
    const DBUS_METHOD_TIMEOUT: Duration = Duration::from_millis(1000);
    const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
    const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
    const MPRIS_PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
    const PLAYERCTLD_BUS: &str = "org.mpris.MediaPlayer2.playerctld";
    const MICROS_PER_SECOND: i64 = 1_000_000;
    const MAX_DURATION_MICROS: i64 = 7 * 24 * 60 * 60 * MICROS_PER_SECOND;

    #[derive(Default)]
    pub(super) struct Session {
        connection: Option<Connection>,
        last_active_bus: Option<String>,
        timeouts: PlayerTimeouts<String>,
        cached: Option<(Instant, Option<MediaSessionInfo>)>,
    }

    enum PlayerQuery {
        Playing(MediaSessionInfo),
        Idle,
        TimedOut,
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

            let sampled = match self.poll_players() {
                Ok(info) => info,
                Err(error) => {
                    tracing::debug!(error = %error, "Linux MPRIS session poll failed");
                    self.connection = None;
                    None
                }
            };
            self.cached = Some((Instant::now(), sampled.clone()));
            sampled
        }

        fn ensure_connection(&mut self) -> zbus::Result<Connection> {
            if let Some(connection) = &self.connection {
                return Ok(connection.clone());
            }
            let connection = Builder::session()?
                .method_timeout(DBUS_METHOD_TIMEOUT)
                .build()?;
            self.connection = Some(connection.clone());
            Ok(connection)
        }

        fn poll_players(&mut self) -> zbus::Result<Option<MediaSessionInfo>> {
            let connection = self.ensure_connection()?;
            let dbus = DBusProxy::new(&connection)?;
            let raw_names: Vec<String> = dbus
                .list_names()?
                .into_iter()
                .map(|name| name.to_string())
                .collect();

            let candidates = order_candidate_buses(&raw_names, self.last_active_bus.as_deref());
            self.timeouts.retain_present(|bus| candidates.contains(bus));

            let now = Instant::now();
            for bus_name in candidates {
                if self.timeouts.is_backed_off(&bus_name, now) {
                    continue;
                }
                match query_player(&connection, &bus_name) {
                    PlayerQuery::Playing(info) => {
                        self.last_active_bus = Some(bus_name.clone());
                        self.timeouts
                            .playing(bus_name, info.clone(), Instant::now());
                        return Ok(Some(info));
                    }
                    PlayerQuery::Idle => self.timeouts.idle(&bus_name),
                    PlayerQuery::TimedOut => {
                        if let Some(info) =
                            self.timeouts.timed_out(bus_name.clone(), Instant::now())
                        {
                            return Ok(Some(info));
                        }
                        tracing::debug!(
                            bus = %bus_name,
                            "Linux MPRIS player query timed out; treating player as idle"
                        );
                    }
                }
            }

            Ok(None)
        }
    }

    pub(super) fn order_candidate_buses(
        raw_names: &[String],
        last_active_bus: Option<&str>,
    ) -> Vec<String> {
        let mut buses: Vec<String> = raw_names
            .iter()
            .filter(|name| name.starts_with(MPRIS_PREFIX) && name.as_str() != PLAYERCTLD_BUS)
            .cloned()
            .collect();
        buses.sort();
        buses.dedup();
        if let Some(preferred) = last_active_bus {
            if let Some(pos) = buses.iter().position(|name| name == preferred) {
                let item = buses.remove(pos);
                buses.insert(0, item);
            }
        }
        buses
    }

    fn query_player(connection: &Connection, bus_name: &str) -> PlayerQuery {
        let Ok(dest) = BusName::try_from(bus_name) else {
            return PlayerQuery::Idle;
        };
        let iface = InterfaceName::from_static_str_unchecked(MPRIS_PLAYER_IFACE);
        let Ok(builder) = PropertiesProxy::builder(connection).destination(dest) else {
            return PlayerQuery::Idle;
        };
        let Ok(builder) = builder.path(MPRIS_PATH) else {
            return PlayerQuery::Idle;
        };
        let Ok(props) = builder.build() else {
            return PlayerQuery::Idle;
        };

        let all = match props.get_all(iface.clone()) {
            Ok(all) => all,
            Err(error) => {
                return if is_timeout_error(&error) {
                    PlayerQuery::TimedOut
                } else {
                    PlayerQuery::Idle
                };
            }
        };

        if !is_playing_status(&all) {
            return PlayerQuery::Idle;
        }

        let position_fallback_us = if all.get("Position").and_then(value_as_i64).is_some() {
            None
        } else {
            match props.get(iface, "Position") {
                Ok(value) => value_as_i64(&value),
                Err(error) if is_timeout_error(&error) => return PlayerQuery::TimedOut,
                Err(_) => None,
            }
        };

        match parse_mpris_player(&all, position_fallback_us) {
            Some(info) => PlayerQuery::Playing(info),
            None => PlayerQuery::Idle,
        }
    }

    fn is_playing_status(properties: &HashMap<String, OwnedValue>) -> bool {
        properties
            .get("PlaybackStatus")
            .and_then(value_as_string)
            .is_some_and(|status| status == "Playing")
    }

    pub(super) fn parse_mpris_player(
        properties: &HashMap<String, OwnedValue>,
        position_fallback_us: Option<i64>,
    ) -> Option<MediaSessionInfo> {
        if !is_playing_status(properties) {
            return None;
        }
        let metadata = properties.get("Metadata").and_then(value_as_dict)?;
        let position_us = properties
            .get("Position")
            .and_then(value_as_i64)
            .or(position_fallback_us);
        parse_mpris_metadata(&metadata, position_us)
    }

    fn is_timeout_error(error: &zbus::fdo::Error) -> bool {
        match error {
            zbus::fdo::Error::TimedOut(_) | zbus::fdo::Error::NoReply(_) => true,
            zbus::fdo::Error::ZBus(zbus::Error::InputOutput(io_err)) => {
                io_err.kind() == std::io::ErrorKind::TimedOut
            }
            zbus::fdo::Error::ZBus(zbus::Error::MethodError(name, _, _)) => {
                name.as_str().ends_with("NoReply") || name.as_str().ends_with("TimedOut")
            }
            _ => false,
        }
    }

    pub(super) fn parse_mpris_metadata(
        metadata: &HashMap<String, OwnedValue>,
        position_us: Option<i64>,
    ) -> Option<MediaSessionInfo> {
        let title = metadata
            .get("xesam:title")
            .and_then(value_as_string)
            .map(|s| s.trim().to_string())?;
        if title.is_empty() {
            return None;
        }

        let artist = first_non_blank(
            ["xesam:artist", "xesam:albumArtist"]
                .into_iter()
                .filter_map(|key| metadata.get(key).and_then(value_as_artist_list)),
        );

        let album = metadata
            .get("xesam:album")
            .and_then(value_as_string)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        let duration_seconds = metadata
            .get("mpris:length")
            .and_then(value_as_i64)
            .filter(|&us| us > 0 && us <= MAX_DURATION_MICROS)
            .map(|us| (us / MICROS_PER_SECOND) as u64);

        let position_seconds = position_us.map(|us| {
            let secs = (us.max(0) / MICROS_PER_SECOND) as u64;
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

    fn value_as_string(val: &OwnedValue) -> Option<String> {
        match unwrap_value(val) {
            Value::Str(s) => Some(s.as_str().to_string()),
            _ => None,
        }
    }

    fn value_as_artist_list(val: &OwnedValue) -> Option<String> {
        match unwrap_value(val) {
            Value::Array(arr) => {
                let artists: Vec<&str> = arr
                    .iter()
                    .filter_map(|item| match item {
                        Value::Str(s) => {
                            let trimmed = s.as_str().trim();
                            (!trimmed.is_empty()).then_some(trimmed)
                        }
                        _ => None,
                    })
                    .collect();
                Some(artists.join(", "))
            }
            Value::Str(s) => Some(s.as_str().trim().to_string()),
            _ => None,
        }
    }

    fn value_as_i64(val: &OwnedValue) -> Option<i64> {
        match unwrap_value(val) {
            Value::I64(n) => Some(*n),
            Value::U64(n) => i64::try_from(*n).ok(),
            Value::I32(n) => Some(i64::from(*n)),
            Value::U32(n) => Some(i64::from(*n)),
            _ => None,
        }
    }

    fn value_as_dict(val: &OwnedValue) -> Option<HashMap<String, OwnedValue>> {
        HashMap::<String, OwnedValue>::try_from(val.try_clone().ok()?).ok()
    }

    fn unwrap_value<'a>(val: &'a OwnedValue) -> &'a Value<'a> {
        let mut current: &Value<'_> = val;
        while let Value::Value(inner) = current {
            current = inner.as_ref();
        }
        current
    }
}

#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
    use std::collections::HashMap;

    use zbus::zvariant::OwnedValue;

    use super::linux_impl::{order_candidate_buses, parse_mpris_metadata, parse_mpris_player};
    use super::MediaSessionInfo;

    #[test]
    fn parses_standard_mpris_metadata() {
        let mut metadata = HashMap::new();
        metadata.insert(
            "xesam:title".to_string(),
            OwnedValue::from(zbus::zvariant::Str::from("Idol")),
        );
        metadata.insert(
            "xesam:artist".to_string(),
            OwnedValue::try_from(zbus::zvariant::Value::from(vec!["YOASOBI", "Guest"])).unwrap(),
        );
        metadata.insert(
            "xesam:album".to_string(),
            OwnedValue::from(zbus::zvariant::Str::from("THE BOOK 3")),
        );
        metadata.insert(
            "mpris:length".to_string(),
            OwnedValue::from(213_000_000_i64),
        );

        let info = parse_mpris_metadata(&metadata, Some(106_500_000)).unwrap();
        assert_eq!(
            info,
            MediaSessionInfo {
                title: "Idol".into(),
                artist: "YOASOBI, Guest".into(),
                album: "THE BOOK 3".into(),
                position_seconds: Some(106),
                duration_seconds: Some(213),
            }
        );
    }

    #[test]
    fn falls_back_to_string_artist_and_album_artist_and_ignores_empty_title() {
        let mut metadata = HashMap::new();
        metadata.insert(
            "xesam:title".to_string(),
            OwnedValue::from(zbus::zvariant::Str::from("   ")),
        );
        assert_eq!(parse_mpris_metadata(&metadata, None), None);

        metadata.insert(
            "xesam:title".to_string(),
            OwnedValue::from(zbus::zvariant::Str::from("Track")),
        );
        metadata.insert(
            "xesam:albumArtist".to_string(),
            OwnedValue::from(zbus::zvariant::Str::from("Album Artist")),
        );
        metadata.insert(
            "mpris:length".to_string(),
            OwnedValue::from(100_000_000_u64),
        );

        let info = parse_mpris_metadata(&metadata, Some(150_000_000)).unwrap();
        assert_eq!(info.artist, "Album Artist");
        assert_eq!(info.position_seconds, Some(100));
        assert_eq!(info.duration_seconds, Some(100));
    }

    #[test]
    fn orders_candidate_buses_with_last_active_first_and_skips_playerctld() {
        let names = vec![
            "org.freedesktop.DBus".to_string(),
            "org.mpris.MediaPlayer2.playerctld".to_string(),
            "org.mpris.MediaPlayer2.vlc".to_string(),
            "org.mpris.MediaPlayer2.chromium.instance3743".to_string(),
            "org.mpris.MediaPlayer2.spotify".to_string(),
        ];

        assert_eq!(
            order_candidate_buses(&names, Some("org.mpris.MediaPlayer2.spotify")),
            vec![
                "org.mpris.MediaPlayer2.spotify",
                "org.mpris.MediaPlayer2.chromium.instance3743",
                "org.mpris.MediaPlayer2.vlc",
            ]
        );
    }

    #[test]
    fn uses_album_artist_when_artist_is_blank() {
        let mut metadata = HashMap::new();
        for (key, value) in [
            ("xesam:title", "Track"),
            ("xesam:artist", " "),
            ("xesam:albumArtist", "Album Artist"),
        ] {
            metadata.insert(
                key.to_string(),
                OwnedValue::from(zbus::zvariant::Str::from(value)),
            );
        }

        let info = parse_mpris_metadata(&metadata, None).unwrap();
        assert_eq!(info.artist, "Album Artist");
    }

    #[test]
    fn ignores_live_stream_sentinel_duration() {
        let mut metadata = HashMap::new();
        metadata.insert(
            "xesam:title".to_string(),
            OwnedValue::from(zbus::zvariant::Str::from("Live Stream")),
        );
        metadata.insert("mpris:length".to_string(), OwnedValue::from(i64::MAX));

        let info = parse_mpris_metadata(&metadata, Some(42_000_000)).unwrap();
        assert_eq!(info.title, "Live Stream");
        assert_eq!(info.duration_seconds, None);
        assert_eq!(info.position_seconds, Some(42));
    }

    #[test]
    fn ignores_paused_and_stopped_players() {
        let mut metadata = HashMap::new();
        metadata.insert(
            "xesam:title".to_string(),
            OwnedValue::from(zbus::zvariant::Str::from("Idol")),
        );
        let metadata_value = OwnedValue::try_from(zbus::zvariant::Value::from(metadata)).unwrap();

        for status in ["Paused", "Stopped"] {
            let mut props = HashMap::new();
            props.insert(
                "PlaybackStatus".to_string(),
                OwnedValue::from(zbus::zvariant::Str::from(status)),
            );
            props.insert("Metadata".to_string(), metadata_value.try_clone().unwrap());
            assert_eq!(parse_mpris_player(&props, None), None);
        }

        let mut playing_props = HashMap::new();
        playing_props.insert(
            "PlaybackStatus".to_string(),
            OwnedValue::from(zbus::zvariant::Str::from("Playing")),
        );
        playing_props.insert("Metadata".to_string(), metadata_value);
        let info = parse_mpris_player(&playing_props, Some(15_000_000)).unwrap();
        assert_eq!(info.title, "Idol");
        assert_eq!(info.position_seconds, Some(15));
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::polling::{interpolate_position, PlayerTimeouts, TIMEOUT_BACKOFF};
    use super::{first_non_blank, MediaSessionInfo};

    fn song(position: u64) -> MediaSessionInfo {
        MediaSessionInfo {
            title: "Song".into(),
            position_seconds: Some(position),
            duration_seconds: Some(100),
            ..Default::default()
        }
    }

    #[test]
    fn position_advances_with_elapsed_time_and_stops_at_the_end() {
        let position = |start, elapsed| {
            interpolate_position(song(start), Duration::from_millis(elapsed)).position_seconds
        };
        assert_eq!(position(10, 1_900), Some(11));
        assert_eq!(position(98, 5_000), Some(100));
    }

    #[test]
    fn current_song_survives_one_timeout_but_not_two_in_a_row() {
        let start = Instant::now();
        let mut timeouts = PlayerTimeouts::default();
        timeouts.playing("spotify", song(10), start);

        let first = start + Duration::from_secs(3);
        assert_eq!(timeouts.timed_out("spotify", first), Some(song(13)));
        assert!(!timeouts.is_backed_off(&"spotify", first));

        let second = first + Duration::from_secs(3);
        assert_eq!(timeouts.timed_out("spotify", second), None);
        assert!(timeouts.is_backed_off(&"spotify", second));
        assert!(!timeouts.is_backed_off(&"spotify", second + TIMEOUT_BACKOFF));
    }

    #[test]
    fn a_reply_between_timeouts_keeps_the_song_visible() {
        let start = Instant::now();
        let mut timeouts = PlayerTimeouts::default();
        for round in 0..3 {
            let now = start + Duration::from_secs(round * 6);
            timeouts.playing("spotify", song(10), now);
            let timed_out_at = now + Duration::from_secs(3);
            assert_eq!(timeouts.timed_out("spotify", timed_out_at), Some(song(13)));
        }
    }

    #[test]
    fn timeout_does_not_bring_back_a_song_that_is_no_longer_current() {
        let now = Instant::now();

        let mut paused = PlayerTimeouts::default();
        paused.playing("spotify", song(10), now);
        paused.idle(&"spotify");
        assert_eq!(paused.timed_out("spotify", now), None);

        let mut other_player = PlayerTimeouts::default();
        other_player.playing("spotify", song(10), now);
        assert_eq!(other_player.timed_out("vlc", now), None);
        assert!(other_player.is_backed_off(&"vlc", now));
        assert_eq!(other_player.timed_out("spotify", now), Some(song(10)));

        let mut restarted = PlayerTimeouts::default();
        restarted.playing("spotify", song(10), now);
        restarted.retain_present(|player| *player == "spotify");
        assert_eq!(restarted.timed_out("spotify", now), Some(song(10)));
        restarted.playing("spotify", song(10), now);
        restarted.retain_present(|_| false);
        assert_eq!(restarted.timed_out("spotify", now), None);
        restarted.retain_present(|_| false);
        assert!(!restarted.is_backed_off(&"spotify", now));

        let mut stale = PlayerTimeouts::default();
        stale.playing("spotify", song(10), now);
        assert_eq!(stale.timed_out("spotify", now + TIMEOUT_BACKOFF), None);
    }

    #[test]
    fn blank_names_fall_through_to_the_next_candidate() {
        let pick = |names: [&str; 2]| first_non_blank(names.map(String::from));
        assert_eq!(pick(["Artist", "Album Artist"]), "Artist");
        assert_eq!(pick([" ", "Album Artist"]), "Album Artist");
        assert_eq!(pick(["", ""]), "");
    }
}
