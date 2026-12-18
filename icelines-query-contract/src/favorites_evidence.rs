//! Cached game lines and background career enrichment for favorites.

use std::{collections::BTreeMap, future::Future, pin::Pin};

pub type PlayerAugmentation<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

pub trait FavoritesEvidence<Line>: Send + Sync {
    fn skater_lines(&self, date: &str, player_ids: &[u32]) -> BTreeMap<u32, Line>;

    fn augment_player<'a>(
        &'a self,
        display: &'a str,
        normalized: &'a str,
    ) -> PlayerAugmentation<'a>;
}
