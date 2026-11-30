use super::*;

#[test]
fn log_line_exposes_time_level_and_content() {
    for (level, expected) in [
        ("Debug", LogLevel::Debug),
        ("Warning", LogLevel::Warning),
        ("Error", LogLevel::Error),
        ("Log", LogLevel::Log),
        ("Exception", LogLevel::Exception),
        ("Verbose", LogLevel::Other("Verbose")),
    ] {
        let raw = line(level, "[Behaviour] OnLeftRoom");
        let parsed = LogLine::parse(&raw).unwrap();
        assert_eq!(parsed.time.to_string(), "2026-01-02 03:04:05");
        assert_eq!(parsed.level, expected);
        assert_eq!(parsed.level.as_str(), level);
        assert_eq!(parsed.content, "[Behaviour] OnLeftRoom");
    }
}

#[test]
fn log_line_strips_the_line_ending_and_accepts_short_content() {
    let parsed = LogLine::parse("2026.01.02 03:04:05 Debug      -  ok\r\n").unwrap();
    assert_eq!(parsed.content, "ok");
    let parsed = LogLine::parse("2026.01.02 03:04:05 Debug      -  ").unwrap();
    assert_eq!(parsed.content, "");
}

#[test]
fn log_line_rejects_lines_without_a_valid_header() {
    for raw in [
        "",
        "-",
        "2026.01.02 03:04:05",
        "2026.01.02 03:04:05 Debug      +  [Behaviour] OnLeftRoom",
        "2026/01/02 03:04:05 Debug      -  [Behaviour] OnLeftRoom",
        "2026.13.40 25:61:61 Debug      -  [Behaviour] OnLeftRoom",
        "２０２６.01.02 03:04:05 Debug      -  [Behaviour] OnLeftRoom",
        "   at VRC.Udon.VM.UdonVM.Interpret () [0x00000] in <00000000000000000000000000000000>:0",
        "\u{FEFF}2026.01.02 03:04:05 Debug      -  [Behaviour] OnLeftRoom",
        "2026.01.02 03:04:05 Debug      -中[Behaviour] OnLeftRoom",
        "2026.01.02 03:04:05 Debug      -x [Behaviour] OnLeftRoom",
        "2026.01.02 03:04:05 Debug      - [Behaviour] OnLeftRoom",
        "2026.01.02 03:04:05 Debug      -",
    ] {
        assert_eq!(LogLine::parse(raw), None, "{raw:?}");
    }
}

#[test]
fn log_line_splits_the_tag_from_the_message() {
    for (content, tag, message) in [
        ("[Behaviour] OnLeftRoom", Some("Behaviour"), "OnLeftRoom"),
        (
            "[API] [42] Sending Get request to x",
            Some("API"),
            "[42] Sending Get request to x",
        ),
        (
            "[Video Playback] Resolving URL 'x'",
            Some("Video Playback"),
            "Resolving URL 'x'",
        ),
        (
            "[Authentication - ÎÍÎÏ] Preforming post login checks for X",
            Some("Authentication - ÎÍÎÏ"),
            "Preforming post login checks for X",
        ),
        (
            "[EOSManager] [Info][LogEOS] Boot",
            Some("EOSManager"),
            "[Info][LogEOS] Boot",
        ),
        (
            "[<color=#EF6291>YamaStream</color>] Loading playlist",
            Some("YamaStream"),
            "Loading playlist",
        ),
        (
            "[<color=\"#f27d4a\">QvPen.Udon.QvPen_Pen</color>] Ready",
            Some("QvPen.Udon.QvPen_Pen"),
            "Ready",
        ),
        (
            "<color=#4287f5>[UpdateNotifier]</color> Local version: 323",
            Some("UpdateNotifier"),
            "Local version: 323",
        ),
        ("[世界] 你好", Some("世界"), "你好"),
        ("[] empty", None, "[] empty"),
        ("User Authenticated: X", None, "User Authenticated: X"),
        ("[unclosed tag", None, "[unclosed tag"),
        ("<color=#fff>no bracket", None, "<color=#fff>no bracket"),
        ("", None, ""),
    ] {
        let raw = debug(content);
        let parsed = LogLine::parse(&raw).unwrap();
        assert_eq!(parsed.tag, tag, "{content:?}");
        assert_eq!(parsed.message, message, "{content:?}");
        assert_eq!(parsed.content, content);
    }
}

#[test]
fn unrecognized_lines_still_expose_their_tag() {
    let raw = debug("[Behaviour] CacheComponents for Example");
    let parsed = LogLine::parse(&raw).unwrap();
    assert_eq!(recognize(&parsed), None);
    assert_eq!(parsed.tag, Some("Behaviour"));
    assert_eq!(parsed.message, "CacheComponents for Example");
}

#[test]
fn world_lines_and_unknown_tags_are_not_recognized() {
    for content in [
        "[USharpVideo] Started video load for URL: https://example.test/a, requested by Udon User",
        "[USharpVideo] Syncing video to 12.5",
        "[VRCX] VideoPlay(PyPyDance) \"https://example.test\",0,10,\"Song\"",
        "nowplaying {\"id\":\"ProTV-1\"} (ProTV)",
        "[<color=#EF6291>YamaStream</color>] Loading playlist",
        "[EOSManager] [Info][LogEOS] Boot",
        "",
        "�����",
        "Ã¤Ã¶Ã¼ ÐŸÑ€Ð¸Ð²ÐµÑ‚ æ–‡å\u{AD}—åŒ–ã'",
    ] {
        assert_eq!(event(content), None, "{content:?}");
    }
}
