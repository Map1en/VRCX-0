#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

mod instance_id;
mod location;

pub use instance_id::{InstanceId, InstanceKind, Segment};
pub use location::{InstanceLocation, Location, ParseLocationError};

#[cfg(test)]
mod tests;
