//! Render inputs for the static IceLines lineup site.
#![deny(unsafe_code)]

pub mod lineup;
pub mod tokens;

pub use icelines_domain_kit::lineup::{CrossTeamMetrics, WebFitClass};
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

pub struct LineupPlayer {
    pub slot: lineup::DepthPlayerSlot,
    pub fit: Option<CrossTeamMetrics>,
}
