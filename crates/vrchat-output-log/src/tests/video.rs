use super::*;

#[test]
fn video_player_lines_report_urls() {
    assert_eq!(
        expect("[Video Playback] Attempting to resolve URL 'https://example.test/動画?q=1'"),
        LogEvent::VideoUrlResolving {
            url: "https://example.test/動画?q=1".into(),
        }
    );
    assert_eq!(
        expect("[Video Playback] Resolving URL 'https://example.test/it's'"),
        LogEvent::VideoUrlResolving {
            url: "https://example.test/it's".into(),
        }
    );
    for content in [
        "[Video Playback] Attempting to resolve URL 'unterminated",
        "User Example added URL https://example.test/a",
    ] {
        assert_eq!(event(content), None, "{content:?}");
    }
}

#[test]
fn video_errors_report_the_source_and_message() {
    for (content, source, message) in [
        (
            "[Video Playback] ERROR: Sign in to confirm you’re not a bot",
            VideoErrorSource::VideoPlayback,
            "Sign in to confirm you’re not a bot",
        ),
        (
            "[AVProVideo] Error: HTTP 403 Forbidden",
            VideoErrorSource::AvPro,
            "HTTP 403 Forbidden",
        ),
        (
            "Attempted to play an untrusted URL (Domain: example.test) that is not allowlisted for public instances.",
            VideoErrorSource::UntrustedUrl,
            "Attempted to play an untrusted URL (Domain: example.test) that is not allowlisted for public instances.",
        ),
    ] {
        assert_eq!(
            expect(content),
            LogEvent::VideoError {
                source,
                message: message.into(),
            },
            "{content:?}"
        );
    }
}
