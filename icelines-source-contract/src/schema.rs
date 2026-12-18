//! Decoded provider rows and portable season packages.

pub use crate::{GoalieStats, SkaterBio, SkaterRealtime, SkaterStats, SkaterTimeOnIce};
use serde::{Deserialize, Serialize};

// ── Contract data (from NHL landing API /v1/player/{id}/landing) ──────────────
//
// NOTE: As of 2026-04-26, the NHL public landing API does not expose contract
// fields. The API returns player bios, career stats, awards, and roster data
// but no salary, expiry type, or expiry year. These fields are present in the
// struct for forward-compatibility and are always None when fetched from the
// current NHL API. Future NHL API versions or a third-party source may populate
// them. The `player_id` is always populated.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PlayerContract {
    pub player_id: u32,
    /// Season whose monetary values are represented (for example, `20262027`).
    #[serde(default)]
    pub valuation_season: Option<String>,
    /// Year the contract expires (e.g. 2027). None — not available in current NHL API.
    pub expiry_year: Option<u16>,
    /// Contract type: "UFA", "RFA", "ELC", etc. None — not available in current NHL API.
    pub expiry_type: Option<String>,
    /// Current-season cap hit / salary in dollars. None — not available in current NHL API.
    pub salary: Option<u64>,
    /// Current-season cap hit in dollars.
    #[serde(default)]
    pub cap_hit: Option<u64>,
    /// Contract average annual value in dollars.
    #[serde(default)]
    pub aav: Option<u64>,
    /// Source identifier for third-party values (for example, `capwages`).
    #[serde(default)]
    pub source: Option<String>,
    /// Direct URL supporting the imported value, when available.
    #[serde(default)]
    pub source_url: Option<String>,
    /// Source freshness timestamp, not the local snapshot creation time.
    #[serde(default)]
    pub source_checked_at: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PagedResponse<T> {
    pub data: Vec<T>,
    pub total: u32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RosterResponse {
    pub forwards: Vec<RosterPlayer>,
    pub defensemen: Vec<RosterPlayer>,
    pub goalies: Vec<RosterPlayer>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterPlayer {
    pub id: u32,
    pub first_name: LocalizedString,
    pub last_name: LocalizedString,
    pub sweater_number: Option<u32>,
    pub position_code: String,
    pub shoots_catches: Option<String>,
    pub birth_date: Option<String>,
    pub birth_country: Option<String>,
    pub height_in_inches: Option<u32>,
    pub weight_in_pounds: Option<u32>,
    pub headshot: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_localized_string")]
    pub birth_city: Option<LocalizedString>,
    #[serde(default, deserialize_with = "deserialize_optional_localized_string")]
    pub birth_state_province: Option<LocalizedString>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum LocalizedString {
    Plain(String),
    Localized { default: String },
}

impl LocalizedString {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Plain(s) => s,
            Self::Localized { default } => default,
        }
    }
}

impl std::fmt::Display for LocalizedString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

fn deserialize_optional_localized_string<'de, D>(
    deserializer: D,
) -> Result<Option<LocalizedString>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        None => Ok(None),
        Some(serde_json::Value::Object(map)) if map.is_empty() => Ok(None),
        Some(value) => serde_json::from_value(value)
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

#[cfg(test)]
mod roster_schema_tests {
    use super::RosterResponse;

    #[test]
    fn empty_optional_location_object_is_missing_but_empty_name_is_invalid() {
        let valid = br#"{
            "forwards": [{
                "id": 1,
                "firstName": {"default": "Test"},
                "lastName": {"default": "Player"},
                "positionCode": "C",
                "birthCity": {"default": "Stockholm"},
                "birthStateProvince": {}
            }],
            "defensemen": [],
            "goalies": []
        }"#;
        let roster: RosterResponse = serde_json::from_slice(valid).unwrap();
        assert!(roster.forwards[0].birth_state_province.is_none());
        assert_eq!(
            roster.forwards[0].birth_city.as_ref().unwrap().as_str(),
            "Stockholm"
        );

        let invalid = String::from_utf8(valid.to_vec())
            .unwrap()
            .replace(r#"{"default": "Test"}"#, "{}");
        assert!(serde_json::from_str::<RosterResponse>(&invalid).is_err());
    }
}

// ── Goalie season stats (Phase G.1) ──────────────────────────────────────────
//
// Mirrors the JSON shape produced by NHL `/stats/rest/en/goalie/summary`
// and bundled at `data/seasons/{S}/goalie-stats.json`. Era-typical nulls:
// `ties` is null for 2005-06 and later (NHL eliminated ties in the lockout
// rules); `ot_losses` is null pre-2005 (no shootout era).

/// Draft identity and season appearances from NHL `/goalie/bios`.
///
/// This is deliberately distinct from [`GoalieStats`]: the summary endpoint
/// has performance but omits draft coordinates, while the bios endpoint is
/// the authority needed to join goalies into complete historical draft
/// cohorts without name matching.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalieBio {
    pub player_id: u32,
    pub goalie_full_name: String,
    pub games_played: u32,
    pub draft_year: Option<u32>,
    pub draft_round: Option<u32>,
    pub draft_overall: Option<u32>,
    pub first_season_for_game_type: Option<u32>,
    #[serde(default)]
    pub season_id: Option<u32>,
}

