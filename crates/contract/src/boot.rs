use std::fmt;

use serde::{Deserialize, Serialize};

/// The identity of one Agent start.
///
/// A new value means that the Agent restarted, so events from before and after
/// the change belong to different runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BootId([u8; 16]);

impl BootId {
    /// Wraps 16 bytes that the Agent drew at random for this start.
    pub const fn from_random(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
}

impl fmt::Display for BootId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}
