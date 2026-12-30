pub use icelines_query_contract::cross_team::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::model::{Position, Season};
    use crate::season_stats::SeasonType;
    use crate::stats_repository::StatsRepository;

    #[test]
    fn l0_web_fit_class_css_mapping_uses_semantic_fit_tokens() {
        assert_eq!(WebFitClass::Elite.css_class(), "fit-elite");
        assert_eq!(WebFitClass::Solid.css_class(), "fit-solid");
        assert_eq!(WebFitClass::Buried.css_class(), "fit-buried");
        assert_eq!(WebFitClass::Stretch.css_class(), "fit-stretch");
    }

    fn build_pool(seeds: &[(u32, &str, &str, Position, f64)]) -> StatsRepository {
        let mut r = StatsRepository::new();
        for &(id, name, team, pos, pace) in seeds {
            let normalized = crate::name::normalize_name(name);
            let identity = fixtures::identity(id).name(name, &normalized).build();
            let mut stats = fixtures::stats(id, 20242025, team).position(pos).build();
            if let Some(ref mut ps) = stats.totals.pace_score {
                ps.pace_82 = pace;
            }
            r.upsert_identity(identity).unwrap();
            r.upsert_stats(stats).unwrap();
        }
        r
    }

    fn metrics_for(seeds: &[(u32, &str, &str, Position, f64)]) -> Vec<CrossTeamMetrics> {
        let repo = build_pool(seeds);
        let views: Vec<_> = repo
            .skaters(Season(20242025), SeasonType::Regular)
            .collect();
        compute_all_views(&views)
    }

    #[test]
    fn l0_cross_team_rank_1_on_own_team() {
        // Top player on SEA should be rank 1 on their own team
        let metrics = metrics_for(&[
            (1, "Elite", "SEA", Position::Center, 140.0),
            (2, "Mid", "SEA", Position::Center, 70.0),
            (3, "Depth", "SEA", Position::Center, 40.0),
        ]);
        let elite = metrics.iter().find(|m| m.avg_other_line < 2.0).unwrap();
        assert_eq!(elite.own_line, 1, "top player must be rank 1 on own team");
    }

    #[test]
    fn l0_cross_team_buried_detection() {
        // "Buried" is 3rd C on EDM (behind two elite players) but would be
        // #1 C on all other teams which have only weak/no centers.
        let metrics = metrics_for(&[
            (1, "Star", "EDM", Position::Center, 140.0),
            (2, "Good", "EDM", Position::Center, 120.0),
            (3, "Buried", "EDM", Position::Center, 110.0),
            (4, "SEA-C1", "SEA", Position::Center, 40.0),
            (5, "NYR-C1", "NYR", Position::Center, 38.0),
            (6, "TOR-C1", "TOR", Position::Center, 35.0),
        ]);
        let buried = metrics.iter().find(|m| m.own_line == 3).unwrap();
        assert!(
            buried.delta > 0.75,
            "delta={}, expected > 0.75",
            buried.delta
        );
        assert_eq!(buried.web_fit_class(), WebFitClass::Buried);
    }

    #[test]
    fn l0_web_fit_class_thresholds() {
        let m = |own: u8, avg: f32| CrossTeamMetrics {
            player_nhl_id: None,
            own_line: own,
            avg_other_line: avg,
            delta: own as f32 - avg,
        };
        // own=1, avg=1.3 → delta=-0.3, avg ≤ 1+0.5=1.5 → Elite
        assert_eq!(m(1, 1.3).web_fit_class(), WebFitClass::Elite);
        // own=1, avg=1.8 → avg ≤ 1+1.25=2.25 → Solid
        assert_eq!(m(1, 1.8).web_fit_class(), WebFitClass::Solid);
        // own=1, avg=2.5 → avg > 2.25 → Stretch
        assert_eq!(m(1, 2.5).web_fit_class(), WebFitClass::Stretch);
        // own=3, avg=1.5 → delta=1.5 > 0.75 → Buried
        assert_eq!(m(3, 1.5).web_fit_class(), WebFitClass::Buried);
    }

    // ── Hart.6.6 — type-homogeneity guards ──────────────────────────────────

    /// Empty slice is vacuously homogeneous — no panic.
    #[test]
    fn l0_hart6_6_compute_all_views_empty_slice_does_not_panic() {
        let views: Vec<crate::stats_repository::PlayerView<'_>> = Vec::new();
        let m = compute_all_views(&views);
        assert!(m.is_empty());
    }

    /// Single-window slice (all Regular) passes the guard.
    #[test]
    fn l0_hart6_6_compute_all_views_homogeneous_regular_succeeds() {
        let metrics = metrics_for(&[
            (1, "Top SEA", "SEA", Position::Center, 100.0),
            (2, "Top BOS", "BOS", Position::Center, 95.0),
        ]);
        assert_eq!(metrics.len(), 2);
    }

    /// Mixed Regular + Playoff slice trips the debug assertion. Test
    /// only fires under debug_assertions (cargo test default); release
    /// builds skip the check entirely per the precondition contract.
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "views must be type-homogeneous")]
    fn l0_hart6_6_compute_all_views_panics_on_mixed_window() {
        let mut r = StatsRepository::new();
        // Player 1: Regular 20242025
        r.upsert_identity(fixtures::identity(1).name("A", "a").build())
            .unwrap();
        r.upsert_stats(
            fixtures::stats(1, 20242025, "EDM")
                .position(Position::Center)
                .build(),
        )
        .unwrap();
        // Player 2: Playoff 20242025 — same season, different type.
        r.upsert_identity(fixtures::identity(2).name("B", "b").build())
            .unwrap();
        r.upsert_stats(
            fixtures::stats(2, 20242025, "EDM")
                .position(Position::Center)
                .season_type(SeasonType::Playoff)
                .build(),
        )
        .unwrap();

        let mut mixed: Vec<_> = r.skaters(Season(20242025), SeasonType::Regular).collect();
        mixed.extend(r.skaters(Season(20242025), SeasonType::Playoff));
        // Should panic: two windows in one slice.
        let _ = compute_all_views(&mixed);
    }

    /// Same season but two season_types in the slice — separate test
    /// targeting `compute_team_strength_views` to confirm the guard fires
    /// on every entry point that takes a view slice.
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "views must be type-homogeneous")]
    fn l0_hart6_6_compute_team_strength_panics_on_mixed_window() {
        let mut r = StatsRepository::new();
        r.upsert_identity(fixtures::identity(1).name("A", "a").build())
            .unwrap();
        r.upsert_stats(
            fixtures::stats(1, 20242025, "EDM")
                .position(Position::Center)
                .build(),
        )
        .unwrap();
        r.upsert_identity(fixtures::identity(2).name("B", "b").build())
            .unwrap();
        r.upsert_stats(
            fixtures::stats(2, 20242025, "EDM")
                .position(Position::Center)
                .season_type(SeasonType::Playoff)
                .build(),
        )
        .unwrap();

        let mut mixed: Vec<_> = r.skaters(Season(20242025), SeasonType::Regular).collect();
        mixed.extend(r.skaters(Season(20242025), SeasonType::Playoff));
        let _ = compute_team_strength_views(&mixed, ScoringMode::Pace);
    }

    // ── Phase Lindsay L.5.3 — ScoringMode::Custom(StatId) ──────────────

    /// `Custom(StatId)` label delegates to `StatId::short_label`.
    #[test]
    fn l0_lindsay_l5_scoring_mode_custom_label_delegates() {
        let mode = ScoringMode::Custom(crate::stats_catalog::StatId::Goals);
        assert_eq!(mode.label(), "G");
        let mode = ScoringMode::Custom(crate::stats_catalog::StatId::PointsPerGame);
        assert_eq!(mode.label(), "PPG");
    }

    /// `toggle()` from Custom returns to Pace (the safe default).
    /// Pace ↔ Fantasy stays binary.
    #[test]
    fn l0_lindsay_l5_scoring_mode_custom_toggle_returns_to_pace() {
        let custom = ScoringMode::Custom(crate::stats_catalog::StatId::Hits);
        assert_eq!(custom.toggle(), ScoringMode::Pace);
        // Binary toggle unchanged.
        assert_eq!(ScoringMode::Pace.toggle(), ScoringMode::Fantasy);
        assert_eq!(ScoringMode::Fantasy.toggle(), ScoringMode::Pace);
    }

    /// `compute_team_strength_views` with Custom mode reads the named
    /// StatId. None → 0.0 fallback (parity with Pace's `unwrap_or(0.0)`
    /// at the same call site).
    #[test]
    fn l0_lindsay_l5_scoring_mode_custom_team_strength_runs() {
        let mut r = StatsRepository::new();
        r.upsert_identity(fixtures::identity(1).name("A", "a").build())
            .unwrap();
        r.upsert_stats(
            fixtures::stats(1, 20242025, "EDM")
                .position(Position::Center)
                .build(),
        )
        .unwrap();
        let views: Vec<_> = r.skaters(Season(20242025), SeasonType::Regular).collect();
        // Should not panic, should not be empty.
        let result = compute_team_strength_views(
            &views,
            ScoringMode::Custom(crate::stats_catalog::StatId::Goals),
        );
        assert!(
            !result.is_empty(),
            "Custom-mode team strength must produce results"
        );
    }
}
