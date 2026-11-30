pub(super) enum Recognized {
    NotMatched,
    Consumed,
    Fact(LogFact),
}

pub(super) enum LogFact {
    RoomJoined {
        location: String,
        world_name: String,
    },
    ApplicationQuit,
    ResourceLoad {
        resource_type: &'static str,
        url: String,
    },
    VideoError {
        message: String,
    },
    ShaderKeywordLimitExceeded,
    AudioConfigurationChanged,
    InputDeviceSet {
        device: String,
    },
    JoinBlockedByMaster,
    AvatarPedestalSwitch {
        user: String,
    },
    OscStartFailed {
        message: String,
    },
}
