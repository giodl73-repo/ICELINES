use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current NHL season identifier — update each October.
/// Format: YYYYZZZZ where YYYY = start year, ZZZZ = end year.
pub const CURRENT_SEASON: u32 = 20_262_027;
pub const CURRENT_SEASON_STR: &str = "20262027";

/// 8-digit YYYYZZZZ season identifier (e.g. Season(20252026)).
/// Newtype prevents silent confusion with 4-digit year u32 values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Season(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum SeasonParseError {
    #[error("season id must be numeric YYYYZZZZ text, got {0:?}")]
    InvalidText(String),
    #[error("season id must be an 8-digit YYYYZZZZ value, got {0}")]
    InvalidShape(u32),
    #[error("season id must span consecutive years, got {0}")]
    NonConsecutiveYears(u32),
}

impl Season {
    pub fn try_new(value: u32) -> Result<Self, SeasonParseError> {
        let start = value / 10_000;
        let end = value % 10_000;
        if !(1900..=2999).contains(&start) || !(1901..=3000).contains(&end) {
            return Err(SeasonParseError::InvalidShape(value));
        }
        if end != start + 1 {
            return Err(SeasonParseError::NonConsecutiveYears(value));
        }
        Ok(Self(value))
    }

    pub fn as_str(self) -> String {
        self.0.to_string()
    }

    pub fn start_year(self) -> u16 {
        (self.0 / 10_000) as u16
    }

    pub fn end_year(self) -> u16 {
        (self.0 % 10_000) as u16
    }
}

impl std::str::FromStr for Season {
    type Err = SeasonParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let value = s
            .parse::<u32>()
            .map_err(|_| SeasonParseError::InvalidText(s.to_string()))?;
        Self::try_new(value)
    }
}

impl std::fmt::Display for Season {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Display as "2025-26" for readability
        let s = self.0.to_string();
        if s.len() == 8 {
            write!(f, "{}-{}", &s[..4], &s[6..])
        } else {
            write!(f, "{}", self.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeasonType {
    Regular,
    Playoff,
}

impl SeasonType {
    pub fn parse_lossy(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "playoff" | "playoffs" => Self::Playoff,
            _ => Self::Regular,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Playoff => "playoff",
        }
    }
}

impl std::fmt::Display for SeasonType {
    /// User-facing form (lowercase). Matches `label()` and the JSON
    /// wire shape — keeps CLI/TUI banners consistent with persisted
    /// data and avoids the Debug-format `Regular`/`Playoff` PascalCase
    /// leaking into error messages.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}
