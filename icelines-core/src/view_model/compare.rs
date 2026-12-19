use serde::{Deserialize, Serialize};

use crate::identity::PlayerId;
use crate::model::Season;
use crate::season_stats::SeasonType;
use crate::stats_repository::{PlayerView, StatsRepository};
use crate::view_model::context::{
    Completeness, EmptyKind, EmptyState, SourceKind, SourceState, ViewContext, ViewWarning,
    ViewWindow,
};
use crate::view_model::player_card::PlayerCardView;
pub use icelines_query_contract::player_similarity::{
    SimilarPlayerRow, SimilarPlayerTarget, SimilarPlayersView,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompareView {
    pub context: ViewContext,
    pub a: Option<PlayerCardView>,
    pub b: Option<PlayerCardView>,
    pub warnings: Vec<ViewWarning>,
    pub empty_state: Option<EmptyState>,
}

impl CompareView {
    pub fn from_repository(
        repo: &StatsRepository,
        a: Option<PlayerId>,
        b: Option<PlayerId>,
        season: Season,
        season_type: SeasonType,
    ) -> Self {
        let has_window = repo.has_window(season, season_type);
        let mut context = ViewContext::new(ViewWindow::new(season, season_type));
        if !has_window {
            context.completeness = Completeness::Unavailable;
            context
                .source_state
                .push(SourceState::missing(SourceKind::Roster));
        }

        let a = a.and_then(|id| PlayerCardView::from_repository(repo, id, season, season_type));
        let b = b.and_then(|id| PlayerCardView::from_repository(repo, id, season, season_type));
        let empty_state = if a.is_none() && b.is_none() {
            Some(EmptyState {
                kind: if has_window {
                    EmptyKind::NoRows
                } else {
                    EmptyKind::MissingSource
                },
                title: "No comparable players".to_string(),
                detail: Some("No resolved player ids produced compare cards.".to_string()),
                recovery: Vec::new(),
            })
        } else {
            None
        };

        Self {
            context,
            a,
            b,
            warnings: Vec::new(),
            empty_state,
        }
    }
}

impl icelines_query_contract::player_similarity::SimilarityPlayer for PlayerView<'_> {
    fn similarity_player(&self) -> icelines_query_contract::player_read::PlayerRead<'_> {
        self.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::model::{PaceScore, Position, Season};
    use crate::season_stats::SeasonType;
    use crate::stats_repository::StatsRepository;

    fn repo_with_players(seeds: &[(u32, &str, Position, u32, u32)]) -> StatsRepository {
        let mut repo = StatsRepository::new();
        for &(id, name, position, goals, points) in seeds {
            let normalized = crate::name::normalize_name(name);
            let identity = fixtures::identity(id).name(name, &normalized).build();
            let mut stats = fixtures::stats(id, 20242025, "EDM")
                .position(position)
                .build();
            stats.totals.goals = goals;
            stats.totals.assists = points.saturating_sub(goals);
            stats.totals.points = points;
            stats.totals.pace_score = Some(PaceScore {
                pace_82: points as f64 / stats.totals.gp as f64 * 82.0,
                goals_per_82: goals as f64 / stats.totals.gp as f64 * 82.0,
                raw_points: points,
                gp: stats.totals.gp,
            });
            repo.upsert_identity(identity).expect("identity fixture");
            repo.upsert_stats(stats).expect("stats fixture");
        }
        repo
    }

    #[test]
    fn similar_players_view_excludes_target_and_uses_same_position_rows() {
        let repo = repo_with_players(&[
            (1, "Target", Position::Center, 30, 90),
            (2, "Close Center", Position::Center, 29, 88),
            (3, "Far Center", Position::Center, 12, 40),
            (4, "Wing", Position::LeftWing, 30, 90),
        ]);
        let views: Vec<_> = repo
            .skaters(Season(20242025), SeasonType::Regular)
            .collect();
        let target = views.iter().find(|view| view.identity.id.0 == 1).unwrap();

        let view = SimilarPlayersView::from_player_views(
            &views,
            target,
            20,
            Season(20242025),
            SeasonType::Regular,
            true,
        );

        assert!(view.empty_state.is_none());
        assert!(view.rows.iter().all(|row| row.player_id.0 != 1));
        assert!(view.rows.iter().all(|row| row.position == Position::Center));
        assert_eq!(view.rows[0].display_name, "Close Center");
    }
}
