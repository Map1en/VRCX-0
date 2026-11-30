use chrono::NaiveDateTime;

const LOG_TIMESTAMP_LEN: usize = 19;
const LOG_LEVEL_START: usize = 20;
const LOG_SEPARATOR_INDEX: usize = 31;
const LOG_SEPARATOR: &[u8] = b"-  ";
const LOG_CONTENT_OFFSET: usize = 34;
const LOG_TIME_FORMAT: &str = "%Y.%m.%d %H:%M:%S";
const COLOR_OPEN: &str = "<color";
const COLOR_CLOSE: &str = "</color>";

/// Level text from a line's header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LogLevel<'a> {
    /// `Debug`.
    Debug,
    /// `Log`.
    Log,
    /// `Warning`.
    Warning,
    /// `Error`.
    Error,
    /// `Exception`.
    Exception,
    /// Any other level text, trimmed.
    Other(&'a str),
}

impl<'a> LogLevel<'a> {
    /// The level as it appears in the log.
    #[must_use]
    pub fn as_str(&self) -> &'a str {
        match self {
            Self::Debug => "Debug",
            Self::Log => "Log",
            Self::Warning => "Warning",
            Self::Error => "Error",
            Self::Exception => "Exception",
            Self::Other(level) => level,
        }
    }
}

/// A line that starts with a header such as `2026.01.02 03:04:05 Debug      -  `.
///
/// Lines without a header continue the previous line; pass them to
/// [`recognize_continuation`](crate::recognize_continuation) instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LogLine<'a> {
    /// Timestamp from the header. The log does not record a time zone.
    pub time: NaiveDateTime,
    /// Severity from the header.
    pub level: LogLevel<'a>,
    /// Text inside the leading `[…]`, with a surrounding `<color…>…</color>` removed; `None`
    /// when there is no tag or the brackets are empty.
    pub tag: Option<&'a str>,
    /// Text after the tag; the same as `content` when there is no tag.
    pub message: &'a str,
    /// Everything after the header, including the tag.
    pub content: &'a str,
}

impl<'a> LogLine<'a> {
    /// Parses one line. A trailing `\r` or `\n` is ignored; `None` means the line has no
    /// header.
    #[must_use]
    pub fn parse(raw: &'a str) -> Option<Self> {
        let raw = raw.trim_end_matches(['\r', '\n']);
        let bytes = raw.as_bytes();
        if bytes.get(LOG_SEPARATOR_INDEX..LOG_CONTENT_OFFSET) != Some(LOG_SEPARATOR)
            || !has_log_timestamp_prefix(bytes)
        {
            return None;
        }
        let time =
            NaiveDateTime::parse_from_str(raw.get(..LOG_TIMESTAMP_LEN)?, LOG_TIME_FORMAT).ok()?;
        let content = raw.get(LOG_CONTENT_OFFSET..)?;
        let (tag, message) = split_tag(content);
        Some(Self {
            time,
            level: parse_level(raw.get(LOG_LEVEL_START..LOG_SEPARATOR_INDEX)),
            tag,
            message,
            content,
        })
    }
}

fn split_tag(content: &str) -> (Option<&str>, &str) {
    let (outer_color, bracketed) = match strip_color_open(content) {
        Some(rest) => (true, rest),
        None => (false, content),
    };
    let Some((name, after)) = bracketed
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
    else {
        return (None, content);
    };
    let after = if outer_color {
        after.strip_prefix(COLOR_CLOSE).unwrap_or(after)
    } else {
        after
    };
    let name = strip_color_open(name)
        .map(|inner| inner.strip_suffix(COLOR_CLOSE).unwrap_or(inner))
        .unwrap_or(name);
    if name.is_empty() {
        return (None, content);
    }
    (Some(name), after.trim_start())
}

fn strip_color_open(text: &str) -> Option<&str> {
    text.strip_prefix(COLOR_OPEN)?
        .split_once('>')
        .map(|(_, rest)| rest)
}

fn parse_level(field: Option<&str>) -> LogLevel<'_> {
    match field.map(str::trim) {
        Some("Debug") => LogLevel::Debug,
        Some("Log") => LogLevel::Log,
        Some("Warning") => LogLevel::Warning,
        Some("Error") => LogLevel::Error,
        Some("Exception") => LogLevel::Exception,
        Some(other) => LogLevel::Other(other),
        None => LogLevel::Other(""),
    }
}

fn has_log_timestamp_prefix(bytes: &[u8]) -> bool {
    const SHAPE: &[u8; LOG_TIMESTAMP_LEN] = b"0000.00.00 00:00:00";
    bytes.len() >= LOG_TIMESTAMP_LEN
        && SHAPE.iter().zip(bytes).all(|(shape, byte)| match shape {
            b'0' => byte.is_ascii_digit(),
            separator => byte == separator,
        })
}
