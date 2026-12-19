//! Compatibility imports for shared Signals projections.

pub use icelines_query_contract::signals::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal_metrics::{SignalEvidenceTier, SignalInput, SignalMetricId, SignalPolarity};
    use crate::fixtures::{identity, stats, test_repo_with};
    use crate::identity::PlayerId;
    use crate::model::Season;
    use crate::season_stats::SeasonType;

    fn signal_player(realtime: bool) -> crate::stats_repository::StatsRepository {
        let identity = identity(8478402).build();
        let mut stats = stats(8478402, 20252026, "EDM");
        if realtime {
            stats = stats.realtime(140, 70, 35, 21);
        }
        test_repo_with(identity, stats.build())
    }

    fn row(view: &PlayerSignalsView, id: SignalMetricId) -> &PlayerSignalRow {
        view.rows
            .iter()
            .find(|row| row.id == id)
            .expect("signal row")
    }

    #[test]
    fn l0_player_signals_view_preserves_signal_descriptors_and_values() {
        let repo = signal_player(true);
        let player = repo
            .view(PlayerId(8478402), Season(20252026), SeasonType::Regular)
            .expect("player view");
        let view =
            PlayerSignalsView::from_player(PlayerSignalsView::context_for_player(&player), &player);

        assert_eq!(view.player_name, "Connor McDavid");
        assert_eq!(view.team, "EDM");
        assert_eq!(view.position, "C");
        assert_eq!(view.games_played, 70);
        assert_eq!(view.rows.len(), SignalMetricId::all().len());

        let physical = row(&view, SignalMetricId::PhysicalEngagementRate);
        assert_eq!(physical.cli_key, "physical-engagement-rate");
        assert_eq!(physical.short_label, "Phys/60");
        assert_eq!(physical.evidence_tier, SignalEvidenceTier::Full);
        assert_eq!(physical.value, Some(9.0));
        assert!(physical.limitations.contains("scorer bias"));

        let puck_management = row(&view, SignalMetricId::PuckManagementDifferential);
        assert_eq!(puck_management.polarity, SignalPolarity::HigherIsBetter);
        assert_eq!(puck_management.value, Some(0.6));

        let penalty_drag = row(&view, SignalMetricId::PenaltyDragRate);
        assert_eq!(penalty_drag.polarity, SignalPolarity::LowerIsBetter);
        assert!(penalty_drag.value.unwrap() > 0.0);
    }

    #[test]
    fn l0_player_signals_view_preserves_unavailable_evidence_without_zero_fill() {
        let repo = signal_player(false);
        let player = repo
            .view(PlayerId(8478402), Season(20252026), SeasonType::Regular)
            .expect("player view");
        let view =
            PlayerSignalsView::from_player(PlayerSignalsView::context_for_player(&player), &player);

        let physical = row(&view, SignalMetricId::PhysicalEngagementRate);
        assert_eq!(physical.value, None);
        assert_eq!(physical.evidence_tier, SignalEvidenceTier::Partial);
        assert_eq!(physical.missing_inputs, vec![SignalInput::Realtime]);

        let puck_management = row(&view, SignalMetricId::PuckManagementDifferential);
        assert_eq!(puck_management.value, None);
        assert_eq!(puck_management.missing_inputs, vec![SignalInput::Realtime]);

        let penalty_drag = row(&view, SignalMetricId::PenaltyDragRate);
        assert!(penalty_drag.value.is_some());
        assert_eq!(penalty_drag.missing_inputs, Vec::<SignalInput>::new());
        assert!(view.non_claims[0].contains("Not a prediction"));
        assert!(view.disclosures[1].contains("not zero value truth"));
        assert_eq!(view.source_authority.coverage_state, "descriptive_derived");
        assert!(view
            .source_authority
            .covered_metrics
            .contains(&"physical_engagement_rate".to_string()));
        assert!(view
            .source_authority
            .blocked_claims
            .contains(&"deployment_recommendation".to_string()));
        assert!(view
            .source_authority
            .limitations
            .contains(&"missing_inputs_render_unavailable_not_zero".to_string()));
    }
}
