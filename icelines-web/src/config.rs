//! `WebConfig` — minimal config slice for `WebState`.
//!
//! The full `Config` lives in `icelines-cli` (consumer crate) and
//! cannot be imported from `icelines-web` without inverting the
//! crate dependency chain. King.1.x patch (broadcast review) advances
//! the active-(season, season_type) plumbing from King.6 → King.1.4 by
//! defining a tiny independent slice here that the askama base
//! template can render.
//!
//! Persistent report toggles still live with the CLI/TUI `Config`
//! type. The web crate cannot import that type without inverting the
//! dependency chain, so `/admin` labels report-toggle writes as deferred
//! instead of pretending runtime web state is durable.
//!
//! Long-term plumbing options:
//!
//! 1. **Move `Config` to `icelines-core`** — proper fix. Inverts the
//!    today's "config-is-cli-concern" assumption. Touches every
//!    `Config::load()` callsite (~15 in icelines-cli).
//! 2. **Pass a serializable snapshot** — `icelines-cli` builds a
//!    snapshot at boot, hands it to `icelines-web`. King.6's PATCH
//!    `/api/v1/reports` writes back through a callback. Smaller blast
//!    radius but two sources of truth.
//! 3. **Define `Config` trait in `icelines-core`, impl in `cli`** —
//!    most flexible, most boilerplate.
//!
//! Today this `WebConfig` struct is intentionally only the runtime
//! active-season slice.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Active-season slice the web layer needs at render time.
///
/// Today this is constructed by `commands::serve` from the CLI's
/// `Config::load()` result. Do not add persistent report toggles here
/// without first moving the durable config contract to a shared crate.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebConfig {
    /// Active season in `YYYYZZZZ` form (e.g. `"20252026"`).
    pub active_season: String,
    /// Active season type (`"regular"` or `"playoff"`).
    pub active_season_type: String,
    /// Human-friendly label rendered in the active-(season, type)
    /// header on every page (`l1_html_each_route_has_active_season_header`
    /// fence). Pre-formatted by the constructor so handlers don't
    /// hold the `Config` lock for a string format.
    pub active_label: String,
    /// Durable named layout store passed in by the CLI boot layer.
    pub layout_store_path: PathBuf,
    /// Runtime acquisition permission supplied by the CLI's live-feed policy.
    #[serde(default = "refresh_enabled")]
    pub date_range_refresh_enabled: bool,
}

impl Default for WebConfig {
    /// Default to the current season, regular. Used by tests and as a
    /// safe boot value before `commands::serve` overwrites with the
    /// real config-derived value.
    fn default() -> Self {
        let active_season = icelines_query_contract::season::CURRENT_SEASON_STR.to_owned();
        let active_season_type = "regular".to_owned();
        Self {
            active_label: format_label(&active_season, &active_season_type),
            active_season,
            active_season_type,
            layout_store_path: default_layout_store_path(),
            date_range_refresh_enabled: true,
        }
    }
}

impl WebConfig {
    pub fn new(active_season: impl Into<String>, active_season_type: impl Into<String>) -> Self {
        let active_season = active_season.into();
        let active_season_type = active_season_type.into();
        Self {
            active_label: format_label(&active_season, &active_season_type),
            active_season,
            active_season_type,
            layout_store_path: default_layout_store_path(),
            date_range_refresh_enabled: true,
        }
    }

    pub fn with_layout_store_path(mut self, path: PathBuf) -> Self {
        self.layout_store_path = path;
        self
    }
}

fn refresh_enabled() -> bool {
    true
}

/// Format a `YYYYZZZZ` season + type into the header label used by
/// every page (e.g. `"2025-26 · Regular"`). Defensively returns the
/// raw string if the season doesn't parse.
fn format_label(season: &str, season_type: &str) -> String {
    if season.len() != 8 {
        return format!("{season} · {season_type}");
    }

    let yy_start = &season[2..4];
    let yy_end = &season[6..8];
    let pretty_type = match season_type {
        "regular" => "Regular",
        "playoff" => "Playoff",
        other => other,
    };
    format!("{yy_start}-{yy_end} · {pretty_type}")
}

fn default_layout_store_path() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(".icelines")
        .join("layouts.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// l0_active_label_format
    /// — broadcast finding: every page's sticky header shows the
    ///   active (season, season_type). Lock the format here so the
    ///   askama template can rely on it.
    #[test]
    fn l0_active_label_format() {
        assert_eq!(
            WebConfig::new("20252026", "regular").active_label,
            "25-26 · Regular"
        );
        assert_eq!(
            WebConfig::new("20242025", "playoff").active_label,
            "24-25 · Playoff"
        );
    }

    /// l0_default_uses_current_season
    /// — Default boot value should track `CURRENT_SEASON_STR` so a
    ///   freshly-spawned WebState is never stuck on a stale season.
    #[test]
    fn l0_default_uses_current_season() {
        let cfg = WebConfig::default();
        assert_eq!(cfg.active_season, icelines_query_contract::season::CURRENT_SEASON_STR);
        assert_eq!(cfg.active_season_type, "regular");
    }

    /// l0_malformed_season_falls_back_to_raw
    /// — defensive: if `commands::serve` somehow hands us a
    ///   non-`YYYYZZZZ` string, we don't panic; we render it raw.
    #[test]
    fn l0_malformed_season_falls_back_to_raw() {
        let cfg = WebConfig::new("not-a-season", "regular");
        assert!(cfg.active_label.contains("not-a-season"));
    }
}
