//! Experimental descriptive bands. No skill, class or family score is implied.
use icelines_domain_kit::{identity::PlayerId, season::Season, teams::Position};
use crate::{
    season_stats::SeasonType,
    player_view::ReadPlayerView,
    season_read::SeasonStatsRead,
};
use crate::rinkcraft_attributes::{definitions, AttributeDefinition};
pub use crate::rinkcraft_attributes::is_attribute_key;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const ATTRIBUTE_PROTOCOL: &str = "rinkcraft.descriptive-attributes.0.1.0-experimental";
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeSeason {
    pub protocol: String,
    pub season: Season,
    pub season_type: SeasonType,
    pub group: String,
    pub games: u32,
    pub minimum_games: u32,
    pub minimum_peers: usize,
    pub eligible_peers: usize,
    pub strength_scope: String,
    pub attributes: Vec<Attribute>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attribute {
    pub key: String,
    pub label: String,
    pub layer: String,
    pub unit: String,
    pub value: Option<f64>,
    pub percentile: Option<f64>,
    pub band: Option<u8>,
    pub measured_peers: usize,
    pub reference_sha256: String,
    pub state: String,
    pub formula: String,
    pub interpretation: String,
}
fn group(p: Position) -> &'static str {
    if p.is_forward() {
        "Forwards"
    } else if p == Position::Goalie {
        "Goalies"
    } else {
        "Defense"
    }
}
fn measured<R: SeasonStatsRead>(d: &AttributeDefinition, v: &ReadPlayerView<'_, R>) -> Option<f64> {
    if !d.stat.applies_to(v.position(), v.is_goalie()) || !d.stat.applies_to_era(v.season()) {
        return None;
    }
    let raw = d.stat.read_from(&v.stats)?;
    let value = if d.per_game {
        if v.gp() == 0 {
            return None;
        }
        raw / f64::from(v.gp())
    } else {
        raw
    };
    value.is_finite().then_some(value)
}
/// Caller supplies one prepared league window. Filtering, dedup and ranking live here.
pub fn build_attribute_season<R: SeasonStatsRead>(
    pid: PlayerId,
    season: Season,
    ty: SeasonType,
    views: Vec<ReadPlayerView<'_, R>>,
) -> Option<AttributeSeason> {
    let mut rows = BTreeMap::new();
    for v in views
        .into_iter()
        .filter(|v| v.season() == season && v.season_type() == ty)
    {
        rows.entry(v.id()).or_insert(v);
    }
    let target = rows.get(&pid)?;
    let goalie = target.position() == Position::Goalie;
    let minimum_games = if goalie { 5 } else { 10 };
    let minimum_peers = if goalie { 10 } else { 20 };
    let eligible: Vec<_> = rows
        .values()
        .filter(|v| group(v.position()) == group(target.position()) && v.gp() >= minimum_games)
        .collect();
    let attributes = definitions(goalie)
        .iter()
        .map(|d| {
            let value = measured(d, target);
            let peers: Vec<_> = eligible
                .iter()
                .filter_map(|v| measured(d, v).map(|x| (v.id(), x)))
                .collect();
            let mut digest = Sha256::new();
            digest.update(ATTRIBUTE_PROTOCOL.as_bytes());
            digest.update(season.0.to_le_bytes());
            digest.update(ty.to_string().as_bytes());
            digest.update(group(target.position()).as_bytes());
            digest.update(d.key.as_bytes());
            for (id, x) in &peers {
                digest.update(id.0.to_le_bytes());
                digest.update(x.to_bits().to_le_bytes());
            }
            let state = if value.is_none() {
                "unavailable"
            } else if target.gp() < minimum_games {
                "insufficient_exposure"
            } else if peers.len() < minimum_peers {
                "insufficient_reference"
            } else {
                "ranked"
            };
            let percentile = value.filter(|_| state == "ranked").map(|x| {
                let below = peers.iter().filter(|(_, v)| *v < x).count();
                let equal = peers.iter().filter(|(_, v)| *v == x).count();
                100.0 * (below as f64 + equal as f64 * 0.5) / peers.len() as f64
            });
            Attribute {
                key: d.key.into(),
                label: d.label.into(),
                layer: d.layer.into(),
                unit: d.unit.into(),
                value,
                percentile,
                band: percentile.map(|p| ((p / 20.0).floor() as u8 + 1).min(5)),
                measured_peers: peers.len(),
                reference_sha256: format!("{:x}", digest.finalize()),
                state: state.into(),
                formula: if d.per_game {
                    format!("{} / games played", d.stat.cli_key())
                } else {
                    format!("catalog: {}", d.stat.cli_key())
                },
                interpretation: d.meaning.into(),
            }
        })
        .collect();
    Some(AttributeSeason {
        protocol: ATTRIBUTE_PROTOCOL.into(),
        season,
        season_type: ty,
        group: group(target.position()).into(),
        games: target.gp(),
        minimum_games,
        minimum_peers,
        eligible_peers: eligible.len(),
        strength_scope: "All strengths · unadjusted".into(),
        attributes,
    })
}
