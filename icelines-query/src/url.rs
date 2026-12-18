pub use icelines_query_contract::stats_catalog::combine_filter_exprs;
pub use icelines_query_contract::url_input::parse_filters_from_query;

/// Wave 17 fix — partition raw filter strings into the
/// new-pipeline plans (handled by `parse_query`) vs
/// legacy-residue (handled by `combine_filter_exprs` →
/// `parse_filter_expr`). Mirrors the CLI's dispatch.
///
/// Returns `(new_plans, legacy_residue, helpful_errors)`:
///   - `new_plans`: parsed via the new pipeline; eval via
///     `Constraint::matches`.
///   - `legacy_residue`: filter strings the new parser
///     rejected for non-helpful reasons; pass to legacy.
///   - `helpful_errors`: parse errors with helpful
///     diagnostics (IncompatiblePredicate / EmptySet /
///     FeatureNotYet / UnknownWindowUnit / ZeroWindowSize
///     / WindowSizeOutOfRange) — surface these instead
///     of falling through to the legacy parser which
///     would give a worse "no op" error.
pub fn partition_new_pipeline_filters(
    raw: &[String],
) -> (Vec<crate::QueryPlan>, Vec<String>, Vec<String>) {
    let mut plans: Vec<crate::QueryPlan> = Vec::new();
    let mut legacy: Vec<String> = Vec::new();
    let mut helpful: Vec<String> = Vec::new();
    for raw_str in raw {
        match crate::parse_query(crate::FilterInput::Cli(raw_str.clone())) {
            Ok(plan) => plans.push(plan),
            Err(es) => {
                let prefer_new = es.iter().any(|e| {
                    matches!(
                        e,
                        crate::ParseError::IncompatiblePredicate { .. }
                            | crate::ParseError::EmptySet { .. }
                            | crate::ParseError::FeatureNotYet { .. }
                            | crate::ParseError::UnknownWindowUnit { .. }
                            | crate::ParseError::ZeroWindowSize { .. }
                            | crate::ParseError::WindowSizeOutOfRange { .. }
                    )
                });
                if prefer_new {
                    for e in es {
                        helpful.push(format!("--filter {raw_str:?}: {e}"));
                    }
                } else {
                    legacy.push(raw_str.clone());
                }
            }
        }
    }
    (plans, legacy, helpful)
}

/// Prepare filters for a surface that uses the query contract.
pub fn prepare_leaderboard_filters(
    raw: &[String],
) -> icelines_query_contract::leaderboard::LeaderboardFilters {
    use icelines_query_contract::leaderboard::{LeaderboardFilter, LeaderboardFilters};

    let (plans, legacy, errors) = partition_new_pipeline_filters(raw);
    let prepared = plans
        .into_iter()
        .map(|plan| Box::new(plan) as Box<dyn LeaderboardFilter>)
        .collect();
    LeaderboardFilters {
        prepared,
        legacy,
        errors,
    }
}

impl icelines_query_contract::leaderboard::LeaderboardFilter for crate::QueryPlan {
    fn matches(
        &self,
        player: &icelines_query_contract::player_read::PlayerRead<'_>,
        provider: &dyn icelines_query_contract::query_provider::DataProvider,
        season: u32,
        today: chrono::NaiveDate,
    ) -> bool {
        let context = crate::EvalCtx::new(provider, crate::StrictMode::Off, false, today, season);
        self.root.matches_read(player, &context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use icelines_query_contract::stats_catalog::{FilterExpr, FilterOp, StatId};

    #[test]
    fn repeated_filters_preserve_order_and_decode_form_values() {
        let got = parse_filters_from_query(
            "sort=points&filter=g%3E%3D30&filter=country%3DCAN+OR+country%3DUSA&filter=",
        );
        assert_eq!(got, vec!["g>=30", "country=CAN OR country=USA"]);
    }

    #[test]
    fn repeated_filters_compose_as_and() {
        let raw = vec!["g>=30".to_string(), "a>=40".to_string()];
        let combined = combine_filter_exprs(&raw)
            .expect("filters should parse")
            .expect("combined filter");

        match combined {
            FilterExpr::And(left, right) => {
                let left = left.as_atom().expect("left atom");
                let right = right.as_atom().expect("right atom");
                assert_eq!(left.stat, StatId::Goals);
                assert_eq!(left.op, FilterOp::Min);
                assert_eq!(right.stat, StatId::Assists);
                assert_eq!(right.op, FilterOp::Min);
            }
            other => panic!("expected AND composition, got {other:?}"),
        }
    }

    #[test]
    fn empty_repeated_filter_set_has_no_expression() {
        let combined = combine_filter_exprs(&[]).expect("empty filter set is valid");
        assert!(combined.is_none());
    }
}
