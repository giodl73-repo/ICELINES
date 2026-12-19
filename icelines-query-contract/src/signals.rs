use serde::{Deserialize, Serialize};

use icelines_domain_kit::teams::TeamAbbr;

use crate::player_read::{PlayerRead, PlayerReadSource};
use crate::season::Season;
use crate::season_read::{SeasonStatsRead, SeasonStatsReadExt};
use crate::season_stats::SeasonType;
use crate::signal_metrics::{
    SignalEvidenceTier, SignalInput, SignalMetricId, SignalMetricUnit, SignalPolarity,
};
use crate::view_context::{ViewContext, ViewWindow};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSignalsView {
    pub context: ViewContext,
    pub player_id: u32,
    pub player_name: String,
    pub team: String,
    pub position: String,
    pub games_played: u32,
    pub rows: Vec<PlayerSignalRow>,
    pub disclosures: Vec<String>,
    pub non_claims: Vec<String>,
    pub source_authority: SignalsSourceAuthority,
}

impl PlayerSignalsView {
    pub fn from_player(context: ViewContext, player: &impl PlayerReadSource) -> Self {
        let player = player.player_read();
        Self {
            context,
            player_id: player.identity.id.0,
            player_name: player.identity.full_name.clone(),
            team: team_display(&player).to_owned(),
            position: player.position().abbreviation().to_string(),
            games_played: player.stats.gp(),
            rows: SignalMetricId::all()
                .iter()
                .copied()
                .map(|metric| PlayerSignalRow::from_metric(metric, &player))
                .collect(),
            disclosures: vec![
                "Signals are descriptive derived metrics built from existing stat inputs."
                    .to_string(),
                "Unavailable Signals mean required evidence is missing or below threshold, not zero value truth."
                    .to_string(),
            ],
            non_claims: vec![
                "Not a prediction, betting edge, injury signal, deployment recommendation, or autonomous coaching decision."
                    .to_string(),
            ],
            source_authority: SignalsSourceAuthority::default(),
        }
    }

