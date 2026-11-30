use vrcx_0_core::game_log_parser::GameLogEventKind;

use super::context::LogContext;
use super::fact::{LogFact, Recognized};
use super::rules;
use super::sink::GameLogParseSink;
use super::text;

pub(super) fn emit(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    ctx: &mut LogContext,
    recognized: Recognized,
) -> bool {
    match recognized {
        Recognized::NotMatched => false,
        Recognized::Consumed => true,
        Recognized::Fact(fact) => {
            if let Some(kind) = translate(out, ctx, fact) {
                out.push_event(fname, line, kind);
            }
            true
        }
    }
}

fn translate(
    out: &mut dyn GameLogParseSink,
    ctx: &mut LogContext,
    fact: LogFact,
) -> Option<GameLogEventKind> {
    let kind = match fact {
        LogFact::RoomJoined {
            location,
            world_name,
        } => {
            rules::reset_on_room_joined(ctx);
            out.set_vrc_closed_gracefully(false);
            GameLogEventKind::Location {
                location,
                world_name,
            }
        }
        LogFact::RoomLeft { destination } => GameLogEventKind::LocationDestination {
            location: destination,
        },
        LogFact::PlayerJoined {
            display_name,
            user_id,
        } => GameLogEventKind::PlayerJoined {
            display_name,
            user_id,
        },
        LogFact::PlayerLeft {
            display_name,
            user_id,
        } => GameLogEventKind::PlayerLeft {
            display_name,
            user_id,
        },
        LogFact::PortalSpawned => GameLogEventKind::PortalSpawn,
        LogFact::NotificationReceived { data } => GameLogEventKind::Notification { data },
        LogFact::ApiGetRequest { url } => GameLogEventKind::ApiRequest { url },
        LogFact::AvatarSwitching {
            display_name,
            avatar_name,
        } => GameLogEventKind::AvatarChange {
            display_name,
            avatar_name,
        },
        LogFact::AvatarPedestalSwitch { user } => message(text::avatar_pedestal_changed(&user)),
        LogFact::JoinBlockedByMaster => message(text::JOIN_BLOCKED_BY_MASTER.into()),
        LogFact::VideoUrlResolving { url } => GameLogEventKind::VideoPlay {
            video_url: url,
            display_name: String::new(),
        },
        LogFact::VideoUrlAdded { display_name, url } => GameLogEventKind::VideoPlay {
            video_url: url,
            display_name,
        },
        LogFact::USharpVideoLoad { url, requested_by } => GameLogEventKind::VideoPlay {
            video_url: url,
            display_name: requested_by,
        },
        LogFact::USharpVideoSync { timestamp } => GameLogEventKind::VideoSync { timestamp },
        LogFact::VideoError { message: error } => {
            if !rules::first_video_error(ctx, &error) {
                return None;
            }
            message(text::video_error(&error))
        }
        LogFact::Screenshot { path } => GameLogEventKind::Screenshot { path },
        LogFact::ResourceLoad { resource_type, url } => {
            if rules::is_vrchat_local_resource_url(&url) {
                return None;
            }
            GameLogEventKind::ResourceLoad {
                resource_type: resource_type.into(),
                resource_url: url,
            }
        }
        LogFact::ExecutiveMessage { message: data }
        | LogFact::FailedToJoin { message: data }
        | LogFact::InstanceResetScheduled { message: data }
        | LogFact::VoteKickInitiated { message: data }
        | LogFact::VoteKickSucceeded { message: data } => GameLogEventKind::Event { data },
        LogFact::StickerSpawned {
            user_id,
            display_name,
            inventory_id,
        } => GameLogEventKind::StickerSpawn {
            user_id,
            display_name,
            inventory_id,
        },
        LogFact::ApplicationQuit => {
            out.set_vrc_closed_gracefully(true);
            GameLogEventKind::VrcQuit
        }
        LogFact::VrInitialized => GameLogEventKind::OpenVrInit,
        LogFact::DesktopMode => GameLogEventKind::DesktopMode,
        LogFact::OscStartFailed { message: error } => message(text::osc_start_failed(&error)),
        LogFact::ShaderKeywordLimitExceeded => {
            if !rules::first_shader_keyword_limit(ctx) {
                return None;
            }
            message(text::SHADER_KEYWORD_LIMIT_REACHED.into())
        }
        LogFact::AudioConfigurationChanged => {
            rules::mark_audio_configuration_changed(ctx);
            return None;
        }
        LogFact::InputDeviceSet { device } => message(text::audio_device_changed(
            &rules::input_device_change(ctx, device)?,
        )),
        LogFact::UdonException { data } => GameLogEventKind::UdonException { data },
    };
    Some(kind)
}

fn message(data: String) -> GameLogEventKind {
    GameLogEventKind::Event { data }
}
