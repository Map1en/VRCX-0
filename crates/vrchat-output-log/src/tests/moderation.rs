use super::*;

#[test]
fn executive_messages_report_the_message() {
    assert_eq!(
        expect("[Behaviour] Received executive message: You have been warned."),
        LogEvent::ExecutiveMessage {
            message: "You have been warned.".into(),
        }
    );
}

#[test]
fn vote_kicks_report_the_message_after_the_tag() {
    assert_eq!(
        expect("[ModerationManager] A vote kick has been initiated against 名前, do you agree?"),
        LogEvent::VoteKickInitiated {
            message: "A vote kick has been initiated against 名前, do you agree?".into(),
        }
    );
    assert_eq!(
        expect("[ModerationManager] Vote to kick 名前 succeeded"),
        LogEvent::VoteKickSucceeded {
            message: "Vote to kick 名前 succeeded".into(),
        }
    );
}
