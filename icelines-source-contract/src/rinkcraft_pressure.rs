//! Credited faceoff outcomes and defensive actions from source observations.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Draws {
    pub taken: u32,
    pub won: u32,
}
/// Credited actions, without a denominator of failed or available actions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActionCounts {
    pub blocks: u32,
    pub takeaways: u32,
    pub late_lead_blocks: u32,
    pub late_lead_takeaways: u32,
}
impl ActionCounts {
    pub fn add(&mut self, other: &Self) {
        self.blocks += other.blocks;
        self.takeaways += other.takeaways;
        self.late_lead_blocks += other.late_lead_blocks;
        self.late_lead_takeaways += other.late_lead_takeaways;
    }
}
