//! Canonical VRChat location-tag parser.
//!
//! A VRChat location tag looks like
//! `wrld_<id>:<instanceName>~<segment>~<segment>...&shortName=<code>` (plus the
//! sentinels `offline` / `private` / `traveling`). This module is the single
//! source of truth for turning that string into structured data; every realtime,
//! presence, and Discord path consumes it instead of re-implementing parsing.

use compact_str::CompactString;
use serde::Serialize;
use serde_json::{json, Value};
use vrchat_location::{InstanceId, InstanceKind, Location};

use crate::open_string_enum::open_string_enum;
use crate::vrchat_endpoints::VRCHAT_SITE_ORIGIN;

open_string_enum! {
    pub enum GroupAccessType {
        Members => "members",
        Plus => "plus",
        Public => "public",
    }
}

open_string_enum! {
    pub enum InstanceType {
        Friends => "friends",
        Group => "group",
        Hidden => "hidden",
        Private => "private",
        Public => "public",
    }
}

open_string_enum! {
    pub enum InstanceRegion {
        Eu => "eu",
        Jp => "jp",
        ApiUnknown => "unknown",
        Us => "us",
        Use => "use",
        Usw => "usw",
        Usx => "usx",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessType {
    Public,
    FriendsPlus,
    Friends,
    InvitePlus,
    Invite,
    Group,
}

impl AccessType {
    const ALL: [Self; 6] = [
        Self::Public,
        Self::FriendsPlus,
        Self::Friends,
        Self::InvitePlus,
        Self::Invite,
        Self::Group,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::FriendsPlus => "friends+",
            Self::Friends => "friends",
            Self::InvitePlus => "invite+",
            Self::Invite => "invite",
            Self::Group => "group",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParsedLocation {
    pub tag: String,
    pub is_offline: bool,
    pub is_private: bool,
    pub is_traveling: bool,
    pub is_real_instance: bool,
    pub world_id: String,
    pub instance_id: String,
    #[specta(type = String)]
    pub instance_name: CompactString,
    pub access_type: String,
    pub access_type_name: String,
    #[specta(type = String)]
    pub region: InstanceRegion,
    #[specta(type = String)]
    pub short_name: CompactString,
    pub user_id: Option<String>,
    pub hidden_id: Option<String>,
    pub private_id: Option<String>,
    pub friends_id: Option<String>,
    pub group_id: Option<String>,
    #[specta(type = Option<String>)]
    pub group_access_type: Option<GroupAccessType>,
    pub can_request_invite: bool,
    pub strict: bool,
    pub age_gate: bool,
}

impl ParsedLocation {
    pub fn access(&self) -> Option<AccessType> {
        AccessType::ALL
            .into_iter()
            .find(|access| access.as_str() == self.access_type)
    }

    pub fn instance_key(&self) -> String {
        if self.world_id.is_empty() || self.instance_id.is_empty() {
            String::new()
        } else {
            format!("{}:{}", self.world_id, self.instance_id)
        }
    }

    pub fn to_frontend_value(&self, tag: &str) -> Value {
        json!({
            "tag": tag,
            "isOffline": self.is_offline,
            "isPrivate": self.is_private,
            "isTraveling": self.is_traveling,
            "isRealInstance": self.is_real_instance,
            "worldId": self.world_id,
            "instanceId": self.instance_id,
            "instanceName": self.instance_name,
            "accessType": self.access_type,
            "accessTypeName": self.access_type_name,
            "region": self.region,
            "shortName": self.short_name,
            "userId": self.user_id,
            "hiddenId": self.hidden_id,
            "privateId": self.private_id,
            "friendsId": self.friends_id,
            "groupId": self.group_id,
            "groupAccessType": self.group_access_type,
            "canRequestInvite": self.can_request_invite,
            "strict": self.strict,
            "ageGate": self.age_gate,
        })
    }
}

pub fn parse_location(tag: &str) -> ParsedLocation {
    let raw = tag.trim();
    let mut parsed = ParsedLocation {
        tag: raw.to_string(),
        ..Default::default()
    };
    match raw {
        "offline" | "offline:offline" => {
            parsed.is_offline = true;
            return parsed;
        }
        "private" | "private:private" => {
            parsed.is_private = true;
            return parsed;
        }
        "traveling" | "traveling:traveling" => {
            parsed.is_traveling = true;
            return parsed;
        }
        _ => {}
    }
    if !is_real_instance(raw) {
        return parsed;
    }
    parsed.is_real_instance = true;
    let (rest, short_name) = split_short_name(raw);
    parsed.short_name = short_name.into();
    let Some((world_id, instance_id)) = rest.split_once(':') else {
        parsed.world_id = rest.to_string();
        return parsed;
    };
    parsed.world_id = world_id.to_string();
    parsed.instance_id = instance_id.to_string();
    let instance = InstanceId::parse(instance_id);
    parsed.instance_name = instance.name().into();
    for segment in instance.segments() {
        let value = segment.value.unwrap_or_default();
        match segment.qualifier {
            "hidden" => parsed.hidden_id = Some(value.to_string()),
            "private" => parsed.private_id = Some(value.to_string()),
            "friends" => parsed.friends_id = Some(value.to_string()),
            "group" => parsed.group_id = Some(value.to_string()),
            "groupAccessType" => parsed.group_access_type = Some(value.into()),
            "region" => parsed.region = value.into(),
            _ => {}
        }
    }
    parsed.can_request_invite = instance.can_request_invite();
    parsed.strict = instance.strict();
    parsed.age_gate = instance.age_gate();
    let (access_type, user_id) = match instance.kind() {
        InstanceKind::Private { .. } if parsed.can_request_invite => {
            (AccessType::InvitePlus, parsed.private_id.clone())
        }
        InstanceKind::Private { .. } => (AccessType::Invite, parsed.private_id.clone()),
        InstanceKind::Friends { .. } => (AccessType::Friends, parsed.friends_id.clone()),
        InstanceKind::Hidden { .. } => (AccessType::FriendsPlus, parsed.hidden_id.clone()),
        InstanceKind::Group { .. } => (AccessType::Group, None),
        _ => (AccessType::Public, None),
    };
    parsed.access_type = access_type.as_str().into();
    parsed.user_id = user_id;
    parsed.access_type_name = match parsed.group_access_type.as_ref() {
        Some(GroupAccessType::Public) => "groupPublic".into(),
        Some(GroupAccessType::Plus) => "groupPlus".into(),
        _ => parsed.access_type.clone(),
    };
    parsed
}

fn split_short_name(tag: &str) -> (&str, &str) {
    const SHORT_NAME_QUALIFIER: &str = "&shortName=";
    match tag.find(SHORT_NAME_QUALIFIER) {
        Some(index) => (&tag[..index], &tag[index + SHORT_NAME_QUALIFIER.len()..]),
        None => (tag, ""),
    }
}

pub fn is_concrete_instance(location: &str) -> bool {
    let location = location.trim();
    is_real_instance(location)
        && matches!(
            Location::parse(split_short_name(location).0),
            Ok(Location::Instance(_))
        )
}

pub fn is_real_instance(location: &str) -> bool {
    let location = location.trim().to_ascii_lowercase();
    if location.is_empty() || location.starts_with("local") {
        return false;
    }
    !matches!(
        location.as_str(),
        ":" | "offline"
            | "offline:offline"
            | "traveling"
            | "traveling:traveling"
            | "private"
            | "private:private"
    )
}

pub fn world_id_from_location(tag: &str) -> String {
    let trimmed = tag.trim();
    if !trimmed.starts_with("wrld_") {
        return String::new();
    }
    trimmed
        .split([':', '~'])
        .next()
        .unwrap_or_default()
        .to_string()
}

pub fn normalize_instance_type(parsed: &ParsedLocation) -> String {
    if parsed.access() != Some(AccessType::Group) {
        return parsed.access_type.clone();
    }
    match parsed.group_access_type.as_ref() {
        Some(GroupAccessType::Members) => "groupOnly".into(),
        Some(GroupAccessType::Plus) => "groupPlus".into(),
        _ => "groupPublic".into(),
    }
}

pub fn format_display_location(
    parsed: &ParsedLocation,
    world_name: &str,
    group_name: &str,
) -> String {
    format_display_location_with_instance(parsed, world_name, group_name, false)
}

pub fn format_display_location_with_instance(
    parsed: &ParsedLocation,
    world_name: &str,
    group_name: &str,
    show_instance_id: bool,
) -> String {
    format_display_location_parts(
        parsed,
        world_name,
        group_name,
        parsed.access_type_name.as_str(),
        show_instance_id,
    )
}

pub struct DisplayLocationLabels<'a> {
    pub public: &'a str,
    pub invite: &'a str,
    pub invite_plus: &'a str,
    pub friends: &'a str,
    pub friends_plus: &'a str,
    pub group: &'a str,
    pub group_public: &'a str,
    pub group_plus: &'a str,
}

pub fn format_display_location_with_labels_and_instance(
    parsed: &ParsedLocation,
    world_name: &str,
    group_name: &str,
    labels: &DisplayLocationLabels<'_>,
    show_instance_id: bool,
) -> String {
    format_display_location_parts(
        parsed,
        world_name,
        group_name,
        access_type_label(parsed, labels),
        show_instance_id,
    )
}

pub fn access_type_label<'a>(
    parsed: &'a ParsedLocation,
    labels: &'a DisplayLocationLabels<'a>,
) -> &'a str {
    match parsed.access_type_name.as_str() {
        "public" => labels.public,
        "invite" => labels.invite,
        "invite+" => labels.invite_plus,
        "friends" => labels.friends,
        "friends+" => labels.friends_plus,
        "group" => labels.group,
        "groupPublic" => labels.group_public,
        "groupPlus" => labels.group_plus,
        _ => parsed.access_type_name.as_str(),
    }
}

pub fn launch_url(parsed: &ParsedLocation) -> String {
    if parsed.world_id.is_empty() || parsed.instance_id.is_empty() {
        return String::new();
    }
    let mut url = format!(
        "{VRCHAT_SITE_ORIGIN}/home/launch?worldId={}&instanceId={}",
        parsed.world_id, parsed.instance_id
    );
    if !parsed.short_name.is_empty() {
        url.push_str("&shortName=");
        url.push_str(&parsed.short_name);
    }
    url
}

pub fn region_label(region: &str) -> String {
    region.trim().to_ascii_uppercase()
}

fn format_display_location_parts(
    parsed: &ParsedLocation,
    world_name: &str,
    group_name: &str,
    access_type_name: &str,
    show_instance_id: bool,
) -> String {
    if parsed.is_offline {
        return "Offline".to_string();
    }
    if parsed.is_private {
        return "Private".to_string();
    }
    if parsed.is_traveling {
        return "Traveling".to_string();
    }
    let world_name = readable_location_part(world_name);
    let group_name = readable_location_part(group_name);
    let instance_suffix = if show_instance_id && !parsed.instance_name.is_empty() {
        format!(" #{}", parsed.instance_name)
    } else {
        String::new()
    };
    if !parsed.world_id.is_empty() {
        if !group_name.is_empty() {
            return format!("{world_name} {access_type_name}({group_name}){instance_suffix}")
                .trim()
                .to_string();
        }
        if !parsed.instance_id.is_empty() {
            return format!("{world_name} {access_type_name}{instance_suffix}")
                .trim()
                .to_string();
        }
    }
    world_name.to_string()
}

pub fn is_meaningful_world_name(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && !trimmed.starts_with("wrld_")
}

fn readable_location_part(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed == "private"
        || trimmed == "private:private"
        || trimmed.starts_with("wrld_")
        || trimmed.starts_with("grp_")
    {
        ""
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests;
