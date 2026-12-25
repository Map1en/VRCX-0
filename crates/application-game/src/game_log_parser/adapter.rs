use vrchat_output_log::{InstanceTransition, LogEvent, ResourceKind};
use vrcx_0_core::game_log_parser::{clean_location, GameLogEventKind, ResourceLoadType};

use super::context::LogContext;
use super::rules;
use super::sink::GameLogParseSink;
use super::text;

pub(super) fn emit(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    ctx: &mut LogContext,
    event: LogEvent,
) {
    let kind = match ctx.with_instance_state(|instance| instance.observe(&event)) {
        Some(transition) => translate_transition(out, ctx, transition),
        None => translate(out, ctx, event),
    };
    if let Some(kind) = kind {
        out.push_event(fname, line, kind);
    }
}

fn translate_transition(
    out: &mut dyn GameLogParseSink,
    ctx: &mut LogContext,
    transition: InstanceTransition,
) -> Option<GameLogEventKind> {
    match transition {
        InstanceTransition::Joined {
            location,
            world_name,
            ..
        } => {
            rules::reset_on_room_joined(ctx);
            out.set_vrc_closed_gracefully(false);
            Some(GameLogEventKind::Location {
                location: clean_location(&location),
                world_name: world_name.unwrap_or_default(),
            })
        }
        InstanceTransition::Left {
            traveling_to_location,
            ..
        } => Some(GameLogEventKind::LocationDestination {
            location: clean_location(&traveling_to_location.unwrap_or_default()),
        }),
        _ => None,
    }
}

fn translate(
    out: &mut dyn GameLogParseSink,
    ctx: &mut LogContext,
    event: LogEvent,
) -> Option<GameLogEventKind> {
    let kind = match event {
        LogEvent::PlayerJoined {
            display_name,
            user_id,
            ..
        } => GameLogEventKind::PlayerJoined {
            display_name,
            user_id: user_id.unwrap_or_default(),
        },
        LogEvent::PlayerLeft {
            display_name,
            user_id,
            ..
        } => GameLogEventKind::PlayerLeft {
            display_name,
            user_id: user_id.unwrap_or_default(),
        },
        LogEvent::PortalSpawned => GameLogEventKind::PortalSpawn,
        LogEvent::NotificationReceived { payload, .. } => {
            GameLogEventKind::Notification { data: payload }
        }
        LogEvent::ApiGetRequest { url, .. } => GameLogEventKind::ApiRequest { url },
        LogEvent::AvatarSwitching {
            display_name,
            avatar_name,
            ..
        } => GameLogEventKind::AvatarChange {
            display_name,
            avatar_name,
        },
        LogEvent::AvatarPedestalSwitch { display_name, .. } => {
            message(text::avatar_pedestal_changed(&display_name))
        }
        LogEvent::InstanceJoinBlocked => message(text::JOIN_BLOCKED_BY_MASTER.into()),
        LogEvent::VideoUrlResolving { url, .. } => GameLogEventKind::VideoPlay {
            video_url: url,
            display_name: String::new(),
        },
        LogEvent::VideoError { message: error, .. } => {
            if !rules::first_video_error(ctx, &error) {
                return None;
            }
            message(text::video_error(&error))
        }
        LogEvent::Screenshot { path, .. } => GameLogEventKind::Screenshot { path },
        LogEvent::ResourceLoad { kind, url, .. } => {
            if rules::is_vrchat_local_resource_url(&url) {
                return None;
            }
            GameLogEventKind::ResourceLoad {
                resource_type: resource_type(kind)?,
                resource_url: url,
            }
        }
        LogEvent::ExecutiveMessage { message: data, .. }
        | LogEvent::InstanceResetScheduled { message: data, .. }
        | LogEvent::VoteKickInitiated { message: data, .. }
        | LogEvent::VoteKickSucceeded { message: data, .. } => GameLogEventKind::Event { data },
        LogEvent::InstanceJoinFailed { detail, .. } => message(text::failed_to_join(&detail)),
        LogEvent::StickerSpawned {
            user_id,
            display_name,
            inventory_item_id,
            ..
        } => GameLogEventKind::StickerSpawn {
            user_id: user_id.unwrap_or_default(),
            display_name: display_name.unwrap_or_default(),
            inventory_id: inventory_item_id.unwrap_or_default(),
        },
        LogEvent::ApplicationQuit => {
            out.set_vrc_closed_gracefully(true);
            GameLogEventKind::VrcQuit
        }
        LogEvent::VrInitialized { .. } => GameLogEventKind::OpenVrInit,
        LogEvent::DesktopMode => GameLogEventKind::DesktopMode,
        LogEvent::OscStartFailed { reason, .. } => message(text::osc_start_failed(&reason)),
        LogEvent::ShaderKeywordLimitExceeded => {
            if !rules::first_shader_keyword_limit(ctx) {
                return None;
            }
            message(text::SHADER_KEYWORD_LIMIT_REACHED.into())
        }
        LogEvent::AudioConfigurationChanged => {
            rules::mark_audio_configuration_changed(ctx);
            return None;
        }
        LogEvent::InputDeviceSet { device, .. } => message(text::audio_device_changed(
            &rules::input_device_change(ctx, device)?,
        )),
        LogEvent::UdonException { message, .. } => GameLogEventKind::UdonException {
            data: text::udon_exception(&message),
        },
        _ => return None,
    };
    Some(kind)
}

fn resource_type(kind: ResourceKind) -> Option<ResourceLoadType> {
    match kind {
        ResourceKind::String => Some(ResourceLoadType::String),
        ResourceKind::Image => Some(ResourceLoadType::Image),
        _ => None,
    }
}

fn message(data: String) -> GameLogEventKind {
    GameLogEventKind::Event { data }
}
