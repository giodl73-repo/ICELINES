//! IceLines signal metrics.
//!
//! Signals are descriptive composite metrics built from existing catalog fields.
//! They are intentionally separate from `StatId` until their methodology and
//! consumer fit are proven across product surfaces.

use serde::{Deserialize, Serialize};

use crate::player_read::PlayerReadSource;
use crate::season_read::{SeasonStatsRead, SeasonStatsReadExt};
use crate::season_stats::MIN_GP;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignalMetricId {
    PhysicalEngagementRate,
    PuckManagementDifferential,
    PenaltyDragRate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignalMetricUnit {
    Per60,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignalPolarity {
    HigherIsBetter,
    LowerIsBetter,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignalInput {
    SampleSize,
    Realtime,
    IceTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignalMetricDescriptor {
    pub id: SignalMetricId,
    pub label: &'static str,
    pub short_label: &'static str,
    pub cli_key: &'static str,
    pub unit: SignalMetricUnit,
    pub polarity: SignalPolarity,
    pub required_inputs: &'static [SignalInput],
    pub methodology: &'static str,
    pub limitations: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignalEvidenceTier {
    Missing,
    Partial,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalEvidence {
    pub tier: SignalEvidenceTier,
    pub missing_inputs: Vec<SignalInput>,
}

const PHYSICAL_ENGAGEMENT_INPUTS: &[SignalInput] = &[
    SignalInput::SampleSize,
    SignalInput::Realtime,
    SignalInput::IceTime,
];
const PUCK_MANAGEMENT_INPUTS: &[SignalInput] = &[
    SignalInput::SampleSize,
    SignalInput::Realtime,
    SignalInput::IceTime,
];
const PENALTY_DRAG_INPUTS: &[SignalInput] = &[SignalInput::SampleSize, SignalInput::IceTime];

impl SignalMetricId {
    pub fn all() -> &'static [SignalMetricId] {
        use SignalMetricId::*;
        &[
            PhysicalEngagementRate,
            PuckManagementDifferential,
            PenaltyDragRate,
        ]
    }

    pub fn descriptor(self) -> SignalMetricDescriptor {
        match self {
            Self::PhysicalEngagementRate => SignalMetricDescriptor {
                id: self,
                label: "Physical Engagement Rate",
                short_label: "Phys/60",
                cli_key: "physical-engagement-rate",
                unit: SignalMetricUnit::Per60,
                polarity: SignalPolarity::Neutral,
                required_inputs: PHYSICAL_ENGAGEMENT_INPUTS,
                methodology: "(hits + blocked shots) per 60 minutes",
                limitations: "Descriptive only; hit and block recording carries rink scorer bias and does not prove puck recovery, possession value, or player quality.",
            },
            Self::PuckManagementDifferential => SignalMetricDescriptor {
                id: self,
                label: "Puck Management Differential",
                short_label: "PMD/60",
                cli_key: "puck-management-differential",
                unit: SignalMetricUnit::Per60,
                polarity: SignalPolarity::HigherIsBetter,
                required_inputs: PUCK_MANAGEMENT_INPUTS,
                methodology: "(takeaways - giveaways) per 60 minutes",
                limitations: "Descriptive only; takeaway/giveaway recording is scorer-dependent and does not isolate teammates, zone, deployment, or puck-recovery context.",
            },
            Self::PenaltyDragRate => SignalMetricDescriptor {
                id: self,
                label: "Penalty Drag Rate",
                short_label: "PIM/60",
                cli_key: "penalty-drag-rate",
                unit: SignalMetricUnit::Per60,
                polarity: SignalPolarity::LowerIsBetter,
                required_inputs: PENALTY_DRAG_INPUTS,
                methodology: "penalty minutes per 60 minutes",
                limitations: "Descriptive only; penalty minutes mix minors, majors, misconducts, and coincidental penalties and do not by themselves prove avoidable team harm.",
            },
        }
    }

    pub fn evidence(self, view: &impl PlayerReadSource) -> SignalEvidence {
        self.evidence_from_stats(view.player_read().stats)
    }

    fn evidence_from_stats(self, stats: &(impl SeasonStatsRead + ?Sized)) -> SignalEvidence {
        let descriptor = self.descriptor();
        let mut missing_inputs = Vec::new();
        for input in descriptor.required_inputs {
            if !input.is_available(stats) {
                missing_inputs.push(*input);
            }
        }
        let tier = if missing_inputs.is_empty() {
            SignalEvidenceTier::Full
        } else if missing_inputs.len() == descriptor.required_inputs.len() {
            SignalEvidenceTier::Missing
        } else {
            SignalEvidenceTier::Partial
        };
        SignalEvidence {
            tier,
            missing_inputs,
        }
    }

    pub fn read(self, view: &impl PlayerReadSource) -> Option<f64> {
        let stats = view.player_read().stats;
        if self.evidence_from_stats(stats).tier != SignalEvidenceTier::Full {
            return None;
        }
        match self {
            Self::PhysicalEngagementRate => {
                let realtime = stats.realtime()?;
                per_60(stats, realtime.hits.saturating_add(realtime.blocked_shots))
            }
            Self::PuckManagementDifferential => {
                let realtime = stats.realtime()?;
                let takeaways = per_60(stats, realtime.takeaways)?;
                let giveaways = per_60(stats, realtime.giveaways)?;
                Some(takeaways - giveaways)
            }
            Self::PenaltyDragRate => per_60(stats, stats.totals().pim),
        }
    }
}

impl SignalInput {
    fn is_available(self, stats: &(impl SeasonStatsRead + ?Sized)) -> bool {
        match self {
            Self::SampleSize => stats.gp() >= MIN_GP,
            Self::Realtime => stats.realtime().is_some(),
            Self::IceTime => total_toi_sec(stats).is_some(),
        }
    }
}

fn total_toi_sec(stats: &(impl SeasonStatsRead + ?Sized)) -> Option<u32> {
    let toi_sec = stats.time_on_ice().map(|t| t.time_on_ice_sec).or_else(|| {
        stats
            .totals()
            .toi_per_game_sec
            .map(|per_g| per_g.saturating_mul(stats.gp()))
    })?;
    (toi_sec >= 300).then_some(toi_sec)
}

fn per_60(stats: &(impl SeasonStatsRead + ?Sized), count: u32) -> Option<f64> {
    Some(count as f64 * 3600.0 / total_toi_sec(stats)? as f64)
}
