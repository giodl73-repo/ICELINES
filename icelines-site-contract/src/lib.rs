//! Render inputs for the static IceLines lineup site.
#![deny(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const FWD_LINES: usize = 4;
pub const DEF_PAIRS: usize = 3;

pub trait SiteRepository {
    fn site_roster(&self, season: u32, teams: &[&str]) -> SiteRoster;
}

pub struct SiteRoster {
    pub strength: HashMap<String, f32>,
    pub teams: HashMap<String, SiteTeam>,
}

pub struct SiteTeam {
    pub forward_lines: [[Option<LineupPlayer>; 3]; FWD_LINES],
    pub defense_pairs: [[Option<LineupPlayer>; 2]; DEF_PAIRS],
}

pub trait SitePlayer {
    fn display_name(&self) -> &str;
    fn headshot_url(&self) -> Option<&str>;
    fn pace_82(&self) -> Option<f64>;
    fn goals_per_82(&self) -> Option<f64>;
    fn games_played(&self) -> Option<i64>;
}

pub struct LineupPlayer {
    pub display_name: String,
    pub headshot_url: Option<String>,
    pub pace_82: Option<f64>,
    pub goals_per_82: Option<f64>,
    pub games_played: Option<i64>,
    pub fit: Option<CrossTeamMetrics>,
}

impl SitePlayer for LineupPlayer {
    fn display_name(&self) -> &str {
        &self.display_name
    }
    fn headshot_url(&self) -> Option<&str> {
        self.headshot_url.as_deref()
    }
    fn pace_82(&self) -> Option<f64> {
        self.pace_82
    }
    fn goals_per_82(&self) -> Option<f64> {
        self.goals_per_82
    }
    fn games_played(&self) -> Option<i64> {
        self.games_played
    }
}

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
