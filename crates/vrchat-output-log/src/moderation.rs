use crate::event::{LogEvent, Recognized};
use crate::text::after_first;

const EXECUTIVE_MESSAGE_PREFIX: &str = "[Behaviour] Received executive message: ";
const MODERATION_MANAGER_TAG: &str = "[ModerationManager] ";
const VOTE_KICK_INITIATED_MARKER: &str =
    "[ModerationManager] A vote kick has been initiated against ";
const VOTE_KICK_SUCCEEDED_MARKER: &str = "[ModerationManager] Vote to kick ";

pub(crate) fn parse_executive_message(content: &str) -> Recognized {
    match content.strip_prefix(EXECUTIVE_MESSAGE_PREFIX) {
        Some(message) => Recognized::Event(LogEvent::ExecutiveMessage {
            message: message.into(),
        }),
        None => Recognized::NotMatched,
    }
}

pub(crate) fn parse_vote_kick_init(content: &str) -> Recognized {
    parse_moderation(content, VOTE_KICK_INITIATED_MARKER, |message| {
        LogEvent::VoteKickInitiated { message }
    })
}

pub(crate) fn parse_vote_kick_success(content: &str) -> Recognized {
    parse_moderation(content, VOTE_KICK_SUCCEEDED_MARKER, |message| {
        LogEvent::VoteKickSucceeded { message }
    })
}

pub(crate) fn parse_moderation(
    content: &str,
    marker: &str,
    event: impl FnOnce(String) -> LogEvent,
) -> Recognized {
    if !content.contains(marker) {
        return Recognized::NotMatched;
    }
    match after_first(content, MODERATION_MANAGER_TAG) {
        Some(message) => Recognized::Event(event(message.into())),
        None => Recognized::Consumed,
    }
}
