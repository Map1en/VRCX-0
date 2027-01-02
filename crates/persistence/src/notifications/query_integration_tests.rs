use std::path::PathBuf;

use serde_json::json;

use super::types::AppNotification;
use super::{
    notification_add_v1, notification_add_v2, notification_delete,
    notification_friend_requests_sync, notification_has_unseen_action_required,
    notification_list_query, notification_mark_read_bulk, NotificationListCursor,
    NotificationListItemOutput, NotificationListQueryInput, NotificationRead,
};
use crate::{DatabaseService, Error};

fn mark_read(db: &DatabaseService, user_id: &str, id: &str, version: i64) -> Result<(), Error> {
    notification_mark_read_bulk(
        db,
        user_id.into(),
        vec![NotificationRead {
            id: id.into(),
            version,
        }],
    )
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vrcx-0-notification-query-{name}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn test_db(name: &str) -> Result<(TestDir, DatabaseService), Error> {
    let dir = TestDir::new(name);
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    Ok((dir, db))
}

fn add_v1(
    db: &DatabaseService,
    user_id: &str,
    id: &str,
    created_at: &str,
    message: &str,
) -> Result<(), Error> {
    notification_add_v1(
        db,
        user_id.into(),
        json!({
            "id": id,
            "created_at": created_at,
            "type": "invite",
            "message": message,
            "senderUserId": "usr_sender_v1",
            "senderUsername": "Legacy Sender",
            "details": { "worldId": "wrld_v1" }
        }),
    )
}

fn add_v2(
    db: &DatabaseService,
    user_id: &str,
    id: &str,
    created_at: &str,
    seen: bool,
    expires_at: &str,
) -> Result<(), Error> {
    notification_add_v2(
        db,
        user_id.into(),
        json!({
            "id": id,
            "createdAt": created_at,
            "updatedAt": created_at,
            "expiresAt": expires_at,
            "type": "invite",
            "message": format!("message-{id}"),
            "title": format!("title-{id}"),
            "seen": seen,
            "senderUserId": "usr_sender_v2",
            "senderUsername": "Current Sender",
            "data": {},
            "responses": [],
            "details": { "worldId": "wrld_v2" }
        }),
    )
}

fn query(
    db: &DatabaseService,
    user_id: &str,
    per_table_limit: i64,
    limit: i64,
    include_unseen: bool,
) -> Result<Vec<NotificationListItemOutput>, Error> {
    notification_list_query(
        db,
        NotificationListQueryInput {
            user_id: user_id.into(),
            search: String::new(),
            filters: Vec::new(),
            per_table_limit,
            limit,
            include_unseen,
            cursor: None,
        },
    )
}

#[test]
fn cursor_pages_continue_after_the_last_row_without_overlap() -> Result<(), Error> {
    let (_dir, db) = test_db("cursor")?;
    let user_id = "usr_owner";
    add_v1(&db, user_id, "v1_a", "2026-09-05T00:00:00Z", "a")?;
    add_v2(&db, user_id, "v2_b", "2026-09-04T00:00:00Z", true, "")?;
    add_v1(&db, user_id, "v1_c", "2026-09-03T00:00:00Z", "c")?;
    add_v2(&db, user_id, "v2_d", "2026-09-03T00:00:00Z", true, "")?;
    add_v2(
        &db,
        user_id,
        "v2_old_unseen",
        "2026-09-01T00:00:00Z",
        false,
        "",
    )?;
    let page = |cursor: Option<NotificationListCursor>| {
        notification_list_query(
            &db,
            NotificationListQueryInput {
                user_id: user_id.into(),
                search: String::new(),
                filters: Vec::new(),
                per_table_limit: 2,
                limit: 2,
                include_unseen: true,
                cursor,
            },
        )
        .map(|rows| rows.into_iter().map(|row| row.id).collect::<Vec<_>>())
    };

    assert_eq!(page(None)?, ["v1_a", "v2_b"]);
    let next = |id: &str| {
        Some(NotificationListCursor {
            created_at: "2026-09-03T00:00:00Z".into(),
            id: id.into(),
        })
    };
    assert_eq!(
        page(Some(NotificationListCursor {
            created_at: "2026-09-04T00:00:00Z".into(),
            id: "v2_b".into(),
        }))?,
        ["v2_d", "v1_c"]
    );
    assert_eq!(page(next("v1_c"))?, ["v2_old_unseen"]);
    assert_eq!(page(next("v2_d"))?, ["v1_c", "v2_old_unseen"]);
    Ok(())
}

#[test]
fn merged_notification_list_keeps_original_v2_precedence_and_global_order() -> Result<(), Error> {
    let (_dir, db) = test_db("merge")?;
    let user_id = "usr_owner";
    add_v1(
        &db,
        user_id,
        "notif_shared",
        "2026-01-03T12:00:00Z",
        "legacy duplicate",
    )?;
    add_v2(
        &db,
        user_id,
        "notif_shared",
        "2026-01-01T10:00:00Z",
        true,
        "2099-01-01T00:00:00Z",
    )?;
    add_v1(
        &db,
        user_id,
        "notif_other",
        "2026-01-02T11:00:00Z",
        "legacy other",
    )?;

    let rows = query(&db, user_id, 10, 10, false)?;

    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        vec!["notif_other", "notif_shared"]
    );
    let shared = rows.iter().find(|row| row.id == "notif_shared").unwrap();
    assert_eq!(shared.version, 2);
    assert_eq!(shared.title, "title-notif_shared");
    assert_eq!(shared.sender_username, "Current Sender");
    Ok(())
}

