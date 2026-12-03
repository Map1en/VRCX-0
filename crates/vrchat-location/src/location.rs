use std::fmt;

use crate::InstanceId;

const OFFLINE: &str = "offline";
const PRIVATE: &str = "private";
const TRAVELING: &str = "traveling";

/// A whole location, such as a user's `location` or an instance's `location`.
///
/// Matching is exact: the input is not trimmed or lowercased. `&shortName=…`
/// copied from a launch URL is not removed and stays at the end of the
/// instance ID: it is part of the instance name when there are no `~`
/// pieces, it is dropped after a `)`, and a last piece without parentheses,
/// such as `~ageGate`, is not recognized. The world ID is not checked, so
/// `local:1` is an instance whose world ID is `local`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Location<'a> {
    /// `offline` or `offline:offline`.
    Offline,
    /// `private` or `private:private`: the location is hidden. Not the same
    /// as [`InstanceKind::Private`](crate::InstanceKind::Private).
    Private,
    /// `traveling` or `traveling:traveling`. The destination is sent
    /// separately, as `travelingToLocation`.
    Traveling,
    /// `<worldId>:<instanceId>` with both parts non-empty.
    Instance(InstanceLocation<'a>),
}

impl<'a> Location<'a> {
    /// Reads a location.
    ///
    /// Fails for an empty string, for text without a `:` that is not one of
    /// the sentinels, such as a bare world ID, and when the world or instance
    /// part is empty.
    pub fn parse(tag: &'a str) -> Result<Self, ParseLocationError> {
        match tag {
            "offline" | "offline:offline" => return Ok(Self::Offline),
            "private" | "private:private" => return Ok(Self::Private),
            "traveling" | "traveling:traveling" => return Ok(Self::Traveling),
            _ => {}
        }
        let (world_id, instance_id) = tag.split_once(':').ok_or(if tag.is_empty() {
            ParseLocationError(ParseLocationErrorKind::Empty)
        } else {
            ParseLocationError(ParseLocationErrorKind::MissingSeparator)
        })?;
        if world_id.is_empty() {
            return Err(ParseLocationError(ParseLocationErrorKind::EmptyWorldId));
        }
        if instance_id.is_empty() {
            return Err(ParseLocationError(ParseLocationErrorKind::EmptyInstanceId));
        }
        Ok(Self::Instance(InstanceLocation {
            world_id,
            instance_id: InstanceId::parse(instance_id),
            raw: tag,
        }))
    }
}

impl<'a> TryFrom<&'a str> for Location<'a> {
    type Error = ParseLocationError;

    fn try_from(tag: &'a str) -> Result<Self, Self::Error> {
        Self::parse(tag)
    }
}

impl fmt::Display for Location<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline => f.write_str(OFFLINE),
            Self::Private => f.write_str(PRIVATE),
            Self::Traveling => f.write_str(TRAVELING),
            Self::Instance(instance) => f.write_str(instance.as_str()),
        }
    }
}

/// A location that names a world and an instance in it.
///
/// [`as_str`](Self::as_str) returns the text that was parsed. It is not
/// rebuilt from the fields, so changing a field does not change it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct InstanceLocation<'a> {
    /// Text before the first `:`, usually `wrld_…`.
    pub world_id: &'a str,
    /// Text after the first `:`.
    pub instance_id: InstanceId<'a>,
    raw: &'a str,
}

impl<'a> InstanceLocation<'a> {
    /// The original location text.
    pub fn as_str(&self) -> &'a str {
        self.raw
    }
}

impl fmt::Display for InstanceLocation<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.raw)
    }
}

impl AsRef<str> for InstanceLocation<'_> {
    fn as_ref(&self) -> &str {
        self.raw
    }
}

/// Why a location could not be read. See [`Location::parse`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParseLocationError(ParseLocationErrorKind);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ParseLocationErrorKind {
    Empty,
    MissingSeparator,
    EmptyWorldId,
    EmptyInstanceId,
}

impl fmt::Display for ParseLocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            ParseLocationErrorKind::Empty => "location is empty",
            ParseLocationErrorKind::MissingSeparator => {
                "location has no ':' between the world and instance"
            }
            ParseLocationErrorKind::EmptyWorldId => "location has an empty world ID",
            ParseLocationErrorKind::EmptyInstanceId => "location has an empty instance ID",
        })
    }
}

impl std::error::Error for ParseLocationError {}
