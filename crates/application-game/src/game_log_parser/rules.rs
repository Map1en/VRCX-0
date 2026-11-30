use chrono::{Local, NaiveDateTime};

use super::context::LogContext;

const VRCHAT_LOCAL_RESOURCE_URL_PREFIXES: [&str; 2] =
    ["http://127.0.0.1:22500", "http://localhost:22500"];

pub(super) fn accepts_line_time(line_date: NaiveDateTime, till_date: NaiveDateTime) -> bool {
    if line_date <= till_date {
        return false;
    }
    let now_local = Local::now().naive_local();
    line_date <= now_local + chrono::Duration::minutes(61)
}

pub(super) fn is_vrchat_local_resource_url(url: &str) -> bool {
    VRCHAT_LOCAL_RESOURCE_URL_PREFIXES
        .iter()
        .any(|prefix| url.starts_with(prefix))
}

pub(super) fn reset_on_room_joined(ctx: &mut LogContext) {
    ctx.last_audio_device.clear();
    ctx.video_errors.clear();
}

pub(super) fn first_video_error(ctx: &mut LogContext, message: &str) -> bool {
    ctx.video_errors.insert(message.to_string())
}

pub(super) fn first_shader_keyword_limit(ctx: &mut LogContext) -> bool {
    !std::mem::replace(&mut ctx.shader_keywords_limit_reached, true)
}

pub(super) fn mark_audio_configuration_changed(ctx: &mut LogContext) {
    ctx.audio_device_changed = true;
}

pub(super) fn input_device_change(ctx: &mut LogContext, device: String) -> Option<String> {
    if ctx.last_audio_device.is_empty() {
        ctx.audio_device_changed = false;
        ctx.last_audio_device = device;
        return None;
    }
    if !ctx.audio_device_changed || ctx.last_audio_device == device {
        return None;
    }
    ctx.audio_device_changed = false;
    ctx.last_audio_device = device.clone();
    Some(device)
}
