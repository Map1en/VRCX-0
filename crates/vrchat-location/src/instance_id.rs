use std::fmt;

const PRIVATE: &str = "private";
const FRIENDS: &str = "friends";
const HIDDEN: &str = "hidden";
const GROUP: &str = "group";
const GROUP_ACCESS_TYPE: &str = "groupAccessType";
const REGION: &str = "region";
const NONCE: &str = "nonce";
const CAN_REQUEST_INVITE: &str = "canRequestInvite";
const STRICT: &str = "strict";
const AGE_GATE: &str = "ageGate";

/// The part of a location after the first `:`, such as
/// `12345~hidden(usr_…)~region(eu)`.
///
/// Parsing never fails: the text before the first `~` is the instance name and
/// every following `~` piece is a [`Segment`]. The community API
/// documentation says an instance ID on its own can also be `offline` or
/// `private`; this type reads those as an instance name, so check for them
/// yourself when you only have the instance ID, or use
/// [`Location::parse`](crate::Location::parse) on the whole location.
///
/// When a qualifier appears more than once, the accessors use the last one.
/// A piece without `(…)` counts as present but has no value, so value
/// accessors return `None` for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InstanceId<'a> {
    raw: &'a str,
}

impl<'a> InstanceId<'a> {
    /// Reads an instance ID. Accepts any text.
    pub fn parse(instance_id: &'a str) -> Self {
        Self { raw: instance_id }
    }

    /// The original text.
    pub fn as_str(&self) -> &'a str {
        self.raw
    }

    /// The text before the first `~`, such as `12345`.
    pub fn name(&self) -> &'a str {
        self.raw.split('~').next().unwrap_or_default()
    }

    /// Instance type, from the owner segment that takes precedence:
    /// `private`, then `friends`, then `hidden`, then `group`. The other
    /// owner segments stay available through [`segments`](Self::segments).
    pub fn kind(&self) -> InstanceKind<'a> {
        if let Some(segment) = self.last(PRIVATE) {
            InstanceKind::Private {
                owner_id: segment.value,
            }
        } else if let Some(segment) = self.last(FRIENDS) {
            InstanceKind::Friends {
                owner_id: segment.value,
            }
        } else if let Some(segment) = self.last(HIDDEN) {
            InstanceKind::Hidden {
                owner_id: segment.value,
            }
        } else if let Some(segment) = self.last(GROUP) {
            InstanceKind::Group {
                group_id: segment.value,
            }
        } else {
            InstanceKind::Public
        }
    }

    /// Value of `~region(…)`, such as `use`.
    pub fn region(&self) -> Option<&'a str> {
        self.value(REGION)
    }

    /// Value of `~groupAccessType(…)`, such as `plus`. Read whether or not
    /// the instance has a `~group(…)` segment.
    pub fn group_access_type(&self) -> Option<&'a str> {
        self.value(GROUP_ACCESS_TYPE)
    }

    /// Value of `~nonce(…)`.
    pub fn nonce(&self) -> Option<&'a str> {
        self.value(NONCE)
    }

    /// Whether a `~canRequestInvite` segment is present, on any instance type.
    pub fn can_request_invite(&self) -> bool {
        self.last(CAN_REQUEST_INVITE).is_some()
    }

    /// Whether a `~strict` segment is present.
    pub fn strict(&self) -> bool {
        self.last(STRICT).is_some()
    }

    /// Whether an `~ageGate` segment is present.
    pub fn age_gate(&self) -> bool {
        self.last(AGE_GATE).is_some()
    }

    /// Every `~` piece after the instance name, in order, including unknown
    /// and repeated qualifiers.
    pub fn segments(&self) -> impl Iterator<Item = Segment<'a>> + use<'a> {
        self.raw.split('~').skip(1).map(Segment::parse)
    }

    fn last(&self, qualifier: &str) -> Option<Segment<'a>> {
        self.segments()
            .filter(|segment| segment.qualifier == qualifier)
            .last()
    }

    fn value(&self, qualifier: &str) -> Option<&'a str> {
        self.last(qualifier).and_then(|segment| segment.value)
    }
}

impl<'a> From<&'a str> for InstanceId<'a> {
    fn from(instance_id: &'a str) -> Self {
        Self::parse(instance_id)
    }
}

impl fmt::Display for InstanceId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.raw)
    }
}

impl AsRef<str> for InstanceId<'_> {
    fn as_ref(&self) -> &str {
        self.raw
    }
}

/// One `~` piece of an instance ID, such as `region(jp)`.
///
/// The value is the text between the first `(` and the last `)`; anything
/// after that `)` is dropped. A piece without a `(` before a `)` is all
/// qualifier and has no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Segment<'a> {
    /// Text before the `(`, such as `region`.
    pub qualifier: &'a str,
    /// Text inside the parentheses, or `None` when there are none.
    pub value: Option<&'a str>,
}

impl<'a> Segment<'a> {
    fn parse(piece: &'a str) -> Self {
        let bounds = piece
            .find('(')
            .zip(piece.rfind(')'))
            .filter(|(open, close)| open < close);
        match bounds {
            Some((open, close)) => Self {
                qualifier: &piece[..open],
                value: Some(&piece[open + 1..close]),
            },
            None => Self {
                qualifier: piece,
                value: None,
            },
        }
    }
}

/// Instance type, matching the API's `type` field.
///
/// IDs are `None` when the segment has no `(…)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InstanceKind<'a> {
    /// No owner segment.
    Public,
    /// `~hidden(…)`, shown in VRChat as Friends+.
    Hidden {
        /// The instance owner's user ID.
        owner_id: Option<&'a str>,
    },
    /// `~friends(…)`.
    Friends {
        /// The instance owner's user ID.
        owner_id: Option<&'a str>,
    },
    /// `~private(…)`, shown in VRChat as Invite, or Invite+ together with
    /// `~canRequestInvite`. Not the same as
    /// [`Location::Private`](crate::Location::Private), which means the
    /// location itself is hidden.
    Private {
        /// The instance owner's user ID.
        owner_id: Option<&'a str>,
    },
    /// `~group(…)`.
    Group {
        /// The owning group's ID.
        group_id: Option<&'a str>,
    },
}

impl<'a> InstanceKind<'a> {
    /// The API's `type` value: `public`, `hidden`, `friends`, `private` or
    /// `group`.
    pub fn instance_type(&self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Hidden { .. } => HIDDEN,
            Self::Friends { .. } => FRIENDS,
            Self::Private { .. } => PRIVATE,
            Self::Group { .. } => GROUP,
        }
    }

    /// The owner named in the tag, matching the API's `ownerId` for
    /// non-public instances: the group ID for a group instance and the user
    /// ID otherwise. `None` for a public instance, whose tag names no owner;
    /// the API can still return a user ID as `ownerId` for one.
    pub fn owner_id(&self) -> Option<&'a str> {
        match *self {
            Self::Public => None,
            Self::Hidden { owner_id } | Self::Friends { owner_id } | Self::Private { owner_id } => {
                owner_id
            }
            Self::Group { group_id } => group_id,
        }
    }
}