// ── ESPN Transactions feed (Phase T.1) ──────────────────────────────────────────
//
// Captured from ESPN's site.api at:
//   https://site.api.espn.com/apis/site/v2/sports/hockey/nhl/transactions
//
// `deny_unknown_fields` is intentionally ON. ESPN sometimes adds metadata
// keys (e.g. `team.logos[]`); when that happens the fetcher falls back to
// a `serde_json::Value` extraction in `EspnSource` and logs the unknown
// field name — loud-on-change without losing the run. See spec
// "Schema validation" for the rationale.

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RawTransaction {
    /// Raw timestamp from ESPN — typically date-only (`2026-04-29`),
    /// occasionally ISO 8601 with time (`2026-04-29T04:00:00Z`).
    /// Caller (T.3) is responsible for normalizing to America/New_York
    /// before bucketing into `Transaction.date`.
    pub date: String,
    /// Free-form English description. Always populated.
    pub description: String,
    /// Team that initiated / received the move. Some rows (league-wide
    /// waiver windows, deadline-related notes) lack a team payload.
    #[serde(default)]
    pub team: Option<RawTransactionTeam>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RawTransactionTeam {
    /// ESPN's internal numeric team id. Stringified in the response.
    pub id: String,
    /// Short abbreviation as ESPN emits it. May need translation via
    /// the ESPN-to-NHL team mapping (e.g. `TB` → `TBL`, `ARI` →
    /// `UTA` post-2024-25).
    pub abbreviation: String,
    /// Full display name (e.g. "Edmonton Oilers"). Stored for the TUI
    /// detail pane; not used for matching.
    pub display_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hart.6.1 — `season_id` rolls in as a `#[serde(default)]` field
    /// on `SkaterStats`. Live API rows always carry it; bundled rows
    /// always carry it; missing → `None` (defensive only).
    #[test]
    fn l0_hart6_1_skater_stats_seasonid_round_trips() {
        let json = r#"{
            "playerId": 8478402,
            "gamesPlayed": 76,
            "goals": 35,
            "assists": 65,
            "points": 100,
            "pointsPerGame": 1.31,
            "ppGoals": 10,
            "ppPoints": 35,
            "shGoals": 0,
            "shPoints": 0,
            "gameWinningGoals": 7,
            "otGoals": 1,
            "shots": 280,
            "shootingPctg": 0.125,
            "plusMinus": 22,
            "timeOnIcePerGame": 1240.5,
            "faceoffWinPct": 0.524,
            "seasonId": 20242025
        }"#;
        let s: SkaterStats = serde_json::from_str(json).expect("parse");
        assert_eq!(s.season_id, Some(20242025));
    }

    /// Hart.6.1 — `season_id` is optional via `#[serde(default)]`. When
    /// the API or a hand-edited fixture omits it, the row still parses.
    #[test]
    fn l0_hart6_1_skater_stats_seasonid_missing_defaults_to_none() {
        let json = r#"{
            "playerId": 8478402,
            "gamesPlayed": 1,
            "goals": 0,
            "assists": 0,
            "points": 0,
            "pointsPerGame": 0.0,
            "ppGoals": 0,
            "ppPoints": 0,
            "shGoals": 0,
            "shPoints": 0,
            "gameWinningGoals": 0,
            "otGoals": 0,
            "shots": 0,
            "shootingPctg": null,
            "plusMinus": 0,
            "timeOnIcePerGame": null,
            "faceoffWinPct": null
        }"#;
        let s: SkaterStats = serde_json::from_str(json).expect("parse without seasonId");
        assert_eq!(s.season_id, None);
    }

    /// Hart.6.1 — bundled bios pre-Hart.6 lack `seasonId`; the field
    /// must default to `None` so existing bundled JSON parses cleanly.
    #[test]
    fn l0_hart6_1_skater_bio_seasonid_optional_for_bundled_compat() {
        let json = r#"{
            "playerId": 8478402,
            "skaterFullName": "Connor McDavid",
            "lastName": "McDavid",
            "gamesPlayed": 76,
            "goals": 35,
            "assists": 65,
            "points": 100,
            "currentTeamAbbrev": "EDM",
            "positionCode": "C"
        }"#;
        let b: SkaterBio = serde_json::from_str(json).expect("bundled bio parses without seasonId");
        assert_eq!(b.season_id, None);
        assert_eq!(b.player_id, 8478402);
    }

    /// Hart.6.1 — when present, `seasonId` round-trips on `SkaterBio` too.
    /// Future-proofs the bundle authoring path which will inject seasonId
    /// per the Hart.6.3 procedure.
    #[test]
    fn l0_hart6_1_skater_bio_seasonid_round_trips_when_present() {
        let json = r#"{
            "playerId": 8478402,
            "skaterFullName": "Connor McDavid",
            "lastName": "McDavid",
            "gamesPlayed": 76,
            "goals": 35,
            "assists": 65,
            "points": 100,
            "currentTeamAbbrev": "EDM",
            "positionCode": "C",
            "seasonId": 20242025
        }"#;
        let b: SkaterBio = serde_json::from_str(json).expect("parse");
        assert_eq!(b.season_id, Some(20242025));
    }
}

/// Versioned interchange envelope. Missing optional reports stay unavailable.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeasonPackage {
    pub schema_version: u32,
    pub season: u32,
    pub season_type: icelines_domain_kit::season::SeasonType,
    pub source: String,
    pub observed_at: Option<String>,
    pub fetched_at: Option<String>,
    pub bios: Vec<SkaterBio>,
    pub stats: Vec<SkaterStats>,
    #[serde(default)]
    pub goalies: Vec<GoalieStats>,
}
