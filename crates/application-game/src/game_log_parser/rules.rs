use chrono::{Local, NaiveDateTime};
use vrcx_0_core::game_log_parser::GameLogEventKind;

use super::context::LogContext;
use super::fact::{LogFact, Recognized};
use super::sink::GameLogParseSink;
use super::text;

const VRCHAT_LOCAL_RESOURCE_URL_PREFIXES: [&str; 2] =
    ["http://127.0.0.1:22500", "http://localhost:22500"];

fn is_vrchat_local_resource_url(url: &str) -> bool {
    VRCHAT_LOCAL_RESOURCE_URL_PREFIXES
        .iter()
        .any(|prefix| url.starts_with(prefix))
}

pub(super) fn accepts_line_time(line_date: NaiveDateTime, till_date: NaiveDateTime) -> bool {
    if line_date <= till_date {
        return false;
    }
    let now_local = Local::now().naive_local();
    line_date <= now_local + chrono::Duration::minutes(61)
}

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
            apply(out, fname, line, ctx, fact);
            true
        }
    }
}

fn apply(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    ctx: &mut LogContext,
    fact: LogFact,
) {
    match fact {
        LogFact::RoomJoined {
            location,
            world_name,
        } => {
            out.push_event(
                fname,
                line,
                GameLogEventKind::Location {
                    location,
                    world_name,
                },
            );
            ctx.last_audio_device.clear();
            ctx.video_errors.clear();
            out.set_vrc_closed_gracefully(false);
        }
        LogFact::ApplicationQuit => {
            out.push_event(fname, line, GameLogEventKind::VrcQuit);
            out.set_vrc_closed_gracefully(true);
        }
        LogFact::ResourceLoad { resource_type, url } => {
            if is_vrchat_local_resource_url(&url) {
                return;
            }
            out.push_event(
                fname,
                line,
                GameLogEventKind::ResourceLoad {
                    resource_type: resource_type.into(),
                    resource_url: url,
                },
            );
        }
        LogFact::VideoError { message } => {
            if !ctx.video_errors.insert(message.clone()) {
                return;
            }
            push_message(out, fname, line, text::video_error(&message));
        }
        LogFact::ShaderKeywordLimitExceeded => {
            if ctx.shader_keywords_limit_reached {
                return;
            }
            push_message(out, fname, line, text::SHADER_KEYWORD_LIMIT_REACHED.into());
            ctx.shader_keywords_limit_reached = true;
        }
        LogFact::AudioConfigurationChanged => {
            ctx.audio_device_changed = true;
        }
        LogFact::InputDeviceSet { device } => {
            if ctx.last_audio_device.is_empty() {
                ctx.audio_device_changed = false;
                ctx.last_audio_device = device;
                return;
            }
            if !ctx.audio_device_changed || ctx.last_audio_device == device {
                return;
            }
            push_message(out, fname, line, text::audio_device_changed(&device));
            ctx.last_audio_device = device;
            ctx.audio_device_changed = false;
        }
        LogFact::JoinBlockedByMaster => {
            push_message(out, fname, line, text::JOIN_BLOCKED_BY_MASTER.into());
        }
        LogFact::AvatarPedestalSwitch { user } => {
            push_message(out, fname, line, text::avatar_pedestal_changed(&user));
        }
        LogFact::OscStartFailed { message } => {
            push_message(out, fname, line, text::osc_start_failed(&message));
        }
    }
}

fn push_message(out: &mut dyn GameLogParseSink, fname: &str, line: &str, data: String) {
    out.push_event(fname, line, GameLogEventKind::Event { data });
}
