use super::fact::{LogFact, Recognized};

pub(super) fn parse_api_request(line: &str, content: &str) -> Recognized {
    if !content.starts_with("[API] [") {
        return Recognized::NotMatched;
    }
    if let Some(pos) = line.rfind("] Sending Get request to ") {
        return Recognized::Fact(LogFact::ApiGetRequest {
            url: line[pos + 25..].into(),
        });
    }
    Recognized::NotMatched
}

pub(super) fn parse_avatar_change(line: &str, content: &str) -> Recognized {
    if !content.starts_with("[Behaviour] Switching ") {
        return Recognized::NotMatched;
    }
    if let Some(pos) = line.rfind(" to avatar ") {
        if let Some(start) = line.rfind("[Behaviour] Switching ") {
            return Recognized::Fact(LogFact::AvatarSwitching {
                display_name: line[start + 22..pos].into(),
                avatar_name: line[pos + 11..].into(),
            });
        }
    }
    Recognized::Consumed
}

pub(super) fn parse_join_blocked(content: &str) -> Recognized {
    if !content.contains("] Master is not sending any events! Moving to a new instance.") {
        return Recognized::NotMatched;
    }
    Recognized::Fact(LogFact::JoinBlockedByMaster)
}

pub(super) fn parse_avatar_pedestal_change(content: &str) -> Recognized {
    let tag = "[Network Processing] RPC invoked SwitchAvatar on AvatarPedestal for ";
    if !content.starts_with(tag) {
        return Recognized::NotMatched;
    }
    Recognized::Fact(LogFact::AvatarPedestalSwitch {
        user: content[tag.len()..].into(),
    })
}

pub(super) fn parse_video_error(content: &str) -> Recognized {
    if content.contains("[Video Playback] ERROR: ") {
        if let Some(pos) = content.find("[Video Playback] ERROR: ") {
            return Recognized::Fact(LogFact::VideoError {
                message: content[pos + 24..].to_string(),
            });
        }
        return Recognized::Consumed;
    }

    if content.contains("[AVProVideo] Error: ") {
        if let Some(pos) = content.find("[AVProVideo] Error: ") {
            return Recognized::Fact(LogFact::VideoError {
                message: content[pos + 20..].to_string(),
            });
        }
        return Recognized::Consumed;
    }

    Recognized::NotMatched
}

pub(super) fn parse_video_change(content: &str) -> Recognized {
    parse_resolving_url(content, "[Video Playback] Attempting to resolve URL '")
}

pub(super) fn parse_avpro_video_change(content: &str) -> Recognized {
    parse_resolving_url(content, "[Video Playback] Resolving URL '")
}

fn parse_resolving_url(content: &str, tag: &str) -> Recognized {
    let Some(rest) = content.strip_prefix(tag) else {
        return Recognized::NotMatched;
    };
    if let Some(end) = rest.rfind('\'') {
        return Recognized::Fact(LogFact::VideoUrlResolving {
            url: rest[..end].into(),
        });
    }
    Recognized::Consumed
}

pub(super) fn parse_sdk2_video_play(content: &str) -> Recognized {
    let Some(rest) = content.strip_prefix("User ") else {
        return Recognized::NotMatched;
    };
    if let Some((display_name, url)) = rest.rsplit_once(" added URL ") {
        return Recognized::Fact(LogFact::VideoUrlAdded {
            display_name: display_name.into(),
            url: url.into(),
        });
    }
    Recognized::NotMatched
}

pub(super) fn parse_usharp_video_play(content: &str) -> Recognized {
    let tag = "[USharpVideo] Started video load for URL: ";
    if !content.starts_with(tag) {
        return Recognized::NotMatched;
    }
    if let Some(pos) = content.rfind(", requested by ") {
        return Recognized::Fact(LogFact::USharpVideoLoad {
            url: content[tag.len()..pos].into(),
            requested_by: content[pos + 15..].into(),
        });
    }
    Recognized::Consumed
}

pub(super) fn parse_usharp_video_sync(content: &str) -> Recognized {
    let Some(timestamp) = content.strip_prefix("[USharpVideo] Syncing video to ") else {
        return Recognized::NotMatched;
    };
    Recognized::Fact(LogFact::USharpVideoSync {
        timestamp: timestamp.into(),
    })
}

pub(super) fn parse_screenshot(line: &str, content: &str) -> Recognized {
    if !content.contains("[VRC Camera] Took screenshot to: ") {
        return Recognized::NotMatched;
    }
    if let Some(pos) = line.rfind("] Took screenshot to: ") {
        return Recognized::Fact(LogFact::Screenshot {
            path: line[pos + 22..].into(),
        });
    }
    Recognized::Consumed
}