    pub fn context_for_player(player: &impl PlayerReadSource) -> ViewContext {
        let player = player.player_read();
        ViewContext::new(ViewWindow::new(
            player.stats.season(),
            player.stats.season_type(),
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalsSourceAuthority {
    pub source: String,
    pub coverage_state: String,
    pub covered_inputs: Vec<String>,
    pub covered_metrics: Vec<String>,
    pub blocked_claims: Vec<String>,
    pub limitations: Vec<String>,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignalRosterEvidenceFilter {
    All,
    Full,
    Partial,
    Missing,
}

impl SignalRosterEvidenceFilter {
    pub fn matches(self, view: &PlayerSignalsView) -> bool {
        match self {
            Self::All => true,
            Self::Full => view
                .rows
                .iter()
                .all(|row| row.evidence_tier == SignalEvidenceTier::Full),
            Self::Partial => view
                .rows
                .iter()
                .any(|row| row.evidence_tier == SignalEvidenceTier::Partial),
            Self::Missing => view
                .rows
                .iter()
                .any(|row| row.evidence_tier == SignalEvidenceTier::Missing),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Full => "full",
            Self::Partial => "partial",
            Self::Missing => "missing",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalsRosterView {
    pub schema_note: String,
    pub team: String,
    pub season: u32,
    pub season_type: String,
    pub rows: Vec<PlayerSignalsView>,
    pub evidence_filter: SignalRosterEvidenceFilter,
    pub total_player_count: usize,
    pub disclosures: Vec<String>,
    pub non_claims: Vec<String>,
    pub source_authority: SignalsSourceAuthority,
}

impl SignalsRosterView {
    pub fn from_players(
        team: TeamAbbr,
        season: Season,
        season_type: SeasonType,
        players: impl IntoIterator<Item = impl PlayerReadSource>,
        evidence_filter: SignalRosterEvidenceFilter,
    ) -> Self {
        let all_rows: Vec<PlayerSignalsView> = players
            .into_iter()
            .filter(|player| team_display(&player.player_read()) == team.0)
            .map(|player| {
                PlayerSignalsView::from_player(
                    PlayerSignalsView::context_for_player(&player),
                    &player,
                )
            })
            .collect();
        let total_player_count = all_rows.len();
        let mut rows: Vec<PlayerSignalsView> = all_rows
            .into_iter()
            .filter(|row| evidence_filter.matches(row))
            .collect();
        rows.sort_by(|a, b| {
            a.player_name
                .cmp(&b.player_name)
                .then_with(|| a.player_id.cmp(&b.player_id))
        });

        Self {
            schema_note: "Team-scoped Signals discovery matrix; not a leaderboard.".to_string(),
            team: team.0,
            season: season.0,
            season_type: season_type.label().to_string(),
            rows,
            evidence_filter,
            total_player_count,
            disclosures: vec![
                "Signals are descriptive derived metrics built from existing stat inputs."
                    .to_string(),
                "Unavailable Signals mean required evidence is missing or below threshold, not zero value truth."
                    .to_string(),
                "This matrix is an inspection aid; open a player Signals card or Markdown packet for full methodology and limitations."
                    .to_string(),
            ],
            non_claims: vec![
                "Not a prediction, betting edge, injury signal, deployment recommendation, player-quality grade, or autonomous coaching decision."
                    .to_string(),
                "Not a Signal leaderboard, StatId promotion, filter key, or analytics-cache metric family."
                    .to_string(),
            ],
            source_authority: SignalsSourceAuthority::default(),
        }
    }

    pub fn filtered_out_count(&self) -> usize {
        self.total_player_count.saturating_sub(self.rows.len())
    }
}

impl Default for SignalsSourceAuthority {
    fn default() -> Self {
        Self {
            source: "PlayerSignalsView stat inputs".to_string(),
            coverage_state: "descriptive_derived".to_string(),
            covered_inputs: vec![
                "season_stat_summary".to_string(),
                "skater_realtime_when_loaded".to_string(),
                "time_on_ice_when_loaded".to_string(),
                "minimum_games_threshold".to_string(),
            ],
            covered_metrics: vec![
                "physical_engagement_rate".to_string(),
                "puck_management_differential".to_string(),
                "penalty_drag_rate".to_string(),
            ],
            blocked_claims: vec![
                "prediction".to_string(),
                "betting_edge".to_string(),
                "injury_signal".to_string(),
                "deployment_recommendation".to_string(),
                "player_quality_grade".to_string(),
                "autonomous_coaching_decision".to_string(),
                "stat_catalog_promotion".to_string(),
                "leaderboard_ranking".to_string(),
            ],
            limitations: vec![
                "missing_inputs_render_unavailable_not_zero".to_string(),
                "realtime_stats_carry_rink_scorer_bias".to_string(),
                "penalty_minutes_mix_penalty_types".to_string(),
                "no_teammate_zone_or_matchup_isolation".to_string(),
            ],
            label: "Signals authority: descriptive derived metrics from loaded stat inputs; not predictions, betting, injury, deployment, player-grade, leaderboard, or autonomous coaching claims."
                .to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSignalRow {
    pub id: SignalMetricId,
    pub label: String,
    pub short_label: String,
    pub cli_key: String,
    pub unit: SignalMetricUnit,
    pub polarity: SignalPolarity,
    pub value: Option<f64>,
    pub evidence_tier: SignalEvidenceTier,
    pub missing_inputs: Vec<SignalInput>,
    pub methodology: String,
    pub limitations: String,
}

impl PlayerSignalRow {
    pub fn from_metric(metric: SignalMetricId, player: &impl PlayerReadSource) -> Self {
        let descriptor = metric.descriptor();
        let evidence = metric.evidence(player);
        Self {
            id: metric,
            label: descriptor.label.to_string(),
            short_label: descriptor.short_label.to_string(),
            cli_key: descriptor.cli_key.to_string(),
            unit: descriptor.unit,
            polarity: descriptor.polarity,
            value: metric.read(player),
            evidence_tier: evidence.tier,
            missing_inputs: evidence.missing_inputs,
            methodology: descriptor.methodology.to_string(),
            limitations: descriptor.limitations.to_string(),
        }
    }
}

fn team_display<'a>(player: &'a PlayerRead<'_, impl SeasonStatsRead + ?Sized>) -> &'a str {
    player.team().map_or("—", |team| team.0.as_str())
}
