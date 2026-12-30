//! Public imports for the shared stat catalog.

pub use icelines_query_contract::stats_catalog::*;
pub use icelines_source_contract::Tier1Row;

#[cfg(test)]
use crate::stats_repository::PlayerView;

#[cfg(test)]
mod tests {
    use super::*;

    // ── Phase Reports — StatId::report_source mapping ────────────────────

    /// Every Tier-1 report kind that the Reports overlay can toggle has
    /// at least one `StatId` whose `report_source()` returns it. If the
    /// mapping ever drifts (e.g. SkaterRealtime is removed but no Hits
    /// re-categorization), this test fires.
    #[test]
    fn l0_reports_each_toggleable_report_owns_at_least_one_stat() {
        use ReportKind::*;
        for kind in [
            SkaterRealtime,
            SkaterTimeOnIce,
            SkaterGoalsForAgainst,
            GoalieAdvanced,
            GoalieSavesByStrength,
        ] {
            let count = StatId::all()
                .iter()
                .filter(|s| s.report_source() == Some(kind))
                .count();
            assert!(
                count > 0,
                "ReportKind::{kind:?} owns 0 StatIds — mapping drift in StatId::report_source"
            );
        }
    }

    /// Sanity-check the canonical mappings: Hits → SkaterRealtime,
    /// EvGoalsFor → SkaterGoalsForAgainst, EvSavePct → GoalieSavesByStrength,
    /// QualityStarts → GoalieAdvanced, PpToi → SkaterTimeOnIce.
    #[test]
    fn l0_reports_canonical_stat_to_report_mappings() {
        use ReportKind::*;
        assert_eq!(StatId::Hits.report_source(), Some(SkaterRealtime));
        assert_eq!(StatId::BlockedShots.report_source(), Some(SkaterRealtime));
        assert_eq!(StatId::PpToi.report_source(), Some(SkaterTimeOnIce));
        assert_eq!(
            StatId::EvGoalsFor.report_source(),
            Some(SkaterGoalsForAgainst)
        );
        assert_eq!(
            StatId::EvSavePct.report_source(),
            Some(GoalieSavesByStrength)
        );
        assert_eq!(StatId::QualityStarts.report_source(), Some(GoalieAdvanced));
    }

    /// Core stats (always available from summary or computed) return
    /// `None` — they're not gated behind any toggle.
    #[test]
    fn l0_reports_core_stats_have_no_report_source() {
        // Summary skater stats
        assert_eq!(StatId::Goals.report_source(), None);
        assert_eq!(StatId::Assists.report_source(), None);
        assert_eq!(StatId::Points.report_source(), None);
        assert_eq!(StatId::PlusMinus.report_source(), None);
        assert_eq!(StatId::Pim.report_source(), None);
        assert_eq!(StatId::FaceoffWinPct.report_source(), None);
        // Summary-derived TOI per game
        assert_eq!(StatId::TotalToiPerGame.report_source(), None);
        // Goalie summary
        assert_eq!(StatId::Wins.report_source(), None);
        assert_eq!(StatId::SavePct.report_source(), None);
        assert_eq!(StatId::Gaa.report_source(), None);
        // Derived
        assert_eq!(StatId::Pace82.report_source(), None);
        assert_eq!(StatId::PointsPerGame.report_source(), None);
    }

    /// Possession + xG stats are Tier-2 / MoneyPuck — not gated by the
    /// overlay toggles (they're on-demand fetched, not bundled).
    #[test]
    fn l0_reports_tier2_and_moneypuck_stats_return_none() {
        assert_eq!(StatId::SatPct.report_source(), None);
        assert_eq!(StatId::IxG.report_source(), None);
        assert_eq!(StatId::OnIceXgFor.report_source(), None);
        assert_eq!(StatId::GoalieXgAgainst.report_source(), None);
        assert_eq!(StatId::GoalsSavedAboveExpected.report_source(), None);
    }

    /// Pin: `ReportKind::all().len()` matches the documented inventory.
    /// 9 Tier-1 + 14 Tier-2 = 23 working endpoints. Matches the spec
    /// §"Endpoint inventory" and the probe artifact.
    #[test]
    fn l0_lindsay_report_kind_count_matches_inventory() {
        assert_eq!(ReportKind::all().len(), 23);
        let tier1: Vec<_> = ReportKind::all()
            .iter()
            .filter(|k| matches!(k.tier(), Tier::Tier1))
            .collect();
        let tier2: Vec<_> = ReportKind::all()
            .iter()
            .filter(|k| matches!(k.tier(), Tier::Tier2))
            .collect();
        assert_eq!(tier1.len(), 9, "9 Tier-1 reports per spec inventory");
        assert_eq!(tier2.len(), 14, "14 Tier-2 reports per spec inventory");
    }

    /// Pin: serde shape is camelCase. JSON keys in
    /// `ChunkedManifest.reports` (L.1.2) and Tier-2 cache keys
    /// (L.1.4 / L.6) round-trip through this representation.
    #[test]
    fn l0_lindsay_report_kind_serde_camel_case() {
        assert_eq!(
            serde_json::to_string(&ReportKind::SkaterTimeOnIce).unwrap(),
            "\"skaterTimeOnIce\"",
        );
        assert_eq!(
            serde_json::to_string(&ReportKind::GoalieSavesByStrength).unwrap(),
            "\"goalieSavesByStrength\"",
        );
        let back: ReportKind = serde_json::from_str("\"skaterGoalsForAgainst\"").unwrap();
        assert_eq!(back, ReportKind::SkaterGoalsForAgainst);
    }

    /// Pin: every endpoint in the probe artifact has a matching `url_path`.
    /// If anyone reorders the variants or renames a path, every snapshot
    /// reading that report kind would break — this test catches the slip
    /// before it ships.
    #[test]
    fn l0_lindsay_url_path_matches_probe_inventory() {
        // Tier-1 sample.
        assert_eq!(ReportKind::SkaterSummary.url_path(), "skater/summary");
        assert_eq!(ReportKind::SkaterTimeOnIce.url_path(), "skater/timeonice");
        assert_eq!(
            ReportKind::SkaterGoalsForAgainst.url_path(),
            "skater/goalsForAgainst",
        );
        assert_eq!(ReportKind::GoalieBios.url_path(), "goalie/bios");
        assert_eq!(
            ReportKind::GoalieSavesByStrength.url_path(),
            "goalie/savesByStrength",
        );
        // Tier-2 sample.
        assert_eq!(
            ReportKind::SkaterPuckPossessions.url_path(),
            "skater/puckPossessions",
        );
        assert_eq!(
            ReportKind::GoalieStartedVsRelieved.url_path(),
            "goalie/startedVsRelieved",
        );
    }

    /// Pin: `supports(season_type)` returns `true` for both regular and
    /// playoff on every Tier-1 endpoint. Verified by the playoff sanity
    /// probe at `data/api-probe-2026-05-02.txt`.
    #[test]
    fn l0_lindsay_tier1_supports_both_season_types() {
        for kind in ReportKind::all() {
            if !matches!(kind.tier(), Tier::Tier1) {
                continue;
            }
            assert!(
                kind.supports(SeasonType::Regular),
                "{:?} must support Regular",
                kind,
            );
            assert!(
                kind.supports(SeasonType::Playoff),
                "{:?} must support Playoff",
                kind,
            );
        }
    }

    /// Pin: `TIER1_REPORTS` covers every Tier-1 `ReportKind`. If anyone
    /// adds a new Tier-1 variant without adding a `Tier1ReportFile`
    /// row, the loader (L.1.4) silently skips that report. This test
    /// catches the omission.
    #[test]
    fn l0_lindsay_tier1_reports_table_is_exhaustive() {
        let tier1_kinds: Vec<ReportKind> = ReportKind::all()
            .iter()
            .filter(|k| matches!(k.tier(), Tier::Tier1))
            .copied()
            .collect();
        let table_kinds: Vec<ReportKind> = TIER1_REPORTS.iter().map(|r| r.kind).collect();
        assert_eq!(
            tier1_kinds, table_kinds,
            "TIER1_REPORTS table must enumerate every Tier-1 ReportKind \
             in declaration order",
        );
    }

