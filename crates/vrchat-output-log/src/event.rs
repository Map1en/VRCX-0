/// An event recognized from one log line.
///
/// Each variant names the line it comes from. Events are what the log says, not verified
/// facts: worlds can write arbitrary lines into the same file. Text fields are copied as
/// written unless the field says otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(tag = "type", rename_all_fields = "camelCase")
)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[non_exhaustive]
pub enum LogEvent {
    /// `[Behaviour] Entering Room: <world name>`.
    #[non_exhaustive]
    InstanceEntering {
        /// `<world name>`.
        world_name: String,
    },
    /// `[Behaviour] Joining <location>`, excluding `Joining friend:` and
    /// `Joining or Creating Room:`.
    #[non_exhaustive]
    InstanceJoining {
        /// `<location>`, such as `wrld_…:12345~region(jp)`.
        location: String,
    },
    /// `[Behaviour] OnLeftRoom`.
    InstanceLeft,
    /// `[Behaviour] Destination fetching: <location>`.
    #[non_exhaustive]
    Traveling {
        /// `<location>`.
        location: String,
    },
    /// `[Behaviour] Failed to join instance <detail>`.
    #[non_exhaustive]
    InstanceJoinFailed {
        /// `<detail>`.
        detail: String,
    },
    /// `… Master is not sending any events! Moving to a new instance.`
    InstanceJoinBlocked,
    /// `[ModerationManager] This instance will be reset in …`.
    #[non_exhaustive]
    InstanceResetScheduled {
        /// Text after `[ModerationManager] `.
        message: String,
    },
    /// `[Behaviour] Instantiated a (Clone [<n>] Portals/PortalInternalDynamic)`.
    PortalSpawned,
    /// `User Authenticated: <name> (<id>)` or
    /// `[Authentication…] Preforming post login checks for <name> (<id>)`.
    #[non_exhaustive]
    Authenticated {
        /// `<name>`.
        display_name: String,
        /// `<id>`: a `usr_…` ID or 10 ASCII letters and digits.
        user_id: String,
    },
    /// `[Behaviour] OnPlayerJoined <name>` or `… <name> (<id>)`.
    #[non_exhaustive]
    PlayerJoined {
        /// `<name>`.
        display_name: String,
        /// `<id>` with only letters, digits and `_ - ~ : ( )` kept; `None` without
        /// parentheses or when nothing is kept. A name that itself ends in parentheses, such
        /// as `Name (AFK)`, is split the same way.
        user_id: Option<String>,
    },
    /// `[Behaviour] OnPlayerLeft <name>` or `… <name> (<id>)`, excluding `OnPlayerLeftRoom`.
    #[non_exhaustive]
    PlayerLeft {
        /// `<name>`.
        display_name: String,
        /// `<id>`, read as in [`LogEvent::PlayerJoined`].
        user_id: Option<String>,
    },
    /// `[Behaviour] Switching <name> to avatar <avatar name>`.
    #[non_exhaustive]
    AvatarSwitching {
        /// `<name>`.
        display_name: String,
        /// `<avatar name>`, split at the last ` to avatar `.
        avatar_name: String,
    },
    /// `[Network Processing] RPC invoked SwitchAvatar on AvatarPedestal for <name>`.
    #[non_exhaustive]
    AvatarPedestalSwitch {
        /// `<name>`.
        display_name: String,
    },
    /// `Received Notification: <<payload>>` or
    /// `[API] Received Notification: <<payload>> received at <time>`.
    #[non_exhaustive]
    NotificationReceived {
        /// `<payload>`. When the notification continues on lines without a header, only the
        /// part on this line.
        payload: String,
    },
    /// `[ModerationManager] A vote kick has been initiated against …`.
    #[non_exhaustive]
    VoteKickInitiated {
        /// Text after `[ModerationManager] `.
        message: String,
    },
    /// `[ModerationManager] Vote to kick …`.
    #[non_exhaustive]
    VoteKickSucceeded {
        /// Text after `[ModerationManager] `.
        message: String,
    },
    /// `[Behaviour] Received executive message: <message>`.
    #[non_exhaustive]
    ExecutiveMessage {
        /// `<message>`.
        message: String,
    },
    /// `[StickersManager] User <id> (<name>) spawned sticker <inv_…>`.
    #[non_exhaustive]
    StickerSpawned {
        /// `<id>` with only letters, digits and `_ - ~ : ( )` kept.
        user_id: Option<String>,
        /// `<name>`.
        display_name: Option<String>,
        /// The text from `inv_` on, with the same characters kept as `user_id`.
        inventory_item_id: Option<String>,
    },
    /// `[Video Playback] Attempting to resolve URL '<url>'` or
    /// `[Video Playback] Resolving URL '<url>'`.
    #[non_exhaustive]
    VideoUrlResolving {
        /// `<url>`.
        url: String,
    },
    /// A video error line; [`VideoErrorSource`] says which.
    #[non_exhaustive]
    VideoError {
        /// Which line it came from.
        source: VideoErrorSource,
        /// Text after the error marker, or for [`VideoErrorSource::UntrustedUrl`] the text
        /// from `Attempted to play an untrusted URL` on.
        message: String,
    },
    /// `… Attempting to load String from URL '<url>'` or
    /// `… Attempting to load image from URL '<url>'`.
    #[non_exhaustive]
    ResourceLoad {
        /// Which of the two lines.
        kind: ResourceKind,
        /// `<url>`.
        url: String,
    },
    /// `VRCApplication: OnApplicationQuit at …` or
    /// `VRCApplication: HandleApplicationQuit at …`.
    ApplicationQuit,
    /// `Initializing VRSDK.` or `STEAMVR HMD Model: <model>`.
    #[non_exhaustive]
    VrInitialized {
        /// `<model>`; `None` for `Initializing VRSDK.`.
        headset_model: Option<String>,
    },
    /// `VR Disabled` or `Initializing XR Failed.`.
    DesktopMode,
    /// `Could not Start OSC: <reason>`.
    #[non_exhaustive]
    OscStartFailed {
        /// `<reason>`.
        reason: String,
    },
    /// `Maximum number (384) of shader global keywords exceeded…`.
    ShaderKeywordLimitExceeded,
    /// `uSpeak: OnAudioConfigurationChanged…`, with or without a leading `[Always]`.
    AudioConfigurationChanged,
    /// `uSpeak: SetInputDevice <n> (<count> total) '<device>'`, with or without a leading
    /// `[Always]`.
    #[non_exhaustive]
    InputDeviceSet {
        /// `<device>`.
        device: String,
    },
    /// `[VRC Camera] Took screenshot to: <path>`.
    #[non_exhaustive]
    Screenshot {
        /// `<path>`.
        path: String,
    },
    /// `[API] [<n>] Sending Get request to <url>`.
    #[non_exhaustive]
    ApiGetRequest {
        /// `<url>`.
        url: String,
    },
    /// A line containing ` ---> VRC.Udon.VM.UdonVMException: `, with or without a header.
    #[non_exhaustive]
    UdonException {
        /// Text after the first such marker.
        message: String,
    },
}

/// Which line a [`LogEvent::VideoError`] came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[non_exhaustive]
pub enum VideoErrorSource {
    /// `[Video Playback] ERROR: <message>`.
    VideoPlayback,
    /// `[AVProVideo] Error: <message>`.
    AvPro,
    /// `Attempted to play an untrusted URL …`.
    UntrustedUrl,
}

/// Which line a [`LogEvent::ResourceLoad`] came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[non_exhaustive]
pub enum ResourceKind {
    /// `Attempting to load String from URL`.
    String,
    /// `Attempting to load image from URL`.
    Image,
}

pub(crate) enum Recognized {
    NotMatched,
    Consumed,
    Event(LogEvent),
}

impl Recognized {
    pub(crate) fn or_else(self, next: impl FnOnce() -> Recognized) -> Recognized {
        match self {
            Self::NotMatched => next(),
            recognized => recognized,
        }
    }

    pub(crate) fn into_event(self) -> Option<LogEvent> {
        match self {
            Self::Event(event) => Some(event),
            Self::NotMatched | Self::Consumed => None,
        }
    }
}
