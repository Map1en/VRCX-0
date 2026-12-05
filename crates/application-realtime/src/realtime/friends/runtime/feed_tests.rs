#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn websocket_friend_update_with_offline_status_does_not_emit_status_feed() {
        let runtime = RealtimeFriendsRuntime::default();
        runtime.set_baseline(
            FriendRosterBaseline {
                current_user_id: "usr_self".into(),
                friends_by_id: [(
                    "usr_friend".to_string(),
                    FriendBaselineEntry {
                        record: FriendRecord {
                            id: "usr_friend".into(),
                            display_name: "Friend".into(),
                            status: "join me".into(),
                            status_description: "Old status".into(),
                            ..FriendRecord::default()
                        },
                        presence: FriendBaselinePresence {
                            state: "online".into(),
                            location: "wrld_old:123".into(),
                            ..FriendBaselinePresence::default()
                        },
                    },
                )]
                .into_iter()
                .collect(),
                ..FriendRosterBaseline::default()
            },
            1,
            0,
        );

        let RealtimeFriendApplyResult::Output(output) =
            runtime.apply_ws_message(&RealtimeWsMessagePayload {
                json: json!({
                    "type": "friend-update",
                    "content": {
                        "userId": "usr_friend",
                        "user": {
                            "id": "usr_friend",
                            "displayName": "Friend",
                            "state": "online",
                            "status": "offline",
                            "statusDescription": "Fresh offline status"
                        }
                    }
                }),
                raw: "{}".into(),
                received_at: "2026-05-15T00:00:01Z".into(),
            })
        else {
            panic!("friend-update should produce an output");
        };

        assert!(output.persistence.feed_entries.is_empty());
        assert!(output.joining.is_empty());
        assert_eq!(output.projection.patches[0].record.status, "offline");
        assert_eq!(
            output.projection.patches[0].record.status_description,
            "Fresh offline status"
        );
    }

    #[test]
    fn duplicate_friend_update_status_payload_only_writes_status_feed_once() {
        let runtime = RealtimeFriendsRuntime::default();
        runtime.set_baseline(
            FriendRosterBaseline {
                current_user_id: "usr_self".into(),
                friends_by_id: [(
                    "usr_friend".to_string(),
                    FriendBaselineEntry {
                        record: FriendRecord {
                            id: "usr_friend".into(),
                            display_name: "Friend".into(),
                            status: "join me".into(),
                            status_description: "Old status".into(),
                            ..FriendRecord::default()
                        },
                        presence: FriendBaselinePresence {
                            state: "online".into(),
                            location: "wrld_old:123".into(),
                            ..FriendBaselinePresence::default()
                        },
                    },
                )]
                .into_iter()
                .collect(),
                ..FriendRosterBaseline::default()
            },
            1,
            0,
        );

        let payload = json!({
            "type": "friend-update",
            "content": {
                "userId": "usr_friend",
                "user": {
                    "id": "usr_friend",
                    "displayName": "Friend",
                    "state": "online",
                    "status": "active",
                    "statusDescription": "Fresh WS status"
                }
            }
        });

        let RealtimeFriendApplyResult::Output(first) =
            runtime.apply_ws_message(&RealtimeWsMessagePayload {
                json: payload.clone(),
                raw: "{}".into(),
                received_at: "2026-05-15T00:00:01Z".into(),
            })
        else {
            panic!("first friend-update should produce an output");
        };
        assert_eq!(
            first.persistence.feed_entries[0].to_json()["type"],
            "Status"
        );

        assert!(matches!(
            runtime.apply_ws_message(&RealtimeWsMessagePayload {
                json: payload,
                raw: "{}".into(),
                received_at: "2026-05-15T00:01:01Z".into(),
            }),
            RealtimeFriendApplyResult::Ignored
        ));
    }

    /// Coverage bar: whatever VRCX-Luo records must not be missing here.
    ///
    /// VRChat does deliver status-light edits for friends who are not in game,
    /// so gating on "was online" left those rows out of the feed even though the
    /// record was updated. The live comparison against VRCX-Luo's database showed
    /// exactly that shape (30 days: 19 of 604 status rows missing, 8 of 12 in the
    /// one-week sample while both clients saw the friend as offline).
    #[test]
    fn websocket_status_light_change_for_an_offline_friend_emits_status_feed() {
        let runtime = RealtimeFriendsRuntime::default();
        runtime.set_baseline(
            FriendRosterBaseline {
                current_user_id: "usr_self".into(),
                friends_by_id: [(
                    "usr_friend".to_string(),
                    FriendBaselineEntry {
                        record: FriendRecord {
                            id: "usr_friend".into(),
                            display_name: "Friend".into(),
                            status: "ask me".into(),
                            status_description: "Old status".into(),
                            ..FriendRecord::default()
                        },
                        presence: FriendBaselinePresence {
                            state: "offline".into(),
                            location: "offline".into(),
                            ..FriendBaselinePresence::default()
                        },
                    },
                )]
                .into_iter()
                .collect(),
                ..FriendRosterBaseline::default()
            },
            1,
            0,
        );

        let RealtimeFriendApplyResult::Output(output) =
            runtime.apply_ws_message(&RealtimeWsMessagePayload {
                json: json!({
                    "type": "friend-update",
                    "content": {
                        "userId": "usr_friend",
                        "user": {
                            "id": "usr_friend",
                            "displayName": "Friend",
                            "state": "offline",
                            "location": "offline",
                            "status": "busy",
                            "statusDescription": "Editing while offline"
                        }
                    }
                }),
                raw: "{}".into(),
                received_at: "2026-05-15T00:00:01Z".into(),
            })
        else {
            panic!("friend-update should produce an output");
        };

        let entry = output
            .persistence
            .feed_entries
            .iter()
            .find(|entry| entry.entry_type() == "Status")
            .expect("a status-light edit is feed-worthy even while the friend is offline");
        let entry = entry.to_json();
        assert_eq!(entry["status"], "busy");
        assert_eq!(entry["previousStatus"], "ask me");
        assert_eq!(entry["statusDescription"], "Editing while offline");
        // The record keeps tracking the light as well.
        assert_eq!(output.projection.patches[0].record.status, "busy");
    }

    #[test]
    fn friend_update_status_a_b_a_writes_each_real_diff() {
        let runtime = RealtimeFriendsRuntime::default();
        runtime.set_baseline(
            FriendRosterBaseline {
                current_user_id: "usr_self".into(),
                friends_by_id: [(
                    "usr_friend".to_string(),
                    FriendBaselineEntry {
                        record: FriendRecord {
                            id: "usr_friend".into(),
                            display_name: "Friend".into(),
                            status: "active".into(),
                            status_description: "A".into(),
                            ..FriendRecord::default()
                        },
                        presence: FriendBaselinePresence {
                            state: "online".into(),
                            location: "wrld_old:123".into(),
                            ..FriendBaselinePresence::default()
                        },
                    },
                )]
                .into_iter()
                .collect(),
                ..FriendRosterBaseline::default()
            },
            1,
            0,
        );

        let RealtimeFriendApplyResult::Output(first) =
            runtime.apply_ws_message(&RealtimeWsMessagePayload {
                json: json!({
                    "type": "friend-update",
                    "content": {
                        "userId": "usr_friend",
                        "user": {
                            "id": "usr_friend",
                            "displayName": "Friend",
                            "state": "online",
                            "status": "join me",
                            "statusDescription": "B"
                        }
                    }
                }),
                raw: "{}".into(),
                received_at: "2026-05-15T00:00:01Z".into(),
            })
        else {
            panic!("first friend-update should produce an output");
        };

        let RealtimeFriendApplyResult::Output(second) =
            runtime.apply_ws_message(&RealtimeWsMessagePayload {
                json: json!({
                    "type": "friend-update",
                    "content": {
                        "userId": "usr_friend",
                        "user": {
                            "id": "usr_friend",
                            "displayName": "Friend",
                            "state": "online",
                            "status": "active",
                            "statusDescription": "A"
                        }
                    }
                }),
                raw: "{}".into(),
                received_at: "2026-05-15T00:02:01Z".into(),
            })
        else {
            panic!("second friend-update should produce an output");
        };

        assert_eq!(
            first.persistence.feed_entries[0].to_json()["type"],
            "Status"
        );
        assert_eq!(
            first.persistence.feed_entries[0].to_json()["status"],
            "join me"
        );
        assert_eq!(
            second.persistence.feed_entries[0].to_json()["type"],
            "Status"
        );
        assert_eq!(
            second.persistence.feed_entries[0].to_json()["status"],
            "active"
        );
    }
}