    /// Pin: filenames in `TIER1_REPORTS` are unique. Two reports
    /// pointing at the same file would silently overwrite each other
    /// at write time and load the wrong substruct at read time.
    #[test]
    fn l0_lindsay_tier1_reports_filenames_unique() {
        let mut seen = std::collections::HashSet::new();
        for r in TIER1_REPORTS {
            assert!(
                seen.insert(r.filename),
                "duplicate Tier-1 filename: {}",
                r.filename,
            );
        }
    }

    /// BENCH closeout #2: pin that every variant currently returns
    /// `is_known_working() == true`. The 23 enumerated variants ARE
    /// the working endpoints (verified 2026-05-02 — see
    /// `data/api-probe-2026-05-02.txt`). The 8 documented-broken
    /// endpoints are intentionally NOT enum variants, so no false
    /// can sneak in today. If a future maintainer adds a variant
    /// for a still-broken endpoint, this test catches it: they MUST
    /// either probe-and-fix the endpoint OR set the new arm's return
    /// to `false`. Either path forces explicit acknowledgement.
    #[test]
    fn l0_lindsay_every_report_kind_is_known_working() {
        for kind in ReportKind::all() {
            assert!(
                kind.is_known_working(),
                "ReportKind::{kind:?} must be known-working OR get a \
                 dedicated false-return arm in is_known_working() — \
                 see data/api-probe-2026-05-02.txt for the inventory"
            );
        }
    }

    // ─── L.2.1 — StatId / StatCategory / StatUnit tests ─────────────────────

    /// Pin total stat count. L.2.1 rationalized to 107; L.4.1 added
    /// `Games` (skater GP — KEEL carry-forward) → 108. Per-category
    /// breakdown:
    ///   Scoring 15 (was 14, +Games)
    ///   SpecialTeams 11
    ///   TwoWay 17
    ///   TimeOnIce 12
    ///   OnIceGoals 8
    ///   Possession 15
    ///   Goalie 23
    ///   Derived 7
    /// Total: 108.
    #[test]
    fn l0_lindsay_stat_id_total_count() {
        assert_eq!(
            StatId::all().len(),
            108,
            "catalog total — drift from 108 means a variant added/removed \
             without updating StatId::all() OR a category test below"
        );
    }

    /// Per-category counts.
    /// 15 + 11 + 17 + 12 + 8 + 15 + 23 + 7 = 108.
    #[test]
    fn l0_lindsay_stat_id_per_category_counts() {
        let count_in = |c: StatCategory| -> usize {
            StatId::all().iter().filter(|s| s.category() == c).count()
        };
        assert_eq!(count_in(StatCategory::Identity), 0, "Identity");
        assert_eq!(
            count_in(StatCategory::Scoring),
            15,
            "Scoring (L.4.1 +Games)"
        );
        assert_eq!(
            count_in(StatCategory::SpecialTeams),
            11,
            "SpecialTeams (PpToiPerGame/ShToiPerGame relocated to TimeOnIce)"
        );
        assert_eq!(count_in(StatCategory::TwoWay), 17, "TwoWay");
        assert_eq!(count_in(StatCategory::TimeOnIce), 12, "TimeOnIce");
        assert_eq!(count_in(StatCategory::OnIceGoals), 8, "OnIceGoals");
        assert_eq!(count_in(StatCategory::Possession), 15, "Possession");
        assert_eq!(
            count_in(StatCategory::Goalie),
            23,
            "Goalie (19 base + 4 GSAx)"
        );
        assert_eq!(count_in(StatCategory::Derived), 7, "Derived");
    }

    /// Iteration determinism — `StatId::all()` returns variants in a
    /// stable order across runs (declaration order). UI dropdowns +
    /// site rendering rely on this (AI-05).
    #[test]
    fn l0_lindsay_stat_id_iteration_deterministic() {
        let first_run: Vec<StatId> = StatId::all().to_vec();
        let second_run: Vec<StatId> = StatId::all().to_vec();
        assert_eq!(first_run, second_run);
        // First four should always be the Scoring leaders (post-L.4.1
        // Games is first; Goals/Assists/Points follow).
        assert_eq!(first_run[0], StatId::Games);
        assert_eq!(first_run[1], StatId::Goals);
        assert_eq!(first_run[2], StatId::Assists);
        assert_eq!(first_run[3], StatId::Points);
    }

    /// Every variant has a unique `cli_key()`. Collisions would silently
    /// route `--filter "X>=1"` to whichever `cli_key()` arm was checked
    /// first by `from_cli_key`'s linear scan. Pin uniqueness here.
    /// Catches accidental copy-paste duplicates across the 107 arms.
    #[test]
    fn l0_lindsay_cli_keys_unique_across_catalog() {
        let mut seen = std::collections::HashSet::new();
        for sid in StatId::all() {
            let key = sid.cli_key();
            assert!(
                seen.insert(key),
                "duplicate cli_key {key:?} — collision blocks --filter / \
                 --sort routing for one of the colliding StatIds"
            );
        }
        // Sanity: 108 unique keys (L.4.1 +Games).
        assert_eq!(seen.len(), 108);
    }

    /// `from_cli_key` round-trip: every variant's `cli_key()` parses
    /// back to itself. Catches a typo'd arm in either direction.
    #[test]
    fn l0_lindsay_cli_key_round_trip() {
        for sid in StatId::all() {
            let key = sid.cli_key();
            let back = StatId::from_cli_key(key)
                .unwrap_or_else(|| panic!("from_cli_key({key:?}) returned None"));
            assert_eq!(*sid, back, "round-trip failed for cli_key {key:?}");
        }
    }

    /// `from_cli_key` returns `None` for unknown keys. CLI grammar
    /// (L.2.4) maps this to `FilterParseError::UnknownStat`. Gaps.1
    /// — parse is now case-insensitive (HITS resolves to Hits) and
    /// accepts short aliases (g→goals, gp→games).
    #[test]
    fn l0_lindsay_cli_key_unknown_returns_none() {
        assert_eq!(StatId::from_cli_key("bogus-stat"), None);
        assert_eq!(StatId::from_cli_key(""), None);
        // Gaps.1 — case-insensitive now.
        assert_eq!(StatId::from_cli_key("HITS"), Some(StatId::Hits));
        // Aliases resolve to canonical StatIds.
        assert_eq!(StatId::from_cli_key("g"), Some(StatId::Goals));
        assert_eq!(StatId::from_cli_key("gp"), Some(StatId::Games));
        assert_eq!(StatId::from_cli_key("ppg"), Some(StatId::PointsPerGame));
        assert_eq!(StatId::from_cli_key("blk"), Some(StatId::BlockedShots));
        // Truly unknown still returns None.
        assert_eq!(StatId::from_cli_key("does-not-exist"), None);
    }

    /// Every variant has non-empty `label()` / `short_label()` /
    /// `narrow_label()`. Catches a missing arm or accidentally-empty
    /// string (would render as "" in TUI / site columns).
    #[test]
    fn l0_lindsay_every_label_non_empty() {
        for sid in StatId::all() {
            assert!(!sid.label().is_empty(), "{sid:?} has empty label()");
            assert!(
                !sid.short_label().is_empty(),
                "{sid:?} has empty short_label()"
            );
            assert!(
                !sid.narrow_label().is_empty(),
                "{sid:?} has empty narrow_label()"
            );
        }
    }

    /// `cli_key()` is hyphen-case lowercase ASCII. Site CSS class names
    /// (`.stat-X`) and URL anchors (`#X`) need this property.
    #[test]
    fn l0_lindsay_cli_keys_are_kebab_case() {
        for sid in StatId::all() {
            let k = sid.cli_key();
            assert!(
                k.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "cli_key {k:?} has non-kebab-case chars (must be [a-z0-9-])",
            );
            assert!(
                !k.starts_with('-') && !k.ends_with('-'),
                "cli_key {k:?} has leading or trailing '-'"
            );
            assert!(!k.contains("--"), "cli_key {k:?} has consecutive '-'");
        }
    }

