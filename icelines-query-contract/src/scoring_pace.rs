//! Shared projection of player scoring pace from normalized season totals.

use serde::{Deserialize, Serialize};

use crate::season_stats::{GpStatus, MIN_GP};
use crate::view_context::{ViewContext, ViewWindow};

const REGULAR_SEASON_PACE_GAMES: u32 = 82;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlayerScoringPaceMetric {
    Goals,
    Points,
    Shots,
}

impl PlayerScoringPaceMetric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Goals => "Goals",
            Self::Points => "Points",
            Self::Shots => "Shots",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerScoringPaceSampleStatus {
    ZeroGames,
    BelowThreshold,
    Eligible,
}

impl PlayerScoringPaceSampleStatus {
    pub fn from_gp(gp: u32) -> Self {
        match GpStatus::from_gp(gp) {
            GpStatus::Unfetched | GpStatus::Zero => Self::ZeroGames,
            GpStatus::BelowThreshold(_) => Self::BelowThreshold,
            GpStatus::Eligible(_) => Self::Eligible,
        }
    }

    pub fn is_eligible(self) -> bool {
        matches!(self, Self::Eligible)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerScoringPaceRow {
    pub metric: PlayerScoringPaceMetric,
    pub label: String,
    pub current_total: u32,
    pub games_played: u32,
    pub sample_status: PlayerScoringPaceSampleStatus,
    pub per_game: Option<f64>,
    pub pace_82: Option<f64>,
    pub projected_finish: Option<f64>,
    pub confidence_low: Option<f64>,
    pub confidence_high: Option<f64>,
    pub remaining_games: Option<u32>,
}

impl PlayerScoringPaceRow {
    pub fn new(
        metric: PlayerScoringPaceMetric,
        current_total: u32,
        games_played: u32,
        remaining_games: Option<u32>,
    ) -> Self {
        let sample_status = PlayerScoringPaceSampleStatus::from_gp(games_played);
        let per_game = sample_status
            .is_eligible()
            .then_some(current_total as f64 / games_played as f64);
        let pace_82 = per_game.map(|value| value * REGULAR_SEASON_PACE_GAMES as f64);
        let projected_finish = per_game
            .zip(remaining_games)
            .map(|(value, remaining)| current_total as f64 + value * remaining as f64);
        let confidence_band = projected_finish.zip(per_game).zip(remaining_games).map(
            |((projected, value), remaining)| {
                let band = per_game_sigma(value, games_played) * remaining as f64;
                ((projected - band).max(0.0), projected + band)
            },
        );
        Self {
            metric,
            label: metric.label().to_string(),
            current_total,
            games_played,
            sample_status,
            per_game,
            pace_82,
            projected_finish,
            confidence_low: confidence_band.map(|(low, _)| low),
            confidence_high: confidence_band.map(|(_, high)| high),
            remaining_games,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerScoringPaceView {
    pub context: ViewContext,
    pub player_id: u32,
    pub player_name: String,
    pub team: String,
    pub position: String,
    pub games_played: u32,
    pub sample_status: PlayerScoringPaceSampleStatus,
    pub min_games: u32,
    pub pace_games: u32,
    pub remaining_games: Option<u32>,
    pub shot_pct: Option<f64>,
    pub rows: Vec<PlayerScoringPaceRow>,
}

/// Normalized season totals used to calculate a player's scoring pace.
pub struct PlayerScoringPaceInput {
    pub player_id: u32,
    pub player_name: String,
    pub team: String,
    pub position: String,
    pub games_played: u32,
    pub goals: u32,
    pub points: u32,
    pub shots: u32,
}

/// Supplies scoring totals and the season they describe.
pub trait PlayerScoringPaceSource {
    fn scoring_pace_input(&self) -> PlayerScoringPaceInput;
    fn scoring_pace_window(&self) -> ViewWindow;
}

impl PlayerScoringPaceView {
    pub fn from_player(
        context: ViewContext,
        player: &(impl PlayerScoringPaceSource + ?Sized),
        remaining_games: Option<u32>,
    ) -> Self {
        let player = player.scoring_pace_input();
        let games_played = player.games_played;
        let sample_status = PlayerScoringPaceSampleStatus::from_gp(games_played);
        let shot_pct = (player.shots > 0).then_some(player.goals as f64 / player.shots as f64);
        let rows = vec![
            PlayerScoringPaceRow::new(
                PlayerScoringPaceMetric::Goals,
                player.goals,
                games_played,
                remaining_games,
            ),
            PlayerScoringPaceRow::new(
                PlayerScoringPaceMetric::Points,
                player.points,
                games_played,
                remaining_games,
            ),
            PlayerScoringPaceRow::new(
                PlayerScoringPaceMetric::Shots,
                player.shots,
                games_played,
                remaining_games,
            ),
        ];
        Self {
            context,
            player_id: player.player_id,
            player_name: player.player_name,
            team: player.team,
            position: player.position,
            games_played,
            sample_status,
            min_games: MIN_GP,
            pace_games: REGULAR_SEASON_PACE_GAMES,
            remaining_games,
            shot_pct,
            rows,
        }
    }

    pub fn context_for_player(player: &(impl PlayerScoringPaceSource + ?Sized)) -> ViewContext {
        ViewContext::new(player.scoring_pace_window())
    }
}

/// Estimate σ of per-game point production from sample size.
/// Smaller GP → wider band (more uncertainty).
/// Uses empirical approximation: σ ≈ 0.65 / sqrt(GP)
pub fn per_game_sigma(ppg: f64, gp: u32) -> f64 {
    if gp == 0 {
        return ppg;
    }
    // Typical NHL skater point variance ≈ 0.65 per game
    0.65 / (gp as f64).sqrt()
}

impl PlayerScoringPaceSource for crate::player_view::PlayerView<'_> {
    fn scoring_pace_input(&self) -> PlayerScoringPaceInput {
        PlayerScoringPaceInput {
            player_id: self.id().0,
            player_name: self.full_name().to_string(),
            team: self.team_display().to_string(),
            position: self.position().abbreviation().to_string(),
            games_played: self.gp(),
            goals: self.goals(),
            points: self.points(),
            shots: self.shots(),
        }
    }

    fn scoring_pace_window(&self) -> ViewWindow {
        ViewWindow::new(self.season(), self.season_type())
    }
}
