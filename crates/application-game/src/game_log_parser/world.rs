use vrcx_0_core::game_log_parser::GameLogEventKind;

use super::sink::GameLogParseSink;

pub(super) fn parse_pypy_dance(out: &mut dyn GameLogParseSink, fname: &str, line: &str) -> bool {
    if !line.contains("[PyPyDance]") {
        return false;
    }
    out.push_event(
        fname,
        line,
        GameLogEventKind::UdonException { data: line.into() },
    );
    true
}

pub(super) fn parse_now_playing_log(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    let Some(data) = content.strip_prefix("nowplaying ") else {
        return false;
    };
    let Some(end) = data.rfind('}').filter(|_| data.starts_with('{')) else {
        return false;
    };
    out.push_event(
        fname,
        line,
        GameLogEventKind::NowPlaying {
            data: data[..=end].into(),
        },
    );
    true
}

pub(super) fn parse_world_vrcx(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    let Some(data) = content.strip_prefix("[VRCX] ") else {
        return false;
    };
    out.push_event(fname, line, GameLogEventKind::Vrcx { data: data.into() });
    true
}

pub(super) fn parse_usharp_video_play(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    let Some(rest) = content.strip_prefix("[USharpVideo] Started video load for URL: ") else {
        return false;
    };
    if let Some((url, requested_by)) = rest.rsplit_once(", requested by ") {
        out.push_event(
            fname,
            line,
            GameLogEventKind::VideoPlay {
                video_url: url.into(),
                display_name: requested_by.into(),
            },
        );
    }
    true
}

pub(super) fn parse_usharp_video_sync(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    let Some(timestamp) = content.strip_prefix("[USharpVideo] Syncing video to ") else {
        return false;
    };
    out.push_event(
        fname,
        line,
        GameLogEventKind::VideoSync {
            timestamp: timestamp.into(),
        },
    );
    true
}

pub(super) fn parse_video_url_added(
    out: &mut dyn GameLogParseSink,
    fname: &str,
    line: &str,
    content: &str,
) -> bool {
    let Some(rest) = content.strip_prefix("User ") else {
        return false;
    };
    let Some((display_name, url)) = rest.rsplit_once(" added URL ") else {
        return false;
    };
    out.push_event(
        fname,
        line,
        GameLogEventKind::VideoPlay {
            video_url: url.into(),
            display_name: display_name.into(),
        },
    );
    true
}