    /// Inverted-unit stats (lower-is-better) report `higher_is_better()
    /// == false`. The fix-point is `Gaa` — the canonical inverted stat.
    /// A few Count stats (Pim, Losses, etc.) are also lower-is-better
    /// but unit-typed as `Count`; the `higher_is_better` arm handles
    /// them explicitly.
    #[test]
    fn l0_lindsay_higher_is_better_inverted_stats() {
        assert!(
            !StatId::Gaa.higher_is_better(),
            "GAA must be lower-is-better"
        );
        assert!(!StatId::Losses.higher_is_better(), "Losses lower-is-better");
        assert!(!StatId::OtLosses.higher_is_better());
        assert!(!StatId::GoalsAgainst.higher_is_better());
        assert!(!StatId::Pim.higher_is_better());
        assert!(!StatId::Giveaways.higher_is_better());
        assert!(!StatId::EvGoalsAgainst.higher_is_better());
        // Sanity: the canonical higher-is-better Goals + SavePct.
        assert!(StatId::Goals.higher_is_better());
        assert!(StatId::SavePct.higher_is_better());
        assert!(StatId::Hits.higher_is_better());
    }

    /// `unit()` matches the field-type discipline on the L.1 substructs:
    /// counts → `u32` storage; pcts → `Option<f32>`; per-60 → `f32`;
    /// seconds → `u32`. Pin a few representative arms.
    #[test]
    fn l0_lindsay_unit_classification_sanity() {
        use StatUnit::*;
        assert_eq!(StatId::Goals.unit(), Count);
        assert_eq!(StatId::ShootingPct.unit(), Pct);
        assert_eq!(StatId::HitsPer60.unit(), Per60);
        assert_eq!(StatId::TotalToi.unit(), Seconds);
        assert_eq!(StatId::Pace82.unit(), Rate);
        assert_eq!(StatId::Gaa.unit(), Inverted);
        assert_eq!(StatId::SavePct.unit(), Pct);
        assert_eq!(StatId::IxG.unit(), Rate);
    }

    /// `StatCategory::all()` lists every category in declaration order.
    /// Drives TUI section-stack rendering.
    #[test]
    fn l0_lindsay_stat_category_all_listed() {
        let categories = StatCategory::all();
        assert_eq!(categories.len(), 9);
        assert_eq!(categories[0], StatCategory::Identity);
        assert_eq!(categories.last(), Some(&StatCategory::Derived));
    }

    // ─── L.2.2 — read / applies_to / available_since tests ─────────────────

    use crate::identity::PlayerId;
    use crate::model::{Position, Season, TeamAbbr};
    use crate::season_stats::{SeasonStats, SeasonStatsBuilder, SeasonType, StatTotals};

    /// `applies_to` truth table — Goalie stats only apply to goalies.
    #[test]
    fn l0_lindsay_applies_to_goalie_category() {
        // Goalie stats — only when is_goalie=true.
        for sid in StatId::all()
            .iter()
            .filter(|s| s.category() == StatCategory::Goalie)
        {
            assert!(
                !sid.applies_to(Position::Center, false),
                "{sid:?} must not apply to skater"
            );
            assert!(
                sid.applies_to(Position::Center, true),
                "{sid:?} must apply to goalie (per-row is_goalie=true)"
            );
        }
    }

    /// `applies_to` — skater stats are HIDDEN on goalie views.
    #[test]
    fn l0_lindsay_applies_to_skater_stats_hidden_on_goalies() {
        for sid in [
            StatId::Goals,
            StatId::Assists,
            StatId::Hits,
            StatId::PpToiPerGame,
        ] {
            assert!(
                sid.applies_to(Position::Center, false),
                "{sid:?} must apply to skater"
            );
            assert!(
                !sid.applies_to(Position::Center, true),
                "{sid:?} must be hidden on goalie views"
            );
        }
    }

    /// `applies_to` — faceoff-taker stats gated to centers only.
    #[test]
    fn l0_lindsay_applies_to_faceoff_centers_only() {
        for sid in [
            StatId::FaceoffWinPct,
            StatId::FaceoffWins,
            StatId::FaceoffLosses,
        ] {
            assert!(sid.applies_to(Position::Center, false), "{sid:?} for C");
            assert!(
                !sid.applies_to(Position::LeftWing, false),
                "{sid:?} blocked for LW"
            );
            assert!(
                !sid.applies_to(Position::Defense, false),
                "{sid:?} blocked for D"
            );
        }
    }

    /// `available_since` — pre-2005 era gates realtime stats.
    #[test]
    fn l0_lindsay_available_since_realtime_2005() {
        for sid in [
            StatId::Hits,
            StatId::BlockedShots,
            StatId::Takeaways,
            StatId::Giveaways,
        ] {
            assert!(
                !sid.applies_to_era(Season(20002001)),
                "{sid:?} not pre-2005"
            );
            assert!(
                sid.applies_to_era(Season(20052006)),
                "{sid:?} OK at 2005-06"
            );
            assert!(sid.applies_to_era(Season(20242025)), "{sid:?} OK modern");
        }
    }

    /// `available_since` — pre-2007 era gates possession + xG.
    #[test]
    fn l0_lindsay_available_since_possession_2007() {
        for sid in [
            StatId::SatPct,
            StatId::IxG,
            StatId::OnIceXgFor,
            StatId::Goals5v5,
        ] {
            assert!(
                !sid.applies_to_era(Season(20062007)),
                "{sid:?} pre-2007 gate"
            );
            assert!(
                sid.applies_to_era(Season(20072008)),
                "{sid:?} OK at 2007-08"
            );
        }
    }

    #[test]
    fn l0_moneypuck_on_ice_xg_catalog_keys_read_advanced_values() {
        let (identity, stats) = crate::fixtures::stat_catalog_variants::skater_modern();
        let pid = identity.id;
        let repo = crate::fixtures::test_repo_with(identity, stats);
        let view = repo
            .view(pid, Season(20242025), SeasonType::Regular)
            .expect("fixture player view should exist");

        assert_eq!(StatId::OnIceXgFor.read(&view), Some(71.0));
        assert_eq!(StatId::OnIceXgAgainst.read(&view), Some(56.0));
        assert_eq!(StatId::XgForPct.read(&view), Some(56.0));
    }

    #[test]
    fn l0_goalie_gsax_catalog_keys_remain_source_blocked() {
        let stats = build_goalie_stats(8400001, 20242025, 2.50, 0.913);
        let (identity, stats) = synthetic_skater_view(stats);
        let view = PlayerView {
            identity: &identity,
            stats: &stats,
            contract: None,
        };

        for (sid, key) in [
            (StatId::GoalieXgAgainst, "goalie-xg-against"),
            (StatId::GoalieXgAgainstPer60, "goalie-xg-against-per-60"),
            (
                StatId::GoalsSavedAboveExpected,
                "goals-saved-above-expected",
            ),
            (StatId::Gsax60, "gsax-per-60"),
        ] {
            assert_eq!(sid.cli_key(), key);
            assert_eq!(StatId::from_cli_key(key), Some(sid));
            assert_eq!(
                sid.read(&view),
                None,
                "{sid:?} must stay source-blocked until goalie xGA evidence is wired"
            );
            assert_eq!(
                sid.report_source(),
                None,
                "{sid:?} is not backed by goalie/advanced or savesByStrength"
            );
        }
    }

    /// `available_since` — Scoring basics always available.
    #[test]
    fn l0_lindsay_available_since_scoring_always() {
        for sid in [
            StatId::Goals,
            StatId::Assists,
            StatId::Points,
            StatId::PlusMinus,
        ] {
            assert_eq!(sid.available_since(), Season(0));
            assert!(sid.applies_to_era(Season(19171918)));
        }
    }

    fn synthetic_skater_view(stats: SeasonStats) -> (crate::identity::PlayerIdentity, SeasonStats) {
        let id = stats.player_id;
        let identity = crate::identity::PlayerIdentity {
            id,
            full_name: "Test Skater".into(),
            name_normalized: "test skater".into(),
            headshot_canonical_url: None,
            bio: crate::identity::PlayerBio::default(),
        };
        (identity, stats)
    }

