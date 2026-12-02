use crate::event::{LogEvent, Recognized};
use crate::text::{after_first, after_last};

const API_PREFIX: &str = "[API] [";
const API_GET_MARKER: &str = "] Sending Get request to ";
const SCREENSHOT_ANCHOR: &str = "[VRC Camera] Took screenshot to: ";
const SCREENSHOT_MARKER: &str = "] Took screenshot to: ";
const APPLICATION_QUIT_MARKERS: [&str; 2] = [
    "VRCApplication: OnApplicationQuit at ",
    "VRCApplication: HandleApplicationQuit at ",
];
const SHADER_KEYWORD_LIMIT_MARKER: &str = "Maximum number (384) of shader global keywords exceeded";
const VR_INITIALIZING_PREFIX: &str = "Initializing VRSDK.";
const HEADSET_MODEL_PREFIX: &str = "STEAMVR HMD Model: ";
const DESKTOP_MODE_PREFIXES: [&str; 2] = ["VR Disabled", "Initializing XR Failed."];
const OSC_FAILED_PREFIX: &str = "Could not Start OSC: ";
const AUDIO_CONFIGURATION_CHANGED_MARKER: &str = "uSpeak: OnAudioConfigurationChanged";
const INPUT_DEVICE_MARKER: &str = "uSpeak: SetInputDevice ";
const INPUT_DEVICE_NAME_MARKER: &str = ") '";
const UDON_EXCEPTION_MARKER: &str = " ---> VRC.Udon.VM.UdonVMException: ";

/// Recognizes the event on a line without a header. Currently only
/// [`LogEvent::UdonException`]. Such lines have no time of their own.
#[must_use]
pub fn recognize_continuation(raw: &str) -> Option<LogEvent> {
    parse_udon_exception(raw).into_event()
}

pub(crate) fn parse_udon_exception(text: &str) -> Recognized {
    match after_first(text, UDON_EXCEPTION_MARKER) {
        Some(message) => Recognized::Event(LogEvent::UdonException {
            message: message.into(),
        }),
        None => Recognized::NotMatched,
    }
}

pub(crate) fn parse_application_quit(content: &str) -> Recognized {
    if !APPLICATION_QUIT_MARKERS
        .iter()
        .any(|marker| content.starts_with(marker))
    {
        return Recognized::NotMatched;
    }
    Recognized::Event(LogEvent::ApplicationQuit)
}

pub(crate) fn parse_vr_initialized(content: &str) -> Recognized {
    if content.starts_with(VR_INITIALIZING_PREFIX) {
        return Recognized::Event(LogEvent::VrInitialized {
            headset_model: None,
        });
    }
    match content.strip_prefix(HEADSET_MODEL_PREFIX) {
        Some(model) => Recognized::Event(LogEvent::VrInitialized {
            headset_model: Some(model.into()),
        }),
        None => Recognized::NotMatched,
    }
}

pub(crate) fn parse_desktop_mode(content: &str) -> Recognized {
    if !DESKTOP_MODE_PREFIXES
        .iter()
        .any(|prefix| content.starts_with(prefix))
    {
        return Recognized::NotMatched;
    }
    Recognized::Event(LogEvent::DesktopMode)
}

pub(crate) fn parse_osc_failed(content: &str) -> Recognized {
    match content.strip_prefix(OSC_FAILED_PREFIX) {
        Some(reason) => Recognized::Event(LogEvent::OscStartFailed {
            reason: reason.into(),
        }),
        None => Recognized::NotMatched,
    }
}

pub(crate) fn parse_shader_keywords_limit(content: &str) -> Recognized {
    if !content.contains(SHADER_KEYWORD_LIMIT_MARKER) {
        return Recognized::NotMatched;
    }
    Recognized::Event(LogEvent::ShaderKeywordLimitExceeded)
}

pub(crate) fn parse_audio_config(content: &str) -> Recognized {
    if content.contains(AUDIO_CONFIGURATION_CHANGED_MARKER) {
        return Recognized::Event(LogEvent::AudioConfigurationChanged);
    }
    if !content.contains(INPUT_DEVICE_MARKER) {
        return Recognized::NotMatched;
    }
    let Some(quoted) = after_last(content, INPUT_DEVICE_NAME_MARKER) else {
        return Recognized::Consumed;
    };
    match quoted.strip_suffix('\'').unwrap_or(quoted) {
        "" => Recognized::Consumed,
        device => Recognized::Event(LogEvent::InputDeviceSet {
            device: device.into(),
        }),
    }
}

pub(crate) fn parse_screenshot(content: &str) -> Recognized {
    if !content.contains(SCREENSHOT_ANCHOR) {
        return Recognized::NotMatched;
    }
    match after_last(content, SCREENSHOT_MARKER) {
        Some(path) => Recognized::Event(LogEvent::Screenshot { path: path.into() }),
        None => Recognized::Consumed,
    }
}

pub(crate) fn parse_api_request(content: &str) -> Recognized {
    if !content.starts_with(API_PREFIX) {
        return Recognized::NotMatched;
    }
    match after_last(content, API_GET_MARKER) {
        Some(url) => Recognized::Event(LogEvent::ApiGetRequest { url: url.into() }),
        None => Recognized::NotMatched,
    }
}
