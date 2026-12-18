//! Admitted skater measurements and their source provenance.

use std::collections::BTreeMap;

pub struct Measurements {
    pub values: BTreeMap<String, f64>,
    pub source_credit: String,
    pub notes: Vec<String>,
}
