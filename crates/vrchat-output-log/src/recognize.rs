use crate::client::{
    parse_api_request, parse_application_quit, parse_audio_config, parse_desktop_mode,
    parse_osc_failed, parse_screenshot, parse_shader_keywords_limit, parse_udon_exception,
    parse_vr_initialized,
};
use crate::downloads::{parse_image_download, parse_string_download};
use crate::event::LogEvent;
use crate::instance::{
    parse_instance_event, parse_instance_join_blocked, parse_instance_join_failed,
    parse_instance_reset, parse_portal_spawn,
};
use crate::inventory::parse_sticker_spawn;
use crate::line::LogLine;
use crate::moderation::{parse_executive_message, parse_vote_kick_init, parse_vote_kick_success};
use crate::notifications::parse_notification;
use crate::users::{
    parse_authenticated_user, parse_avatar_pedestal_switch, parse_avatar_switching,
    parse_player_joined_or_left,
};
use crate::video::{parse_untrusted_url, parse_video_error, parse_video_url_resolving};

/// Recognizes the event on a line with a header.
///
/// Returns `None` when no recognizer matches; [`LogLine::tag`] and [`LogLine::message`] are
/// still available for such lines.
#[must_use]
pub fn recognize(line: &LogLine<'_>) -> Option<LogEvent> {
    let content = line.content;
    let recognized = parse_udon_exception(content).or_else(|| parse_authenticated_user(content));
    let recognized = if content.starts_with('[') {
        recognized
            .or_else(|| parse_player_joined_or_left(content))
            .or_else(|| parse_instance_event(content))
            .or_else(|| parse_portal_spawn(content))
            .or_else(|| parse_notification(content))
            .or_else(|| parse_api_request(content))
            .or_else(|| parse_avatar_switching(content))
            .or_else(|| parse_instance_join_blocked(content))
            .or_else(|| parse_avatar_pedestal_switch(content))
            .or_else(|| parse_video_error(content))
            .or_else(|| parse_video_url_resolving(content))
            .or_else(|| parse_audio_config(content))
            .or_else(|| parse_screenshot(content))
            .or_else(|| parse_string_download(content))
            .or_else(|| parse_image_download(content))
            .or_else(|| parse_executive_message(content))
            .or_else(|| parse_instance_join_failed(content))
            .or_else(|| parse_instance_reset(content))
            .or_else(|| parse_vote_kick_init(content))
            .or_else(|| parse_vote_kick_success(content))
            .or_else(|| parse_sticker_spawn(content))
    } else {
        recognized
            .or_else(|| parse_shader_keywords_limit(content))
            .or_else(|| parse_application_quit(content))
            .or_else(|| parse_vr_initialized(content))
            .or_else(|| parse_desktop_mode(content))
            .or_else(|| parse_osc_failed(content))
            .or_else(|| parse_untrusted_url(content))
            .or_else(|| parse_notification(content))
            .or_else(|| parse_audio_config(content))
    };
    recognized.into_event()
}
