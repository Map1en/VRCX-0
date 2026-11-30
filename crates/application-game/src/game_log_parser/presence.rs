use vrcx_0_core::game_log_parser::{clean_location, parse_room_log_event, RoomLogEvent};

use super::context::LogContext;
use super::fact::{LogFact, Recognized};

pub(super) struct ParsedUserInfo {
    pub(super) display_name: String,
    pub(super) user_id: String,
}

pub(super) fn parse_user_info(s: &str) -> ParsedUserInfo {
    if let Some(pos) = s.rfind(" (") {
        let display_name = s[..pos].to_string();
        let end = s
            .rfind(')')
            .filter(|end| *end >= pos + 2)
            .unwrap_or(s.len());
        let user_id: String = s[pos + 2..end]
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '~' | ':' | '(' | ')'))
            .collect();
        ParsedUserInfo {
            display_name,
            user_id,
        }
    } else {
        ParsedUserInfo {
            display_name: s.to_string(),
            user_id: String::new(),
        }
    }
}

pub(super) fn parse_location(line: &str, content: &str, ctx: &mut LogContext) -> Recognized {
    match parse_room_log_event(line, content) {
        Some(RoomLogEvent::Entering { world_name }) => {
            ctx.recent_world_name = world_name.to_string();
            Recognized::Consumed
        }
        Some(RoomLogEvent::Joining { location }) => Recognized::Fact(LogFact::RoomJoined {
            location: clean_location(location),
            world_name: ctx.recent_world_name.clone(),
        }),
        Some(RoomLogEvent::Left) | None => Recognized::NotMatched,
    }
}

pub(super) fn parse_location_destination(
    line: &str,
    content: &str,
    ctx: &mut LogContext,
) -> Recognized {
    if parse_room_log_event(line, content) == Some(RoomLogEvent::Left) {
        return Recognized::Fact(LogFact::RoomLeft {
            destination: std::mem::take(&mut ctx.location_destination),
        });
    }

    if content.contains("[Behaviour] Destination fetching: ") {
        if let Some(pos) = line.rfind("] Destination fetching: ") {
            ctx.location_destination = clean_location(&line[pos + 24..]);
        }
        return Recognized::Consumed;
    }

    Recognized::NotMatched
}

pub(super) fn parse_player_joined_or_left(line: &str, content: &str) -> Recognized {
    if content.contains("[Behaviour] OnPlayerJoined") && !content.contains("] OnPlayerJoined:") {
        return match parse_player_marker(line, "] OnPlayerJoined", 17) {
            Some(ParsedUserInfo {
                display_name,
                user_id,
            }) => Recognized::Fact(LogFact::PlayerJoined {
                display_name,
                user_id,
            }),
            None => Recognized::Consumed,
        };
    }

    if content.contains("[Behaviour] OnPlayerLeft")
        && !content.contains("] OnPlayerLeftRoom")
        && !content.contains("] OnPlayerLeft:")
    {
        return match parse_player_marker(line, "] OnPlayerLeft", 15) {
            Some(ParsedUserInfo {
                display_name,
                user_id,
            }) => Recognized::Fact(LogFact::PlayerLeft {
                display_name,
                user_id,
            }),
            None => Recognized::Consumed,
        };
    }

    Recognized::NotMatched
}

fn parse_player_marker(line: &str, marker: &str, offset: usize) -> Option<ParsedUserInfo> {
    let pos = line.rfind(marker)?;
    let user_info = parse_user_info(line.get(pos + offset..).unwrap_or_default());
    (!user_info.display_name.is_empty() || !user_info.user_id.is_empty()).then_some(user_info)
}

pub(super) fn parse_portal_spawn(line: &str) -> Recognized {
    if line.contains("[Behaviour] Instantiated a (Clone [")
        && line.contains("] Portals/PortalInternalDynamic)")
    {
        return Recognized::Fact(LogFact::PortalSpawned);
    }
    Recognized::NotMatched
}

pub(super) fn parse_notification(line: &str, content: &str) -> Recognized {
    if !content.starts_with("[API] Received Notification: <") {
        return Recognized::NotMatched;
    }
    if let Some(pos) = line.rfind("> received at ") {
        if let Some(start) = line.find("[API] Received Notification: <") {
            return Recognized::Fact(LogFact::NotificationReceived {
                data: line[start + 30..pos].into(),
            });
        }
    }
    Recognized::Consumed
}
