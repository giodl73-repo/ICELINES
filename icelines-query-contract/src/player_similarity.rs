//! Shared comparable-player view and cohort scoring.

use icelines_domain_kit::{
    identity::PlayerId,
    metrics::{MetricCell, MetricUnit, MetricValue, StatKey, ValuePrecision},
    teams::Position,
};
use serde::{Deserialize, Serialize};

use crate::player_read::PlayerRead;
use crate::season::Season;
use crate::season_read::SeasonStatsReadExt;
use crate::season_stats::SeasonType;
use crate::stats_catalog::StatId;
use crate::view_context::{
    Completeness, EmptyKind, EmptyState, SourceKind, SourceState, ViewContext, ViewWarning,
    ViewWindow,
};

/// Supplies a borrowed identity and season row for comparison.
pub trait SimilarityPlayer {
    fn similarity_player(&self) -> PlayerRead<'_>;
}

impl SimilarityPlayer for PlayerRead<'_> {
    fn similarity_player(&self) -> PlayerRead<'_> {
        PlayerRead {
            identity: self.identity,
            stats: self.stats,
            contract: self.contract,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimilarPlayersView {
    pub context: ViewContext,
    pub target: SimilarPlayerTarget,
    pub cohort_count: usize,
    pub rows: Vec<SimilarPlayerRow>,
    pub warnings: Vec<ViewWarning>,
    pub empty_state: Option<EmptyState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimilarPlayerTarget {
    pub player_id: PlayerId,
    pub display_name: String,
    pub team_display: String,
    pub position: Position,
    pub age: Option<u8>,
    pub draft_label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimilarPlayerRow {
    pub rank: usize,
    pub player_id: PlayerId,
    pub display_name: String,
    pub team_display: String,
    pub position: Position,
    pub age: Option<u8>,
    pub draft_label: String,
    pub similarity_pct: u32,
    pub distance: f64,
    pub metrics: Vec<MetricCell>,
}

impl SimilarPlayersView {
    pub fn from_player_views<P: SimilarityPlayer>(
        views: &[P],
        target: &P,
        n: usize,
        season: Season,
        season_type: SeasonType,
        has_window: bool,
    ) -> Self {
        let target = target.similarity_player();
        let target_age = view_age(&target);
        let cohort: Vec<PlayerRead<'_>> = views
            .iter()
            .map(SimilarityPlayer::similarity_player)
            .filter(|view| {
                view.position() == target.position()
                    && view.stats.pace_score().is_some()
                    && view_age(view)
                        .zip(target_age)
                        .map(|(age, target_age)| (age as i32 - target_age as i32).abs() <= 2)
                        .unwrap_or(false)
            })
            .collect();

        let target_summary = SimilarPlayerTarget {
            player_id: target.identity.id,
            display_name: target.identity.full_name.clone(),
            team_display: team_display(&target).to_string(),
            position: target.position(),
            age: target_age,
            draft_label: draft_label(&target),
        };

        let mut context = ViewContext::new(ViewWindow::new(season, season_type));
        if !has_window {
            context.completeness = Completeness::Unavailable;
            context
                .source_state
                .push(SourceState::missing(SourceKind::Roster));
        }

        if cohort.len() < 3 {
            return Self {
                context,
                target: target_summary,
                cohort_count: cohort.len(),
                rows: Vec::new(),
                warnings: Vec::new(),
                empty_state: Some(EmptyState {
                    kind: if has_window {
                        EmptyKind::NoRows
                    } else {
                        EmptyKind::MissingSource
                    },
                    title: "Similarity cohort too small".to_string(),
                    detail: Some(format!(
                        "Need at least 3 same-position players aged within 2 years; found {}.",
                        cohort.len()
                    )),
                    recovery: Vec::new(),
                }),
            };
        }

        let ppgs: Vec<f64> = cohort
            .iter()
            .map(|view| StatId::PointsPerGame.read(view.stats).unwrap_or(0.0))
            .collect();
        let gpgs: Vec<f64> = cohort
            .iter()
            .map(|view| StatId::GoalsPerGame.read(view.stats).unwrap_or(0.0))
            .collect();
        let picks: Vec<f64> = cohort.iter().map(|view| draft_pick_score(view)).collect();

        let (ppg_mu, ppg_sd) = mean_std(&ppgs);
        let (gpg_mu, gpg_sd) = mean_std(&gpgs);
        let (pick_mu, pick_sd) = mean_std(&picks);

        let target_norm = &target.identity.name_normalized;
        let target_index = cohort
            .iter()
            .position(|view| &view.identity.name_normalized == target_norm)
            .unwrap_or(0);
        let target_z_ppg = zscore(ppgs[target_index], ppg_mu, ppg_sd);
        let target_z_gpg = zscore(gpgs[target_index], gpg_mu, gpg_sd);
        let target_z_pick = zscore(picks[target_index], pick_mu, pick_sd);

        let mut scored: Vec<(&PlayerRead<'_>, f64)> = cohort
            .iter()
            .zip(ppgs.iter())
            .zip(gpgs.iter())
            .zip(picks.iter())
            .map(|(((view, &ppg), &gpg), &pick)| {
                let dz_ppg = zscore(ppg, ppg_mu, ppg_sd) - target_z_ppg;
                let dz_gpg = zscore(gpg, gpg_mu, gpg_sd) - target_z_gpg;
                let dz_pick = zscore(pick, pick_mu, pick_sd) - target_z_pick;
                let distance = (dz_ppg * dz_ppg + dz_gpg * dz_gpg + dz_pick * dz_pick).sqrt();
                (view, distance)
            })
            .collect();

        scored.sort_by(|a, b| {
            a.1.partial_cmp(&b.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.identity.id.0.cmp(&b.0.identity.id.0))
        });
        scored.retain(|(view, _)| &view.identity.name_normalized != target_norm);

        let rows: Vec<SimilarPlayerRow> = scored
            .into_iter()
            .take(n)
            .enumerate()
            .map(|(idx, (view, distance))| {
                let points_per_game = StatId::PointsPerGame.read(view.stats);
                SimilarPlayerRow {
                    rank: idx + 1,
                    player_id: view.identity.id,
                    display_name: view.identity.full_name.clone(),
                    team_display: team_display(view).to_string(),
                    position: view.position(),
                    age: view_age(view),
                    draft_label: draft_label(view),
                    similarity_pct: (100.0 / (1.0 + distance)) as u32,
                    distance,
                    metrics: vec![MetricCell {
                        key: StatKey::from("points_per_game"),
                        label: "PPG".to_string(),
                        value: points_per_game
                            .map(MetricValue::Decimal)
                            .unwrap_or(MetricValue::Missing),
                        unit: MetricUnit::PerGame,
                        precision: ValuePrecision::ThreeDecimals,
                        token: None,
                    }],
                }
            })
            .collect();

        Self {
            context,
            target: target_summary,
            cohort_count: cohort.len(),
            rows,
            warnings: Vec::new(),
            empty_state: None,
        }
    }
}

fn view_age(view: &PlayerRead<'_>) -> Option<u8> {
    view.identity
        .bio
        .birth_date
        .as_deref()
        .and_then(|date| date.get(..4))
        .and_then(|year| year.parse::<u32>().ok())
        .map(|birth_year| 2026u32.saturating_sub(birth_year) as u8)
}

fn draft_label(view: &PlayerRead<'_>) -> String {
    let bio = &view.identity.bio;
    match (bio.draft_year, bio.draft_round, bio.draft_overall) {
        (Some(year), Some(round), Some(overall)) => format!("{year} R{round}#{overall}"),
        (Some(year), _, _) => year.to_string(),
        _ => "UD".to_string(),
    }
}

fn draft_pick_score(view: &PlayerRead<'_>) -> f64 {
    view.identity
        .bio
        .draft_overall
        .map(|pick| 1.0 - (pick as f64 - 1.0) / 399.0)
        .unwrap_or(0.0)
}

fn mean_std(values: &[f64]) -> (f64, f64) {
    let n = values.len() as f64;
    if n == 0.0 {
        return (0.0, 1.0);
    }
    let mean = values.iter().sum::<f64>() / n;
    let variance = values
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / n;
    let std = variance.sqrt();
    (mean, if std < 1e-10 { 1.0 } else { std })
}

fn zscore(value: f64, mean: f64, std: f64) -> f64 {
    (value - mean) / std
}

fn team_display<'a>(view: &'a PlayerRead<'_>) -> &'a str {
    view.team().map(|team| team.0.as_str()).unwrap_or("—")
}

impl SimilarityPlayer for crate::player_view::PlayerView<'_> {
    fn similarity_player(&self) -> crate::player_read::PlayerRead<'_> {
        self.into()
    }
}
