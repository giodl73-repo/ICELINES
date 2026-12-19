pub use icelines_rinkcraft_kit::rinkcraft_game::*;

#[cfg(test)]
mod tests {
    use super::*;
    fn rules() -> GameRules {
        GameRules {
            schema: RULES_SCHEMA.into(),
            version: "test".into(),
            title: "Neutral game rules".into(),
            standard_array: [17, 16, 15, 13, 11, 9],
            templates: vec![GameTemplate {
                id: "test".into(),
                branch: Branch::Skater,
                class_id: "test".into(),
                class_name: "Test".into(),
                specialty: "Route reader".into(),
                description: "A fictional test build.".into(),
                priority: [2, 4, 1, 0, 5, 3],
                task_skills: vec!["Outlet".into()],
                methods: vec!["Quick exchange".into()],
                tendencies: vec![],
                playbook_options: vec!["High support".into()],
            }],
        }
    }
    fn request(scores: ScoreMethod) -> BuildRequest {
        BuildRequest {
            template_id: "test".into(),
            name: "Fictional skater".into(),
            position: "F".into(),
            scores,
            inspiration: None,
        }
    }
    #[test]
    fn priorities_differentiate_without_measuring_a_player() {
        let p = build(&rules(), request(ScoreMethod::StandardArray)).unwrap();
        assert_eq!(
            p.capabilities.iter().map(|a| a.score).collect::<Vec<_>>(),
            vec![13, 15, 17, 9, 16, 11]
        );
        assert!(p
            .capabilities
            .iter()
            .all(|a| a.source == "game_rules_not_nhl_assessment"));
        assert_eq!(p.profile_kind, "fictional_game_character");
    }
    #[test]
    fn seeded_rolls_replay_and_drop_one_minimum() {
        let a = build(&rules(), request(ScoreMethod::Roll { seed: 42 })).unwrap();
        let b = build(&rules(), request(ScoreMethod::Roll { seed: 42 })).unwrap();
        assert_eq!(a.dice, b.dice);
        assert_eq!(a.capabilities, b.capabilities);
        assert_eq!(a.dice.len(), 6);
        for (d, total) in a.dice.iter().zip(&a.rolled_totals) {
            assert!(d.iter().all(|x| (1..=6).contains(x)));
            assert_eq!(*total, d.iter().sum::<u8>() - d.iter().min().unwrap());
        }
        let c = build(&rules(), request(ScoreMethod::Roll { seed: 43 })).unwrap();
        assert_ne!(a.dice, c.dice);
    }
    #[test]
    fn manual_values_are_not_reordered_and_bounds_are_real() {
        let p = build(
            &rules(),
            request(ScoreMethod::Manual {
                scores: [1, 2, 3, 18, 19, 20],
            }),
        )
        .unwrap();
        assert_eq!(p.capabilities[0].score, 1);
        assert!(build(&rules(), request(ScoreMethod::Manual { scores: [0; 6] })).is_err());
        assert!(build(&rules(), request(ScoreMethod::Manual { scores: [21; 6] })).is_err());
    }
    #[test]
    fn branches_and_labels_never_mix() {
        let mut r = rules();
        r.templates[0].branch = Branch::Goalie;
        assert!(build(&r, request(ScoreMethod::StandardArray)).is_err());
        let mut req = request(ScoreMethod::StandardArray);
        req.position = "G".into();
        let p = build(&r, req).unwrap();
        assert_eq!(p.capabilities[0].label, "Tracking");
        assert_eq!(p.capabilities[5].label, "Puck Play");
    }
    #[test]
    fn invalid_priorities_and_schema_are_rejected() {
        let mut r = rules();
        r.templates[0].priority = [0; 6];
        assert!(r.validate().is_err());
        r = rules();
        r.templates.push(r.templates[0].clone());
        assert!(r.validate().is_err());
        r = rules();
        r.schema = "rinkcraft.character-catalog.v1".into();
        assert!(r.validate().is_err());
    }
    #[test]
    fn inspiration_is_provenance_not_rating_input() {
        let mut r = request(ScoreMethod::Roll { seed: 42 });
        let a = build(&rules(), r.clone()).unwrap();
        r.inspiration = Some(Inspiration {
            player_id: 1,
            player_name: "Inspiration only".into(),
            evidence_season: 20252026,
            documentary_catalog_sha256: None,
        });
        let b = build(&rules(), r).unwrap();
        assert_eq!(a.capabilities, b.capabilities);
        assert!(b.inspiration.is_some());
    }
    #[test]
    fn exported_profiles_roundtrip_and_reject_rating_tampering() {
        let rules_json = serde_json::to_string(&rules()).unwrap();
        let p = build(&rules(), request(ScoreMethod::Roll { seed: 42 })).unwrap();
        let data = serde_json::to_string(&p).unwrap();
        assert_eq!(import_from_json(&rules_json, &data).unwrap(), data);
        let mut tampered = serde_json::to_value(&p).unwrap();
        tampered["capabilities"][0]["score"] = serde_json::json!(20);
        assert!(import_from_json(&rules_json, &tampered.to_string()).is_err());
        let mut changed = rules();
        changed.version = "different".into();
        assert!(import_from_json(&serde_json::to_string(&changed).unwrap(), &data).is_err());
    }
    #[test]
    fn json_boundary_rejects_unknown_and_oversized_input() {
        let rules_json = serde_json::to_string(&rules()).unwrap();
        let req = serde_json::to_value(request(ScoreMethod::StandardArray)).unwrap();
        let mut invalid = req.clone();
        invalid["verified_nhl_rating"] = serde_json::json!(true);
        assert!(build_from_json(&rules_json, &invalid.to_string()).is_err());
        assert!(build_from_json(&"x".repeat(65537), &req.to_string()).is_err());
        let game = build_from_json(&rules_json, &req.to_string()).unwrap();
        assert!(
            serde_json::from_str::<crate::view_model::rinkcraft_character::CharacterCatalog>(&game)
                .is_err()
        );
    }
}