    /// `read()` for Scoring basics returns the value from `totals`.
    #[test]
    fn l0_lindsay_read_scoring_basics() {
        let stats = SeasonStatsBuilder::new(
            PlayerId(8478402),
            Season(20242025),
            SeasonType::Regular,
            Position::Center,
        )
        .add_team_stint(crate::season_stats::TeamStint {
            team: TeamAbbr("EDM".into()),
            started: Some("2024-10-09".into()),
            ended: None,
            gp: 70,
            goals: 30,
            assists: 80,
            points: 110,
            goalie: None,
        })
        .with_totals(StatTotals {
            gp: 70,
            goals: 30,
            assists: 80,
            points: 110,
            shots: 280,
            pp_goals: 12,
            pp_points: 36,
            sh_goals: 1,
            sh_points: 1,
            gwg: 8,
            ot_goals: 2,
            ..Default::default()
        })
        .build();
        let (identity, stats) = synthetic_skater_view(stats);
        let view = PlayerView {
            identity: &identity,
            stats: &stats,
            contract: None,
        };

        assert_eq!(StatId::Goals.read(&view), Some(30.0));
        assert_eq!(StatId::Assists.read(&view), Some(80.0));
        assert_eq!(StatId::Points.read(&view), Some(110.0));
        assert_eq!(StatId::PpGoals.read(&view), Some(12.0));
        assert_eq!(StatId::PpPoints.read(&view), Some(36.0));
        assert_eq!(StatId::ShGoals.read(&view), Some(1.0));
        assert_eq!(StatId::Gwg.read(&view), Some(8.0));
        assert_eq!(StatId::OtGoals.read(&view), Some(2.0));
        assert_eq!(StatId::Shots.read(&view), Some(280.0));
        // EvGoals = total - PP - SH = 30 - 12 - 1 = 17
        assert_eq!(StatId::EvGoals.read(&view), Some(17.0));
    }

    fn build_stats_with_totals(player_id: u32, season: u32, totals: StatTotals) -> SeasonStats {
        SeasonStatsBuilder::new(
            PlayerId(player_id),
            Season(season),
            SeasonType::Regular,
            Position::Center,
        )
        .add_team_stint(crate::season_stats::TeamStint {
            team: TeamAbbr("EDM".into()),
            started: Some("2024-10-09".into()),
            ended: None,
            gp: totals.gp,
            goals: totals.goals,
            assists: totals.assists,
            points: totals.points,
            goalie: None,
        })
        .with_totals(totals)
        .build()
    }

    /// `read()` for derived per-game stats returns None below MIN_GP.
    #[test]
    fn l0_lindsay_read_per_game_below_min_gp() {
        let stats = build_stats_with_totals(
            8400000,
            20242025,
            StatTotals {
                gp: 5,
                goals: 5,
                assists: 5,
                points: 10,
                ..Default::default()
            },
        );
        let (identity, stats) = synthetic_skater_view(stats);
        let view = PlayerView {
            identity: &identity,
            stats: &stats,
            contract: None,
        };
        assert_eq!(
            StatId::PointsPerGame.read(&view),
            None,
            "GP=5 < MIN_GP must return None"
        );
        assert_eq!(StatId::GoalsPerGame.read(&view), None);
        assert_eq!(StatId::AssistsPerGame.read(&view), None);
    }

    /// `read()` for derived per-game stats works at MIN_GP boundary.
    #[test]
    fn l0_lindsay_read_per_game_at_min_gp() {
        let stats = build_stats_with_totals(
            8400000,
            20242025,
            StatTotals {
                gp: 10,
                goals: 5,
                assists: 5,
                points: 10,
                ..Default::default()
            },
        );
        let (identity, stats) = synthetic_skater_view(stats);
        let view = PlayerView {
            identity: &identity,
            stats: &stats,
            contract: None,
        };
        assert_eq!(StatId::PointsPerGame.read(&view), Some(1.0));
        assert_eq!(StatId::GoalsPerGame.read(&view), Some(0.5));
        assert_eq!(StatId::AssistsPerGame.read(&view), Some(0.5));
    }

    /// DI-11 — `read()` returns None for OnIceGoals stats when traded
    /// in window (multi-stint). Category-boundary guard.
    #[test]
    fn l0_lindsay_read_on_ice_goals_di11_traded_in_window() {
        let stats = SeasonStatsBuilder::new(
            PlayerId(8400000),
            Season(20242025),
            SeasonType::Regular,
            Position::Center,
        )
        .add_team_stint(crate::season_stats::TeamStint {
            team: TeamAbbr("EDM".into()),
            started: Some("2024-10-09".into()),
            ended: Some("2025-02-01".into()),
            gp: 40,
            goals: 15,
            assists: 25,
            points: 40,
            goalie: None,
        })
        .add_team_stint(crate::season_stats::TeamStint {
            team: TeamAbbr("FLA".into()),
            started: Some("2025-02-02".into()),
            ended: None,
            gp: 30,
            goals: 10,
            assists: 15,
            points: 25,
            goalie: None,
        })
        .with_totals(StatTotals {
            gp: 70,
            goals: 25,
            assists: 40,
            points: 65,
            ..Default::default()
        })
        .with_goals_for_against(crate::season_stats::GoalsForAgainstStats {
            ev_goals_for: 100,
            ev_goals_against: 80,
            ev_goals_for_pct: Some(0.555),
            pp_goals_for: 30,
            pp_goals_against: 1,
            sh_goals_for: 1,
            sh_goals_against: 5,
            even_strength_goal_difference: 20,
            ev_time_on_ice_per_game_sec: 1100,
            offensive_points: Some(45),
            defensive_points: Some(20),
        })
        .build();
        let (identity, stats) = synthetic_skater_view(stats);
        let view = PlayerView {
            identity: &identity,
            stats: &stats,
            contract: None,
        };

        // Multi-stint → was_traded_in_window() is true → DI-11 fires.
        assert!(view.was_traded_in_window());
        assert_eq!(
            StatId::EvGoalsFor.read(&view),
            None,
            "DI-11 — OnIceGoals must short-circuit to None when traded"
        );
        assert_eq!(StatId::EvenStrengthGoalDifference.read(&view), None);

        // EvenStrengthTimeOnIcePerGame is in TimeOnIce category, NOT
        // OnIceGoals. DI-11 must NOT fire — stat reads through.
        assert_eq!(
            StatId::EvenStrengthTimeOnIcePerGame.read(&view),
            Some(1100.0),
            "TimeOnIce category exempt from DI-11"
        );
        // Scoring stats unaffected.
        assert_eq!(StatId::Goals.read(&view), Some(25.0));
    }

    fn build_goalie_stats(player_id: u32, season: u32, gaa: f32, sv_pct: f32) -> SeasonStats {
        SeasonStatsBuilder::new(
            PlayerId(player_id),
            Season(season),
            SeasonType::Regular,
            Position::Goalie,
        )
        .add_team_stint(crate::season_stats::TeamStint {
            team: TeamAbbr("EDM".into()),
            started: Some("2024-10-09".into()),
            ended: None,
            gp: 50,
            goals: 0,
            assists: 0,
            points: 0,
            goalie: None,
        })
        .with_totals(StatTotals {
            gp: 50,
            ..Default::default()
        })
        .with_goalie(crate::season_stats::GoalieSeasonStats {
            games_started: 50,
            wins: 30,
            losses: 18,
            ot_losses: Some(2),
            ties: None,
            shots_against: 1500,
            goals_against: 130,
            saves: 1370,
            save_pct: Some(sv_pct),
            goals_against_average: Some(gaa),
            shutouts: 5,
            time_on_ice_sec: 3000 * 60,
        })
        .build()
    }

    /// `sort_cmp`: higher_is_better stats sort descending; None last.
    #[test]
    fn l0_owned_sort_values_keep_precision_identity_and_missing_rules() {
        use crate::identity::PlayerId;
        use std::cmp::Ordering;
        let a = PlayerId(1);
        let b = PlayerId(2);
        assert_eq!(
            StatId::Goals.sort_values_cmp(Some(20.0), a, Some(20.0), b),
            Ordering::Less
        );
        assert_eq!(
            StatId::Goals.sort_values_cmp(Some(10.0), a, Some(20.0), b),
            Ordering::Greater
        );
        assert_eq!(
            StatId::Gaa.sort_values_cmp(Some(3.001), b, Some(3.002), a),
            Ordering::Less
        );
        for stat in [StatId::Goals, StatId::Gaa] {
            assert_eq!(
                stat.sort_values_cmp(None, a, Some(1.0), b),
                Ordering::Greater
            );
            assert_eq!(stat.sort_values_cmp(Some(1.0), b, None, a), Ordering::Less);
            assert_eq!(stat.sort_values_cmp(None, a, None, b), Ordering::Less);
        }
    }

