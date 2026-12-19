pub use icelines_query_contract::rinkcraft_attribute_assessment::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{identity::PlayerId, model::{Position, Season}, season_stats::SeasonType};
    use crate::{fixtures, stats_repository::StatsRepository};
    fn repo() -> StatsRepository {
        let mut r = StatsRepository::with_lru_cap(4);
        for id in 1..=25 {
            r.upsert_identity(fixtures::identity(id).build()).unwrap();
            let mut row = fixtures::stats(id, 20252026, "AAA").build();
            row.position = Position::Defense;
            row.totals.gp = 10;
            row.totals.shots = id * 10;
            row.totals.goals = 0;
            row.realtime = None;
            r.upsert_stats(row).unwrap();
        }
        r
    }
    #[test]
    fn descriptive_bands_use_rates_ties_zeros_and_missingness() {
        let r = repo();
        let s = build_attribute_season(
            PlayerId(25),
            Season(20252026),
            SeasonType::Regular,
            r.read_league(Season(20252026), SeasonType::Regular)
                .collect(),
        )
        .unwrap();
        let a = &s.attributes[0];
        assert_eq!(a.value, Some(25.0));
        assert_eq!(a.percentile, Some(98.0));
        assert_eq!(a.band, Some(5));
        assert_eq!(s.attributes[2].value, Some(0.0));
        assert_eq!(s.attributes[2].percentile, Some(50.0));
        assert_eq!(s.attributes[2].band, Some(3));
        assert_eq!(s.attributes[3].value, None);
        assert_eq!(s.attributes[3].band, None);
        assert_eq!(a.reference_sha256.len(), 64);
    }
    #[test]
    fn insufficient_exposure_small_reference_and_duplicate_ids_are_explicit() {
        let mut r = repo();
        let mut row = r
            .season(PlayerId(25), Season(20252026), SeasonType::Regular)
            .unwrap()
            .clone();
        row.totals.gp = 1;
        r.upsert_stats(row).unwrap();
        let s = build_attribute_season(
            PlayerId(25),
            Season(20252026),
            SeasonType::Regular,
            r.read_league(Season(20252026), SeasonType::Regular)
                .collect(),
        )
        .unwrap();
        assert_eq!(s.attributes[0].state, "insufficient_exposure");
        assert_eq!(s.attributes[0].band, None);
        let views = r
            .read_league(Season(20252026), SeasonType::Regular)
            // Player 25 was made ineligible above; hash iteration order must not
            // decide whether this two-eligible-peer duplicate fixture has one.
            .filter(|view| view.id() != PlayerId(25))
            .take(2)
            .collect::<Vec<_>>();
        let pid = views[0].id();
        let mut duplicate = views.clone();
        duplicate.extend(views);
        let small =
            build_attribute_season(pid, Season(20252026), SeasonType::Regular, duplicate).unwrap();
        assert_eq!(small.eligible_peers, 2);
        assert_eq!(small.attributes[0].state, "insufficient_reference");
        assert!(build_attribute_season(
            pid,
            Season(20252026),
            SeasonType::Playoff,
            r.read_league(Season(20252026), SeasonType::Regular)
                .collect()
        )
        .is_none());
    }

    #[test]
    fn rates_use_actual_games_and_forward_cohorts_do_not_change_defense_ranks() {
        let mut r = repo();
        let mut row = r
            .season(PlayerId(2), Season(20252026), SeasonType::Regular)
            .unwrap()
            .clone();
        row.totals.gp = 20;
        row.totals.shots = 20;
        r.upsert_stats(row).unwrap();
        for id in 101..=130 {
            r.upsert_identity(fixtures::identity(id).build()).unwrap();
            let mut row = fixtures::stats(id, 20252026, "AAA").build();
            row.position = Position::Center;
            row.totals.gp = 10;
            row.totals.shots = 1000;
            r.upsert_stats(row).unwrap();
        }
        let s = build_attribute_season(
            PlayerId(1),
            Season(20252026),
            SeasonType::Regular,
            r.read_league(Season(20252026), SeasonType::Regular)
                .collect(),
        )
        .unwrap();
        assert_eq!(s.eligible_peers, 25);
        assert_eq!(s.attributes[0].value, Some(1.0));
        assert_eq!(s.attributes[0].percentile, Some(4.0));
    }

    #[test]
    fn goalies_have_separate_workload_and_outcome_attributes() {
        let mut r = repo();
        for id in 101..=110 {
            r.upsert_identity(fixtures::identity(id).build()).unwrap();
            let mut row = fixtures::goalie_mid_playoff_trade_default(id, 20252026).build();
            row.season_type = SeasonType::Regular;
            row.totals.gp = 10;
            r.upsert_stats(row).unwrap();
        }
        let s = build_attribute_season(
            PlayerId(101),
            Season(20252026),
            SeasonType::Regular,
            r.read_league(Season(20252026), SeasonType::Regular)
                .collect(),
        )
        .unwrap();
        assert_eq!(s.group, "Goalies");
        assert_eq!(s.eligible_peers, 10);
        assert_eq!(s.attributes.len(), 3);
        assert_eq!(s.attributes[0].key, "save-outcome");
        assert_eq!(s.attributes[0].band, Some(3));
        assert_eq!(s.attributes[1].value, Some(28.0));
    }
}
