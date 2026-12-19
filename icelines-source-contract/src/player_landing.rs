//! Contract hints decoded from NHL player landing payloads.

use icelines_domain_kit::error::CareerParseError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::schema::PlayerContract;

/// Extract contract hints from an official NHL player landing payload. The
/// current public API normally omits these fields; absence remains `None`.
pub fn parse_player_landing_contract(player_id: u32, raw: &Value) -> PlayerContract {
    let expiry_year = raw["currentContract"]["expiryYear"]
        .as_u64()
        .map(|year| year as u16)
        .or_else(|| raw["expiryYear"].as_u64().map(|year| year as u16));
    let expiry_type = raw["currentContract"]["expiryType"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| raw["expiryType"].as_str().map(str::to_owned));
    let salary = raw["currentContract"]["capHit"]
        .as_u64()
        .or_else(|| raw["currentContract"]["salary"].as_u64())
        .or_else(|| raw["capHit"].as_u64());
    PlayerContract {
        player_id,
        expiry_year,
        expiry_type,
        salary,
        ..PlayerContract::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfficialNhlOrganizationFact {
    pub player_id: u32,
    #[serde(default)]
    pub current_team_abbrev: Option<String>,
    #[serde(default)]
    pub current_team_id: Option<u32>,
    #[serde(default)]
    pub is_active: Option<bool>,
    pub observed_at: String,
    pub source_url: String,
}

pub fn parse_official_nhl_organization_fact(
    player_id: u32,
    observed_at: impl Into<String>,
    raw: &Value,
) -> Result<OfficialNhlOrganizationFact, CareerParseError> {
    let observed_at = observed_at.into();
    if chrono::DateTime::parse_from_rfc3339(&observed_at).is_err() {
        return Err(CareerParseError::InvalidOrganizationFact(
            "observed_at must be RFC 3339".to_owned(),
        ));
    }
    if raw
        .get("playerId")
        .and_then(Value::as_u64)
        .is_some_and(|found| found != u64::from(player_id))
    {
        return Err(CareerParseError::InvalidOrganizationFact(format!(
            "landing playerId does not match requested player {player_id}"
        )));
    }
    let current_team_abbrev = raw
        .get("currentTeamAbbrev")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_uppercase);
    if current_team_abbrev.as_deref().is_some_and(|team| {
        !(2..=4).contains(&team.len()) || !team.bytes().all(|byte| byte.is_ascii_uppercase())
    }) {
        return Err(CareerParseError::InvalidOrganizationFact(
            "currentTeamAbbrev must be a 2-4 character uppercase abbreviation".to_owned(),
        ));
    }
    Ok(OfficialNhlOrganizationFact {
        player_id,
        current_team_abbrev,
        current_team_id: raw
            .get("currentTeamId")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok()),
        is_active: raw.get("isActive").and_then(Value::as_bool),
        observed_at,
        source_url: format!("https://api-web.nhle.com/v1/player/{player_id}/landing"),
    })
}
