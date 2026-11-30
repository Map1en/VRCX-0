use super::*;

#[test]
fn stickers_report_the_user_and_a_filtered_inventory_item_id() {
    assert_eq!(
        expect(&format!(
            "[StickersManager] User {USER_ID} (Sticker Fan) spawned sticker inv_1234-abc!?"
        )),
        LogEvent::StickerSpawned {
            user_id: Some(USER_ID.into()),
            display_name: Some("Sticker Fan".into()),
            inventory_item_id: Some("inv_1234-abc".into()),
        }
    );
    assert_eq!(
        expect(&format!(
            "[StickersManager] User {USER_ID} spawned sticker inv_1"
        )),
        LogEvent::StickerSpawned {
            user_id: Some(USER_ID.into()),
            display_name: None,
            inventory_item_id: Some("inv_1".into()),
        }
    );
    assert_eq!(event("[StickersManager] User  spawned sticker inv_1"), None);
}
