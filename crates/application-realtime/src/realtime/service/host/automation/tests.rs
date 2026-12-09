use serde_json::json;
use vrcx_0_core::OwnerId;

use super::super::test_support::{runtime_with_active_session, seed_friend_baseline};
use super::{decline_response_data, invite_automation_send_body, AutoDeclineAction};
use crate::realtime::{
    RealtimeNotificationOutput, RealtimeNotificationProjection, RealtimeNotificationUpsert,
};
use vrcx_0_application_core::ConfigStore;

fn friend_request_projection() -> RealtimeNotificationProjection {
    RealtimeNotificationProjection {
        generation: 1,
        upserts: vec![RealtimeNotificationUpsert {
            notification: json!({
                "id": "frq_1",
                "createdAt": "2026-10-02T00:00:00.000Z",
                "type": "friendRequest",
                "senderUserId": "usr_stranger",
                "senderUsername": "Stranger",
            })
            .into(),
            insert_defaults: None,
            notify_menu: true,
            deliver_runtime: true,
            run_automation: true,
        }],
        ..RealtimeNotificationProjection::default()
    }
}

#[test]
fn auto_decline_only_picks_never_met_senders_when_enabled() {
    let (_dir, runtime, _session) =
        runtime_with_active_session("friend-request-auto-decline").expect("realtime runtime");
    let declined_ids = || {
        runtime
            .runtime()
            .notifications_to_auto_decline(&friend_request_projection())
            .into_iter()
            .map(|decline| decline.facts.id)
            .collect::<Vec<_>>()
    };

    assert!(declined_ids().is_empty());

    runtime
        .store()
        .config
        .set_bool("autoDeclineFriendRequests", true)
        .unwrap();
    runtime.store().set_game_log_join_count("usr_stranger", 1);
    assert!(declined_ids().is_empty());

    runtime.store().set_game_log_join_count("usr_stranger", 0);
    assert_eq!(declined_ids(), ["frq_1"]);
}

#[test]
fn an_auto_declined_friend_request_never_reaches_the_activity_router() {
    let (_dir, runtime, session) =
        runtime_with_active_session("friend-request-auto-decline-toast").expect("realtime runtime");
    let deliver = || {
        runtime
            .runtime()
            .apply_notification_output(RealtimeNotificationOutput {
                owner_user_id: OwnerId::new(session.user_id.clone()),
                projection: friend_request_projection(),
                ..RealtimeNotificationOutput::default()
            });
        runtime
            .activity_sink_for_test()
            .take_events()
            .into_iter()
            .map(|event| event.source_id)
            .collect::<Vec<_>>()
    };

    assert_eq!(deliver(), ["notification:frq_1"]);

    runtime
        .store()
        .config
        .set_bool("autoDeclineFriendRequests", true)
        .unwrap();
    runtime.store().set_game_log_join_count("usr_stranger", 0);
    assert!(deliver().is_empty());
}

fn group_invite_projection() -> RealtimeNotificationProjection {
    let invite = |id: &str, sender: &str, sender_name: &str| RealtimeNotificationUpsert {
        notification: json!({
            "id": id,
            "createdAt": "2026-12-09T00:00:00.000Z",
            "type": "group.invite",
            "version": 2,
            "senderUserId": sender,
            "senderUsername": sender_name,
            "responses": [
                { "type": "accept", "data": "grp_spam" },
                { "type": "decline", "data": "grp_spam" },
                { "type": "block", "data": "grp_spam" },
            ],
        })
        .into(),
        insert_defaults: None,
        notify_menu: true,
        deliver_runtime: true,
        run_automation: true,
    };
    RealtimeNotificationProjection {
        generation: 1,
        upserts: vec![
            invite("not_from_stranger", "usr_stranger", "Stranger"),
            invite("not_from_friend", "usr_friend", "Friend"),
        ],
        ..RealtimeNotificationProjection::default()
    }
}

#[test]
fn group_invite_auto_decline_follows_the_chosen_sender_scope() {
    let (_dir, runtime, session) =
        runtime_with_active_session("group-invite-auto-decline").expect("realtime runtime");
    let declined_ids = || {
        runtime
            .runtime()
            .notifications_to_auto_decline(&group_invite_projection())
            .into_iter()
            .map(|decline| decline.facts.id)
            .collect::<Vec<_>>()
    };
    let set_mode = |mode: &str| {
        runtime
            .store()
            .config
            .set_string("autoDeclineGroupInvites", mode)
            .unwrap();
    };

    assert!(declined_ids().is_empty());

    set_mode("NonFriends");
    assert!(declined_ids().is_empty());

    seed_friend_baseline(&runtime, &session);
    assert_eq!(declined_ids(), ["not_from_stranger"]);

    set_mode("Everyone");
    assert_eq!(declined_ids(), ["not_from_stranger", "not_from_friend"]);

    set_mode("Off");
    assert!(declined_ids().is_empty());
}

#[test]
fn group_invite_auto_decline_responds_with_the_invite_decline_payload() {
    let (_dir, runtime, _session) =
        runtime_with_active_session("group-invite-auto-decline-action").expect("realtime runtime");
    runtime
        .store()
        .config
        .set_string("autoDeclineGroupInvites", "Everyone")
        .unwrap();

    let declines = runtime
        .runtime()
        .notifications_to_auto_decline(&group_invite_projection());

    assert!(declines.iter().all(|decline| matches!(
        &decline.action,
        AutoDeclineAction::GroupInvite { decline_data } if decline_data == "grp_spam"
    )));
    assert_eq!(
        decline_response_data(&json!({ "responses": [{ "type": "accept", "data": "grp_a" }] })),
        None
    );
    assert_eq!(
        decline_response_data(&json!({ "responses": [{ "type": "decline", "data": null }] })),
        Some(json!(""))
    );
}

#[test]
fn an_auto_declined_group_invite_never_reaches_the_activity_router() {
    let (_dir, runtime, session) =
        runtime_with_active_session("group-invite-auto-decline-toast").expect("realtime runtime");
    let deliver = || {
        runtime
            .runtime()
            .apply_notification_output(RealtimeNotificationOutput {
                owner_user_id: OwnerId::new(session.user_id.clone()),
                projection: group_invite_projection(),
                ..RealtimeNotificationOutput::default()
            });
        runtime
            .activity_sink_for_test()
            .take_events()
            .into_iter()
            .map(|event| event.source_id)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        deliver(),
        [
            "notification:not_from_stranger",
            "notification:not_from_friend"
        ]
    );

    seed_friend_baseline(&runtime, &session);
    runtime
        .store()
        .config
        .set_string("autoDeclineGroupInvites", "NonFriends")
        .unwrap();
    assert_eq!(deliver(), ["notification:not_from_friend"]);
}

#[test]
fn auto_invite_body_attaches_message_slot_only_when_chosen() {
    let without = invite_automation_send_body("wrld_a:1", "wrld_a", "World", None);
    assert!(without.get("messageSlot").is_none());

    let with = invite_automation_send_body("wrld_a:1", "wrld_a", "World", Some(3));
    assert_eq!(with["messageSlot"], 3);
    assert_eq!(with["rsvp"], true);
}
