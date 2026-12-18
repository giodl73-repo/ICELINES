//! Browser bindings around the shared normalized IceLines engine.
//! This crate takes bytes, never paths or network handles. One worker owns it.
#![deny(unsafe_code)]

use std::collections::{HashMap, HashSet, VecDeque};

use chrono::NaiveDate;
use icelines_core::identity::PlayerId;
use icelines_core::model::{Position, Season};
use icelines_core::season_stats::SeasonType;
#[cfg(feature = "sparse-storage")]
use icelines_core::sparse_season::SparseSeasonRepository;
#[cfg(not(feature = "sparse-storage"))]
use icelines_core::stats_repository::StatsRepository;
use icelines_core::SeasonStatsRead;
#[cfg(not(feature = "sparse-storage"))]
type PackageRepository = StatsRepository;
#[cfg(feature = "sparse-storage")]
type PackageRepository = SparseSeasonRepository;
use icelines_core::source_normalization::{
    build_goalie_identity, build_goalie_season_stats, build_identity, build_skater_stats,
    NormalizationError,
};
use icelines_query::{
    DataProvider, EvalCtx, FetchError, FetchEvent, FilterInput, PlanRequirement, StrictMode,
};
use icelines_sources::schema::SkaterStats;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use wasm_bindgen::prelude::*;

mod package_limits;

const MAX_PACKAGE_BYTES: usize = 100 * 1024 * 1024;
const MAX_RESIDENT_WINDOWS: usize = 8;
const MAX_RESIDENT_INPUT_BYTES: usize = 64 * 1024 * 1024;