    /// `sort_cmp`: higher_is_better stats sort descending; None last.
    #[test]
    fn l0_lindsay_sort_cmp_higher_is_better_descending() {
        use std::cmp::Ordering;
        let s1 = build_stats_with_totals(
            8478402,
            20242025,
            StatTotals {
                gp: 82,
                goals: 50,
                ..Default::default()
            },
        );
        let s2 = build_stats_with_totals(
            8479318,
            20242025,
            StatTotals {
                gp: 82,
                goals: 30,
                ..Default::default()
            },
        );
        let (id1, s1c) = synthetic_skater_view(s1);
        let (id2, s2c) = synthetic_skater_view(s2);
        let v1 = PlayerView {
            identity: &id1,
            stats: &s1c,
            contract: None,
        };
        let v2 = PlayerView {
            identity: &id2,
            stats: &s2c,
            contract: None,
        };
        // McDavid (50G) before Marner (30G) — descending Goals.
        assert_eq!(StatId::Goals.sort_cmp(&v1, &v2), Ordering::Less);
        // Reverse direction → reverse cmp.
        assert_eq!(StatId::Goals.sort_cmp(&v2, &v1), Ordering::Greater);
    }

    /// `sort_cmp`: lower_is_better (Gaa) sorts ascending.
    #[test]
    fn l0_lindsay_sort_cmp_inverted_ascending() {
        use std::cmp::Ordering;
        let s1 = build_goalie_stats(8400001, 20242025, 2.50, 0.913);
        let s2 = build_goalie_stats(8400002, 20242025, 3.10, 0.893);
        let (id1, s1c) = synthetic_skater_view(s1);
        let (id2, s2c) = synthetic_skater_view(s2);
        let v1 = PlayerView {
            identity: &id1,
            stats: &s1c,
            contract: None,
        };
        let v2 = PlayerView {
            identity: &id2,
            stats: &s2c,
            contract: None,
        };
        // GAA 2.50 (better) before 3.10 — ascending GAA.
        assert_eq!(StatId::Gaa.sort_cmp(&v1, &v2), Ordering::Less);
    }

    // ── EDGE E1 (L.5b post-fix) — sort_cmp picker edge cases ────────────

    /// EDGE E1.1 — `sort_cmp` for Gaa (Inverted unit / lower_is_better)
    /// sorts ascending AND a None value sorts last regardless of
    /// direction. Without this, picking `gaa` in the picker would put
    /// goalies-without-data at the TOP (artificial low-GAA zero) — the
    /// opposite of what the user wants.
    #[test]
    fn l0_lindsay_l5b_edge_picker_gaa_none_sorts_last() {
        use std::cmp::Ordering;
        let s_with_gaa = build_goalie_stats(8400001, 20242025, 2.50, 0.913);
        let s_no_gaa = build_stats_with_totals(
            8400002,
            20242025,
            StatTotals {
                gp: 70,
                goals: 30,
                assists: 50,
                points: 80,
                ..Default::default()
            },
        );
        let (id1, s1c) = synthetic_skater_view(s_with_gaa);
        let (id2, s2c) = synthetic_skater_view(s_no_gaa);
        let v_gaa = PlayerView {
            identity: &id1,
            stats: &s1c,
            contract: None,
        };
        let v_no = PlayerView {
            identity: &id2,
            stats: &s2c,
            contract: None,
        };
        // GAA reads Some on the goalie view, None on the skater view.
        // Sort: goalie-with-data first, no-data last.
        assert_eq!(
            StatId::Gaa.sort_cmp(&v_gaa, &v_no),
            Ordering::Less,
            "Some(Gaa) before None — None sorts last per AI-06"
        );
        assert_eq!(
            StatId::Gaa.sort_cmp(&v_no, &v_gaa),
            Ordering::Greater,
            "None after Some(Gaa) — None sorts last per AI-06"
        );
    }

    /// EDGE E1.2 — `EvGoalsForPct` picker pick on a multi-stint view
    /// returns None per DI-11 (OnIceGoals category trade-window guard).
    /// `sort_cmp` sorts None last, so traded players don't show
    /// artificial zero values at the top.
    #[test]
    fn l0_lindsay_l5b_edge_picker_ev_goals_for_pct_traded_returns_none() {
        let (identity, stats) = crate::fixtures::stat_catalog_variants::traded_multistint();
        let view = PlayerView {
            identity: &identity,
            stats: &stats,
            contract: None,
        };
        // DI-11 fires — the OnIceGoals trade-window guard.
        assert_eq!(
            StatId::EvGoalsForPct.read(&view),
            None,
            "DI-11: OnIceGoals reads return None on multi-stint views"
        );
    }

    /// EDGE E1.3 — `PointsPerGame` picker pick on a sub-MIN_GP view
    /// returns None per the MIN_GP=10 derived-rate gate. Sub-MIN_GP
    /// players don't appear at the top of a PPG-sorted leaderboard
    /// with artificial 0.0 values.
    #[test]
    fn l0_lindsay_l5b_edge_picker_points_per_game_below_min_gp_returns_none() {
        let (identity, stats) = crate::fixtures::stat_catalog_variants::low_gp();
        let view = PlayerView {
            identity: &identity,
            stats: &stats,
            contract: None,
        };
        // GP < 10 → PointsPerGame returns None per MIN_GP guard.
        assert_eq!(
            StatId::PointsPerGame.read(&view),
            None,
            "MIN_GP=10 guard: derived rate returns None below threshold"
        );
        // Sanity — Goals (Count) is unaffected by the gate.
        assert!(
            StatId::Goals.read(&view).is_some(),
            "raw counts not gated by MIN_GP"
        );
    }

    /// `aggregate_read` — strict propagation: any None → None.
    #[test]
    fn l0_lindsay_aggregate_read_strict_propagation() {
        let s1 = build_stats_with_totals(
            8478402,
            20242025,
            StatTotals {
                gp: 82,
                goals: 50,
                ..Default::default()
            },
        );
        let s2 = build_stats_with_totals(
            8478402,
            20232024,
            StatTotals {
                gp: 5,
                goals: 3,
                ..Default::default() // < MIN_GP
            },
        );
        let (id1, s1c) = synthetic_skater_view(s1);
        let (id2, s2c) = synthetic_skater_view(s2);
        let v1 = PlayerView {
            identity: &id1,
            stats: &s1c,
            contract: None,
        };
        let v2 = PlayerView {
            identity: &id2,
            stats: &s2c,
            contract: None,
        };

        // Goals (Count) — sums across windows even when GP varies.
        assert_eq!(StatId::Goals.aggregate_read(&[v1, v2]), Some(53.0));

        // PointsPerGame — second window below MIN_GP returns None →
        // aggregate propagates None.
        assert_eq!(StatId::PointsPerGame.aggregate_read(&[v1, v2]), None);
    }

