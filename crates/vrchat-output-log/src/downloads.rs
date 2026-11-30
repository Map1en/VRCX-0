use crate::event::{LogEvent, Recognized, ResourceKind};
use crate::text::after_last;

const STRING_DOWNLOAD_MARKER: &str = "] Attempting to load String from URL '";
const IMAGE_DOWNLOAD_MARKER: &str = "] Attempting to load image from URL '";

pub(crate) fn parse_string_download(content: &str) -> Recognized {
    parse_resource_download(content, STRING_DOWNLOAD_MARKER, ResourceKind::String)
}

pub(crate) fn parse_image_download(content: &str) -> Recognized {
    parse_resource_download(content, IMAGE_DOWNLOAD_MARKER, ResourceKind::Image)
}

fn parse_resource_download(content: &str, marker: &str, kind: ResourceKind) -> Recognized {
    if !content.contains(marker) {
        return Recognized::NotMatched;
    }
    match after_last(content, marker).and_then(|rest| rest.rsplit_once('\'')) {
        Some((url, _)) => Recognized::Event(LogEvent::ResourceLoad {
            kind,
            url: url.into(),
        }),
        None => Recognized::Consumed,
    }
}
