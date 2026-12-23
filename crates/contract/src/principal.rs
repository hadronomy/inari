use std::fmt;

use serde::{Deserialize, Serialize};

/// The operating system account that a local Client runs as.
///
/// It is a SID string on Windows and `uid:<number>` on Unix. It names an account
/// for audit and display. Holding a `Principal` grants nothing.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Principal(String);

impl Principal {
    /// The longest SID string: revision 1 with 15 sub-authorities.
    pub const MAX_LEN: usize = 184;

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Principal {
    type Error = InvalidPrincipal;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        // Printable ASCII only, because this value reaches terminals and logs.
        let printable = value
            .bytes()
            .all(|byte| byte.is_ascii_graphic());
        if value.is_empty() || value.len() > Self::MAX_LEN || !printable {
            return Err(InvalidPrincipal);
        }
        Ok(Self(value))
    }
}

impl From<Principal> for String {
    fn from(principal: Principal) -> Self {
        principal.0
    }
}

impl fmt::Display for Principal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("an OS account name must have 1 to {} printable ASCII characters", Principal::MAX_LEN)]
pub struct InvalidPrincipal;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_what_a_terminal_or_log_must_not_receive() {
        for value in ["", "uid:0\n", "\u{1b}[2J", &"x".repeat(Principal::MAX_LEN + 1)] {
            assert!(Principal::try_from(value.to_owned()).is_err(), "{value:?}");
        }
        assert_eq!(
            Principal::try_from("S-1-5-18".to_owned())
                .unwrap()
                .as_str(),
            "S-1-5-18"
        );
    }
}
