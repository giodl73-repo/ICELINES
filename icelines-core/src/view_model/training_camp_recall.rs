//! Validated camp evidence for AHL recall composition.

use std::collections::{BTreeMap, BTreeSet};

use icelines_query_contract::recall_camp::{
    RecallCampForecast, RecallCampPlayerEvidence, RecallTrainingCamp,
};
use sha2::{Digest, Sha256};

use super::training_camp::{
    TrainingCampLeagueForecastView, TRAINING_CAMP_FORECAST_SCHEMA,
    TRAINING_CAMP_LEAGUE_FORECAST_SCHEMA,
};

impl RecallTrainingCamp for TrainingCampLeagueForecastView {
    fn recall_evidence(&self, target_season: u32) -> Result<RecallCampForecast, String> {
        let forecast_count = self
            .teams
            .iter()
            .filter(|team| team.forecast.is_some())
            .count();
        if self.schema != TRAINING_CAMP_LEAGUE_FORECAST_SCHEMA
            || self.season != target_season
            || self.teams_requested != self.teams.len()
            || self.teams_simulated != forecast_count
            || self.teams_failed != self.teams.len().saturating_sub(forecast_count)
        {
            return Err(
                "recall readiness requires a matching training-camp league forecast".to_owned(),
            );
        }
        let mut teams = BTreeSet::new();
        let mut players = BTreeMap::new();
        for team in &self.teams {
            if !teams.insert(team.team.clone()) {
                return Err("training-camp league forecast contains duplicate teams".to_owned());
            }
            let Some(forecast) = &team.forecast else {
                continue;
            };
            if forecast.schema != TRAINING_CAMP_FORECAST_SCHEMA
                || forecast.season != target_season
                || forecast.team != team.team
            {
                return Err(format!(
                    "training-camp forecast axes do not match {}",
                    team.team
                ));
            }
            for player in &forecast.players {
                if player.player_id == 0
                    || !player.projected_score.is_finite()
                    || !player.gp_confidence.is_finite()
                    || !(0.0..=1.0).contains(&player.gp_confidence)
                    || !player.make_probability.is_finite()
                    || !(0.0..=1.0).contains(&player.make_probability)
                    || !player.cut_probability.is_finite()
                    || !close(player.make_probability + player.cut_probability, 1.0)
                    || !close(
                        player.make_probability,
                        player.dressed_probability + player.healthy_scratch_probability,
                    )
                {
                    return Err(format!(
                        "training-camp forecast has invalid readiness evidence for {}",
                        player.player_id
                    ));
                }
                if players
                    .insert(
                        player.player_id,
                        RecallCampPlayerEvidence {
                            projected_score: player.projected_score,
                            gp_confidence: player.gp_confidence,
                            make_probability: player.make_probability,
                        },
                    )
                    .is_some()
                {
                    return Err(format!(
                        "training-camp league forecast repeats player {}",
                        player.player_id
                    ));
                }
            }
        }
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        Ok(RecallCampForecast {
            players,
            fingerprint: format!("sha256:{:x}", Sha256::digest(bytes)),
        })
    }
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1e-9 * left.abs().max(right.abs()).max(1.0)
}
