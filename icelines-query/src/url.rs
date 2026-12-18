pub use icelines_query_contract::stats_catalog::combine_filter_exprs;
pub use icelines_query_contract::url_input::parse_filters_from_query;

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
