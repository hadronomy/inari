use std::fmt;
use std::str::FromStr;

/// Which Agent on this host to reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Channel {
    /// The Agent that the installer registered as a system service. Only an
    /// Agent Administrator can open this channel.
    Installed,
    /// An Agent that the current user started. Only that user can open it.
    Private(ChannelName),
}

/// Tells the private Agents of one user apart.
///
/// The name becomes part of a file path and a pipe name, so it accepts only
/// lowercase ASCII letters, digits, and hyphens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelName(String);

impl ChannelName {
    pub const MAX_LEN: usize = 32;
}

impl FromStr for ChannelName {
    type Err = InvalidChannelName;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let allowed = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-');
        if name.is_empty() || name.len() > Self::MAX_LEN || !name.bytes().all(allowed) {
            return Err(InvalidChannelName);
        }
        Ok(Self(name.to_owned()))
    }
}

impl fmt::Display for ChannelName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, thiserror::Error)]
#[error(
    "a channel name must have 1 to {} lowercase letters, digits, or hyphens",
    ChannelName::MAX_LEN
)]
pub struct InvalidChannelName;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_names_that_could_leave_the_channel_directory() {
        for name in ["", "..", "a/b", r"a\b", "Dev", "a b", &"a".repeat(33)] {
            assert!(name.parse::<ChannelName>().is_err(), "{name:?}");
        }
        assert_eq!(
            "dev-2"
                .parse::<ChannelName>()
                .unwrap()
                .to_string(),
            "dev-2"
        );
    }
}
