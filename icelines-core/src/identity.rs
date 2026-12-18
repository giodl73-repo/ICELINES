//! Public imports for player identity and shared identifiers.

pub use icelines_domain_kit::identity::{GameId, GameIdError, PlayerId, PlayerIdError};
pub use icelines_query_contract::identity::{IdentityMergeError, PlayerBio, PlayerIdentity};

#[cfg(test)]
mod tests {
    use super::*;

    fn base_identity() -> PlayerIdentity {
        PlayerIdentity {
            id: PlayerId(8478402),
            full_name: "Connor McDavid".to_string(),
            name_normalized: "connor mcdavid".to_string(),
            headshot_canonical_url: Some(
                "https://assets.nhle.com/mugs/nhl/default/8478402.png".into(),
            ),
            bio: PlayerBio {
                birth_date: Some("1997-01-13".into()),
                birth_country: Some("CAN".into()),
                nationality_code: Some("CAN".into()),
                birth_city: Some("Richmond Hill".into()),
                birth_state_province: Some("ON".into()),
                height_in_inches: Some(73),
                weight_lbs: Some(193),
                draft_year: Some(2015),
                draft_round: Some(1),
                draft_overall: Some(1),
                shoots_catches: Some("L".into()),
                rookie_season: Some("20152016".into()),
            },
        }
    }

    #[test]
    fn l0_hart1_serde_round_trip_player_id() {
        let id = PlayerId(8478402);
        let s = serde_json::to_string(&id).unwrap();
        assert_eq!(s, "8478402", "PlayerId emits bare integer");
        let back: PlayerId = serde_json::from_str(&s).unwrap();
        assert_eq!(back, id);
    }

    #[test]
    fn l0_player_id_try_new_rejects_zero() {
        assert_eq!(PlayerId::try_new(0), Err(PlayerIdError::Zero));
        assert_eq!(PlayerId::try_new(8478402), Ok(PlayerId(8478402)));
    }

    #[test]
    fn l0_game_id_try_new_rejects_zero() {
        assert_eq!(GameId::try_new(0), Err(GameIdError::Zero));
        assert_eq!(GameId::try_new(2025020001), Ok(GameId(2025020001)));
    }

    #[test]
    fn l0_hart1_serde_round_trip_identity() {
        let ident = base_identity();
        let s = serde_json::to_string(&ident).unwrap();
        let back: PlayerIdentity = serde_json::from_str(&s).unwrap();
        assert_eq!(back.id, ident.id);
        assert_eq!(back.full_name, ident.full_name);
        assert_eq!(back.bio.birth_date, ident.bio.birth_date);
        assert_eq!(back.bio.rookie_season, ident.bio.rookie_season);
    }

