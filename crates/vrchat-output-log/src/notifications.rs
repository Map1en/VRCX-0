use crate::event::{LogEvent, Recognized};

const API_TAG: &str = "[API] ";
const NOTIFICATION_PREFIX: &str = "Received Notification: <";
const NOTIFICATION_SUFFIX: &str = "> received at ";

pub(crate) fn parse_notification(content: &str) -> Recognized {
    let untagged = content.strip_prefix(API_TAG).unwrap_or(content);
    let Some(rest) = untagged.strip_prefix(NOTIFICATION_PREFIX) else {
        return Recognized::NotMatched;
    };
    let payload = match rest.rsplit_once(NOTIFICATION_SUFFIX) {
        Some((payload, _)) => payload,
        None => rest.strip_suffix('>').unwrap_or(rest),
    };
    Recognized::Event(LogEvent::NotificationReceived {
        payload: payload.into(),
    })
}
