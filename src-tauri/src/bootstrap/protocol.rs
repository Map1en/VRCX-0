use std::borrow::Cow;

use tauri::http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE,
};
use tauri::http::{Request, Response, StatusCode};
use vrcx_0_runtime_host_desktop::RecapAudioRuntime;

use crate::state::AppState;

pub fn screenshot_protocol_response(
    request: Request<Vec<u8>>,
    state: &AppState,
) -> Response<Cow<'static, [u8]>> {
    let path = match percent_encoding::percent_decode_str(&request.uri().path()[1..]).decode_utf8()
    {
        Ok(path) => path.into_owned(),
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Vec::new().into())
                .unwrap();
        }
    };

    let path_buf = std::path::PathBuf::from(&path);
    let is_png = path_buf
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));

    if !is_png || !path_buf.is_file() {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap();
    }

    if !state.runtime_host().is_known_runtime_root_path(&path_buf) {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap();
    }

    match std::fs::read(&path_buf) {
        Ok(bytes) => Response::builder()
            .header(CONTENT_TYPE, "image/png")
            .body(bytes.into())
            .unwrap(),
        Err(_) => Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Vec::new().into())
            .unwrap(),
    }
}

pub fn screenshot_thumbnail_protocol_response(
    request: Request<Vec<u8>>,
    state: &AppState,
) -> Response<Cow<'static, [u8]>> {
    let path = match percent_encoding::percent_decode_str(&request.uri().path()[1..]).decode_utf8()
    {
        Ok(path) => path.into_owned(),
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Vec::new().into())
                .unwrap();
        }
    };

    let path_buf = std::path::PathBuf::from(&path);
    let is_webp = path_buf
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("webp"));

    if !is_webp
        || !path_buf.is_file()
        || !state.runtime_host().is_screenshot_thumbnail_path(&path_buf)
    {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap();
    }

    match std::fs::read(&path_buf) {
        Ok(bytes) => Response::builder()
            .header(CONTENT_TYPE, "image/webp")
            .body(bytes.into())
            .unwrap(),
        Err(_) => Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Vec::new().into())
            .unwrap(),
    }
}

fn background_image_content_type(path: &std::path::Path) -> Option<&'static str> {
    let extension = path.extension().and_then(|ext| ext.to_str())?;
    if extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg") {
        return Some("image/jpeg");
    }
    if extension.eq_ignore_ascii_case("png") {
        return Some("image/png");
    }
    if extension.eq_ignore_ascii_case("webp") {
        return Some("image/webp");
    }
    None
}

pub fn background_image_protocol_response(
    request: Request<Vec<u8>>,
    state: &AppState,
) -> Response<Cow<'static, [u8]>> {
    let raw_path = request.uri().path().trim_start_matches('/');
    if raw_path.is_empty() {
        return Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .body(Vec::new().into())
            .unwrap();
    }

    let path = match percent_encoding::percent_decode_str(raw_path).decode_utf8() {
        Ok(path) => path.into_owned(),
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Vec::new().into())
                .unwrap();
        }
    };

    let path_buf = std::path::PathBuf::from(&path);
    let Some(content_type) = background_image_content_type(&path_buf) else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap();
    };

    if !path_buf.is_file()
        || state
            .runtime_host()
            .ensure_host_read_allowed(&path_buf)
            .is_err()
    {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap();
    }

    match std::fs::read(&path_buf) {
        Ok(bytes) => Response::builder()
            .header(CONTENT_TYPE, content_type)
            .body(bytes.into())
            .unwrap(),
        Err(_) => Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Vec::new().into())
            .unwrap(),
    }
}

fn byte_range(header: Option<&str>, len: usize) -> Option<(usize, usize)> {
    let spec = header?.strip_prefix("bytes=")?;
    let (start, end) = spec.split_once('-')?;
    let last = len.checked_sub(1)?;
    let (start, end) = if start.is_empty() {
        let suffix: usize = end.parse().ok()?;
        (len.checked_sub(suffix.min(len))?, last)
    } else {
        let start: usize = start.parse().ok()?;
        let end = if end.is_empty() {
            last
        } else {
            end.parse::<usize>().ok()?.min(last)
        };
        (start, end)
    };
    (start <= end && end < len).then_some((start, end))
}

pub fn recap_audio_protocol_response(
    request: &Request<Vec<u8>>,
    recap_audio: &RecapAudioRuntime,
) -> Response<Cow<'static, [u8]>> {
    let section = request.uri().path().trim_start_matches('/');
    let Some(audio) = recap_audio.track(section) else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap();
    };
    let builder = Response::builder()
        .header(CONTENT_TYPE, "audio/webm")
        .header(ACCEPT_RANGES, "bytes")
        .header(CACHE_CONTROL, "no-store");
    let range = request
        .headers()
        .get(RANGE)
        .and_then(|value| value.to_str().ok());
    if range.is_none() {
        return builder
            .header(CONTENT_LENGTH, audio.len())
            .body(audio.to_vec().into())
            .unwrap();
    }
    match byte_range(range, audio.len()) {
        Some((start, end)) => builder
            .status(StatusCode::PARTIAL_CONTENT)
            .header(
                CONTENT_RANGE,
                format!("bytes {start}-{end}/{}", audio.len()),
            )
            .header(CONTENT_LENGTH, end - start + 1)
            .body(audio[start..=end].to_vec().into())
            .unwrap(),
        None => Response::builder()
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(CONTENT_RANGE, format!("bytes */{}", audio.len()))
            .body(Vec::new().into())
            .unwrap(),
    }
}

#[cfg(test)]
mod recap_audio_tests {
    use super::byte_range;

    #[test]
    fn parses_byte_ranges() {
        assert_eq!(byte_range(Some("bytes=0-"), 10), Some((0, 9)));
        assert_eq!(byte_range(Some("bytes=2-4"), 10), Some((2, 4)));
        assert_eq!(byte_range(Some("bytes=5-99"), 10), Some((5, 9)));
        assert_eq!(byte_range(Some("bytes=-3"), 10), Some((7, 9)));
        assert_eq!(byte_range(Some("bytes=10-"), 10), None);
        assert_eq!(byte_range(Some("bytes=4-2"), 10), None);
        assert_eq!(byte_range(Some("items=0-1"), 10), None);
        assert_eq!(byte_range(Some("bytes=0-"), 0), None);
    }
}
