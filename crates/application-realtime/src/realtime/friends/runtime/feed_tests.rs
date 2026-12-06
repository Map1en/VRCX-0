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

    fn runtime_with_friend(state: &str, location: &str, status: &str) -> RealtimeFriendsRuntime {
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
                            status: status.into(),
                            status_description: "Note".into(),
                            ..FriendRecord::default()
                        },
                        presence: FriendBaselinePresence {
                            state: state.into(),
                            location: location.into(),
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
        runtime
    }

    fn status_feeds(result: RealtimeFriendApplyResult) -> Vec<Value> {
        let RealtimeFriendApplyResult::Output(output) = result else {
            return Vec::new();
        };
        output
            .persistence
            .feed_entries
            .iter()
            .map(|entry| entry.to_json())
            .filter(|entry| entry["type"] == "Status")
            .collect()
    }

    fn ws_status_feeds(
        runtime: &RealtimeFriendsRuntime,
        kind: &str,
        mut content: Value,
        status: &str,
        received_at: &str,
    ) -> Vec<Value> {
        content["userId"] = json!("usr_friend");
        content["user"] = json!({
            "id": "usr_friend",
            "displayName": "Friend",
            "status": status,
            "statusDescription": "Note"
        });
        status_feeds(runtime.apply_ws_message(&RealtimeWsMessagePayload {
            json: json!({ "type": kind, "content": content }),
            raw: "{}".into(),
            received_at: received_at.into(),
        }))
    }

    #[test]
    fn status_change_carried_by_a_location_event_emits_status_feed() {
        let runtime = runtime_with_friend("online", "wrld_old:123", "join me");

        let feeds = ws_status_feeds(
            &runtime,
            "friend-location",
            json!({ "location": "wrld_new:456", "worldId": "wrld_new" }),
            "busy",
            "2026-05-15T00:00:01Z",
        );

        assert_eq!(feeds.len(), 1);
        assert_eq!(feeds[0]["previousStatus"], "join me");
        assert_eq!(feeds[0]["status"], "busy");
    }

    #[test]
    fn friend_out_of_game_status_change_compares_against_the_last_websocket_status() {
        let runtime = runtime_with_friend("offline", "offline", "active");

        assert!(ws_status_feeds(
            &runtime,
            "friend-active",
            json!({ "platform": "web" }),
            "ask me",
            "2026-05-15T00:00:01Z",
        )
        .is_empty());
        let feeds = ws_status_feeds(
            &runtime,
            "friend-update",
            json!({}),
            "busy",
            "2026-05-15T00:01:01Z",
        );

        assert_eq!(feeds.len(), 1);
        assert_eq!(feeds[0]["previousStatus"], "ask me");
        assert_eq!(feeds[0]["status"], "busy");
    }

    #[test]
    fn active_friend_first_status_change_after_baseline_emits_status_feed() {
        let runtime = runtime_with_friend("active", "offline", "ask me");

        let feeds = ws_status_feeds(
            &runtime,
            "friend-update",
            json!({}),
            "busy",
            "2026-05-15T00:00:01Z",
        );

        assert_eq!(feeds.len(), 1);
        assert_eq!(feeds[0]["previousStatus"], "ask me");
        assert_eq!(feeds[0]["status"], "busy");
    }

    #[test]
    fn null_status_description_is_not_a_status_change() {
        let runtime = runtime_with_friend("online", "wrld_old:123", "join me");

        let feeds = status_feeds(runtime.apply_ws_message(&RealtimeWsMessagePayload {
            json: json!({
                "type": "friend-update",
                "content": {
                    "userId": "usr_friend",
                    "user": {
                        "id": "usr_friend",
                        "displayName": "Friend",
                        "status": "join me",
                        "statusDescription": null
                    }
                }
            }),
            raw: "{}".into(),
            received_at: "2026-05-15T00:00:01Z".into(),
        }));
        assert!(feeds.is_empty());

        assert!(ws_status_feeds(
            &runtime,
            "friend-update",
            json!({}),
            "join me",
            "2026-05-15T00:01:01Z",
        )
        .is_empty());
    }

    #[test]
    fn refetched_profile_status_does_not_feed_a_later_websocket_comparison() {
        let runtime = runtime_with_friend("online", "wrld_old:123", "join me");
        assert_eq!(
            ws_status_feeds(
                &runtime,
                "friend-update",
                json!({}),
                "busy",
                "2026-05-15T00:00:01Z",
            )
            .len(),
            1
        );

        let rev = runtime.friend_rev_of(1, "usr_friend").unwrap_or_default();
        assert!(status_feeds(runtime.apply_refetched_user_profile_if_rev(
            1,
            "usr_friend",
            rev,
            json!({
                "id": "usr_friend",
                "displayName": "Friend",
                "state": "offline",
                "location": "offline",
                "status": "active",
                "statusDescription": "Note"
            }),
            "2026-05-15T00:01:01Z",
        ))
        .is_empty());

        assert!(ws_status_feeds(
            &runtime,
            "friend-update",
            json!({}),
            "busy",
            "2026-05-15T00:02:01Z",
        )
        .is_empty());
    }
}