    #[test]
    fn l0_hart1_serde_default_on_missing_optionals() {
        // A pre-Hart bundle wouldn't have headshot_canonical_url or any
        // bio field. #[serde(default)] should let it parse cleanly.
        let json = r#"{
            "id": 8478402,
            "full_name": "Connor McDavid",
            "name_normalized": "connor mcdavid",
            "bio": {}
        }"#;
        let ident: PlayerIdentity = serde_json::from_str(json).unwrap();
        assert_eq!(ident.headshot_canonical_url, None);
        assert_eq!(ident.bio.birth_date, None);
        assert_eq!(ident.bio.rookie_season, None);
    }

    #[test]
    fn l0_hart1_merge_keeps_prior_on_bogus_weight() {
        let mut prior = base_identity();
        let mut incoming = base_identity();
        incoming.bio.weight_lbs = Some(40); // bogus
        prior.merge_with(incoming).unwrap();
        assert_eq!(prior.bio.weight_lbs, Some(193));
    }

    #[test]
    fn l0_hart1_merge_keeps_prior_on_bogus_height() {
        let mut prior = base_identity();
        let mut incoming = base_identity();
        incoming.bio.height_in_inches = Some(48); // bogus
        prior.merge_with(incoming).unwrap();
        assert_eq!(prior.bio.height_in_inches, Some(73));
    }

    #[test]
    fn l0_hart1_merge_immovable_birth_date() {
        let mut prior = base_identity();
        let mut incoming = base_identity();
        incoming.bio.birth_date = Some("2001-01-01".into());
        prior.merge_with(incoming).unwrap();
        // Prior had a non-null birth_date — keep it.
        assert_eq!(prior.bio.birth_date, Some("1997-01-13".into()));
    }

    #[test]
    fn l0_hart1_merge_fills_null_birth_date() {
        let mut prior = base_identity();
        prior.bio.birth_date = None;
        let incoming = base_identity();
        prior.merge_with(incoming).unwrap();
        assert_eq!(prior.bio.birth_date, Some("1997-01-13".into()));
    }

    #[test]
    fn l0_hart1_merge_immovable_draft_details() {
        let mut prior = base_identity();
        let mut incoming = base_identity();
        incoming.bio.draft_year = Some(1999);
        incoming.bio.draft_round = Some(7);
        incoming.bio.draft_overall = Some(202);
        prior.merge_with(incoming).unwrap();
        assert_eq!(prior.bio.draft_year, Some(2015));
        assert_eq!(prior.bio.draft_round, Some(1));
        assert_eq!(prior.bio.draft_overall, Some(1));
    }

    #[test]
    fn l0_hart1_merge_rookie_season_immovable_silent_when_same() {
        let mut prior = base_identity();
        let incoming = base_identity();
        prior.merge_with(incoming).unwrap();
        assert_eq!(prior.bio.rookie_season, Some("20152016".into()));
    }

    #[test]
    fn l0_hart1_merge_rookie_season_mismatch_is_reissue_error() {
        let mut prior = base_identity();
        let mut incoming = base_identity();
        incoming.bio.rookie_season = Some("20212022".into());
        let err = prior.merge_with(incoming).unwrap_err();
        assert_eq!(
            err,
            IdentityMergeError::LikelyIdReissue {
                id: PlayerId(8478402),
                prior_rookie_season: Some("20152016".into()),
                incoming_rookie_season: Some("20212022".into()),
            }
        );
        // Critically: prior must be unchanged after a rejected merge.
        assert_eq!(prior.bio.rookie_season, Some("20152016".into()));
        assert_eq!(prior.bio.draft_year, Some(2015));
    }

    #[test]
    fn l0_hart1_merge_rookie_season_fills_null() {
        let mut prior = base_identity();
        prior.bio.rookie_season = None;
        let incoming = base_identity();
        prior.merge_with(incoming).unwrap();
        assert_eq!(prior.bio.rookie_season, Some("20152016".into()));
    }

    #[test]
    fn l0_hart1_merge_shoots_catches_immovable_on_mismatch() {
        let mut prior = base_identity();
        let mut incoming = base_identity();
        incoming.bio.shoots_catches = Some("R".into());
        prior.merge_with(incoming).unwrap();
        // Prior had "L"; mismatch keeps prior.
        assert_eq!(prior.bio.shoots_catches, Some("L".into()));
    }

    #[test]
    fn l0_hart1_merge_fills_name_when_incoming_better() {
        let mut prior = base_identity();
        prior.full_name = "C. McDavid".into();
        let incoming = base_identity();
        prior.merge_with(incoming).unwrap();
        assert_eq!(prior.full_name, "Connor McDavid");
    }

    /// B1: explicit boundary tests for the sanity-floor ranges.
    /// Off-by-one in `..=` vs `..` would silently slip past the
    /// proptest (which never samples boundary values directly).
    #[test]
    fn l0_hart1_merge_weight_boundaries() {
        // weight=99 rejected (one below floor)
        let mut p = base_identity();
        let mut inc = base_identity();
        inc.bio.weight_lbs = Some(99);
        p.merge_with(inc).unwrap();
        assert_eq!(p.bio.weight_lbs, Some(193), "weight=99 must be rejected");

        // weight=100 accepted (exact floor)
        let mut p = base_identity();
        let mut inc = base_identity();
        inc.bio.weight_lbs = Some(100);
        p.merge_with(inc).unwrap();
        assert_eq!(p.bio.weight_lbs, Some(100), "weight=100 must be accepted");

        // weight=350 accepted (exact ceiling)
        let mut p = base_identity();
        let mut inc = base_identity();
        inc.bio.weight_lbs = Some(350);
        p.merge_with(inc).unwrap();
        assert_eq!(p.bio.weight_lbs, Some(350), "weight=350 must be accepted");

        // weight=351 rejected (one above ceiling)
        let mut p = base_identity();
        let mut inc = base_identity();
        inc.bio.weight_lbs = Some(351);
        p.merge_with(inc).unwrap();
        assert_eq!(p.bio.weight_lbs, Some(193), "weight=351 must be rejected");
    }

    #[test]
    fn l0_hart1_merge_height_boundaries() {
        // height=59 rejected
        let mut p = base_identity();
        let mut inc = base_identity();
        inc.bio.height_in_inches = Some(59);
        p.merge_with(inc).unwrap();
        assert_eq!(
            p.bio.height_in_inches,
            Some(73),
            "height=59 must be rejected"
        );

        // height=60 accepted
        let mut p = base_identity();
        let mut inc = base_identity();
        inc.bio.height_in_inches = Some(60);
        p.merge_with(inc).unwrap();
        assert_eq!(
            p.bio.height_in_inches,
            Some(60),
            "height=60 must be accepted"
        );

        // height=84 accepted
        let mut p = base_identity();
        let mut inc = base_identity();
        inc.bio.height_in_inches = Some(84);
        p.merge_with(inc).unwrap();
        assert_eq!(
            p.bio.height_in_inches,
            Some(84),
            "height=84 must be accepted"
        );

        // height=85 rejected
        let mut p = base_identity();
        let mut inc = base_identity();
        inc.bio.height_in_inches = Some(85);
        p.merge_with(inc).unwrap();
        assert_eq!(
            p.bio.height_in_inches,
            Some(73),
            "height=85 must be rejected"
        );
    }

    /// B2: every `if foo.is_some()` guard must keep prior intact when
    /// incoming is None. Checks the negative branch of the
    /// most-recent-non-null-wins fields.
    #[test]
    fn l0_hart1_merge_keeps_prior_on_none_incoming() {
        let mut prior = base_identity();
        let mut incoming = base_identity();

        // Wipe every Optional on incoming.
        incoming.bio.birth_date = None;
        incoming.bio.birth_country = None;
        incoming.bio.nationality_code = None;
        incoming.bio.height_in_inches = None;
        incoming.bio.weight_lbs = None;
        incoming.bio.draft_year = None;
        incoming.bio.draft_round = None;
        incoming.bio.draft_overall = None;
        incoming.bio.shoots_catches = None;
        incoming.bio.rookie_season = None;
        incoming.headshot_canonical_url = None;

        prior.merge_with(incoming).unwrap();

        assert_eq!(prior.bio.birth_date, Some("1997-01-13".into()));
        assert_eq!(prior.bio.birth_country, Some("CAN".into()));
        assert_eq!(prior.bio.nationality_code, Some("CAN".into()));
        assert_eq!(prior.bio.height_in_inches, Some(73));
        assert_eq!(prior.bio.weight_lbs, Some(193));
        assert_eq!(prior.bio.draft_year, Some(2015));
        assert_eq!(prior.bio.draft_round, Some(1));
        assert_eq!(prior.bio.draft_overall, Some(1));
        assert_eq!(prior.bio.shoots_catches, Some("L".into()));
        assert_eq!(prior.bio.rookie_season, Some("20152016".into()));
        assert!(prior.headshot_canonical_url.is_some());
    }

    /// B3: merging the same incoming twice yields the same result as
    /// merging it once. Catches accumulator bugs (e.g. concatenating
    /// names instead of replacing).
    #[test]
    fn l0_hart1_merge_is_idempotent() {
        let mut once = base_identity();
        let mut twice = base_identity();

        // Drift prior so merge actually does something.
        once.bio.weight_lbs = Some(180);
        twice.bio.weight_lbs = Some(180);
        once.bio.shoots_catches = None;
        twice.bio.shoots_catches = None;

        let incoming = base_identity();
        once.merge_with(incoming.clone()).unwrap();

        twice.merge_with(incoming.clone()).unwrap();
        twice.merge_with(incoming).unwrap();

        assert_eq!(once.full_name, twice.full_name);
        assert_eq!(once.bio.weight_lbs, twice.bio.weight_lbs);
        assert_eq!(once.bio.shoots_catches, twice.bio.shoots_catches);
        assert_eq!(once.bio.rookie_season, twice.bio.rookie_season);
        assert_eq!(once.headshot_canonical_url, twice.headshot_canonical_url);
    }

    proptest::proptest! {
        /// Merge policy: bad-incoming values never poison good prior values.
        /// proptest spans the bogus ranges and asserts prior is preserved.
        #[test]
        fn merge_policy_proptest(
            prior_w in 100u32..=350,
            prior_h in 60u32..=84,
            bad_w_low  in 0u32..100,
            bad_w_high in 351u32..1000,
            bad_h_low  in 0u32..60,
            bad_h_high in 85u32..120,
        ) {
            for &bad_w in &[bad_w_low, bad_w_high] {
                for &bad_h in &[bad_h_low, bad_h_high] {
                    let mut prior = base_identity();
                    prior.bio.weight_lbs = Some(prior_w);
                    prior.bio.height_in_inches = Some(prior_h);

                    let mut incoming = base_identity();
                    incoming.bio.weight_lbs = Some(bad_w);
                    incoming.bio.height_in_inches = Some(bad_h);

                    prior.merge_with(incoming).unwrap();
                    proptest::prop_assert_eq!(prior.bio.weight_lbs, Some(prior_w));
                    proptest::prop_assert_eq!(prior.bio.height_in_inches, Some(prior_h));
                }
            }
        }
    }
}
