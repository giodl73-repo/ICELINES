//! Shared lineup slot records.
use crate::tokens::{MetricCell, SemanticToken};
use icelines_domain_kit::{
    identity::PlayerId,
    teams::{Position, TeamAbbr},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DepthPlayerSlot {
    pub player_id: PlayerId,
    pub display_name: String,
    pub team: TeamAbbr,
    pub headshot_canonical_url: Option<String>,
    pub slot: DepthSlotKind,
    pub position: Position,
    pub evidence: DeploymentEvidence,
    pub metrics: Vec<MetricCell>,
    pub tokens: Vec<SemanticToken>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DepthSlotKind {
    Forward { line: u8, slot: ForwardSlot },
    Defense { pair: u8, side: DefenseSide },
    Goalie,
    Extra,
    Unplaced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForwardSlot {
    LeftWing,
    Center,
    RightWing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DefenseSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentEvidence {
    Actual,
    Estimated,
    Unknown,
}
