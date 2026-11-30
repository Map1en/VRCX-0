use vrcx_0_core::game_log_parser::VIDEO_ERROR_EVENT_PREFIX;

pub(super) const JOIN_BLOCKED_BY_MASTER: &str = "Joining instance blocked by master";
pub(super) const SHADER_KEYWORD_LIMIT_REACHED: &str = "Shader Keyword Limit has been reached";

pub(super) fn video_error(message: &str) -> String {
    format!("{VIDEO_ERROR_EVENT_PREFIX} {message}")
}

pub(super) fn avatar_pedestal_changed(user: &str) -> String {
    format!("{user} changed avatar pedestal")
}

pub(super) fn osc_start_failed(reason: &str) -> String {
    format!("VRChat couldn't start OSC server, \"Could not Start OSC: {reason}\"")
}

pub(super) fn audio_device_changed(device: &str) -> String {
    format!("Audio device changed, mic set to '{device}'")
}

pub(super) fn failed_to_join(detail: &str) -> String {
    format!("Failed to join instance {detail}")
}

pub(super) fn udon_exception(message: &str) -> String {
    format!(" ---> VRC.Udon.VM.UdonVMException: {message}")
}
