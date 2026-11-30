use super::context::LogContext;
use super::fact::Recognized;
use super::media::{
    parse_api_request, parse_avatar_change, parse_avatar_pedestal_change, parse_avpro_video_change,
    parse_join_blocked, parse_screenshot, parse_sdk2_video_play, parse_usharp_video_play,
    parse_usharp_video_sync, parse_video_change, parse_video_error,
};
use super::presence::{
    parse_location, parse_location_destination, parse_notification, parse_player_joined_or_left,
    parse_portal_spawn,
};
use super::system::{
    parse_application_quit, parse_audio_config, parse_desktop_mode, parse_failed_to_join,
    parse_image_download, parse_instance_reset, parse_openvr_init, parse_osc_failed,
    parse_shader_keywords_limit, parse_sticker_spawn, parse_string_download, parse_untrusted_url,
    parse_vote_kick, parse_vote_kick_init, parse_vote_kick_success,
};

pub(super) fn recognize(line: &str, content: &str, ctx: &mut LogContext) -> Recognized {
    if content.starts_with('[') {
        parse_player_joined_or_left(line, content)
            .or_else(|| parse_location(line, content, ctx))
            .or_else(|| parse_location_destination(line, content, ctx))
            .or_else(|| parse_portal_spawn(line))
            .or_else(|| parse_notification(line, content))
            .or_else(|| parse_api_request(line, content))
            .or_else(|| parse_avatar_change(line, content))
            .or_else(|| parse_join_blocked(content))
            .or_else(|| parse_avatar_pedestal_change(content))
            .or_else(|| parse_video_error(content))
            .or_else(|| parse_video_change(content))
            .or_else(|| parse_avpro_video_change(content))
            .or_else(|| parse_usharp_video_play(content))
            .or_else(|| parse_usharp_video_sync(content))
            .or_else(|| parse_audio_config(line, content))
            .or_else(|| parse_screenshot(line, content))
            .or_else(|| parse_string_download(line, content))
            .or_else(|| parse_image_download(line, content))
            .or_else(|| parse_vote_kick(content))
            .or_else(|| parse_failed_to_join(content))
            .or_else(|| parse_instance_reset(content))
            .or_else(|| parse_vote_kick_init(content))
            .or_else(|| parse_vote_kick_success(content))
            .or_else(|| parse_sticker_spawn(content))
    } else {
        parse_shader_keywords_limit(content)
            .or_else(|| parse_sdk2_video_play(content))
            .or_else(|| parse_application_quit(content))
            .or_else(|| parse_openvr_init(content))
            .or_else(|| parse_desktop_mode(content))
            .or_else(|| parse_osc_failed(content))
            .or_else(|| parse_untrusted_url(content))
    }
}
