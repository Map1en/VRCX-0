use crate::event::{LogEvent, Recognized};
use crate::text::{after_last, keep_id_chars};

const AUTHENTICATED_PREFIX: &str = "User Authenticated: ";
const POST_LOGIN_TAG_PREFIX: &str = "[Authentication";
const POST_LOGIN_MARKER: &str = "] Preforming post login checks for ";
const USER_ID_PREFIX: &str = "usr_";
const LEGACY_USER_ID_LEN: usize = 10;
const PLAYER_JOINED_ANCHOR: &str = "[Behaviour] OnPlayerJoined";
const PLAYER_JOINED_MARKER: &str = "] OnPlayerJoined ";
const PLAYER_JOINED_EXCLUDED: &str = "] OnPlayerJoined:";
const PLAYER_LEFT_ANCHOR: &str = "[Behaviour] OnPlayerLeft";
const PLAYER_LEFT_MARKER: &str = "] OnPlayerLeft ";
const PLAYER_LEFT_EXCLUDED: [&str; 2] = ["] OnPlayerLeftRoom", "] OnPlayerLeft:"];
const AVATAR_SWITCH_PREFIX: &str = "[Behaviour] Switching ";
const AVATAR_SWITCH_SEPARATOR: &str = " to avatar ";
const AVATAR_PEDESTAL_PREFIX: &str =
    "[Network Processing] RPC invoked SwitchAvatar on AvatarPedestal for ";

pub(crate) fn parse_authenticated_user(content: &str) -> Recognized {
    let subject = content.strip_prefix(AUTHENTICATED_PREFIX).or_else(|| {
        content
            .strip_prefix(POST_LOGIN_TAG_PREFIX)?
            .split_once(POST_LOGIN_MARKER)
            .map(|(_, subject)| subject)
    });
    let user = subject
        .and_then(|subject| subject.strip_suffix(')'))
        .and_then(|subject| subject.rsplit_once(" ("))
        .filter(|(_, user_id)| {
            user_id.starts_with(USER_ID_PREFIX)
                || (user_id.len() == LEGACY_USER_ID_LEN
                    && user_id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        });
    match user {
        Some((display_name, user_id)) => Recognized::Event(LogEvent::Authenticated {
            display_name: display_name.into(),
            user_id: user_id.into(),
        }),
        None => Recognized::NotMatched,
    }
}

struct ParsedUserInfo {
    display_name: String,
    user_id: Option<String>,
}

fn parse_user_info(text: &str) -> ParsedUserInfo {
    match text.rsplit_once(" (") {
        Some((display_name, tail)) => {
            let id = keep_id_chars(tail.rsplit_once(')').map_or(tail, |(id, _)| id));
            ParsedUserInfo {
                display_name: display_name.to_string(),
                user_id: (!id.is_empty()).then_some(id),
            }
        }
        None => ParsedUserInfo {
            display_name: text.to_string(),
            user_id: None,
        },
    }
}

pub(crate) fn parse_player_joined_or_left(content: &str) -> Recognized {
    if content.contains(PLAYER_JOINED_ANCHOR) && !content.contains(PLAYER_JOINED_EXCLUDED) {
        return match player_after(content, PLAYER_JOINED_MARKER) {
            Some(player) => Recognized::Event(LogEvent::PlayerJoined {
                display_name: player.display_name,
                user_id: player.user_id,
            }),
            None => Recognized::Consumed,
        };
    }

    if content.contains(PLAYER_LEFT_ANCHOR)
        && !PLAYER_LEFT_EXCLUDED
            .iter()
            .any(|excluded| content.contains(excluded))
    {
        return match player_after(content, PLAYER_LEFT_MARKER) {
            Some(player) => Recognized::Event(LogEvent::PlayerLeft {
                display_name: player.display_name,
                user_id: player.user_id,
            }),
            None => Recognized::Consumed,
        };
    }

    Recognized::NotMatched
}

fn player_after(content: &str, marker: &str) -> Option<ParsedUserInfo> {
    let player = parse_user_info(after_last(content, marker)?);
    (!player.display_name.is_empty() || player.user_id.is_some()).then_some(player)
}

pub(crate) fn parse_avatar_switching(content: &str) -> Recognized {
    let Some(rest) = content.strip_prefix(AVATAR_SWITCH_PREFIX) else {
        return Recognized::NotMatched;
    };
    match rest.rsplit_once(AVATAR_SWITCH_SEPARATOR) {
        Some((display_name, avatar_name)) => Recognized::Event(LogEvent::AvatarSwitching {
            display_name: display_name.into(),
            avatar_name: avatar_name.into(),
        }),
        None => Recognized::Consumed,
    }
}

pub(crate) fn parse_avatar_pedestal_switch(content: &str) -> Recognized {
    match content.strip_prefix(AVATAR_PEDESTAL_PREFIX) {
        Some(user) => Recognized::Event(LogEvent::AvatarPedestalSwitch {
            display_name: user.into(),
        }),
        None => Recognized::NotMatched,
    }
}
