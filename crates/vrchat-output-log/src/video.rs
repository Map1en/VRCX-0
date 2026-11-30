use crate::event::{LogEvent, Recognized, VideoErrorSource};
use crate::text::after_first;

const VIDEO_ERROR_MARKERS: [(&str, VideoErrorSource); 2] = [
    ("[Video Playback] ERROR: ", VideoErrorSource::VideoPlayback),
    ("[AVProVideo] Error: ", VideoErrorSource::AvPro),
];
const ATTEMPTING_TO_RESOLVE_URL_PREFIX: &str = "[Video Playback] Attempting to resolve URL '";
const RESOLVING_URL_PREFIX: &str = "[Video Playback] Resolving URL '";
const UNTRUSTED_URL_MARKER: &str = "Attempted to play an untrusted URL";

pub(crate) fn parse_video_error(content: &str) -> Recognized {
    VIDEO_ERROR_MARKERS
        .iter()
        .find_map(|(marker, source)| {
            after_first(content, marker).map(|message| LogEvent::VideoError {
                source: *source,
                message: message.into(),
            })
        })
        .map_or(Recognized::NotMatched, Recognized::Event)
}

pub(crate) fn parse_video_url_resolving(content: &str) -> Recognized {
    parse_resolving_url(content, ATTEMPTING_TO_RESOLVE_URL_PREFIX)
        .or_else(|| parse_resolving_url(content, RESOLVING_URL_PREFIX))
}

fn parse_resolving_url(content: &str, prefix: &str) -> Recognized {
    let Some(rest) = content.strip_prefix(prefix) else {
        return Recognized::NotMatched;
    };
    match rest.rsplit_once('\'') {
        Some((url, _)) => Recognized::Event(LogEvent::VideoUrlResolving { url: url.into() }),
        None => Recognized::Consumed,
    }
}

pub(crate) fn parse_untrusted_url(content: &str) -> Recognized {
    match content.find(UNTRUSTED_URL_MARKER) {
        Some(start) => Recognized::Event(LogEvent::VideoError {
            source: VideoErrorSource::UntrustedUrl,
            message: content[start..].into(),
        }),
        None => Recognized::NotMatched,
    }
}
