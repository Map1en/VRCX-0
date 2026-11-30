#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

mod client;
mod downloads;
mod event;
mod instance;
mod inventory;
mod line;
mod moderation;
mod notifications;
mod recognize;
mod text;
mod users;
mod video;

pub use chrono;
pub use client::recognize_continuation;
pub use event::{LogEvent, ResourceKind, VideoErrorSource};
pub use instance::{InstanceState, InstanceTransition};
pub use line::{LogLevel, LogLine};
pub use recognize::recognize;

#[cfg(test)]
mod tests;
