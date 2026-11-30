use super::*;

#[test]
fn resource_downloads_report_every_url_including_local_ones() {
    assert_eq!(
        expect(
            "[String Download] Attempting to load String from URL 'https://example.test/data.json'"
        ),
        LogEvent::ResourceLoad {
            kind: ResourceKind::String,
            url: "https://example.test/data.json".into(),
        }
    );
    assert_eq!(
        expect(
            "[Image Download] Attempting to load image from URL 'http://127.0.0.1:22500/thumb.png'"
        ),
        LogEvent::ResourceLoad {
            kind: ResourceKind::Image,
            url: "http://127.0.0.1:22500/thumb.png".into(),
        }
    );
    assert_eq!(
        event("[Image Download] Attempting to load image from URL 'unterminated"),
        None
    );
}
