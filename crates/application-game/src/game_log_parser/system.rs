use vrcx_0_core::game_log_parser::GameLogEventKind;

use super::fact::{LogFact, Recognized};
use super::sink::GameLogParseSink;

pub(crate) const APPLICATION_QUIT_MARKERS: [&str; 2] = [
    "VRCApplication: OnApplicationQuit at ",
    "VRCApplication: HandleApplicationQuit at ",
];

pub(super) fn parse_shader_keywords_limit(content: &str) -> Recognized {
    if !content.contains("Maximum number (384) of shader global keywords exceeded") {
        return Recognized::NotMatched;
    }
    Recognized::Fact(LogFact::ShaderKeywordLimitExceeded)
}

pub(super) fn parse_application_quit(content: &str) -> Recognized {
    if !APPLICATION_QUIT_MARKERS
        .iter()
        .any(|marker| content.starts_with(marker))
    {
        return Recognized::NotMatched;
    }
    Recognized::Fact(LogFact::ApplicationQuit)
}

pub(super) fn parse_openvr_init(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    if !content.starts_with("Initializing VRSDK.") && !content.starts_with("STEAMVR HMD Model: ") {
        return false;
    }
    out.push_event(fname, line, GameLogEventKind::OpenVrInit);
    true
}

pub(super) fn parse_desktop_mode(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    if !content.starts_with("VR Disabled") {
        return false;
    }
    out.push_event(fname, line, GameLogEventKind::DesktopMode);
    true
}

pub(super) fn parse_string_download(line: &str, content: &str) -> Recognized {
    parse_resource_download(
        line,
        content,
        "] Attempting to load String from URL '",
        "StringLoad",
    )
}

pub(super) fn parse_image_download(line: &str, content: &str) -> Recognized {
    parse_resource_download(
        line,
        content,
        "] Attempting to load image from URL '",
        "ImageLoad",
    )
}

fn parse_resource_download(
    line: &str,
    content: &str,
    tag: &str,
    resource_type: &'static str,
) -> Recognized {
    if !content.contains(tag) {
        return Recognized::NotMatched;
    }
    if let Some(pos) = line.rfind(tag) {
        let rest = &line[pos + tag.len()..];
        if let Some(end) = rest.rfind('\'') {
            return Recognized::Fact(LogFact::ResourceLoad {
                resource_type,
                url: rest[..end].into(),
            });
        }
    }
    Recognized::Consumed
}

pub(super) fn parse_vote_kick(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    let tag = "[Behaviour] Received executive message: ";
    if !content.starts_with(tag) {
        return false;
    }
    out.push_event(
        fname,
        line,
        GameLogEventKind::Event {
            data: content[tag.len()..].into(),
        },
    );
    true
}

pub(super) fn parse_failed_to_join(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    let tag = "[Behaviour] Failed to join instance ";
    if !content.starts_with(tag) {
        return false;
    }
    out.push_event(
        fname,
        line,
        GameLogEventKind::Event {
            data: content[12..].into(),
        },
    );
    true
}

pub(super) fn parse_osc_failed(content: &str) -> Recognized {
    if !content.starts_with("Could not Start OSC: ") {
        return Recognized::NotMatched;
    }
    Recognized::Fact(LogFact::OscStartFailed {
        message: content.into(),
    })
}

pub(super) fn parse_untrusted_url(content: &str) -> Recognized {
    if !content.contains("Attempted to play an untrusted URL") {
        return Recognized::NotMatched;
    }
    Recognized::Fact(LogFact::VideoError {
        message: content.into(),
    })
}

pub(super) fn parse_instance_reset(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    if !content.contains("[ModerationManager] This instance will be reset in ") {
        return false;
    }
    if let Some(pos) = content.find("[ModerationManager] ") {
        out.push_event(
            fname,
            line,
            GameLogEventKind::Event {
                data: content[pos + 20..].into(),
            },
        );
    }
    true
}

pub(super) fn parse_vote_kick_init(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    if !content.contains("[ModerationManager] A vote kick has been initiated against ") {
        return false;
    }
    if let Some(pos) = content.find("[ModerationManager] ") {
        out.push_event(
            fname,
            line,
            GameLogEventKind::Event {
                data: content[pos + 20..].into(),
            },
        );
    }
    true
}

pub(super) fn parse_vote_kick_success(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    if !content.contains("[ModerationManager] Vote to kick ") {
        return false;
    }
    if let Some(pos) = content.find("[ModerationManager] ") {
        out.push_event(
            fname,
            line,
            GameLogEventKind::Event {
                data: content[pos + 20..].into(),
            },
        );
    }
    true
}

pub(super) fn parse_sticker_spawn(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    if !content.contains("[StickersManager] User ")
        || !content.contains("inv_")
        || !content.contains("spawned sticker")
    {
        return false;
    }

    if let Some(pos) = content.find("[StickersManager] User ") {
        let info = &content[pos + 23..];
        let user_info = info
            .split_once(" spawned sticker")
            .map(|(user_info, _)| user_info)
            .unwrap_or(info);
        let (raw_user_id, display_name) = user_info
            .split_once(" (")
            .map(|(user_id, display_name)| {
                (
                    user_id,
                    display_name.strip_suffix(')').unwrap_or(display_name),
                )
            })
            .unwrap_or((user_info, ""));
        let user_id = raw_user_id
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '~' | ':' | '(' | ')'))
            .collect::<String>();
        let display_name = display_name.to_string();
        if display_name.is_empty() && user_id.is_empty() {
            return true;
        }
        let inv_id = if let Some(inv_pos) = info.find("inv_") {
            info[inv_pos..]
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '~' | ':' | '(' | ')'))
                .collect::<String>()
        } else {
            String::new()
        };
        out.push_event(
            fname,
            line,
            GameLogEventKind::StickerSpawn {
                user_id,
                display_name,
                inventory_id: inv_id,
            },
        );
    }
    true
}

pub(super) fn parse_audio_config(line: &str, content: &str) -> Recognized {
    if content.contains("[Always] uSpeak: OnAudioConfigurationChanged") {
        return Recognized::Fact(LogFact::AudioConfigurationChanged);
    }

    if content.contains("[Always] uSpeak: SetInputDevice 0") {
        if let Some(pos) = line.rfind(") '") {
            let mut device = line[pos + 3..].chars();
            device.next_back();
            let device = device.as_str();
            if device.is_empty() {
                return Recognized::Consumed;
            }
            return Recognized::Fact(LogFact::InputDeviceSet {
                device: device.to_string(),
            });
        }
        return Recognized::Consumed;
    }

    Recognized::NotMatched
}

pub(super) fn parse_udon_exception(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
) -> bool {
    if let Some(pos) = line.find(" ---> VRC.Udon.VM.UdonVMException: ") {
        out.push_event(
            fname,
            line,
            GameLogEventKind::UdonException {
                data: line[pos..].into(),
            },
        );
        return true;
    }
    false
}
