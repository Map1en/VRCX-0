use crate::event::{LogEvent, Recognized};
use crate::text::{after_first, keep_id_chars};

const STICKER_USER_MARKER: &str = "[StickersManager] User ";
const STICKER_SPAWNED_MARKER: &str = "spawned sticker";
const STICKER_SPAWNED_SEPARATOR: &str = " spawned sticker";
const INVENTORY_ID_PREFIX: &str = "inv_";

pub(crate) fn parse_sticker_spawn(content: &str) -> Recognized {
    if ![
        STICKER_USER_MARKER,
        INVENTORY_ID_PREFIX,
        STICKER_SPAWNED_MARKER,
    ]
    .iter()
    .all(|marker| content.contains(marker))
    {
        return Recognized::NotMatched;
    }

    let Some(info) = after_first(content, STICKER_USER_MARKER) else {
        return Recognized::Consumed;
    };
    let user_info = info
        .split_once(STICKER_SPAWNED_SEPARATOR)
        .map_or(info, |(user_info, _)| user_info);
    let (raw_user_id, display_name) =
        user_info
            .split_once(" (")
            .map_or((user_info, ""), |(user_id, display_name)| {
                (
                    user_id,
                    display_name.strip_suffix(')').unwrap_or(display_name),
                )
            });
    let user_id = Some(keep_id_chars(raw_user_id)).filter(|id| !id.is_empty());
    let display_name = Some(display_name).filter(|name| !name.is_empty());
    if display_name.is_none() && user_id.is_none() {
        return Recognized::Consumed;
    }
    let inventory_item_id = info
        .find(INVENTORY_ID_PREFIX)
        .map(|start| keep_id_chars(&info[start..]))
        .filter(|id| !id.is_empty());
    Recognized::Event(LogEvent::StickerSpawned {
        user_id,
        display_name: display_name.map(str::to_string),
        inventory_item_id,
    })
}
