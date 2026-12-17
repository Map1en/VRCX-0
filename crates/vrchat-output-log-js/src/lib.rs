use serde::Serialize;
use tsify::{Ts, Tsify};
use vrchat_output_log::{
    recognize, recognize_continuation, InstanceState, InstanceTransition, LogEvent,
};
use wasm_bindgen::prelude::*;

/// What `LogReader.read` found in one line.
#[derive(Serialize, Tsify)]
pub struct LogEntry {
    /// The line's header fields; `undefined` when the line has no header and continues the
    /// previous one.
    line: Option<LogLine>,
    /// The recognized event, if any. Continuation lines carry no time of their own.
    event: Option<LogEvent>,
    /// The instance change this event completes, if any.
    transition: Option<InstanceTransition>,
}

/// A line that starts with a header such as `2026.01.02 03:04:05 Debug      -  `.
#[derive(Serialize, Tsify)]
pub struct LogLine {
    /// Timestamp from the header, such as `2026-01-02T03:04:05`. The log does not record a
    /// time zone.
    time: String,
    /// Level text from the header, such as `Debug` or `Error`.
    level: String,
    /// Text inside the leading `[…]`, with a surrounding `<color…>…</color>` removed;
    /// `undefined` when there is no tag or the brackets are empty.
    tag: Option<String>,
    /// Text after the tag; the same as `content` when there is no tag.
    message: String,
    /// Everything after the header, including the tag.
    content: String,
}

/// Reads lines in log order and joins instance events from separate lines.
#[wasm_bindgen]
pub struct LogReader {
    state: InstanceState,
}

#[wasm_bindgen]
impl LogReader {
    /// Starts from `state`, saved from an earlier reader, or from an empty state.
    #[wasm_bindgen(constructor)]
    pub fn new(state: Option<Ts<InstanceState>>) -> Result<LogReader, JsError> {
        let state = match state {
            Some(state) => state.to_rust()?,
            None => InstanceState::default(),
        };
        Ok(Self { state })
    }

    /// Reads one line. A trailing `\r` or `\n` is ignored.
    pub fn read(&mut self, raw: &str) -> Result<Ts<LogEntry>, JsError> {
        let raw = raw.trim_end_matches(['\r', '\n']);
        let line = vrchat_output_log::LogLine::parse(raw);
        let event = match &line {
            Some(line) => recognize(line),
            None => recognize_continuation(raw),
        };
        let transition = event.as_ref().and_then(|event| self.state.observe(event));
        let entry = LogEntry {
            line: line.map(|line| LogLine {
                time: line.time.format("%Y-%m-%dT%H:%M:%S").to_string(),
                level: line.level.as_str().into(),
                tag: line.tag.map(Into::into),
                message: line.message.into(),
                content: line.content.into(),
            }),
            event,
            transition,
        };
        Ok(Ts::from_rust(&entry)?)
    }

    /// The current instance state, to save and pass to a later reader.
    #[wasm_bindgen(getter)]
    pub fn state(&self) -> Result<Ts<InstanceState>, JsError> {
        Ok(Ts::from_rust(&self.state)?)
    }
}
