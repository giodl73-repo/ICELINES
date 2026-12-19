//! Compatibility imports for the shared signal metrics.

pub use icelines_query_contract::signal_metrics::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MIN_GP;
    use crate::fixtures::{identity, stats};
    use crate::stats_repository::PlayerView;

    fn signal_view() -> (
        crate::identity::PlayerIdentity,
        crate::season_stats::SeasonStats,
    ) {
        let identity = identity(8478402).build();
        let stats = stats(8478402, 20252026, "EDM")
            .realtime(140, 70, 35, 21)
            .build();
        (identity, stats)
    }

    fn view<'a>(
        identity: &'a crate::identity::PlayerIdentity,
        stats: &'a crate::season_stats::SeasonStats,
    ) -> PlayerView<'a> {
        PlayerView {
            identity,
            stats,
            contract: None,
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "actual={actual} expected={expected}"
        );
    }

    #[test]
    fn l0_signal_metrics_have_stable_descriptors_and_sort_polarity() {
        let all = SignalMetricId::all();
        assert_eq!(
            all,
            &[
                SignalMetricId::PhysicalEngagementRate,
                SignalMetricId::PuckManagementDifferential,
                SignalMetricId::PenaltyDragRate
            ]
        );

        let physical = SignalMetricId::PhysicalEngagementRate.descriptor();
        assert_eq!(physical.cli_key, "physical-engagement-rate");
        assert_eq!(physical.polarity, SignalPolarity::Neutral);
        assert!(physical.limitations.contains("scorer bias"));

        let puck_management = SignalMetricId::PuckManagementDifferential.descriptor();
        assert_eq!(puck_management.polarity, SignalPolarity::HigherIsBetter);
        assert!(puck_management.limitations.contains("scorer-dependent"));

        let penalty_drag = SignalMetricId::PenaltyDragRate.descriptor();
        assert_eq!(penalty_drag.polarity, SignalPolarity::LowerIsBetter);
        assert!(penalty_drag.limitations.contains("coincidental penalties"));
    }

    #[test]
    fn l0_signal_metrics_compute_from_existing_realtime_and_toi_inputs() {
        let (identity, stats) = signal_view();
        let view = view(&identity, &stats);

        assert_close(
            SignalMetricId::PhysicalEngagementRate.read(&view).unwrap(),
            9.0,
        );
        assert_close(
            SignalMetricId::PuckManagementDifferential
                .read(&view)
                .unwrap(),
            0.6,
        );
        assert_close(
            SignalMetricId::PenaltyDragRate.read(&view).unwrap(),
            20.0 * 3600.0 / (70.0 * 20.0 * 60.0),
        );
    }

    #[test]
    fn l0_signal_metrics_do_not_zero_fill_missing_realtime() {
        let identity = identity(8478402).build();
        let stats = stats(8478402, 20252026, "EDM").build();
        let view = view(&identity, &stats);

        assert_eq!(SignalMetricId::PhysicalEngagementRate.read(&view), None);
        assert_eq!(SignalMetricId::PuckManagementDifferential.read(&view), None);
        assert!(SignalMetricId::PenaltyDragRate.read(&view).is_some());

        let evidence = SignalMetricId::PhysicalEngagementRate.evidence(&view);
        assert_eq!(evidence.tier, SignalEvidenceTier::Partial);
        assert_eq!(evidence.missing_inputs, vec![SignalInput::Realtime]);
    }

    #[test]
    fn l0_signal_metrics_refuse_missing_ice_time_and_small_samples() {
        let (identity, mut stats) = signal_view();
        stats.totals.toi_per_game_sec = None;
        let missing_toi_view = view(&identity, &stats);
        assert_eq!(
            SignalMetricId::PenaltyDragRate.read(&missing_toi_view),
            None
        );
        assert_eq!(
            SignalMetricId::PenaltyDragRate
                .evidence(&missing_toi_view)
                .missing_inputs,
            vec![SignalInput::IceTime]
        );

        let (identity, mut stats) = signal_view();
        stats.totals.gp = MIN_GP - 1;
        let small_sample_view = view(&identity, &stats);
        assert_eq!(
            SignalMetricId::PhysicalEngagementRate.read(&small_sample_view),
            None
        );
        assert_eq!(
            SignalMetricId::PhysicalEngagementRate
                .evidence(&small_sample_view)
                .missing_inputs,
            vec![SignalInput::SampleSize]
        );
    }

    #[test]
    fn l0_signal_metrics_preserve_ordering_contracts() {
        let (identity, mut stats) = signal_view();
        let baseline = SignalMetricId::PuckManagementDifferential
            .read(&view(&identity, &stats))
            .unwrap();

        stats.realtime.as_mut().unwrap().takeaways += 14;
        let improved = SignalMetricId::PuckManagementDifferential
            .read(&view(&identity, &stats))
            .unwrap();
        assert!(improved > baseline);

        let (identity, mut stats) = signal_view();
        let baseline = SignalMetricId::PenaltyDragRate
            .read(&view(&identity, &stats))
            .unwrap();
        stats.totals.pim += 20;
        let worse = SignalMetricId::PenaltyDragRate
            .read(&view(&identity, &stats))
            .unwrap();
        assert!(worse > baseline);
        assert_eq!(
            SignalMetricId::PenaltyDragRate.descriptor().polarity,
            SignalPolarity::LowerIsBetter
        );
    }
}
