//! Team strength rows shared by depth reports.

use icelines_domain_kit::teams::TeamAbbr;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DepthTeamStrengthRow {
    pub team: TeamAbbr,
    pub c_score: f64,
    pub lw_score: f64,
    pub rw_score: f64,
    pub d_score: f64,
    pub total: f64,
    pub c_top: String,
    pub lw_top: String,
    pub rw_top: String,
    pub d_top: String,
}
