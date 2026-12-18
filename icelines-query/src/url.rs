use icelines_core::stats_catalog::{parse_filter_expr, FilterExpr, FilterParseError};

pub use icelines_query_contract::url_input::parse_filters_from_query;

/// Combine multiple filter strings into one catalog `FilterExpr`.
///
/// Each string is parsed independently, then repeated filters are joined with
/// top-level AND. This mirrors repeated CLI `--filter` semantics.
pub fn combine_filter_exprs(raw: &[String]) -> Result<Option<FilterExpr>, FilterParseError> {
    let mut combined: Option<FilterExpr> = None;
    for raw_str in raw {
        let parsed = parse_filter_expr(raw_str)?;
        combined = Some(match combined {
            None => parsed,
            Some(existing) => FilterExpr::And(Box::new(existing), Box::new(parsed)),
        });
    }
    Ok(combined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use icelines_core::stats_catalog::{FilterOp, StatId};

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