    /// `aggregate_read` — empty slice returns None.
    #[test]
    fn l0_lindsay_aggregate_read_empty_returns_none() {
        assert_eq!(StatId::Goals.aggregate_read::<PlayerView<'_>>(&[]), None);
    }

    // ─── L.4.1 — Games StatId + default_in_career_table tests ────────────

    /// `Games` parses from cli_key `"games"`. Closes the L.3 catalog
    /// gap KEEL flagged: `--filter "games>=70"` previously errored as
    /// UnknownStat; post-L.4.1 it routes to `StatId::Games`.
    #[test]
    fn l0_lindsay_games_stat_id_from_cli_key() {
        assert_eq!(StatId::from_cli_key("games"), Some(StatId::Games));
    }

    /// `Games::read(view)` returns `view.stats.totals.gp` as f64.
    #[test]
    fn l0_lindsay_games_stat_id_reads_gp_from_totals() {
        let stats = build_stats_with_totals(
            8478402,
            20242025,
            StatTotals {
                gp: 70,
                goals: 30,
                assists: 50,
                points: 80,
                ..Default::default()
            },
        );
        let (identity, stats) = synthetic_skater_view(stats);
        let view = PlayerView {
            identity: &identity,
            stats: &stats,
            contract: None,
        };
        assert_eq!(StatId::Games.read(&view), Some(70.0));
    }

    /// `Games` is in the Scoring category; iteration order places it
    /// before Goals (declaration-first).
    #[test]
    fn l0_lindsay_games_in_scoring_category() {
        assert_eq!(StatId::Games.category(), StatCategory::Scoring);
        let pos_games = StatId::all()
            .iter()
            .position(|&s| s == StatId::Games)
            .unwrap();
        let pos_goals = StatId::all()
            .iter()
            .position(|&s| s == StatId::Goals)
            .unwrap();
        assert!(
            pos_games < pos_goals,
            "Games should iterate before Goals (declaration order)"
        );
    }

    /// `default_in_career_table` for skaters: the 15 expected default
    /// stats return true; non-default stats return false.
    /// (Post-SCOUT-3 L.5b: PointsPerGame added → 15 common + FaceoffWinPct = 16 for C.)
    #[test]
    fn l0_lindsay_default_in_career_table_skater_defaults() {
        use crate::model::Position::*;
        let center_defaults: Vec<StatId> = StatId::all()
            .iter()
            .copied()
            .filter(|s| s.default_in_career_table(Center))
            .collect();
        assert_eq!(
            center_defaults.len(),
            16,
            "Center default = 16 (skater_common 15 + FOWinPct)"
        );
        assert!(center_defaults.contains(&StatId::Games));
        assert!(center_defaults.contains(&StatId::Goals));
        assert!(
            center_defaults.contains(&StatId::Gwg),
            "Gwg in skater default (SCOUT L.4)"
        );
        assert!(
            center_defaults.contains(&StatId::PointsPerGame),
            "PointsPerGame in skater default (SCOUT-3 L.5b)"
        );
        assert!(center_defaults.contains(&StatId::FaceoffWinPct));
        // Non-default stat for Center.
        assert!(!StatId::PpAssistsPer60.default_in_career_table(Center));
        assert!(!StatId::SatPct.default_in_career_table(Center));
    }

    /// LeftWing/RightWing get the 15 skater defaults (no position
    /// extras). Defense gets 15 + EvGoalsForPct = 16 per SCOUT-8 L.5b.
    #[test]
    fn l0_lindsay_default_in_career_table_wingers_no_faceoff() {
        use crate::model::Position::*;
        let lw_defaults: Vec<StatId> = StatId::all()
            .iter()
            .copied()
            .filter(|s| s.default_in_career_table(LeftWing))
            .collect();
        assert_eq!(lw_defaults.len(), 15, "LW default = 15 skater common");
        assert!(
            !lw_defaults.contains(&StatId::FaceoffWinPct),
            "FaceoffWinPct is Center-only"
        );
        assert!(
            !lw_defaults.contains(&StatId::EvGoalsForPct),
            "EvGoalsForPct is Defense-only (SCOUT-8 L.5b)"
        );

        let d_defaults: Vec<StatId> = StatId::all()
            .iter()
            .copied()
            .filter(|s| s.default_in_career_table(Defense))
            .collect();
        assert_eq!(
            d_defaults.len(),
            16,
            "Defense default = 16 (skater_common 15 + EvGoalsForPct)"
        );
        assert!(
            d_defaults.contains(&StatId::EvGoalsForPct),
            "EvGoalsForPct in Defense default (SCOUT-8 L.5b)"
        );
    }

    /// Goalie gets 11 goalie-specific default columns. (Post-SCOUT L.4:
    /// dropped RegulationWins, added Saves + ShotsAgainst — net 10 → 11.)
    #[test]
    fn l0_lindsay_default_in_career_table_goalie() {
        use crate::model::Position::*;
        let goalie_defaults: Vec<StatId> = StatId::all()
            .iter()
            .copied()
            .filter(|s| s.default_in_career_table(Goalie))
            .collect();
        assert_eq!(goalie_defaults.len(), 11, "Goalie default = 11");
        assert!(goalie_defaults.contains(&StatId::SavePct));
        assert!(goalie_defaults.contains(&StatId::Gaa));
        assert!(goalie_defaults.contains(&StatId::QualityStarts));
        assert!(
            goalie_defaults.contains(&StatId::Saves),
            "Saves added per SCOUT L.4 (volume context for SV%)"
        );
        assert!(
            goalie_defaults.contains(&StatId::ShotsAgainst),
            "ShotsAgainst added per SCOUT L.4 (volume context for GAA)"
        );
        assert!(
            !goalie_defaults.contains(&StatId::RegulationWins),
            "RegulationWins dropped from default (non-canonical)"
        );
        // Skater stats are NOT in goalie defaults.
        assert!(!goalie_defaults.contains(&StatId::Games));
        assert!(!goalie_defaults.contains(&StatId::Goals));
    }

    /// Identity / non-selectable stats never appear in any career-table default.
    #[test]
    fn l0_lindsay_default_in_career_table_identity_excluded() {
        use crate::model::Position::*;
        // Pick a few clearly-non-default stats.
        let non_defaults = [
            StatId::PpGoalsAgainstPer60,
            StatId::OnIceXgFor,
            StatId::PaceSortKey,
        ];
        for s in non_defaults {
            for pos in [Center, LeftWing, RightWing, Defense, Goalie] {
                assert!(
                    !s.default_in_career_table(pos),
                    "{s:?} should not be a default for {pos:?}"
                );
            }
        }
    }

    // ─── L.2.4 — FilterParseError + parse_filter tests ─────────────────────

    /// Happy path: all four ops parse + every category exercised.
    #[test]
    fn l0_lindsay_parse_filter_happy_paths() {
        let f = parse_filter("goals>=30").unwrap();
        assert_eq!(f.stat, StatId::Goals);
        assert_eq!(f.op, FilterOp::Min);
        assert_eq!(f.value, 30.0);

        let f = parse_filter("save-pct==0.92").unwrap();
        assert_eq!(f.stat, StatId::SavePct);
        assert_eq!(f.op, FilterOp::Equals);
        assert!((f.value - 0.92).abs() < 1e-9);

        let f = parse_filter("hits-per-60<=2.0").unwrap();
        assert_eq!(f.stat, StatId::HitsPer60);
        assert_eq!(f.op, FilterOp::Max);

        // Single-`=` shorthand for Equals.
        let f = parse_filter("plus-minus=22").unwrap();
        assert_eq!(f.stat, StatId::PlusMinus);
        assert_eq!(f.op, FilterOp::Equals);
        assert_eq!(f.value, 22.0);
    }

    /// Whitespace tolerance: trim, allowed around op.
    #[test]
    fn l0_lindsay_parse_filter_whitespace_tolerated() {
        for input in &[
            "  goals>=30  ",
            "goals >= 30",
            "  goals  >=  30  ",
            "\tgoals\t>=\t30\t",
        ] {
            let f =
                parse_filter(input).unwrap_or_else(|e| panic!("input {input:?} should parse: {e}"));
            assert_eq!(f.stat, StatId::Goals);
            assert_eq!(f.op, FilterOp::Min);
            assert_eq!(f.value, 30.0);
        }
    }

    /// EmptyInput: empty + whitespace-only.
    #[test]
    fn l0_lindsay_parse_filter_empty_input_variant() {
        for input in &["", "   ", "\t\t", " \n\r"] {
            assert_eq!(
                parse_filter(input).unwrap_err(),
                FilterParseError::EmptyInput,
                "{input:?} should be EmptyInput"
            );
        }
    }

    /// EmptyStatKey: op present, stat-key empty/whitespace.
    #[test]
    fn l0_lindsay_parse_filter_empty_stat_key_variant() {
        for input in &[">=10", "<=5", "==1", "  >=  10  "] {
            let err = parse_filter(input).unwrap_err();
            assert_eq!(
                err,
                FilterParseError::EmptyStatKey,
                "{input:?} should be EmptyStatKey, got {err:?}"
            );
        }
    }

    /// MissingOp: no op token.
    #[test]
    fn l0_lindsay_parse_filter_missing_op_variant() {
        for input in &["hits10", "hits 10", "goals", "shots-per-game"] {
            let err = parse_filter(input).unwrap_err();
            assert!(
                matches!(err, FilterParseError::MissingOp { .. }),
                "{input:?} should be MissingOp, got {err:?}"
            );
        }
    }

    /// KEEL D2 (L.5b post-fix) — `=>` / `=<` typos get a "did you mean
    /// `>=` / `<=`?" hint in the error message. Both classify as
    /// MultipleOps in the current parser (the `=` and `>` each detect
    /// as ops).
    #[test]
    fn l0_lindsay_l5b_parse_filter_typo_hint_for_swapped_op() {
        let err = parse_filter("hits=>10").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("did you mean `>=`?"),
            "expected typo hint for `=>`; got {msg:?}"
        );

        let err = parse_filter("hits=<10").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("did you mean `<=`?"),
            "expected typo hint for `=<`; got {msg:?}"
        );
    }

    /// MultipleOps: more than one op token.
    #[test]
    fn l0_lindsay_parse_filter_multiple_ops_variant() {
        for input in &["hits>=>5", "hits===5", "hits>=>=5", "hits<>=5"] {
            let err = parse_filter(input).unwrap_err();
            assert!(
                matches!(err, FilterParseError::MultipleOps { .. }),
                "{input:?} should be MultipleOps, got {err:?}"
            );
        }
    }

    /// UnknownStat: parses but not in catalog. Gaps.1 — UPPERCASE
    /// keys now resolve case-insensitively (HITS → Hits), so
    /// `GOALS>=10` is no longer an UnknownStat. Adjusted inputs to
    /// genuinely-unknown keys.
    #[test]
    fn l0_lindsay_parse_filter_unknown_stat_variant() {
        for input in &[
            "hots-per-60>=2",
            "foo=5",
            "totally-fake-stat>=10",
            "made-up-stat==1",
        ] {
            let err = parse_filter(input).unwrap_err();
            assert!(
                matches!(err, FilterParseError::UnknownStat { .. }),
                "{input:?} should be UnknownStat, got {err:?}"
            );
        }
    }

    /// BadNumber: number portion fails f64 parse. Includes locale comma.
    #[test]
    fn l0_lindsay_parse_filter_bad_number_variant() {
        for input in &[
            "hits>=abc",
            "hits>=1,5", // locale comma — explicitly rejected
            "hits>=",    // empty number
            "hits>=1.2.3",
        ] {
            let err = parse_filter(input).unwrap_err();
            assert!(
                matches!(err, FilterParseError::BadNumber { .. }),
                "{input:?} should be BadNumber, got {err:?}"
            );
        }
    }

    /// NotFinite: parses to NaN / +inf / -inf.
    #[test]
    fn l0_lindsay_parse_filter_not_finite_variant() {
        for input in &["hits>=NaN", "hits>=inf", "hits>=-inf", "hits>=+inf"] {
            let err = parse_filter(input).unwrap_err();
            assert!(
                matches!(err, FilterParseError::NotFinite { .. }),
                "{input:?} should be NotFinite, got {err:?}"
            );
        }
    }

    /// `StatFilter::new` finite-value gate. Direct constructor path.
    #[test]
    fn l0_lindsay_stat_filter_new_finite_gate() {
        // Finite values pass.
        let f = StatFilter::new(StatId::Goals, FilterOp::Min, 30.0).unwrap();
        assert_eq!(f.value, 30.0);
        // NaN rejected.
        let err = StatFilter::new(StatId::Goals, FilterOp::Min, f64::NAN).unwrap_err();
        assert!(matches!(err, FilterParseError::NotFinite { .. }));
        // +inf rejected.
        let err = StatFilter::new(StatId::Goals, FilterOp::Min, f64::INFINITY).unwrap_err();
        assert!(matches!(err, FilterParseError::NotFinite { .. }));
        // -inf rejected.
        let err = StatFilter::new(StatId::Goals, FilterOp::Min, f64::NEG_INFINITY).unwrap_err();
        assert!(matches!(err, FilterParseError::NotFinite { .. }));
    }

    /// `FilterParseError` Display strings include actionable info.
    #[test]
    fn l0_lindsay_filter_parse_error_display_messages() {
        let err = parse_filter("foo=5").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("foo"),
            "UnknownStat msg should mention key: {msg}"
        );
        assert!(
            msg.contains("unknown stat"),
            "msg should label error class: {msg}"
        );

        let err = parse_filter("hits>=NaN").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("not finite"),
            "NotFinite msg should label: {msg}"
        );
        assert!(
            msg.contains("NaN"),
            "NotFinite msg should mention token: {msg}"
        );
    }

    /// Op-priority: `>=` wins over `=` at the same position.
    /// Pin the routing for `hits>=10` (which contains `=` as a substring
    /// of `>=`) — it must parse as Min, not Equals.
    #[test]
    fn l0_lindsay_parse_filter_op_priority_two_char_first() {
        let f = parse_filter("hits>=10").unwrap();
        assert_eq!(f.op, FilterOp::Min);
        let f = parse_filter("hits<=10").unwrap();
        assert_eq!(f.op, FilterOp::Max);
        let f = parse_filter("hits==10").unwrap();
        assert_eq!(f.op, FilterOp::Equals);
        let f = parse_filter("hits=10").unwrap();
        assert_eq!(f.op, FilterOp::Equals);
    }

    // ── Filter.OR — boolean grammar (AND / OR / NOT / parens) ──────────

    #[test]
    fn l0_filter_expr_bare_atom_round_trips_to_atom_variant() {
        let e = parse_filter_expr("g>=50").unwrap();
        assert!(e.is_atom());
        let atom = e.as_atom().unwrap();
        assert_eq!(atom.stat, StatId::Goals);
        assert_eq!(atom.value, 50.0);
    }

    #[test]
    fn l0_filter_expr_or_two_atoms() {
        let e = parse_filter_expr("g>=50 OR a>=50").unwrap();
        match e {
            FilterExpr::Or(a, b) => {
                assert_eq!(a.as_atom().unwrap().stat, StatId::Goals);
                assert_eq!(b.as_atom().unwrap().stat, StatId::Assists);
            }
            other => panic!("expected Or, got {other:?}"),
        }
    }

    #[test]
    fn l0_filter_expr_and_two_atoms() {
        let e = parse_filter_expr("g>=30 AND a>=30").unwrap();
        match e {
            FilterExpr::And(a, b) => {
                assert_eq!(a.as_atom().unwrap().stat, StatId::Goals);
                assert_eq!(b.as_atom().unwrap().stat, StatId::Assists);
            }
            other => panic!("expected And, got {other:?}"),
        }
    }

    #[test]
    fn l0_filter_expr_not_unary() {
        let e = parse_filter_expr("NOT pim>=100").unwrap();
        match e {
            FilterExpr::Not(inner) => {
                assert_eq!(inner.as_atom().unwrap().stat, StatId::Pim);
            }
            other => panic!("expected Not, got {other:?}"),
        }
    }

    #[test]
    fn l0_filter_expr_parens_grouping_changes_associativity() {
        // `(g>=30 AND a>=30) OR p>=80` — parens force OR at top.
        let e = parse_filter_expr("(g>=30 AND a>=30) OR p>=80").unwrap();
        match e {
            FilterExpr::Or(a, b) => {
                assert!(matches!(*a, FilterExpr::And(_, _)));
                assert_eq!(b.as_atom().unwrap().stat, StatId::Points);
            }
            other => panic!("expected Or-of-And, got {other:?}"),
        }
    }

    #[test]
    fn l0_filter_expr_precedence_and_binds_tighter_than_or() {
        // No parens: `g>=30 AND a>=30 OR p>=80` parses as
        // `(g>=30 AND a>=30) OR p>=80`.
        let e = parse_filter_expr("g>=30 AND a>=30 OR p>=80").unwrap();
        match e {
            FilterExpr::Or(a, b) => {
                assert!(matches!(*a, FilterExpr::And(_, _)));
                assert_eq!(b.as_atom().unwrap().stat, StatId::Points);
            }
            other => panic!("AND must bind tighter than OR; got {other:?}"),
        }
    }

    #[test]
    fn l0_filter_expr_keywords_case_insensitive() {
        // Both `or` and `OR` work; same for and/AND, not/NOT.
        let e1 = parse_filter_expr("g>=50 or a>=50").unwrap();
        let e2 = parse_filter_expr("g>=50 OR a>=50").unwrap();
        let e3 = parse_filter_expr("g>=50 Or a>=50").unwrap();
        assert!(matches!(e1, FilterExpr::Or(_, _)));
        assert!(matches!(e2, FilterExpr::Or(_, _)));
        assert!(matches!(e3, FilterExpr::Or(_, _)));
    }

    #[test]
    fn l0_filter_expr_keyword_inside_atom_is_not_a_keyword() {
        // `goals` contains "OR" embedded but it's not a word boundary
        // hit — the atom parses as a stat, not as a malformed expr.
        let e = parse_filter_expr("goals>=30").unwrap();
        assert_eq!(e.as_atom().unwrap().stat, StatId::Goals);
    }

    #[test]
    fn l0_filter_expr_double_not_cancels() {
        let e = parse_filter_expr("NOT NOT g>=30").unwrap();
        match e {
            FilterExpr::Not(inner) => match *inner {
                FilterExpr::Not(_) => {}
                other => panic!("expected Not-of-Not, got {other:?}"),
            },
            other => panic!("expected Not at top, got {other:?}"),
        }
    }

    #[test]
    fn l0_filter_expr_unclosed_paren_errors() {
        let err = parse_filter_expr("(g>=30 AND a>=30").unwrap_err();
        assert_eq!(err, FilterParseError::UnclosedParen);
    }

    #[test]
    fn l0_filter_expr_unexpected_rparen_errors() {
        // Trailing `)` after a complete expression — the top-level
        // parser surfaces it as UnexpectedToken because parse_or
        // already returned a clean tree before seeing the rparen.
        // The mid-expression rparen path returns UnexpectedRParen
        // (covered by the leading-rparen test below).
        let err = parse_filter_expr("g>=30)").unwrap_err();
        assert!(
            matches!(
                err,
                FilterParseError::UnexpectedToken { .. } | FilterParseError::UnexpectedRParen
            ),
            "got {err:?}"
        );
    }

    #[test]
    fn l0_filter_expr_leading_rparen_errors() {
        let err = parse_filter_expr(") g>=30").unwrap_err();
        assert_eq!(err, FilterParseError::UnexpectedRParen);
    }

    #[test]
    fn l0_filter_expr_dangling_and_errors() {
        let err = parse_filter_expr("g>=30 AND").unwrap_err();
        assert_eq!(err, FilterParseError::UnexpectedEnd);
    }

    #[test]
    fn l0_filter_expr_dangling_not_errors() {
        let err = parse_filter_expr("NOT").unwrap_err();
        assert_eq!(err, FilterParseError::UnexpectedEnd);
    }

    #[test]
    fn l0_filter_expr_propagates_atom_errors() {
        // Invalid atom inside the expression — propagates via parse_filter.
        let err = parse_filter_expr("totally-fake>=10 OR g>=50").unwrap_err();
        assert!(matches!(err, FilterParseError::UnknownStat { .. }));
    }

    #[test]
    fn l0_filter_expr_empty_input_errors() {
        let err = parse_filter_expr("").unwrap_err();
        assert_eq!(err, FilterParseError::EmptyInput);
    }

    #[test]
    fn l0_filter_expr_whitespace_only_errors() {
        let err = parse_filter_expr("   ").unwrap_err();
        assert_eq!(err, FilterParseError::EmptyInput);
    }

    #[test]
    fn l0_filter_expr_aliases_inside_compound() {
        // Short aliases must work inside boolean expressions too.
        let e = parse_filter_expr("g>=50 OR a>=50").unwrap();
        match e {
            FilterExpr::Or(a, b) => {
                assert_eq!(a.as_atom().unwrap().stat, StatId::Goals);
                assert_eq!(b.as_atom().unwrap().stat, StatId::Assists);
            }
            _ => panic!("expected Or"),
        }
    }

    #[test]
    fn l0_filter_expr_three_way_or_left_associative() {
        // `g>=50 OR a>=50 OR p>=80` parses as `((g OR a) OR p)`.
        let e = parse_filter_expr("g>=50 OR a>=50 OR p>=80").unwrap();
        match e {
            FilterExpr::Or(left, right) => {
                assert!(matches!(*left, FilterExpr::Or(_, _)));
                assert_eq!(right.as_atom().unwrap().stat, StatId::Points);
            }
            _ => panic!("expected nested Or"),
        }
    }

    // ── Phase Foster.5 — windowed atom grammar ──────────────────────────────

    use crate::timeframe::Timeframe;

    #[test]
    fn l0_foster5_windowed_atom_no_window_is_none() {
        let a = WindowedAtom::parse("g>=10").unwrap();
        assert_eq!(a.stat, StatId::Goals);
        assert!(a.window.is_none(), "no .window suffix → None");
        assert_eq!(a.value, 10.0);
    }

    #[test]
    fn l0_foster5_windowed_atom_with_week_suffix() {
        let a = WindowedAtom::parse("g.week>=10").unwrap();
        assert_eq!(a.stat, StatId::Goals);
        assert_eq!(a.window, Some(Timeframe::Week));
        assert_eq!(a.value, 10.0);
    }

    #[test]
    fn l0_foster5_windowed_atom_all_window_keywords() {
        for (key, want) in [
            ("g.day>=1", Timeframe::Day),
            ("g.week>=10", Timeframe::Week),
            ("g.month>=20", Timeframe::Month),
            ("g.season>=50", Timeframe::Season),
        ] {
            let a = WindowedAtom::parse(key).unwrap();
            assert_eq!(a.window, Some(want), "input {key}");
        }
    }

    #[test]
    fn l0_foster5_windowed_atom_unknown_window_falls_back_to_full_key() {
        // `pp-pct` is a real stat key; `pp-pct.unrecognized>=0.5` should
        // try `pp-pct.unrecognized` as a stat key (unknown → error).
        let err = WindowedAtom::parse("pp-pct.notawindow>=0.5").unwrap_err();
        assert!(matches!(err, FilterParseError::UnknownStat { .. }));
    }

    #[test]
    fn l0_foster5_windowed_atom_resolved_window_picks_default() {
        let bare = WindowedAtom::parse("g>=10").unwrap();
        assert_eq!(bare.resolved_window(Timeframe::Season), Timeframe::Season);
        assert_eq!(bare.resolved_window(Timeframe::Week), Timeframe::Week);

        let explicit = WindowedAtom::parse("g.month>=20").unwrap();
        // Explicit window beats the default.
        assert_eq!(explicit.resolved_window(Timeframe::Week), Timeframe::Month);
    }

    #[test]
    fn l0_foster5_windowed_atom_rejects_garbage() {
        // Empty input
        assert!(matches!(
            WindowedAtom::parse("").unwrap_err(),
            FilterParseError::EmptyInput
        ));
        // Missing op
        assert!(matches!(
            WindowedAtom::parse("g.week").unwrap_err(),
            FilterParseError::MissingOp { .. }
        ));
        // Multiple ops in value
        assert!(matches!(
            WindowedAtom::parse("g.week>=>10").unwrap_err(),
            FilterParseError::MultipleOps { .. }
        ));
        // Non-numeric value
        assert!(matches!(
            WindowedAtom::parse("g.week>=ten").unwrap_err(),
            FilterParseError::BadNumber { .. }
        ));
    }

    #[test]
    fn l0_foster5_windowed_atom_round_trips_through_parse_filter() {
        // Bare atom (no .window) should produce the same StatId+op+value
        // as parse_filter — proves they share the op/value handling.
        let windowed = WindowedAtom::parse("hits>=5").unwrap();
        let plain = parse_filter("hits>=5").unwrap();
        assert_eq!(windowed.stat, plain.stat);
        assert_eq!(windowed.op, plain.op);
        assert_eq!(windowed.value, plain.value);
    }
}
