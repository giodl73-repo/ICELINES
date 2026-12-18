use crate::{IcelinesError, TeamAbbr};

pub use icelines_source_contract::teams::{ALL_NHL_TEAM_ABBREVIATIONS, CANONICAL_TEAMS};

/// Yahoo abbreviations that differ from NHL API abbreviations.
const YAHOO_TO_NHL: &[(&str, &str)] = &[("LA", "LAK"), ("NJ", "NJD"), ("TB", "TBL"), ("SJ", "SJS")];

impl TeamAbbr {
    /// Parse a team abbreviation — accepts both NHL API and Yahoo formats.
    /// Returns Err for unknown abbreviations.
    pub fn parse(s: &str) -> Result<Self, IcelinesError> {
        let upper = s.trim().to_uppercase();
        // Normalize Yahoo abbreviation to NHL format
        let normalized = YAHOO_TO_NHL
            .iter()
            .find(|(yahoo, _)| *yahoo == upper.as_str())
            .map(|(_, nhl)| *nhl)
            .unwrap_or(upper.as_str());
        if CANONICAL_TEAMS.iter().any(|(abbr, _)| *abbr == normalized) {
            Ok(Self(normalized.to_owned()))
        } else {
            Err(IcelinesError::UnknownTeam(s.to_owned()))
        }
    }

    pub fn full_name(&self) -> Option<&'static str> {
        CANONICAL_TEAMS
            .iter()
            .find(|(abbr, _)| *abbr == self.0.as_str())
            .map(|(_, name)| *name)
    }

    pub fn all() -> impl Iterator<Item = TeamAbbr> {
        CANONICAL_TEAMS
            .iter()
            .map(|(abbr, _)| TeamAbbr(abbr.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l0_team_parse_sea_valid() {
        assert!(TeamAbbr::parse("SEA").is_ok());
    }

    #[test]
    fn l0_team_parse_xyz_invalid() {
        assert!(TeamAbbr::parse("XYZ").is_err());
    }

    #[test]
    fn l0_team_parse_yahoo_la_normalizes_to_lak() {
        let t = TeamAbbr::parse("LA").unwrap();
        assert_eq!(t.as_str(), "LAK");
    }

    #[test]
    fn l0_team_parse_yahoo_nj_normalizes_to_njd() {
        let t = TeamAbbr::parse("NJ").unwrap();
        assert_eq!(t.as_str(), "NJD");
    }

    #[test]
    fn l0_team_all_returns_32_teams() {
        assert_eq!(TeamAbbr::all().count(), 32);
    }

    #[test]
    fn l0_abbreviation_catalog_matches_named_team_catalog() {
        let named = CANONICAL_TEAMS
            .iter()
            .map(|(abbreviation, _)| *abbreviation)
            .collect::<Vec<_>>();
        assert_eq!(named, ALL_NHL_TEAM_ABBREVIATIONS);
    }

    #[test]
    fn l0_team_full_name_sea() {
        let t = TeamAbbr::parse("SEA").unwrap();
        assert_eq!(t.full_name(), Some("Seattle Kraken"));
    }
}
