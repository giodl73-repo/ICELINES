pub use icelines_query_contract::rinkcraft_profile::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{identity::PlayerId, model::{Position, Season}, season_stats::SeasonType, stats_catalog::StatId, stats_repository::StatsRepository};
    use crate::{
        fixtures,
        season_stats::{GoalieSeasonStats, RealtimeStats, StatTotals, TeamStint},
    };

    fn repo_row(repo: &mut StatsRepository, season: Season, gp: u32, goals: u32, shots: u32) {
        let mut row = fixtures::stats(1, season.0, "AAA").build();
        row.totals = StatTotals {
            gp,
            goals,
            points: goals,
            shots,
            ..Default::default()
        };
        row.team_stints = vec![TeamStint {
            team: crate::model::TeamAbbr("AAA".into()),
            started: None,
            ended: None,
            gp,
            goals,
            assists: 0,
            points: goals,
            goalie: None,
        }];
        row.realtime = None;
        row.advanced = None;
        row.time_on_ice = None;
        row.goals_for_against = None;
        repo.upsert_stats(row).unwrap();
    }
    fn request() -> RinkcraftProfileRequest {
        RinkcraftProfileRequest {
            player_id: PlayerId(1),
            season_type: SeasonType::Regular,
            first_season: None,
            last_season: None,
        }
    }
    fn metric(profile: &RinkcraftStatProfile, stat: StatId) -> &ProfileMetric {
        profile
            .summary
            .iter()
            .find(|m| m.key == stat.cli_key())
            .unwrap()
    }
    fn repo() -> StatsRepository {
        let mut r = StatsRepository::with_lru_cap(80);
        r.upsert_identity(
            fixtures::identity(1)
                .name("Test Skater", "test skater")
                .build(),
        )
        .unwrap();
        r
    }

    #[test]
    fn rinkcraft_profile_recomposes_shooting_percentage_and_keeps_missing_optional_reports() {
        let mut r = repo();
        let y = Season(crate::CURRENT_SEASON);
        repo_row(&mut r, y, 10, 5, 10);
        repo_row(&mut r, Season(y.0 - 10001), 80, 10, 100);
        let p = build_rinkcraft_stat_profile(&r, request()).unwrap();
        assert!((metric(&p, StatId::ShootingPct).value.unwrap() - 15.0 / 110.0).abs() < 1e-12);
        assert_eq!(metric(&p, StatId::Goals).value, Some(15.0));
        assert_eq!(metric(&p, StatId::Hits).value, None);
        assert_eq!(p.latest_available.unwrap().season, y);
    }
    #[test]
    fn rinkcraft_profile_excludes_playoffs_and_marks_unloaded_seasons() {
        let mut r = repo();
        let y = Season(crate::CURRENT_SEASON);
        repo_row(&mut r, y, 10, 3, 30);
        let mut playoff = fixtures::stats(1, y.0, "AAA").build();
        playoff.season_type = SeasonType::Playoff;
        r.upsert_stats(playoff).unwrap();
        let p = build_rinkcraft_stat_profile(
            &r,
            RinkcraftProfileRequest {
                first_season: Some(Season(y.0 - 10001)),
                last_season: Some(y),
                ..request()
            },
        )
        .unwrap();
        assert_eq!(metric(&p, StatId::Goals).value, Some(3.0));
        assert_eq!(
            p.absent_seasons_in_requested_range,
            vec![Season(y.0 - 10001)]
        );
        assert_eq!(p.timeline.len(), 1);
    }

    #[test]
    fn rinkcraft_profile_time_rates_use_ice_time_and_report_numeric_changes_only() {
        use crate::season_stats::TimeOnIceStats;
        let mut r = repo();
        let y = Season(crate::CURRENT_SEASON);
        for (season, gp, hits) in [(Season(y.0 - 10001), 1, 10), (y, 100, 20)] {
            repo_row(&mut r, season, gp, 0, 0);
            let mut row = r
                .season(PlayerId(1), season, SeasonType::Regular)
                .unwrap()
                .clone();
            row.realtime = Some(RealtimeStats {
                hits,
                ..Default::default()
            });
            row.time_on_ice = Some(TimeOnIceStats {
                time_on_ice_sec: 3600,
                ..Default::default()
            });
            r.upsert_stats(row).unwrap();
        }
        let p = build_rinkcraft_stat_profile(&r, request()).unwrap();
        assert_eq!(metric(&p, StatId::HitsPer60).value, Some(15.0));
        assert!(
            (metric(&p, StatId::TotalToiPerGame).value.unwrap() - 7200.0 / 101.0).abs() < 1e-12
        );
        assert_eq!(
            metric(&p, StatId::HitsPer60)
                .ratio
                .as_ref()
                .unwrap()
                .denominator,
            7200.0
        );
        assert!(p.changes[0].consecutive);
        assert_eq!(
            p.changes[0]
                .metrics
                .iter()
                .find(|m| m.key == StatId::Hits.cli_key())
                .unwrap()
                .difference,
            Some(10.0)
        );
        assert!(p
            .unmeasured_dimensions
            .iter()
            .any(|s| s.contains("system_assignment")));
    }
    #[test]
    fn rinkcraft_profile_does_not_fill_missing_season_or_average_model_rates() {
        let mut r = repo();
        let y = Season(crate::CURRENT_SEASON);
        repo_row(&mut r, y, 10, 0, 0);
        repo_row(&mut r, Season(y.0 - 10001), 20, 0, 0);
        let mut row = r
            .view(PlayerId(1), y, SeasonType::Regular)
            .unwrap()
            .stats
            .clone();
        row.realtime = Some(RealtimeStats {
            hits: 0,
            ..Default::default()
        });
        r.upsert_stats(row).unwrap();
        let p = build_rinkcraft_stat_profile(&r, request()).unwrap();
        assert_eq!(
            metric(&p, StatId::Hits).status,
            ProfileMetricStatus::IncompleteCoverage
        );
        assert_eq!(metric(&p, StatId::Hits).value, None);
        assert_eq!(metric(&p, StatId::ShootingPct).value, None);
        assert_eq!(
            metric(&p, StatId::IxgPer60).status,
            ProfileMetricStatus::AggregationUnsupported
        );
    }
    #[test]
    fn rinkcraft_profile_goalie_save_percentage_uses_shots_not_games() {
        let mut r = repo();
        let y = Season(crate::CURRENT_SEASON);
        for (season, gp, saves, shots) in [(y, 2, 9, 10), (Season(y.0 - 10001), 1, 80, 100)] {
            let mut row = fixtures::stats(1, season.0, "AAA").build();
            row.position = Position::Goalie;
            row.goalie = Some(GoalieSeasonStats {
                saves,
                shots_against: shots,
                goals_against: shots - saves,
                ..Default::default()
            });
            row.totals.gp = gp;
            row.team_stints[0].gp = gp;
            r.upsert_stats(row).unwrap();
        }
        let p = build_rinkcraft_stat_profile(&r, request()).unwrap();
        assert!((metric(&p, StatId::SavePct).value.unwrap() - 89.0 / 110.0).abs() < 1e-12);
        assert_eq!(
            metric(&p, StatId::Goals).status,
            ProfileMetricStatus::NotApplicable
        );
    }

    #[test]
    fn rinkcraft_profile_reading_guide_is_additive_to_legacy_records() {
        let mut r = repo();
        repo_row(&mut r, Season(crate::CURRENT_SEASON), 10, 2, 3);
        let p = build_rinkcraft_stat_profile(&r, request()).unwrap();
        assert!(!p.evidence_guide.is_empty());
        let mut legacy = serde_json::to_value(&p).unwrap();
        legacy.as_object_mut().unwrap().remove("evidence_guide");
        let restored: RinkcraftStatProfile = serde_json::from_value(legacy).unwrap();
        assert!(restored.evidence_guide.is_empty());
        assert_eq!(restored.summary, p.summary);
        assert_eq!(restored.timeline, p.timeline);
        assert_eq!(restored.character_sheet, p.character_sheet);
        assert_eq!(restored.attribute_seasons, p.attribute_seasons);
    }
    #[test]
    fn rinkcraft_profile_empty_unknown_and_reversed_windows_are_explicit() {
        let r = repo();
        let y = Season(crate::CURRENT_SEASON);
        assert!(build_rinkcraft_stat_profile(&r, request())
            .unwrap()
            .latest_available
            .is_none());
        assert_eq!(
            build_rinkcraft_stat_profile(
                &r,
                RinkcraftProfileRequest {
                    player_id: PlayerId(2),
                    ..request()
                }
            )
            .unwrap_err(),
            RinkcraftProfileError::UnknownPlayer(PlayerId(2))
        );
        assert_eq!(
            build_rinkcraft_stat_profile(
                &r,
                RinkcraftProfileRequest {
                    first_season: Some(y),
                    last_season: Some(Season(y.0 - 10001)),
                    ..request()
                }
            )
            .unwrap_err(),
            RinkcraftProfileError::ReversedWindow
        );
    }
}
