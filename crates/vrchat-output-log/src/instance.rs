use crate::event::{LogEvent, Recognized};
use crate::moderation::parse_moderation;
use crate::text::after_last;

const ENTERING_ROOM_ANCHOR: &str = "[Behaviour] Entering Room: ";
const ENTERING_ROOM_MARKER: &str = "] Entering Room: ";
const LEFT_ROOM_ANCHOR: &str = "[Behaviour] OnLeftRoom";
const JOINING_ANCHOR: &str = "[Behaviour] Joining ";
const JOINING_MARKER: &str = "] Joining ";
const JOINING_EXCLUDED: [&str; 2] = ["] Joining or Creating Room: ", "] Joining friend: "];
const DESTINATION_ANCHOR: &str = "[Behaviour] Destination fetching: ";
const DESTINATION_MARKER: &str = "] Destination fetching: ";
const PORTAL_MARKERS: [&str; 2] = [
    "[Behaviour] Instantiated a (Clone [",
    "] Portals/PortalInternalDynamic)",
];
const JOIN_BLOCKED_MARKER: &str = "] Master is not sending any events! Moving to a new instance.";
const FAILED_TO_JOIN_PREFIX: &str = "[Behaviour] Failed to join instance ";
const INSTANCE_RESET_MARKER: &str = "[ModerationManager] This instance will be reset in ";

pub(crate) fn parse_instance_event(content: &str) -> Recognized {
    if content.contains(ENTERING_ROOM_ANCHOR) {
        return event_after(content, ENTERING_ROOM_MARKER, |world_name| {
            LogEvent::InstanceEntering { world_name }
        });
    }

    if content.contains(LEFT_ROOM_ANCHOR) {
        return Recognized::Event(LogEvent::InstanceLeft);
    }

    if content.contains(JOINING_ANCHOR)
        && !JOINING_EXCLUDED
            .iter()
            .any(|excluded| content.contains(excluded))
    {
        return event_after(content, JOINING_MARKER, |location| {
            LogEvent::InstanceJoining { location }
        });
    }

    if content.contains(DESTINATION_ANCHOR) {
        return event_after(content, DESTINATION_MARKER, |location| {
            LogEvent::Traveling { location }
        });
    }

    Recognized::NotMatched
}

fn event_after(content: &str, marker: &str, event: impl FnOnce(String) -> LogEvent) -> Recognized {
    match after_last(content, marker) {
        Some(value) => Recognized::Event(event(value.into())),
        None => Recognized::Consumed,
    }
}

pub(crate) fn parse_portal_spawn(content: &str) -> Recognized {
    if PORTAL_MARKERS.iter().all(|marker| content.contains(marker)) {
        return Recognized::Event(LogEvent::PortalSpawned);
    }
    Recognized::NotMatched
}

pub(crate) fn parse_instance_join_blocked(content: &str) -> Recognized {
    if !content.contains(JOIN_BLOCKED_MARKER) {
        return Recognized::NotMatched;
    }
    Recognized::Event(LogEvent::InstanceJoinBlocked)
}

pub(crate) fn parse_instance_join_failed(content: &str) -> Recognized {
    match content.strip_prefix(FAILED_TO_JOIN_PREFIX) {
        Some(detail) => Recognized::Event(LogEvent::InstanceJoinFailed {
            detail: detail.into(),
        }),
        None => Recognized::NotMatched,
    }
}

pub(crate) fn parse_instance_reset(content: &str) -> Recognized {
    parse_moderation(content, INSTANCE_RESET_MARKER, |message| {
        LogEvent::InstanceResetScheduled { message }
    })
}

/// Joins instance events from separate lines: the world name from
/// [`LogEvent::InstanceEntering`] and the location from [`LogEvent::Traveling`].
///
/// Feed every event to [`InstanceState::observe`] in log order. The fields are public so the
/// state can be saved and restored between reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(default, rename_all = "camelCase")
)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[non_exhaustive]
pub struct InstanceState {
    /// World name from the last [`LogEvent::InstanceEntering`], cleared on
    /// [`LogEvent::InstanceLeft`].
    pub world_name: Option<String>,
    /// Location from the last [`LogEvent::Traveling`], cleared on
    /// [`LogEvent::InstanceLeft`].
    pub traveling_to_location: Option<String>,
}

/// An instance change completed by [`InstanceState::observe`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(tag = "type", rename_all_fields = "camelCase")
)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[non_exhaustive]
pub enum InstanceTransition {
    /// From [`LogEvent::InstanceJoining`].
    #[non_exhaustive]
    Joined {
        /// Instance location from [`LogEvent::InstanceJoining`].
        location: String,
        /// World name from the preceding [`LogEvent::InstanceEntering`], if any.
        world_name: Option<String>,
    },
    /// From [`LogEvent::InstanceLeft`].
    #[non_exhaustive]
    Left {
        /// Location from the preceding [`LogEvent::Traveling`], if any.
        traveling_to_location: Option<String>,
    },
}

impl InstanceState {
    /// Updates the state with `event` and returns the instance change it completes, if any.
    pub fn observe(&mut self, event: &LogEvent) -> Option<InstanceTransition> {
        match event {
            LogEvent::InstanceEntering { world_name } => {
                self.world_name = Some(world_name.clone());
                None
            }
            LogEvent::Traveling { location } => {
                self.traveling_to_location = Some(location.clone());
                None
            }
            LogEvent::InstanceJoining { location } => Some(InstanceTransition::Joined {
                location: location.clone(),
                world_name: self.world_name.clone(),
            }),
            LogEvent::InstanceLeft => {
                self.world_name = None;
                Some(InstanceTransition::Left {
                    traveling_to_location: self.traveling_to_location.take(),
                })
            }
            _ => None,
        }
    }
}
