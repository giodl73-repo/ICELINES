//! Portable draft-pick outcome and valuation calculations.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DRAFT_PICK_VALUE_CURVE_SCHEMA: &str = "draft_pick_value_curve.v1";
pub const DRAFT_PICK_VALUE_METHOD: &str =
    "mature-cohort fixed-horizon outcomes with weighted monotone regression";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftPickOutcomeObservation {
    pub draft_year: u16,
    pub overall_pick: u16,
    pub outcome_value: f64,
    pub observed_horizon_years: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftPickValueConfig {
    pub training_cutoff_year: u16,
    pub outcome_horizon_years: u8,
    pub max_overall_pick: u16,
    pub outcome_measure: String,
    pub annual_future_discount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftPickValueRow {
    pub overall_pick: u16,
    pub expected_value: f64,
    pub expected_value_low: f64,
    pub expected_value_high: f64,
    pub observations: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftPickValueCurve {
    pub schema: String,
    pub method: String,
    pub training_cutoff_year: u16,
    pub outcome_horizon_years: u8,
    pub max_overall_pick: u16,
    pub outcome_measure: String,
    pub annual_future_discount: f64,
    pub observations: usize,
    pub values: Vec<DraftPickValueRow>,
    pub disclosures: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftPickSlotOutcome {
    pub overall_pick: u16,
    pub probability: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftPickAssetInput {
    pub id: String,
    pub draft_year: u16,
    /// Lottery, standings, protection, and deferral uncertainty is expanded
    /// into mutually exclusive overall-pick outcomes by the source adapter.
    pub slot_outcomes: Vec<DraftPickSlotOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftPickAssetValue {
    pub id: String,
    pub draft_year: u16,
    pub expected_overall_pick: f64,
    pub expected_value: f64,
    pub expected_value_low: f64,
    pub expected_value_high: f64,
    pub future_discount: f64,
    pub uncertainty_width: f64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum DraftPickValueError {
    #[error("draft-pick curve configuration is invalid: {0}")]
    InvalidConfig(String),
    #[error("draft-pick observations are invalid: {0}")]
    InvalidObservations(String),
    #[error("draft-pick slot distribution is invalid: {0}")]
    InvalidDistribution(String),
}

#[derive(Debug, Clone)]
struct PickAggregate {
    count: usize,
    sum: f64,
    sum_squares: f64,
}

#[derive(Debug, Clone)]
struct MonotoneBlock {
    start: usize,
    end: usize,
    weight: usize,
    weighted_sum: f64,
}

impl MonotoneBlock {
    fn mean(&self) -> f64 {
        self.weighted_sum / self.weight as f64
    }
}

pub fn build_draft_pick_value_curve(
    observations: Vec<DraftPickOutcomeObservation>,
    config: DraftPickValueConfig,
) -> Result<DraftPickValueCurve, DraftPickValueError> {
    validate_curve_config(&config)?;
    let eligible = observations
        .into_iter()
        .filter(|row| {
            row.draft_year <= config.training_cutoff_year
                && row.observed_horizon_years >= config.outcome_horizon_years
        })
        .collect::<Vec<_>>();
    if eligible.is_empty() {
        return Err(DraftPickValueError::InvalidObservations(
            "no mature observation predates the training cutoff".to_owned(),
        ));
    }
    if eligible.iter().any(|row| {
        row.overall_pick == 0
            || row.overall_pick > config.max_overall_pick
            || !row.outcome_value.is_finite()
            || row.outcome_value < 0.0
    }) {
        return Err(DraftPickValueError::InvalidObservations(
            "pick must be in range and outcome must be finite and non-negative".to_owned(),
        ));
    }
    let mut by_pick = BTreeMap::<u16, PickAggregate>::new();
    for row in &eligible {
        let aggregate = by_pick.entry(row.overall_pick).or_insert(PickAggregate {
            count: 0,
            sum: 0.0,
            sum_squares: 0.0,
        });
        aggregate.count += 1;
        aggregate.sum += row.outcome_value;
        aggregate.sum_squares += row.outcome_value * row.outcome_value;
    }
    let missing = (1..=config.max_overall_pick)
        .filter(|pick| !by_pick.contains_key(pick))
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(DraftPickValueError::InvalidObservations(format!(
            "mature cohort has no observation for {} of {} slots (first missing: {})",
            missing.len(),
            config.max_overall_pick,
            missing[0]
        )));
    }
    let aggregates = (1..=config.max_overall_pick)
        .map(|pick| by_pick.get(&pick).expect("coverage checked").clone())
        .collect::<Vec<_>>();
    let monotone = decreasing_isotonic_means(&aggregates);
    let values = aggregates
        .iter()
        .zip(monotone)
        .enumerate()
        .map(|(index, (aggregate, expected_value))| {
            let variance = if aggregate.count > 1 {
                ((aggregate.sum_squares - aggregate.sum * aggregate.sum / aggregate.count as f64)
                    / (aggregate.count - 1) as f64)
                    .max(0.0)
            } else {
                0.0
            };
            let margin = 1.96 * (variance / aggregate.count as f64).sqrt();
            DraftPickValueRow {
                overall_pick: index as u16 + 1,
                expected_value,
                expected_value_low: (expected_value - margin).max(0.0),
                expected_value_high: expected_value + margin,
                observations: aggregate.count,
            }
        })
        .collect();
    Ok(DraftPickValueCurve {
        schema: DRAFT_PICK_VALUE_CURVE_SCHEMA.to_owned(),
        method: DRAFT_PICK_VALUE_METHOD.to_owned(),
        training_cutoff_year: config.training_cutoff_year,
        outcome_horizon_years: config.outcome_horizon_years,
        max_overall_pick: config.max_overall_pick,
        outcome_measure: config.outcome_measure,
        annual_future_discount: config.annual_future_discount,
        observations: eligible.len(),
        values,
        disclosures: vec![
            "Expected pick value does not predict the identity or ceiling of the eventual selection."
                .to_owned(),
            "Earlier picks are constrained to retain at least the expected value of later picks; uncertainty remains visible."
                .to_owned(),
        ],
    })
}

pub fn value_draft_pick_asset(
    curve: &DraftPickValueCurve,
    asset: &DraftPickAssetInput,
    current_draft_year: u16,
) -> Result<DraftPickAssetValue, DraftPickValueError> {
    if asset.id.trim().is_empty() || asset.draft_year < current_draft_year {
        return Err(DraftPickValueError::InvalidDistribution(
            "asset requires an ID and a current or future draft year".to_owned(),
        ));
    }
    if asset.slot_outcomes.is_empty()
        || asset.slot_outcomes.iter().any(|row| {
            row.overall_pick == 0
                || row.overall_pick > curve.max_overall_pick
                || !row.probability.is_finite()
                || row.probability < 0.0
        })
    {
        return Err(DraftPickValueError::InvalidDistribution(
            "slot outcomes must be non-empty, in range, and non-negative".to_owned(),
        ));
    }
    let probability = asset
        .slot_outcomes
        .iter()
        .map(|row| row.probability)
        .sum::<f64>();
    if (probability - 1.0).abs() > 1e-6 {
        return Err(DraftPickValueError::InvalidDistribution(format!(
            "slot probabilities sum to {probability:.6}, expected 1"
        )));
    }
    let years_away = asset.draft_year - current_draft_year;
    let future_discount = curve.annual_future_discount.powi(i32::from(years_away));
    let mut expected_pick = 0.0;
    let mut expected_value = 0.0;
    let mut expected_low = 0.0;
    let mut expected_high = 0.0;
    for outcome in &asset.slot_outcomes {
        let row = &curve.values[usize::from(outcome.overall_pick - 1)];
        expected_pick += f64::from(outcome.overall_pick) * outcome.probability;
        expected_value += row.expected_value * outcome.probability;
        expected_low += row.expected_value_low * outcome.probability;
        expected_high += row.expected_value_high * outcome.probability;
    }
    expected_value *= future_discount;
    expected_low *= future_discount;
    expected_high *= future_discount;
    Ok(DraftPickAssetValue {
        id: asset.id.clone(),
        draft_year: asset.draft_year,
        expected_overall_pick: expected_pick,
        expected_value,
        expected_value_low: expected_low,
        expected_value_high: expected_high,
        future_discount,
        uncertainty_width: expected_high - expected_low,
    })
}

fn validate_curve_config(config: &DraftPickValueConfig) -> Result<(), DraftPickValueError> {
    if config.training_cutoff_year < 1970
        || config.outcome_horizon_years == 0
        || config.max_overall_pick == 0
        || config.outcome_measure.trim().is_empty()
        || !config.annual_future_discount.is_finite()
        || !(0.0..=1.0).contains(&config.annual_future_discount)
    {
        return Err(DraftPickValueError::InvalidConfig(
            "cutoff, horizon, draft size, measure, and 0-1 discount are required".to_owned(),
        ));
    }
    Ok(())
}

fn decreasing_isotonic_means(aggregates: &[PickAggregate]) -> Vec<f64> {
    let mut blocks = Vec::<MonotoneBlock>::new();
    for (index, aggregate) in aggregates.iter().enumerate() {
        blocks.push(MonotoneBlock {
            start: index,
            end: index,
            weight: aggregate.count,
            weighted_sum: aggregate.sum,
        });
        while blocks.len() >= 2 {
            let right = blocks.len() - 1;
            let left = right - 1;
            if blocks[left].mean() >= blocks[right].mean() {
                break;
            }
            let latter = blocks.pop().expect("right block exists");
            let former = blocks.pop().expect("left block exists");
            blocks.push(MonotoneBlock {
                start: former.start,
                end: latter.end,
                weight: former.weight + latter.weight,
                weighted_sum: former.weighted_sum + latter.weighted_sum,
            });
        }
    }
    let mut output = vec![0.0; aggregates.len()];
    for block in blocks {
        output[block.start..=block.end].fill(block.mean());
    }
    output
}