#[test]
fn unseen_expansion_keeps_unexpired_rows_beyond_the_per_table_window() -> Result<(), Error> {
    let (_dir, db) = test_db("unseen")?;
    let user_id = "usr_owner";
    add_v2(
        &db,
        user_id,
        "seen-newest",
        "2026-03-03T00:00:00Z",
        true,
        "2099-01-01T00:00:00Z",
    )?;
    add_v2(
        &db,
        user_id,
        "unseen-older",
        "2026-03-02T00:00:00Z",
        false,
        "2099-01-01T00:00:00Z",
    )?;
    add_v2(
        &db,
        user_id,
        "unseen-expired",
        "2026-03-01T00:00:00Z",
        false,
        "2000-01-01T00:00:00Z",
    )?;

    assert_eq!(
        query(&db, user_id, 1, 10, false)?
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["seen-newest"]
    );
    assert_eq!(
        query(&db, user_id, 1, 10, true)?
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["seen-newest", "unseen-older"]
    );
    Ok(())
}

#[test]
fn notification_list_applies_final_limit_with_stable_id_ties() -> Result<(), Error> {
    let (_dir, db) = test_db("limit")?;
    let user_id = "usr_owner";
    for id in ["notif_a", "notif_c", "notif_b"] {
        add_v1(&db, user_id, id, "2026-04-01T00:00:00Z", "same timestamp")?;
    }

    let rows = query(&db, user_id, 10, 2, false)?;

    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        vec!["notif_c", "notif_b"]
    );
    Ok(())
}

#[test]
fn notification_tables_remain_scoped_to_the_requested_account() -> Result<(), Error> {
    let (_dir, db) = test_db("account-scope")?;
    add_v1(
        &db,
        "usr_owner_a",
        "notif_a",
        "2026-05-01T00:00:00Z",
        "owner a",
    )?;
    add_v1(
        &db,
        "usr_owner_b",
        "notif_b",
        "2026-05-02T00:00:00Z",
        "owner b",
    )?;

    let rows = query(&db, "usr_owner_a", 10, 10, true)?;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "notif_a");
    Ok(())
}

#[test]
fn seen_v1_friend_request_stays_seen_when_remote_sync_keeps_it_active() -> Result<(), Error> {
    let (_dir, db) = test_db("v1-friend-request-seen-sync")?;
    let user_id = "usr_owner";
    let friend_request = json!({
        "id": "notif_friend_request",
        "createdAt": "2026-08-20T11:00:00Z",
        "type": "friendRequest",
        "senderUserId": "usr_sender",
        "senderUsername": "Sender"
    });
    notification_add_v1(&db, user_id.into(), friend_request.clone())?;
    mark_read(&db, user_id, "notif_friend_request", 1)?;

    notification_friend_requests_sync(
        &db,
        user_id.into(),
        vec![friend_request],
        true,
        Vec::new(),
        true,
    )?;

    let rows = query(&db, user_id, 10, 10, true)?;
    assert_eq!(rows.len(), 1);
    assert!(rows[0].seen);
    assert!(!rows[0].expired);
    Ok(())
}

#[test]
fn instance_closed_keeps_its_location_after_a_reload() -> Result<(), Error> {
    let (_dir, db) = test_db("instance-closed-location")?;
    let user_id = "usr_owner";
    notification_add_v1(
        &db,
        user_id.into(),
        json!({
            "id": "notif_instance_closed",
            "created_at": "2026-09-07T02:27:00Z",
            "type": "instance.closed",
            "location": "wrld_home:12345"
        }),
    )?;

    let rows = query(&db, user_id, 10, 10, true)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].location, "wrld_home:12345");
    Ok(())
}

