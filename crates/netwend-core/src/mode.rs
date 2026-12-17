use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// How the engine treats traffic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// The engine does not process any traffic. This is the safe default.
    #[default]
    Direct,
    /// All supported traffic is processed.
    Global,
    /// Only the applications listed in the profile are processed.
    Application,
    /// Traffic is processed according to explicit rules.
    RuleBased,
}

impl Mode {
    pub const ALL: [Mode; 4] = [
        Mode::Direct,
        Mode::Global,
        Mode::Application,
        Mode::RuleBased,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Direct => "direct",
            Mode::Global => "global",
            Mode::Application => "application",
            Mode::RuleBased => "rule-based",
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Mode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Mode::ALL
            .into_iter()
            .find(|mode| mode.as_str() == s)
            .ok_or_else(|| format!("unknown mode `{s}`"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_direct() {
        assert_eq!(Mode::default(), Mode::Direct);
    }

    #[test]
    fn round_trips_through_str() {
        for mode in Mode::ALL {
            assert_eq!(mode.as_str().parse::<Mode>(), Ok(mode));
        }
        assert!("turbo".parse::<Mode>().is_err());
    }
}
