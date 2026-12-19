//! Shared lineup slot records.
use crate::metrics::{MetricCell, SemanticToken};
use crate::{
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

pub use crate::metrics::DeploymentEvidence;

/// Per-player cross-team metrics.
#[derive(Debug, Clone)]
pub struct CrossTeamMetrics {
    pub player_nhl_id: Option<u32>,
    pub own_line: u8,        // rank on own team at their position (1-indexed)
    pub avg_other_line: f32, // average rank across the other 31 teams
    pub delta: f32,          // own_line - avg_other_line (positive = buried)
}

impl CrossTeamMetrics {
    /// Fit class based on relative cross-team ranking (web site model).
    /// Uses own_line vs avg_other_line, not absolute pace thresholds.
    pub fn web_fit_class(&self) -> WebFitClass {
        let own = self.own_line as f32;
        let avg = self.avg_other_line;
        if own - avg > 0.75 {
            WebFitClass::Buried // blue: could play higher elsewhere
        } else if avg <= own + 0.5 {
            WebFitClass::Elite // green: true caliber for this line
        } else if avg <= own + 1.25 {
            WebFitClass::Solid // yellow: ok but above their level
        } else {
            WebFitClass::Stretch // red: overextended
        }
    }
}

/// Web site fit classification (relative, cross-team).
/// Different from terminal FitClass which uses absolute pace thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebFitClass {
    Elite,   // green  — avg ≤ own + 0.5
    Solid,   // yellow — avg ≤ own + 1.25
    Buried,  // blue   — avg < own - 0.75
    Stretch, // red    — avg > own + 1.25
}

impl WebFitClass {
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Elite => "fit-elite",
            Self::Solid => "fit-solid",
            Self::Buried => "fit-buried",
            Self::Stretch => "fit-stretch",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Elite => "★",
            Self::Solid => "~",
            Self::Buried => "↑",
            Self::Stretch => "↓",
        }
    }
}
