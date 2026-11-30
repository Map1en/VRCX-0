pub(super) enum Recognized {
    NotMatched,
    Consumed,
    Fact(LogFact),
}

impl Recognized {
    pub(super) fn or_else(self, next: impl FnOnce() -> Recognized) -> Recognized {
        match self {
            Self::NotMatched => next(),
            recognized => recognized,
        }
    }
}

pub(super) enum LogFact {
    RoomJoined {
        location: String,
        world_name: String,
    },
    RoomLeft {
        destination: String,
    },
    PlayerJoined {
        display_name: String,
        user_id: String,
    },
    PlayerLeft {
        display_name: String,
        user_id: String,
    },
    PortalSpawned,
    NotificationReceived {
        data: String,
    },
    ApiGetRequest {
        url: String,
    },
    AvatarSwitching {
        display_name: String,
        avatar_name: String,
    },
    AvatarPedestalSwitch {
        user: String,
    },
    JoinBlockedByMaster,
    VideoUrlResolving {
        url: String,
    },
    VideoUrlAdded {
        display_name: String,
        url: String,
    },
    USharpVideoLoad {
        url: String,
        requested_by: String,
    },
    USharpVideoSync {
        timestamp: String,
    },
    VideoError {
        message: String,
    },
    Screenshot {
        path: String,
    },
    ResourceLoad {
        resource_type: &'static str,
        url: String,
    },
    ExecutiveMessage {
        message: String,
    },
    FailedToJoin {
        message: String,
    },
    InstanceResetScheduled {
        message: String,
    },
    VoteKickInitiated {
        message: String,
    },
    VoteKickSucceeded {
        message: String,
    },
    StickerSpawned {
        user_id: String,
        display_name: String,
        inventory_id: String,
    },
    ApplicationQuit,
    VrInitialized,
    DesktopMode,
    OscStartFailed {
        message: String,
    },
    ShaderKeywordLimitExceeded,
    AudioConfigurationChanged,
    InputDeviceSet {
        device: String,
    },
    UdonException {
        data: String,
    },
}
