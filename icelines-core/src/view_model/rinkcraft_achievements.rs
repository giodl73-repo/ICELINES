pub use icelines_query_contract::rinkcraft_achievements::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    fn input() -> Input {
        Input {
            season: 20242025,
            source_urls: vec![],
            source_sha256: "test".into(),
            players: (1..=40)
                .map(|n| PlayerInput {
                    player_id: n,
                    name: format!("Example {n}"),
                    group: "Forwards".into(),
                    games: 40,
                    counts: BTreeMap::from([
                        ("hits".into(), n as f64),
                        ("blocks".into(), n as f64),
                        ("points".into(), n as f64),
                    ]),
                })
                .collect(),
        }
    }
    #[test]
    fn canonical_scope_and_incoherent_pp_counts_reject() {
        use crate::{
            fixtures, identity::PlayerId, model::Season, season_stats::SeasonType,
            stats_repository::StatsRepository,
        };
        let mut repo = StatsRepository::with_lru_cap(2);
        repo.upsert_identity(fixtures::identity(1).build()).unwrap();
        let mut row = fixtures::stats(1, 20242025, "AAA").build();
        row.totals.pp_points = 0;
        row.totals.pp_goals = 1;
        repo.upsert_stats(row).unwrap();
        assert!(from_league(
            vec![repo
                .view(PlayerId(1), Season(20242025), SeasonType::Regular)
                .unwrap()],
            20242025,
            1
        )
        .is_err());
        assert!(from_league(
            vec![repo
                .view(PlayerId(1), Season(20242025), SeasonType::Regular)
                .unwrap()],
            20252026,
            1
        )
        .is_err());
    }
    #[test]
    fn conjunctions_tiers_and_three_stat_rules() {
        let c = evaluate(&input(), &default_rules()).unwrap();
        let p = c.profiles.last().unwrap();
        let f = p.feats.iter().find(|f| f.id == "triple-threat").unwrap();
        assert_eq!(f.tier.as_deref(), Some("Gold"));
        assert_eq!(f.matched, 3);
        assert!(f.conditions.iter().all(|c| c.percentile == Some(98.75)));
    }
    #[test]
    fn missing_is_not_zero_and_one_condition_cannot_carry_the_badge() {
        let mut i = input();
        i.players[39].counts.remove("blocks");
        let c = evaluate(&i, &default_rules()).unwrap();
        assert_eq!(
            c.profiles[39]
                .feats
                .iter()
                .find(|f| f.id == "shot-shield")
                .unwrap()
                .state,
            "unavailable"
        );
        i.players[39].counts.insert("blocks".into(), 0.);
        let c = evaluate(&i, &default_rules()).unwrap();
        let f = c.profiles[39]
            .feats
            .iter()
            .find(|f| f.id == "shot-shield")
            .unwrap();
        assert_eq!(f.state, "not_earned");
        assert_eq!(f.matched, 1);
    }
    #[test]
    fn eligibility_ties_and_rule_validation() {
        let mut i = input();
        i.players[0].games = 1;
        let c = evaluate(&i, &default_rules()).unwrap();
        assert!(c.profiles[0].feats.iter().all(|f| f.state == "ineligible"));
        for p in &mut i.players {
            p.games = 40;
            p.counts.insert("hits".into(), 1.);
        }
        let c = evaluate(&i, &default_rules()).unwrap();
        assert_eq!(c.profiles[39].feats[0].conditions[0].percentile, Some(50.));
        let mut r = default_rules();
        let repeated = r[0].metrics[0].clone();
        r[0].metrics.push(repeated);
        assert!(evaluate(&i, &r).is_err());
    }
}
