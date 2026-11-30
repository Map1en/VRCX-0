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
    if !content.starts_with("[VRCX] ") {
        return false;
    }
    let data = &content[7..];
    out.push_event(fname, line, GameLogEventKind::Vrcx { data: data.into() });
    true
}
