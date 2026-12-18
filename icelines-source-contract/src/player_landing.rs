//! Contract hints decoded from NHL player landing payloads.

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