pub use icelines_sources::schema::SeasonPackage;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("invalid package: {0}")]
    InvalidPackage(String),
    #[error("invalid query: {0}")]
    InvalidQuery(String),
    #[error("missing data: {0}")]
    MissingData(String),
    #[error(transparent)]
    Normalize(#[from] NormalizationError),
    #[error(transparent)]
    Repository(#[from] icelines_core::stats_repository::RepoError),
    #[cfg(feature = "sparse-storage")]
    #[error(transparent)]
    Sparse(#[from] icelines_core::sparse_season::SparseSeasonError),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryRequest {
    pub filter: String,
    pub sort: String,
    pub goalies: bool,
    #[serde(default)]
    pub minimum_games: Option<u32>,
    pub today: String,
}

#[derive(Debug, Serialize)]
pub struct PlayerRow {
    pub player_id: u32,
    pub name: String,
    pub team: String,
    pub position: String,
    pub gp: u32,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    pub pace_82: Option<f64>,
    pub save_pct: Option<f64>,
    pub gaa: Option<f64>,
    pub wins: Option<u32>,
    pub hits: Option<u32>,
    pub blocked_shots: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct QueryResult {
    pub schema_version: u32,
    pub season: u32,
    pub season_type: SeasonType,
    pub revision: String,
    pub source: String,
    pub observed_at: Option<String>,
    pub fetched_at: Option<String>,
    pub missing_sources: Vec<String>,
    pub minimum_games: u32,
    pub pace_minimum_games: u32,
    pub rows: Vec<PlayerRow>,
}

#[derive(Debug, Serialize)]
struct PackageMetadata<'a> {
    schema_version: u32,
    season: u32,
    season_type: &'a SeasonType,
    source: &'a str,
    observed_at: &'a Option<String>,
    fetched_at: &'a Option<String>,
}

#[derive(Debug, Serialize)]
struct PlayerHistory {
    schema_version: u32,
    player_id: u32,
    rows: Vec<PlayerHistoryRow>,
}

#[derive(Debug, Serialize)]
struct PlayerHistoryRow {
    season: u32,
    season_type: SeasonType,
    revision: String,
    source: String,
    observed_at: Option<String>,
    fetched_at: Option<String>,
    goalie: Option<bool>,
    player: Option<PlayerRow>,
}

fn project_player<R: SeasonStatsRead>(
    view: &icelines_core::stats_repository::ReadPlayerView<'_, R>,
) -> PlayerRow {
    let goalie = view.stats.goalie();
    PlayerRow {
        player_id: view.identity.id.0,
        name: view.identity.full_name.clone(),
        team: view.team_display().to_owned(),
        position: format!("{:?}", view.position()),
        gp: view.gp(),
        goals: view.goals(),
        assists: view.assists(),
        points: view.points(),
        pace_82: view.pace_82(),
        save_pct: goalie.and_then(|g| g.save_pct).map(f64::from),
        gaa: goalie.and_then(|g| g.goals_against_average).map(f64::from),
        wins: goalie.map(|g| g.wins),
        hits: view.hits(),
        blocked_shots: view.blocked_shots(),
    }
}

struct PreparedProvider;
impl DataProvider for PreparedProvider {
    fn ensure(&self, _: &PlanRequirement, _: &mut dyn FnMut(FetchEvent)) -> Result<(), FetchError> {
        Err(FetchError::DataMissingNoFetch {
            what: "browser queries require prepared data".into(),
        })
    }
}

struct ActivePackage {
    package: SeasonPackage,
    repository: PackageRepository,
    revision: String,
    input_bytes: usize,
}

#[wasm_bindgen]
pub struct BrowserEngine {
    active: Option<ActivePackage>,
    resident: VecDeque<ActivePackage>,
}

impl Default for BrowserEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl BrowserEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            active: None,
            resident: VecDeque::new(),
        }
    }

    /// Stage and validate before replacing the active repository.
    pub fn load_package(&mut self, bytes: &[u8]) -> Result<String, JsValue> {
        self.load_bytes(bytes)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn query(&self, request: &str) -> Result<String, JsValue> {
        let request: QueryRequest = serde_json::from_str(request)
            .map_err(|e| JsValue::from_str(&format!("invalid query: {e}")))?;
        let result = self
            .execute(&request)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_json::to_string(&result).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Return the validated active header without decoding the raw package again.
    pub fn package_metadata(&self) -> Result<String, JsValue> {
        let metadata = self
            .active_metadata()
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_json::to_string(&metadata).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn export_package(&self) -> Result<Vec<u8>, JsValue> {
        let active = self
            .active
            .as_ref()
            .ok_or_else(|| JsValue::from_str("missing data: load a package"))?;
        serde_json::to_vec(&active.package).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Stateless workload projection; never mutates resident packages or ratings.
    pub fn deployment_report(
        &self,
        bytes: &[u8],
        player: u32,
        season: u32,
        game_type: u8,
        goalie: bool,
        source_url: &str,
    ) -> Result<String, JsValue> {
        let card = icelines_sources::nhl::deployment::parse(
            bytes, player, season, game_type, goalie, source_url,
        )
        .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&card).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn current_season(&self) -> u32 {
        icelines_core::CURRENT_SEASON
    }
    /// Stateless supplied-cohort research records; no package or rating mutation.
    pub fn seasonal_record_catalog(&self, input: &[u8]) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_seasonal_records::evaluate_json(input)
            .map_err(|e| JsValue::from_str(&e))
    }
    /// Simple supplied-cohort 1–20 stat estimates, shared with the native scorer.
    pub fn stat_attribute_catalog(&self, input: &str) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_stat_scores::evaluate_json(input)
            .map_err(|e| JsValue::from_str(&e))
    }
    /// Select precomputed estimates without crossing actor, season or GP boundaries.
    pub fn stat_attribute_profile(
        &self,
        source: &str,
        player_id: u32,
        season: u32,
        games: u32,
    ) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_stat_scores::catalog_profile_json(
            source, player_id, season, games,
        )
        .map_err(|e| JsValue::from_str(&e))
    }
    /// Apply the same snapshot-aware attachment used by native profiles.
    pub fn profile_stat_attributes(&self, source: &str, profile: &str) -> Result<String, JsValue> {
        let catalog = icelines_core::view_model::rinkcraft_stat_scores::Catalog::from_json(source)
            .map_err(|e| JsValue::from_str(&e))?;
        let mut profile: icelines_core::view_model::rinkcraft_profile::RinkcraftStatProfile =
            serde_json::from_str(profile).map_err(|e| JsValue::from_str(&e.to_string()))?;
        icelines_core::view_model::rinkcraft_profile::attach_stat_attribute_catalog(
            &mut profile,
            &catalog,
        )
        .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&serde_json::json!({"stat_attribute_seasons":profile.stat_attribute_seasons,"stat_attribute_changes":profile.stat_attribute_changes,"deployment_evidence":profile.deployment_evidence,"limitations":profile.limitations})).map_err(|e|JsValue::from_str(&e.to_string()))
    }
    /// Same goalie-event projection used by native profiles; never scores abilities.
    pub fn profile_goalie_puck(&self, source: &str, profile: &str) -> Result<String, JsValue> {
        let mut profile: icelines_core::view_model::rinkcraft_profile::RinkcraftStatProfile =
            serde_json::from_str(profile).map_err(|e| JsValue::from_str(&e.to_string()))?;
        icelines_core::view_model::rinkcraft_goalie_puck::attach(&mut profile, source)
            .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&profile.goalie_puck_events).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    /// Versioned one/two/three-stat conjunctions, separate from classes and abilities.
    /// Select front-card tasks without altering earned feats or their measurements.
    pub fn task_repertoire(&self, source: &str) -> Result<String, JsValue> {
        let profile: icelines_core::view_model::rinkcraft_achievements::AchievementProfile = serde_json::from_str(source).map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_json::to_string(&icelines_core::view_model::rinkcraft_task_repertoire::select(&profile)).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn achievement_catalog(&self, reports: &[u8], rules: &str) -> Result<String, JsValue> {
        let input = icelines_sources::nhl::achievements::parse(reports)
            .map_err(|e| JsValue::from_str(&e))?;
        let rules: Vec<icelines_core::view_model::rinkcraft_achievements::Rule> =
            serde_json::from_str(rules).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let catalog = icelines_core::view_model::rinkcraft_achievements::evaluate(&input, &rules)
            .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&catalog).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Select an already validated window by exact revision; never fetch or save.
    pub fn select_resident(&mut self, revision: &str) -> Result<(), JsValue> {
        self.select_revision(revision)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn resident_revisions(&self) -> String {
        serde_json::to_string(
            &self
                .resident
                .iter()
                .chain(self.active.iter())
                .map(|window| &window.revision)
                .collect::<Vec<_>>(),
        )
        .expect("revision strings serialize")
    }

    pub fn unload_active(&mut self) {
        self.active = None;
    }

    /// Stateless projection: schedule acquisition never replaces season stats.
    pub fn schedule_week(&self, bytes: &[u8]) -> Result<String, JsValue> {
        if bytes.len() > 2 * 1024 * 1024 {
            return Err(JsValue::from_str("Schedule response exceeds 2 MiB"));
        }
        let raw: serde_json::Value = serde_json::from_slice(bytes)
            .map_err(|e| JsValue::from_str(&format!("invalid schedule: {e}")))?;
        let games = icelines_sources::nhl::schedule::parse_game_week(&raw)
            .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&games).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn player_detail(&self, player_id: u32) -> Result<String, JsValue> {
        let active = self
            .active
            .as_ref()
            .ok_or_else(|| JsValue::from_str("missing data: load a package"))?;
        let view = active
            .repository
            .read_league(Season(active.package.season), active.package.season_type)
            .find(|view| view.id().0 == player_id)
            .ok_or_else(|| JsValue::from_str("missing data: player absent in this season"))?;
        serde_json::to_string(&serde_json::json!({
            "schema_version": 1, "revision": active.revision,
            "season": active.package.season, "season_type": active.package.season_type,
            "identity": view.identity, "stats": view.stats,
            "history": self.history(player_id),
        }))
        .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Same profile semantics as native IceLines, limited to resident packages.
    pub fn rinkcraft_profile(&self, request: &str) -> Result<String, JsValue> {
        let request = serde_json::from_str(request)
            .map_err(|e| JsValue::from_str(&format!("invalid profile request: {e}")))?;
        let profile = self
            .prepared_rinkcraft_profile(request)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_json::to_string(&profile).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    /// Curated research input is explicitly supplied; no stat-to-class inference or IO.
    pub fn numerical_catalog(&self, source: &str, season: Option<u32>) -> Result<String, JsValue> {
        let h = icelines_core::view_model::rinkcraft_history::parse_source(source)
            .map_err(|e| JsValue::from_str(&e))?;
        let view = h.catalog_view(season).map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&view).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn numerical_snapshot(
        &self,
        source: &str,
        player_id: u32,
        first: Option<u32>,
        last: Option<u32>,
        exact: Option<u32>,
    ) -> Result<String, JsValue> {
        let h = icelines_core::view_model::rinkcraft_history::parse_source(source)
            .map_err(|e| JsValue::from_str(&e))?;
        let selected = h
            .snapshot(player_id, first, last, exact)
            .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&selected).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn numerical_history(
        &self,
        catalog: &str,
        player_id: u32,
        first: Option<u32>,
        last: Option<u32>,
    ) -> Result<String, JsValue> {
        let history = icelines_core::view_model::rinkcraft_history::parse_source(catalog)
            .map_err(|e| JsValue::from_str(&e))?;
        let card = history
            .card(player_id, first, last)
            .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&card).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn numerical_evidence(
        &self,
        catalog: &str,
        player_id: u32,
        ceiling: Option<u32>,
    ) -> Result<String, JsValue> {
        let c = icelines_core::view_model::rinkcraft_numbers::parse_catalog(catalog)
            .map_err(|e| JsValue::from_str(&e))?;
        let card = c
            .card(player_id, ceiling)
            .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&card).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn numerical_comparison(
        &self,
        catalog: &str,
        left: u32,
        right: u32,
    ) -> Result<String, JsValue> {
        let c = icelines_core::view_model::rinkcraft_numbers::parse_catalog(catalog)
            .map_err(|e| JsValue::from_str(&e))?;
        let comparison = c.compare(left, right).map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&comparison).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn game_character(&self, rules: &str, request: &str) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_game::build_from_json(rules, request)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn possession_session(
        &self,
        character_rules: &str,
        rules: &str,
        request: &str,
    ) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_possession::from_json(character_rules, rules, request)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn export_possession_replay(
        &self,
        character_rules: &str,
        rules: &str,
        request: &str,
    ) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_possession::export_replay_from_json(
            character_rules,
            rules,
            request,
        )
        .map_err(|e| JsValue::from_str(&e))
    }
    pub fn import_possession_replay(&self, replay: &str) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_possession::import_replay_from_json(replay)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn inspect_possession_replay(&self, replay: &str, step: f64) -> Result<String, JsValue> {
        if !step.is_finite() || step.fract() != 0.0 || !(0.0..=16.0).contains(&step) {
            return Err(JsValue::from_str(
                "Review step must be an integer from 0 to 16",
            ));
        }
        icelines_core::view_model::rinkcraft_possession::inspect_replay_from_json(
            replay,
            step as usize,
        )
        .map_err(|e| JsValue::from_str(&e))
    }
    pub fn branch_possession_replay(&self, replay: &str, fork: &str) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_possession::branch_replay_from_json(replay, fork)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn compare_possession_plans(&self, replay: &str) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_plan_compare::compare_replay_from_json(replay)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn unit_studio(&self, command: &str) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_unit_studio::from_json(command)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn import_game_character(&self, rules: &str, character: &str) -> Result<String, JsValue> {
        icelines_core::view_model::rinkcraft_game::import_from_json(rules, character)
            .map_err(|e| JsValue::from_str(&e))
    }
    pub fn character_sheet(
        &self,
        catalog: &str,
        player_id: u32,
        season: u32,
    ) -> Result<String, JsValue> {
        if catalog.len() > 128 * 1024 {
            return Err(JsValue::from_str("character catalog exceeds 128 KiB"));
        }
        let c: icelines_core::view_model::rinkcraft_character::CharacterCatalog =
            serde_json::from_str(catalog).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let s = c
            .sheet(PlayerId(player_id), Season(season))
            .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&s).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}

impl BrowserEngine {
    pub fn prepared_rinkcraft_profile(
        &self,
        request: icelines_core::view_model::rinkcraft_profile::RinkcraftProfileRequest,
    ) -> Result<icelines_core::view_model::rinkcraft_profile::RinkcraftStatProfile, EngineError>
    {
        use icelines_core::view_model::rinkcraft_profile::build_rinkcraft_stat_profile_from_views;
        let windows: Vec<_> = self
            .active
            .iter()
            .chain(self.resident.iter().rev())
            .collect();
        let identity = windows
            .iter()
            .find_map(|w| w.repository.identity(request.player_id))
            .ok_or_else(|| {
                EngineError::MissingData("player identity absent from resident packages".into())
            })?;
        let views = windows
            .iter()
            .filter_map(|w| {
                w.repository.view(
                    request.player_id,
                    Season(w.package.season),
                    w.package.season_type,
                )
            })
            .collect();
        let mut profile =
            build_rinkcraft_stat_profile_from_views(&identity.full_name, request, views)
                .map_err(|e| EngineError::InvalidQuery(e.to_string()))?;
        profile.source_windows = profile.included_seasons.iter().map(|s|
            icelines_core::view_model::rinkcraft_profile::ProfileSourceWindow {
                season:*s,season_type:request.season_type,
                missing_reports:vec!["Package v1: realtime, MoneyPuck, time-on-ice, goals-for-against and goalie advanced reports are not included".into()],
            }).collect();
        profile.limitations.push("Browser profile covers resident prepared packages only (at most eight windows), not a fetched or verified complete career. Package v1 omits optional realtime, MoneyPuck, TOI and advanced reports; those metrics remain unavailable. Eviction can shorten this profile.".into());
        if request.season_type == SeasonType::Regular {
            if let Some(s) = profile.latest_available.as_ref() {
                if let Some(w) = windows.iter().find(|w| {
                    w.package.season == s.season.0 && w.package.season_type == request.season_type
                }) {
                    profile.achievements =
                        icelines_core::view_model::rinkcraft_achievements::from_league(
                            w.repository
                                .read_league(s.season, request.season_type)
                                .collect(),
                            s.season.0,
                            request.player_id.0,
                        )
                        .ok()
                        .flatten();
                }
            }
        }
        profile.attribute_seasons = profile
            .included_seasons
            .iter()
            .filter_map(|s| {
                let w = windows.iter().find(|w| {
                    w.package.season == s.0 && w.package.season_type == request.season_type
                })?;
                icelines_core::view_model::rinkcraft_attributes::build_attribute_season(
                    request.player_id,
                    *s,
                    request.season_type,
                    w.repository.read_league(*s, request.season_type).collect(),
                )
            })
            .collect();
        Ok(profile)
    }

    /// Read the resident windows without selecting them, changing LRU order or fetching.
    fn history(&self, player_id: u32) -> PlayerHistory {
        let mut rows: Vec<_> = self
            .resident
            .iter()
            .chain(self.active.iter())
            .map(|window| {
                let package = &window.package;
                let view = window.repository.view(
                    PlayerId(player_id),
                    Season(package.season),
                    package.season_type,
                );
                PlayerHistoryRow {
                    season: package.season,
                    season_type: package.season_type,
                    revision: window.revision.clone(),
                    source: package.source.clone(),
                    observed_at: package.observed_at.clone(),
                    fetched_at: package.fetched_at.clone(),
                    goalie: view.as_ref().map(|view| view.is_goalie()),
                    player: view.as_ref().map(project_player),
                }
            })
            .collect();
        rows.sort_by_key(|row| {
            (
                std::cmp::Reverse(row.season),
                matches!(row.season_type, SeasonType::Playoff),
            )
        });
        PlayerHistory {
            schema_version: 1,
            player_id,
            rows,
        }
    }

    fn active_metadata(&self) -> Result<PackageMetadata<'_>, EngineError> {
        let package = &self
            .active
            .as_ref()
            .ok_or_else(|| EngineError::MissingData("load a package".into()))?
            .package;
        Ok(PackageMetadata {
            schema_version: package.schema_version,
            season: package.season,
            season_type: &package.season_type,
            source: &package.source,
            observed_at: &package.observed_at,
            fetched_at: &package.fetched_at,
        })
    }

    pub fn load_bytes(&mut self, bytes: &[u8]) -> Result<String, EngineError> {
        if bytes.len() > MAX_PACKAGE_BYTES {
            return Err(EngineError::InvalidPackage(
                "expanded package exceeds 100 MiB".into(),
            ));
        }
        let revision = format!("{:x}", Sha256::digest(bytes));
        if self.select_revision(&revision).is_ok() {
            return Ok(revision);
        }
        package_limits::validate(bytes).map_err(EngineError::InvalidPackage)?;
        let package: SeasonPackage = serde_json::from_slice(bytes)
            .map_err(|e| EngineError::InvalidPackage(e.to_string()))?;
        if package.schema_version != 1 {
            return Err(EngineError::InvalidPackage(
                "unsupported schema version".into(),
            ));
        }
        let season = Season::try_new(package.season)
            .map_err(|e| EngineError::InvalidPackage(e.to_string()))?;
        if package.source.trim().is_empty()
            || (package.bios.is_empty() && package.goalies.is_empty())
        {
            return Err(EngineError::InvalidPackage(
                "source and player records are required".into(),
            ));
        }
        for timestamp in [&package.observed_at, &package.fetched_at]
            .into_iter()
            .flatten()
        {
            chrono::DateTime::parse_from_rfc3339(timestamp)
                .map_err(|e| EngineError::InvalidPackage(format!("invalid timestamp: {e}")))?;
        }
        let mismatch = package
            .bios
            .iter()
            .filter_map(|r| r.season_id)
            .chain(package.stats.iter().filter_map(|r| r.season_id))
            .chain(package.goalies.iter().map(|r| r.season_id))
            .find(|s| *s != season.0);
        if let Some(found) = mismatch {
            return Err(EngineError::InvalidPackage(format!(
                "requested season {}, found {found}",
                season.0
            )));
        }
        let stats: HashMap<u32, &SkaterStats> =
            package.stats.iter().map(|s| (s.player_id, s)).collect();
        #[cfg(not(feature = "sparse-storage"))]
        let mut repo = StatsRepository::with_lru_cap(8);
        #[cfg(feature = "sparse-storage")]
        let mut repo = SparseSeasonRepository::new();
        let mut seen = HashSet::new();
        for bio in package
            .bios
            .iter()
            .rev()
            .filter(|b| seen.insert(b.player_id))
        {
            let Some(position) = Position::from_api_code(&bio.position_code) else {
                continue;
            };
            if position == Position::Goalie {
                continue;
            }
            let id = PlayerId(bio.player_id);
            repo.upsert_identity(build_identity(id, bio))?;
            repo.upsert_stats(build_skater_stats(
                id,
                season,
                package.season_type,
                position,
                bio,
                stats.get(&bio.player_id).copied(),
                None,
                None,
                None,
            )?)?;
        }
        for goalie in &package.goalies {
            let id = PlayerId(goalie.player_id);
            if repo.identity(id).is_none() {
                repo.upsert_identity(build_goalie_identity(goalie))?;
            }
            repo.upsert_stats(build_goalie_season_stats(
                id,
                season,
                package.season_type,
                goalie,
            )?)?;
        }
        let next = ActivePackage {
            package,
            repository: repo,
            revision: revision.clone(),
            input_bytes: bytes.len(),
        };
        // One revision per season/type window. A refresh replaces that window
        // only after complete normalization, preserving the last good revision
        // and its LRU order on invalid input.
        self.resident
            .retain(|window| !Self::same_window(window, &next));
        if let Some(previous) = self.active.take() {
            if !Self::same_window(&previous, &next) {
                self.resident.push_back(previous);
            }
        }
        self.active = Some(next);
        self.trim_resident();
        Ok(revision)
    }

    fn same_window(left: &ActivePackage, right: &ActivePackage) -> bool {
        left.package.season == right.package.season
            && left.package.season_type == right.package.season_type
    }

    fn trim_resident(&mut self) {
        while !self.resident.is_empty()
            && (self.resident.len() + usize::from(self.active.is_some()) > MAX_RESIDENT_WINDOWS
                || self
                    .resident
                    .iter()
                    .chain(self.active.iter())
                    .map(|window| window.input_bytes)
                    .sum::<usize>()
                    > MAX_RESIDENT_INPUT_BYTES)
        {
            self.resident.pop_front();
        }
    }

    fn select_revision(&mut self, revision: &str) -> Result<(), EngineError> {
        if self
            .active
            .as_ref()
            .is_some_and(|window| window.revision == revision)
        {
            return Ok(());
        }
        let index = self
            .resident
            .iter()
            .position(|window| window.revision == revision)
            .ok_or_else(|| {
                EngineError::MissingData("season window was evicted; reload its package".into())
            })?;
        let next = self
            .resident
            .remove(index)
            .expect("located resident window");
        if let Some(previous) = self.active.take() {
            self.resident.push_back(previous);
        }
        self.active = Some(next);
        self.trim_resident();
        Ok(())
    }

    pub fn execute(&self, request: &QueryRequest) -> Result<QueryResult, EngineError> {
        let active = self
            .active
            .as_ref()
            .ok_or_else(|| EngineError::MissingData("load a season package".into()))?;
        let package = &active.package;
        let today = NaiveDate::parse_from_str(&request.today, "%Y-%m-%d")
            .map_err(|e| EngineError::InvalidQuery(e.to_string()))?;
        let plan = if request.filter.trim().is_empty() {
            None
        } else {
            Some(
                icelines_query::parse_query(FilterInput::Form(request.filter.clone()))
                    .map_err(|e| EngineError::InvalidQuery(format!("{e:?}")))?,
            )
        };
        if plan.as_ref().is_some_and(|p| p.root.needs_provider()) {
            return Err(EngineError::MissingData(
                "this query requires game logs or career data; season packages do not contain them"
                    .into(),
            ));
        }
        if ![
            "points", "goals", "assists", "gp", "pace", "wins", "save_pct", "gaa",
        ]
        .contains(&request.sort.as_str())
        {
            return Err(EngineError::InvalidQuery("unsupported sort".into()));
        }
        if (request.goalies
            && ["points", "goals", "assists", "pace"].contains(&request.sort.as_str()))
            || (!request.goalies && ["wins", "save_pct", "gaa"].contains(&request.sort.as_str()))
        {
            return Err(EngineError::InvalidQuery(
                "sort does not apply to this player type".into(),
            ));
        }
        let provider = PreparedProvider;
        let ctx = EvalCtx::new(&provider, StrictMode::Off, true, today, package.season);
        let minimum_games = request.minimum_games.unwrap_or_else(|| {
            if request.goalies {
                icelines_core::view_model::goalies::qualified_goalie_games(package.season_type)
            } else {
                0
            }
        });
        let mut views: Vec<_> = active
            .repository
            .read_league(Season(package.season), package.season_type)
            .filter(|view| view.is_goalie() == request.goalies)
            .filter(|view| view.gp() >= minimum_games)
            .filter(|view| {
                plan.as_ref().is_none_or(|p| {
                    p.root.matches_read(
                        &icelines_query::PlayerRead {
                            identity: view.identity,
                            stats: &view.stats,
                            contract: view.contract,
                        },
                        &ctx,
                    )
                })
            })
            .collect();
        if request.goalies {
            let sort = icelines_core::GoalieLeaderboardSort::from_key(&request.sort)
                .ok_or_else(|| EngineError::InvalidQuery("unsupported goalie sort".into()))?;
            views.sort_by(|a, b| sort.compare_read_views(a, b));
        } else if request.sort == "pace" {
            icelines_core::scoring::sort_read_views_by_pace(&mut views);
        } else {
            let metric = icelines_core::stats_catalog::StatId::from_cli_key(&request.sort)
                .ok_or_else(|| EngineError::InvalidQuery("unsupported skater sort".into()))?;
            views.sort_by(|a, b| metric.sort_read_cmp(a, b));
        }
        let rows: Vec<PlayerRow> = views
            .into_iter()
            .map(|view| project_player(&view))
            .collect();
        Ok(QueryResult {
            schema_version: 1,
            season: package.season,
            season_type: package.season_type,
            revision: active.revision.clone(),
            source: package.source.clone(),
            observed_at: package.observed_at.clone(),
            fetched_at: package.fetched_at.clone(),
            missing_sources: vec![
                "realtime".into(),
                "MoneyPuck".into(),
                "contracts".into(),
                "time on ice reports".into(),
            ],
            minimum_games,
            pace_minimum_games: icelines_core::model::MIN_GP,
            rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rinkcraft_browser_uses_shared_builder_and_only_resident_competition() {
        use icelines_core::view_model::rinkcraft_profile::{
            ProfileMetricStatus, RinkcraftProfileRequest,
        };
        let mut engine = BrowserEngine::new();
        let request = RinkcraftProfileRequest {
            player_id: PlayerId(1),
            season_type: SeasonType::Regular,
            first_season: None,
            last_season: None,
        };
        assert!(engine.prepared_rinkcraft_profile(request).is_err());
        for season in [20242025, 20252026] {
            engine
                .load_bytes(&serde_json::to_vec(&season_package(season)).unwrap())
                .unwrap();
        }
        let revisions = engine.resident_revisions();
        let profile = engine.prepared_rinkcraft_profile(request).unwrap();
        assert_eq!(
            profile.included_seasons,
            vec![Season(20242025), Season(20252026)]
        );
        assert_eq!(
            profile
                .summary
                .iter()
                .find(|m| m.key == "goals")
                .unwrap()
                .value,
            Some(40.0)
        );
        assert_eq!(
            profile
                .summary
                .iter()
                .find(|m| m.key == "hits")
                .unwrap()
                .status,
            ProfileMetricStatus::Unavailable
        );
        assert_eq!(profile.changes.len(), 1);
        assert_eq!(profile.attribute_seasons.len(), 2);
        assert_eq!(profile.attribute_seasons[0].attributes[0].value, Some(0.0));
        assert_eq!(
            profile.attribute_seasons[0].attributes[0].state,
            "insufficient_reference"
        );
        assert_eq!(profile.attribute_seasons[0].attributes[0].band, None);
        assert_eq!(engine.resident_revisions(), revisions);
        let playoff = engine
            .prepared_rinkcraft_profile(RinkcraftProfileRequest {
                season_type: SeasonType::Playoff,
                ..request
            })
            .unwrap();
        assert!(playoff.timeline.is_empty());
        engine.unload_active();
        assert_eq!(
            engine
                .prepared_rinkcraft_profile(request)
                .unwrap()
                .timeline
                .len(),
            1
        );
    }

    fn package() -> serde_json::Value {
        // Hand-audited 82 GP, 20 G + 30 A = 50 P, 50 P/82 pace.
        // Bio's current team differs from the season stats on purpose.
        serde_json::json!({
            "schema_version": 1, "season": 20252026, "season_type": "regular",
            "source": "fixture", "observed_at": null, "fetched_at": null,
            "bios": [{"playerId": 1, "skaterFullName": "Juraj Slafkovský",
                "lastName": "Slafkovský", "positionCode": "L", "currentTeamAbbrev": "MTL",
                "gamesPlayed": 82, "goals": 20, "assists": 30, "points": 50}],
            "stats": [{"playerId": 1, "seasonId": 20252026, "teamAbbrevs": "SEA,NYR",
                "gamesPlayed": 82, "goals": 20, "assists": 30, "points": 50,
                "pointsPerGame": 0.609756, "ppGoals": 0, "ppPoints": 0,
                "shGoals": 0, "shPoints": 0, "gameWinningGoals": 0,
                "otGoals": 0, "shots": 0, "plusMinus": 0}], "goalies": []
        })
    }

    fn season_package(season: u32) -> serde_json::Value {
        let mut value = package();
        value["season"] = season.into();
        value["stats"][0]["seasonId"] = season.into();
        value
    }

    #[test]
    fn history_preserves_windows_missing_records_and_query_values_without_selection() {
        let mut engine = BrowserEngine::new();
        assert!(engine.history(1).rows.is_empty());
        let mut absent = season_package(20232024);
        absent["bios"][0]["playerId"] = 2.into();
        absent["stats"][0]["playerId"] = 2.into();
        load(&mut engine, &absent).unwrap();
        let mut older = season_package(20242025);
        older["source"] = "history fixture".into();
        older["observed_at"] = "2025-06-01T00:00:00Z".into();
        let older_revision = load(&mut engine, &older).unwrap();
        let mut playoff = package();
        playoff["season_type"] = "playoff".into();
        for family in ["bios", "stats"] {
            for field in ["gamesPlayed", "goals", "assists", "points"] {
                playoff[family][0][field] = 0.into();
            }
        }
        playoff["stats"][0]["pointsPerGame"] = 0.into();
        load(&mut engine, &playoff).unwrap();
        load(&mut engine, &package()).unwrap();
        let before = serde_json::to_value(engine.execute(&request("")).unwrap()).unwrap();
        let order = engine.resident_revisions();
        let history = engine.history(1);
        assert_eq!(history.rows.len(), 4);
        assert_eq!(history.rows[0].season_type, SeasonType::Regular);
        assert_eq!(history.rows[1].season_type, SeasonType::Playoff);
        assert_eq!(history.rows[1].player.as_ref().unwrap().gp, 0);
        assert!(history.rows[1].player.as_ref().unwrap().pace_82.is_none());
        assert_eq!(history.rows[2].season, 20242025);
        assert_eq!(history.rows[2].revision, older_revision);
        assert_eq!(history.rows[2].source, "history fixture");
        assert_eq!(
            history.rows[2].observed_at.as_deref(),
            Some("2025-06-01T00:00:00Z")
        );
        assert!(history.rows[3].player.is_none());
        assert!(history.rows[3].goalie.is_none());
        assert_eq!(
            serde_json::to_value(&history.rows[0].player).unwrap(),
            before["rows"][0]
        );
        assert!(engine
            .history(999)
            .rows
            .iter()
            .all(|row| row.player.is_none()));
        assert_eq!(engine.resident_revisions(), order);
        assert_eq!(
            serde_json::to_value(engine.execute(&request("")).unwrap()).unwrap(),
            before
        );
    }

    #[test]
    fn history_tracks_refresh_unload_and_lru_eviction() {
        let mut engine = BrowserEngine::new();
        for year in 2010..2019 {
            load(&mut engine, &season_package(year * 10000 + year + 1)).unwrap();
        }
        let history = engine.history(1);
        assert_eq!(history.rows.len(), 8);
        assert!(!history.rows.iter().any(|row| row.season == 20102011));
        let mut refreshed = season_package(20172018);
        refreshed["source"] = "refreshed history fixture".into();
        let revision = load(&mut engine, &refreshed).unwrap();
        let history = engine.history(1);
        let window = history
            .rows
            .iter()
            .find(|row| row.season == 20172018)
            .unwrap();
        assert_eq!(window.revision, revision);
        assert_eq!(window.source, "refreshed history fixture");
        assert_eq!(
            history
                .rows
                .iter()
                .filter(|row| row.season == 20172018)
                .count(),
            1
        );
        engine.unload_active();
        assert_eq!(engine.history(1).rows.len(), 7);
        assert!(!engine
            .history(1)
            .rows
            .iter()
            .any(|row| row.season == 20172018));
    }

    #[test]
    fn resident_windows_are_lru_bounded_and_missing_selection_preserves_active() {
        let mut engine = BrowserEngine::new();
        let mut revisions = Vec::new();
        for year in 2010..2019 {
            revisions.push(load(&mut engine, &season_package(year * 10000 + year + 1)).unwrap());
        }
        assert_eq!(engine.resident.len(), 7);
        assert!(engine.select_revision(&revisions[0]).is_err());
        assert_eq!(engine.execute(&request("")).unwrap().revision, revisions[8]);
        engine.select_revision(&revisions[1]).unwrap();
        assert_eq!(engine.execute(&request("")).unwrap().season, 20112012);
        load(&mut engine, &season_package(20192020)).unwrap();
        assert!(engine.select_revision(&revisions[2]).is_err());
        engine.select_revision(&revisions[1]).unwrap();
        assert_eq!(engine.execute(&request("")).unwrap().rows[0].points, 50);
    }

    #[test]
    fn resident_refresh_replaces_only_same_window_after_validation() {
        let mut engine = BrowserEngine::new();
        let regular = load(&mut engine, &package()).unwrap();
        let mut playoff_package = package();
        playoff_package["season_type"] = "playoff".into();
        let playoff = load(&mut engine, &playoff_package).unwrap();
        let before = engine.resident_revisions();
        let mut invalid = package();
        invalid["schema_version"] = 2.into();
        assert!(load(&mut engine, &invalid).is_err());
        assert_eq!(engine.resident_revisions(), before);
        let mut refresh = package();
        refresh["fetched_at"] = "2026-10-04T00:00:00Z".into();
        let refreshed = load(&mut engine, &refresh).unwrap();
        assert_ne!(refreshed, regular);
        assert!(engine.select_revision(&regular).is_err());
        engine.select_revision(&playoff).unwrap();
        assert_eq!(
            engine.execute(&request("")).unwrap().season_type,
            SeasonType::Playoff
        );
        assert_eq!(engine.resident.len(), 1);
    }

    #[test]
    fn unload_removes_selected_window_but_keeps_other_resident_seasons() {
        let mut engine = BrowserEngine::new();
        let first = load(&mut engine, &season_package(20232024)).unwrap();
        let second = load(&mut engine, &season_package(20242025)).unwrap();
        engine.unload_active();
        assert!(engine.execute(&request("")).is_err());
        assert!(engine.select_revision(&second).is_err());
        engine.select_revision(&first).unwrap();
        assert_eq!(engine.execute(&request("")).unwrap().season, 20232024);
    }

    #[test]
    fn resident_input_budget_evicts_older_windows_and_keeps_large_active_alone() {
        let mut engine = BrowserEngine::new();
        load(&mut engine, &season_package(20232024)).unwrap();
        load(&mut engine, &season_package(20242025)).unwrap();
        // Exercise accounting at the boundary without allocating giant JSON.
        engine.resident[0].input_bytes = MAX_RESIDENT_INPUT_BYTES;
        engine.trim_resident();
        assert!(engine.resident.is_empty());
        load(&mut engine, &season_package(20252026)).unwrap();
        engine.active.as_mut().unwrap().input_bytes = MAX_RESIDENT_INPUT_BYTES + 1;
        engine.trim_resident();
        assert!(engine.resident.is_empty());
        assert_eq!(engine.execute(&request("")).unwrap().season, 20252026);
    }

    #[test]
    fn resource_rejection_preserves_active_data_and_resident_order() {
        let mut engine = BrowserEngine::new();
        load(&mut engine, &season_package(20232024)).unwrap();
        load(&mut engine, &season_package(20242025)).unwrap();
        let revisions = engine.resident_revisions();
        let before = serde_json::to_value(engine.execute(&request("")).unwrap()).unwrap();
        let mut oversized_name = package();
        oversized_name["bios"][0]["skaterFullName"] = "x".repeat(1025).into();
        let mut oversized_metadata = package();
        oversized_metadata["source"] = "x".repeat(1025).into();
        let mut oversized_rows = package();
        oversized_rows["bios"] = vec![package()["bios"][0].clone(); 10_001].into();
        for invalid in [oversized_name, oversized_metadata, oversized_rows] {
            let error = load(&mut engine, &invalid).unwrap_err().to_string();
            assert!(
                error.contains("package string exceeds") || error.contains("package array exceeds"),
                "{error}"
            );
            assert_eq!(engine.resident_revisions(), revisions);
            assert_eq!(
                serde_json::to_value(engine.execute(&request("")).unwrap()).unwrap(),
                before
            );
        }
    }
    fn request(filter: &str) -> QueryRequest {
        QueryRequest {
            filter: filter.into(),
            sort: "points".into(),
            goalies: false,
            minimum_games: Some(0),
            today: "2026-10-03".into(),
        }
    }

    fn load(engine: &mut BrowserEngine, value: &serde_json::Value) -> Result<String, EngineError> {
        engine.load_bytes(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn metadata_tracks_validated_selection_without_player_arrays() {
        let mut engine = BrowserEngine::new();
        assert!(engine.active_metadata().is_err());
        let original = package();
        let first = load(&mut engine, &original).unwrap();
        let expected = |package: &serde_json::Value| {
            let mut header = package.clone();
            for key in ["bios", "stats", "goalies"] {
                header.as_object_mut().unwrap().remove(key);
            }
            header
        };
        assert_eq!(
            serde_json::to_value(engine.active_metadata().unwrap()).unwrap(),
            expected(&original)
        );
        let mut replacement = package();
        replacement["source"] = "Replacement source".into();
        replacement["season_type"] = "playoff".into();
        load(&mut engine, &replacement).unwrap();
        assert_eq!(
            serde_json::to_value(engine.active_metadata().unwrap()).unwrap(),
            expected(&replacement)
        );
        let mut invalid = replacement.clone();
        invalid["schema_version"] = 2.into();
        assert!(load(&mut engine, &invalid).is_err());
        assert_eq!(
            serde_json::to_value(engine.active_metadata().unwrap()).unwrap(),
            expected(&replacement)
        );
        engine.select_revision(&first).unwrap();
        assert_eq!(
            serde_json::to_value(engine.active_metadata().unwrap()).unwrap(),
            expected(&original)
        );
        engine.unload_active();
        assert!(engine.active_metadata().is_err());
    }

    #[test]
    fn shared_filter_normalization_and_missing_values() {
        let mut engine = BrowserEngine::new();
        load(&mut engine, &package()).unwrap();
        let result = engine.execute(&request("p>=50 AND gp=82")).unwrap();
        assert_eq!(result.rows.len(), 1);
        let row = &result.rows[0];
        assert_eq!(row.name, "Juraj Slafkovský");
        assert_eq!(row.team, "SEA/NYR");
        assert_eq!(row.points, 50);
        assert_eq!(row.pace_82, Some(50.0));
        assert_eq!(row.hits, None);
        assert_eq!(row.save_pct, None);
        assert!(engine.execute(&request("p>50")).unwrap().rows.is_empty());
    }

    #[test]
    fn count_sorts_use_identity_ties_without_secondary_points_or_names() {
        let mut fixture = package();
        let bio = fixture["bios"][0].clone();
        let stat = fixture["stats"][0].clone();
        let mut bios = Vec::new();
        let mut stats = Vec::new();
        for (id, name, gp, goals, assists) in [
            (2, "Alpha", 82, 20, 30),
            (1, "Zed", 82, 20, 30),
            (3, "Beta", 80, 20, 50),
        ] {
            let mut b = bio.clone();
            let mut s = stat.clone();
            for row in [&mut b, &mut s] {
                row["playerId"] = id.into();
                row["gamesPlayed"] = gp.into();
                row["goals"] = goals.into();
                row["assists"] = assists.into();
                row["points"] = (goals + assists).into();
            }
            b["skaterFullName"] = name.into();
            bios.push(b);
            stats.push(s);
        }
        fixture["bios"] = bios.into();
        fixture["stats"] = stats.into();
        let mut engine = BrowserEngine::new();
        load(&mut engine, &fixture).unwrap();
        for (sort, expected) in [
            ("points", vec![3, 1, 2]),
            ("goals", vec![1, 2, 3]),
            ("assists", vec![3, 1, 2]),
            ("gp", vec![1, 2, 3]),
        ] {
            let mut query = request("");
            query.sort = sort.into();
            assert_eq!(
                engine
                    .execute(&query)
                    .unwrap()
                    .rows
                    .iter()
                    .map(|row| row.player_id)
                    .collect::<Vec<_>>(),
                expected,
                "sort={sort}"
            );
        }
    }

    #[test]
    fn failed_replacement_keeps_previous_revision() {
        let mut engine = BrowserEngine::new();
        let revision = load(&mut engine, &package()).unwrap();
        let mut invalid = package();
        invalid["stats"][0]["seasonId"] = serde_json::json!(20242025);
        assert!(load(&mut engine, &invalid).is_err());
        assert_eq!(engine.execute(&request("")).unwrap().revision, revision);
        invalid = package();
        invalid["schema_version"] = serde_json::json!(99);
        assert!(load(&mut engine, &invalid).is_err());
        assert_eq!(engine.execute(&request("")).unwrap().revision, revision);
    }

    #[test]
    fn game_logs_are_required_instead_of_silent_empty_results() {
        let mut engine = BrowserEngine::new();
        load(&mut engine, &package()).unwrap();
        assert!(matches!(
            engine.execute(&request("g.last5g>=1")),
            Err(EngineError::MissingData(_))
        ));
    }

    #[test]
    fn season_type_and_zero_games_survive_normalization() {
        let mut engine = BrowserEngine::new();
        let mut value = package();
        value["season_type"] = serde_json::json!("playoff");
        value["stats"][0]["gamesPlayed"] = serde_json::json!(0);
        value["stats"][0]["goals"] = serde_json::json!(0);
        value["stats"][0]["assists"] = serde_json::json!(0);
        value["stats"][0]["points"] = serde_json::json!(0);
        load(&mut engine, &value).unwrap();
        let result = engine.execute(&request("")).unwrap();
        assert_eq!(result.season_type, SeasonType::Playoff);
        assert_eq!(result.rows[0].gp, 0);
        assert_eq!(result.rows[0].pace_82, None);
    }

    #[test]
    fn pace_uses_shared_goal_tiebreak_and_ten_game_boundary() {
        let mut value = package();
        let bio = value["bios"][0].clone();
        let stats = value["stats"][0].clone();
        let mut bios = Vec::new();
        let mut reports = Vec::new();
        // Equal pace at 10 GP: more goals wins, then stable ID. A 9-GP
        // high scorer stays present but its guarded pace is unavailable.
        for (id, gp, goals, assists) in
            [(1, 10, 2, 8), (2, 10, 6, 4), (3, 10, 6, 4), (4, 9, 20, 20)]
        {
            let mut b = bio.clone();
            b["playerId"] = serde_json::json!(id);
            let mut s = stats.clone();
            s["playerId"] = serde_json::json!(id);
            s["gamesPlayed"] = serde_json::json!(gp);
            s["goals"] = serde_json::json!(goals);
            s["assists"] = serde_json::json!(assists);
            s["points"] = serde_json::json!(goals + assists);
            bios.push(b);
            reports.push(s);
        }
        value["bios"] = serde_json::json!(bios);
        value["stats"] = serde_json::json!(reports);
        let mut engine = BrowserEngine::new();
        load(&mut engine, &value).unwrap();
        let mut query = request("");
        query.sort = "pace".into();
        let result = engine.execute(&query).unwrap();
        assert_eq!(
            result.rows.iter().map(|r| r.player_id).collect::<Vec<_>>(),
            vec![2, 3, 1, 4]
        );
        assert_eq!(result.rows[0].pace_82, Some(82.0));
        assert_eq!(result.rows[3].pace_82, None);
        assert_eq!(result.pace_minimum_games, 10);
        query.minimum_games = Some(10);
        assert_eq!(engine.execute(&query).unwrap().rows.len(), 3);
    }

    #[test]
    fn goalie_default_floor_is_contextual_and_zero_is_an_override() {
        let mut engine = BrowserEngine::new();
        let mut value = package();
        let mut query = request("");
        query.goalies = true;
        query.sort = "save_pct".into();
        query.minimum_games = None;
        load(&mut engine, &value).unwrap();
        assert_eq!(engine.execute(&query).unwrap().minimum_games, 5);
        value["season_type"] = serde_json::json!("playoff");
        load(&mut engine, &value).unwrap();
        assert_eq!(engine.execute(&query).unwrap().minimum_games, 1);
        query.minimum_games = Some(0);
        assert_eq!(engine.execute(&query).unwrap().minimum_games, 0);
        let mut wire = serde_json::to_value(&query).unwrap();
        assert_eq!(
            serde_json::from_value::<QueryRequest>(wire.clone())
                .unwrap()
                .minimum_games,
            Some(0)
        );
        wire.as_object_mut().unwrap().remove("minimum_games");
        assert_eq!(
            serde_json::from_value::<QueryRequest>(wire.clone())
                .unwrap()
                .minimum_games,
            None
        );
        wire["minimum_games"] = serde_json::Value::Null;
        assert_eq!(
            serde_json::from_value::<QueryRequest>(wire)
                .unwrap()
                .minimum_games,
            None
        );
    }

    #[test]
    fn nullable_timestamps_are_unknown_and_invalid_timestamps_fail() {
        let mut engine = BrowserEngine::new();
        let mut value = package();
        load(&mut engine, &value).unwrap();
        assert_eq!(engine.execute(&request("")).unwrap().observed_at, None);
        value["observed_at"] = serde_json::json!("yesterday");
        assert!(load(&mut engine, &value).is_err());
    }
}