#[test]
fn app_notifications_list_with_their_message_key_and_can_be_deleted() -> Result<(), Error> {
    let (_dir, db) = test_db("app-notifications")?;
    let user_id = "usr_owner";
    crate::realtime::write_realtime_batch(
        &db,
        &crate::ownership::OwnerId::new(user_id),
        &crate::realtime::RealtimePersistenceBatch {
            app_notification_upserts: vec![AppNotification {
                id: "groupChange:grp_1:2026-10-30T00:00:00Z".into(),
                created_at: "2026-10-30T00:00:00Z".into(),
                r#type: "groupChange".into(),
                subject_id: "grp_1".into(),
                subject_name: "Club".into(),
                image_url: "https://example.test/icon.png".into(),
                message_key: "notifications.group_member_roles".into(),
                message_params: [("roles".to_string(), "Staff".to_string())].into(),
            }],
            ..Default::default()
        },
    )?;
    add_v1(
        &db,
        user_id,
        "legacy_invite",
        "2026-09-01T00:00:00Z",
        "invite",
    )?;

    let rows = query(&db, user_id, 10, 10, true)?;
    assert_eq!(rows.len(), 2);
    let app = &rows[0];
    assert_eq!(app.r#type, "groupChange");
    assert_eq!(app.sender_user_id, "grp_1");
    assert_eq!(app.sender_username, "Club");
    assert_eq!(
        app.details,
        json!({
            "messageKey": "notifications.group_member_roles",
            "messageParams": { "roles": "Staff" }
        })
    );

    let filtered = notification_list_query(
        &db,
        NotificationListQueryInput {
            user_id: user_id.into(),
            search: "club".into(),
            filters: vec!["groupChange".into()],
            per_table_limit: 10,
            limit: 10,
            include_unseen: true,
            cursor: None,
        },
    )?;
    assert_eq!(filtered.len(), 1);

    notification_delete(&db, user_id.into(), app.id.clone())?;
    assert_eq!(query(&db, user_id, 10, 10, true)?.len(), 1);
    Ok(())
}

#[test]
fn search_ignores_the_case_of_non_ascii_names() -> Result<(), Error> {
    let (_dir, db) = test_db("search-non-ascii")?;
    let user_id = "usr_owner";
    for (id, sender) in [("notif_a", "École ＡＢＣ"), ("notif_b", "Other")] {
        notification_add_v1(
            &db,
            user_id.into(),
            json!({
                "id": id,
                "createdAt": "2026-09-01T00:00:00Z",
                "type": "invite",
                "senderUsername": sender
            }),
        )?;
    }

    for search in ["École", "éCOLE", "ＡＢＣ"] {
        let rows = notification_list_query(
            &db,
            NotificationListQueryInput {
                user_id: user_id.into(),
                search: search.into(),
                filters: Vec::new(),
                per_table_limit: 10,
                limit: 10,
                include_unseen: false,
                cursor: None,
            },
        )?;
        let ids: Vec<_> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids, ["notif_a"], "{search}");
    }
    Ok(())
}

#[test]
fn unseen_indicator_matches_frontend_action_required_rules() -> Result<(), Error> {
    let (_dir, db) = test_db("unseen-indicator")?;
    let user_id = "usr_owner";
    add_v1(
        &db,
        user_id,
        "legacy_invite",
        "2026-09-01T00:00:00Z",
        "invite",
    )?;
    assert!(!notification_has_unseen_action_required(&db, user_id)?);

    notification_add_v1(
        &db,
        user_id.into(),
        json!({
            "id": "friend_request",
            "createdAt": "2026-09-01T00:00:01Z",
            "type": "friendRequest",
            "senderUserId": "usr_sender"
        }),
    )?;
    assert!(notification_has_unseen_action_required(&db, user_id)?);

    mark_read(&db, user_id, "friend_request", 1)?;
    assert!(!notification_has_unseen_action_required(&db, user_id)?);

    add_v2(
        &db,
        user_id,
        "unseen_v2",
        "2026-09-01T00:00:02Z",
        false,
        "2099-01-01T00:00:00Z",
    )?;
    assert!(notification_has_unseen_action_required(&db, user_id)?);

    mark_read(&db, user_id, "unseen_v2", 2)?;
    add_v2(
        &db,
        user_id,
        "expired_v2",
        "2026-09-01T00:00:03Z",
        false,
        "2000-01-01T00:00:00Z",
    )?;
    assert!(!notification_has_unseen_action_required(&db, user_id)?);
    Ok(())
}

#[test]
fn notification_list_attaches_group_keys_only_to_groupable_rows() -> Result<(), Error> {
    let (_dir, db) = test_db("group-key")?;
    let user_id = "usr_owner";
    add_v1(&db, user_id, "notif_invite", "2026-01-02T12:00:00Z", "join")?;
    notification_add_v2(
        &db,
        user_id.into(),
        json!({
            "id": "notif_announcement",
            "createdAt": "2026-01-02T12:00:00Z",
            "type": "group.announcement",
            "seen": false,
            "senderUserId": "usr_admin",
            "data": { "groupId": "grp_club" },
            "responses": [],
            "details": {}
        }),
    )?;

    let rows = query(&db, user_id, 10, 10, true)?;
    let group_key = |id: &str| {
        rows.iter()
            .find(|row| row.id == id)
            .map(|row| row.group_key.clone())
    };

    assert_eq!(group_key("notif_invite"), Some(None));
    assert_eq!(
        group_key("notif_announcement"),
        Some(Some("group.announcement:grp_club".to_string()))
    );
    Ok(())
}
