//! Shared player award rows decoded from the NHL player landing response.

pub use icelines_domain_kit::player_awards::*;

use icelines_domain_kit::season::Season;
use serde_json::Value;

/// Parse the provider-owned awards portion of a player landing document.
/// View context and player presentation remain consumer responsibilities.
pub fn parse_player_award_rows(raw: &Value) -> Vec<PlayerAwardRow> {
    raw.get("awards")
        .and_then(Value::as_array)
        .map(|entries| entries.iter().filter_map(parse_award_row).collect())
        .unwrap_or_default()
}

fn parse_award_row(entry: &Value) -> Option<PlayerAwardRow> {
    let trophy = entry
        .get("trophy")
        .and_then(|value| value.get("default"))
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())?
        .to_owned();
    let seasons = entry
        .get("seasons")
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(parse_award_season).collect())
        .unwrap_or_default();
    Some(PlayerAwardRow { trophy, seasons })
}

fn parse_award_season(entry: &Value) -> Option<PlayerAwardSeasonRow> {
    let season = entry
        .get("seasonId")
        .or_else(|| entry.get("season"))
        .and_then(Value::as_u64)? as u32;
    Some(PlayerAwardSeasonRow {
        season: Season(season),
        game_type_id: entry
            .get("gameTypeId")
            .and_then(Value::as_u64)
            .map(|value| value as u8)
            .unwrap_or(2),
        games_played: u32_field(entry, "gamesPlayed"),
        goals: u32_field(entry, "goals"),
        assists: u32_field(entry, "assists"),
        points: u32_field(entry, "points"),
        plus_minus: i32_field(entry, "plusMinus"),
        pim: u32_field(entry, "pim"),
        hits: u32_field(entry, "hits"),
        blocked_shots: u32_field(entry, "blockedShots"),
    })
}

fn u32_field(value: &Value, key: &str) -> Option<u32> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .map(|value| value as u32)
}

fn i32_field(value: &Value, key: &str) -> Option<i32> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .map(|value| value as i32)
}
