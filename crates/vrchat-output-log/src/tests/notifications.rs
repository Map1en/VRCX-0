use super::*;

#[test]
fn tagged_notifications_end_at_received_at() {
    assert_eq!(
        expect("[API] Received Notification: <{\"type\":\"invite\"}> received at 2026-01-02"),
        LogEvent::NotificationReceived {
            payload: "{\"type\":\"invite\"}".into(),
        }
    );
}

#[test]
fn notifications_are_read_with_and_without_the_api_tag() {
    for prefix in ["", "[API] "] {
        assert_eq!(
            expect(&format!(
                "{prefix}Received Notification: <Notification from username:Example, type:invite> received at 01/02/2026 03:04:05 UTC"
            )),
            LogEvent::NotificationReceived {
                payload: "Notification from username:Example, type:invite".into(),
            },
            "{prefix:?}"
        );
    }
}

#[test]
fn untagged_notifications_end_at_the_closing_bracket_or_the_line() {
    assert_eq!(
        expect("Received Notification: <Notification from username:Example, type:group, message: \"Hi\">"),
        LogEvent::NotificationReceived {
            payload: "Notification from username:Example, type:group, message: \"Hi\"".into(),
        }
    );
    assert_eq!(
        expect("Received Notification: <Notification from username:Example, message: \"first line"),
        LogEvent::NotificationReceived {
            payload: "Notification from username:Example, message: \"first line".into(),
        }
    );
}
