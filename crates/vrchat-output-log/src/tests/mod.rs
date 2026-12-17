mod anchors;
mod client;
mod downloads;
mod instance;
mod inventory;
mod line;
mod moderation;
mod notifications;
mod robustness;
#[cfg(feature = "serde")]
mod serde;
mod users;
mod video;

use anchors::ANCHORS;

use crate::{
    recognize, recognize_continuation, InstanceState, InstanceTransition, LogEvent, LogLevel,
    LogLine, ResourceKind, VideoErrorSource,
};

const USER_ID: &str = "usr_00000000-0000-4000-8000-000000000001";

fn line(level: &str, content: &str) -> String {
    format!("2026.01.02 03:04:05 {level:<10} -  {content}")
}

fn debug(content: &str) -> String {
    line("Debug", content)
}

fn event(content: &str) -> Option<LogEvent> {
    let raw = debug(content);
    recognize(&LogLine::parse(&raw).expect("test line has a valid header"))
}

fn expect(content: &str) -> LogEvent {
    event(content).unwrap_or_else(|| panic!("expected an event for {content:?}"))
}

fn observe_all(instance: &mut InstanceState, contents: &[&str]) -> Vec<InstanceTransition> {
    contents
        .iter()
        .filter_map(|content| instance.observe(&expect(content)))
        .collect()
}
