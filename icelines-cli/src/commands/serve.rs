//! `icelines serve` — boot the web dashboard. Phase King Clancy King.1.5.
//!
//! Constructs a `WebState` (active-season label from the user's
//! `~/.icelines/config.toml`), mounts the `icelines-web` router, binds
//! a TCP socket, optionally launches the user's browser, and runs
//! until Ctrl-C.
//!
//! ## Behavior contract (from spec "Migration mechanics")
//!
//! 1. Print `→ http://...` to stdout BEFORE attempting to open a
//!    browser. The user always has the URL even if the open fails.
//! 2. Honor the `BROWSER` env var (the `open` crate does this for us).
//! 3. Swallow open errors silently — never fail `serve` because a
//!    browser couldn't launch (headless, WSL without a registered
//!    handler, SSH-tunnel use, etc.).
//! 4. `--no-open` skips steps 2-3.
//! 5. Bind error (port in use) → exit 1 with a clear hint, NOT
//!    auto-bump (auto-bump silently changes the printed URL).
//! 6. `--bind 0.0.0.0`: print a `WARNING: LAN mode...` banner.

use std::net::SocketAddr;
use std::process;

use crate::config::Config;
use icelines_core::CURRENT_SEASON_STR;
use icelines_web::{router, WebConfig, WebState};

/// Entry point — `Commands::Serve` arm of `dispatch()` calls this.
pub async fn run(
    port: u16,
    bind: Option<String>,
    no_open: bool,
    no_cache: bool,
    cors_origin: Option<String>,
    cfg: &Config,
) -> anyhow::Result<()> {
    // King.1.5 doesn't yet implement --no-cache or --cors-origin
    // semantics; King.2 wires the response cache, King.1.6 the CORS
    // middleware. Document the no-op for users now so the flag isn't
    // a silent lie.
    if no_cache {
        eprintln!("info: --no-cache acknowledged but inert until King.2 ships the response cache.");
    }
    if cors_origin.is_some() {
        eprintln!(
            "info: --cors-origin acknowledged but inert until King.1.6 ships the CORS middleware."
        );
    }

    let addr = resolve_bind(port, bind.as_deref())?;

    // Active-season label sourced from the user's config (with a
    // safe fallback to `CURRENT_SEASON`). King.6's PATCH
    // /api/v1/active-season will let users change this from the UI;
    // until then, edit `~/.icelines/config.toml` to switch.
    let active_season = cfg
        .season
        .map(|s| s.to_string())
        .unwrap_or_else(|| CURRENT_SEASON_STR.to_owned());
    // King.6 will introduce a per-user season-type setting; for
    // now everyone defaults to regular season.
    let mut web_config = WebConfig::new(active_season.clone(), "regular")
        .with_layout_store_path(cfg.layout_store_path());
    web_config.date_range_refresh_enabled = crate::config::live_feeds_enabled();

    // King.2.1 — load the active season's skater + goalie data into
    // the repo at boot. Same code path the CLI's query commands use.
    // First-paint cost is one-time at boot (~hundreds of ms for the
    // bundled current season); per-request handlers just take a brief
    // read lock.
    let active_season_u32: u32 = active_season.parse().map_err(|e| {
        anyhow::anyhow!("active season '{active_season}' is not a YYYYZZZZ id: {e}")
    })?;
    let store = icelines_fetch::snapshot::SnapshotStore::new(cfg.snapshot_dir());
    let load_outcome = icelines_fetch::stats_loader::load_into_repo(
        icelines_core::model::Season(active_season_u32),
        icelines_core::season_stats::SeasonType::Regular,
        &store,
    );
    let repo = match load_outcome {
        Ok(o) => {
            let n_identities = o.repo.iter_identities().count();
            println!("  loaded {n_identities} player identities for season {active_season}");
            o.repo
        }
        Err(e) => {
            eprintln!("warn: failed to load season {active_season} into repo: {e}");
            eprintln!("      /leaders will show an empty table. To populate, run:");
            eprintln!("        icelines fetch all  (or `icelines fetch stats`)");
            icelines_core::stats_repository::StatsRepository::new()
        }
    };

    let snapshots_root = cfg.snapshot_dir();
    let card_data_root = icelines_fetch::CardPublicationStore::default_root();
    let goal_analysis_root = icelines_fetch::goal_analysis::default_data_root();
    let goal_analysis_live = crate::config::live_feeds_enabled();
    let state = WebState {
        fantasy_reader: Some(std::sync::Arc::new(
            icelines_fetch::fantasy_reader::LocalFantasyReader,
        )),
        admin_data: Some(std::sync::Arc::new(icelines_fetch::admin_data::LocalAdminData)),
        game_cache_loader: Some(std::sync::Arc::new(
            icelines_fetch::game_cache::LocalGameCacheLoader,
        )),
        player_awards_provider: Some(std::sync::Arc::new(
            icelines_fetch::player_awards::NhlPlayerAwards,
        )),
        rinkcraft_reader: Some(std::sync::Arc::new(
            icelines_fetch::rinkcraft_reader::LocalRinkcraftReader,
        )),
        poach_store: Some(std::sync::Arc::new(
            icelines_fetch::poach_store::LocalPoachStore,
        )),
        scoring_reader: Some(std::sync::Arc::new(
            icelines_fetch::scoring_provider::LocalScoringReader,
        )),
        favorites_evidence_provider: Some(std::sync::Arc::new(
            icelines_fetch::favorites_evidence::LocalFavoritesEvidence,
        )),
        analytics_cache_reader: Some(std::sync::Arc::new(
            icelines_fetch::analytics_cache_store::LocalAnalyticsCache,
        )),
        career_stats_provider: Some(std::sync::Arc::new(
            icelines_fetch::stats_loader::LocalCareerStats,
        )),
        records_provider: Some(std::sync::Arc::new(
            icelines_fetch::records_provider::LocalRecords,
        )),
        game_boxscore_provider: Some(std::sync::Arc::new(
            icelines_fetch::game_boxscore::NhlGameBoxscores,
        )),
        streak_provider: Some(std::sync::Arc::new(icelines_fetch::streaks_provider::CachedStreaks)),
        player_directory: Some(std::sync::Arc::new(
            icelines_fetch::stats_loader::BundledPlayerDirectory,
        )),
        transaction_provider: Some(std::sync::Arc::new(
            icelines_fetch::transactions::LocalTransactions::new(Some(&snapshots_root)),
        )),
        date_range_provider: Some(std::sync::Arc::new(icelines_fetch::date_range::NhlDateRangeProvider)),
        career_cohort_provider: Some(std::sync::Arc::new(
            icelines_fetch::career_cohort::LocalCareerCohorts,
        )),
        calendar_provider: Some(std::sync::Arc::new(icelines_fetch::calendar::NhlCalendar::default())),
        leaderboard_query: Some(icelines_query::url::prepare_leaderboard_filters),
        leaderboard_data_factory: Some(icelines_fetch::query_provider::local_leaderboard_data),
        goal_analysis_provider: Some(std::sync::Arc::new(
            icelines_fetch::goal_analysis::LocalGoalAnalysis::new(
                goal_analysis_root.clone(),
                goal_analysis_live,
            ),
        )),
        goal_analysis_root: std::sync::Arc::new(Some(goal_analysis_root)),
        goal_analysis_live,
        repo: std::sync::Arc::new(tokio::sync::RwLock::new(repo)),
        config: std::sync::Arc::new(tokio::sync::RwLock::new(web_config.clone())),
        snapshots_root: std::sync::Arc::new(Some(snapshots_root)),
        matchup_card_reader: Some(std::sync::Arc::new(
            icelines_fetch::CardPublicationStore::under_data_root(&card_data_root),
        )),
        card_data_root: std::sync::Arc::new(Some(card_data_root)),
    };

    let app = router(state);

    // Bind. Fail loud on AddrInUse — auto-bump silently changes the
    // printed URL and breaks scripts.
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            eprintln!("error: port {} already in use", addr.port());
            eprintln!(
                "hint:  try '--port {}' or stop the process holding {}",
                addr.port() + 1,
                addr.port()
            );
            process::exit(1);
        }
        Err(e) => {
            eprintln!("error: failed to bind {addr}: {e}");
            process::exit(1);
        }
    };

    let launch = build_launch_plan(addr, &web_config.active_label, no_open);

    // 1. Print URL FIRST — before any browser-open attempt — so users
    //    always have the URL even if open fails.
    for line in &launch.stdout_lines {
        println!("{line}");
    }

    // 6. LAN-mode security banner.
    for line in &launch.stderr_lines {
        eprintln!("{line}");
    }

    // 2-4. Auto-open browser unless --no-open.
    if launch.auto_open {
        // open::that honors $BROWSER on Linux; uses Launch Services
        // on macOS; uses ShellExecute on Windows. Errors are NOT
        // failures of `serve` — print a brief note and continue.
        if let Err(e) = open::that(&launch.url) {
            eprintln!("info: browser auto-open failed ({e}). Open the URL above manually.");
        }
    }

    // Run forever (until Ctrl-C signals shutdown).
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct ServeLaunchPlan {
    url: String,
    stdout_lines: Vec<String>,
    stderr_lines: Vec<&'static str>,
    auto_open: bool,
}

fn build_launch_plan(addr: SocketAddr, active_label: &str, no_open: bool) -> ServeLaunchPlan {
    let url = format!("http://{addr}/");
    let mut stderr_lines = Vec::new();
    if is_lan_bind(addr) {
        stderr_lines.extend([
            "",
            "WARNING: LAN mode — no auth, no TLS.",
            "         Anyone on your network can read your data.",
            "         Bind to 127.0.0.1 (default) for localhost-only access.",
            "",
        ]);
    }

    ServeLaunchPlan {
        stdout_lines: vec![
            format!("→ {url}  (active season: {active_label})"),
            "  Ctrl-C to stop.".to_owned(),
        ],
        url,
        stderr_lines,
        auto_open: !no_open,
    }
}

fn is_lan_bind(addr: SocketAddr) -> bool {
    addr.ip() != std::net::IpAddr::from([127, 0, 0, 1])
}

/// Resolve `--port` + `--bind` into a final SocketAddr per the spec's
/// "--bind vs --port precedence" rules.
fn resolve_bind(port: u16, bind: Option<&str>) -> anyhow::Result<SocketAddr> {
    use std::str::FromStr;
    match bind {
        // No --bind: 127.0.0.1 + --port
        None => Ok(SocketAddr::new([127, 0, 0, 1].into(), port)),
        // --bind ADDR (no port): use --port
        Some(addr) if !addr.contains(':') => {
            let ip = std::net::IpAddr::from_str(addr)
                .map_err(|e| anyhow::anyhow!("invalid --bind address {addr:?}: {e}"))?;
            Ok(SocketAddr::new(ip, port))
        }
        // --bind ADDR:PORT
        Some(addr) => {
            let sa = SocketAddr::from_str(addr)
                .map_err(|e| anyhow::anyhow!("invalid --bind {addr:?}: {e}"))?;
            // If both --bind:PORT and --port were specified with
            // different ports, --bind wins (per spec) but warn the
            // user so they don't get a surprise.
            if port != 8000 && sa.port() != port {
                eprintln!(
                    "warn: --bind {addr} overrides --port {port}; serving on {}",
                    sa.port()
                );
            }
            Ok(sa)
        }
    }
}

/// Future-proof shutdown handler — listen for Ctrl-C only today;
/// King.10 adds SIGTERM for systemd-style deployments.
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    eprintln!("\n→ shutdown signal received, draining connections...");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// l0_resolve_bind_default
    /// — No --bind, default port → 127.0.0.1:8000.
    #[test]
    fn l0_resolve_bind_default() {
        let addr = resolve_bind(8000, None).unwrap();
        assert_eq!(addr.to_string(), "127.0.0.1:8000");
    }

    /// l0_resolve_bind_custom_port
    /// — --port 9000 only → 127.0.0.1:9000.
    #[test]
    fn l0_resolve_bind_custom_port() {
        let addr = resolve_bind(9000, None).unwrap();
        assert_eq!(addr.to_string(), "127.0.0.1:9000");
    }

    /// l0_resolve_bind_addr_only_uses_port_flag
    /// — --bind 0.0.0.0 (no port) → uses --port.
    #[test]
    fn l0_resolve_bind_addr_only_uses_port_flag() {
        let addr = resolve_bind(8000, Some("0.0.0.0")).unwrap();
        assert_eq!(addr.to_string(), "0.0.0.0:8000");
    }

    /// l0_resolve_bind_addr_with_port
    /// — --bind 0.0.0.0:9999 → uses that exact port.
    #[test]
    fn l0_resolve_bind_addr_with_port() {
        let addr = resolve_bind(8000, Some("0.0.0.0:9999")).unwrap();
        assert_eq!(addr.to_string(), "0.0.0.0:9999");
    }

    /// l0_resolve_bind_invalid_address_errors
    /// — bad address rejected with a useful error (not panic).
    #[test]
    fn l0_resolve_bind_invalid_address_errors() {
        let err = resolve_bind(8000, Some("not-an-ip")).unwrap_err();
        assert!(err.to_string().contains("invalid --bind"));
    }

    #[test]
    fn l0_launch_plan_prints_url_before_browser_open() {
        let addr = resolve_bind(8000, None).unwrap();
        let plan = build_launch_plan(addr, "2025-26 regular", false);

        assert_eq!(plan.url, "http://127.0.0.1:8000/");
        assert_eq!(
            plan.stdout_lines.first().map(String::as_str),
            Some("→ http://127.0.0.1:8000/  (active season: 2025-26 regular)")
        );
        assert_eq!(
            plan.stdout_lines.get(1).map(String::as_str),
            Some("  Ctrl-C to stop.")
        );
        assert!(plan.auto_open);
        assert!(plan.stderr_lines.is_empty());
    }

    #[test]
    fn l0_launch_plan_no_open_skips_browser_open() {
        let addr = resolve_bind(8000, None).unwrap();
        let plan = build_launch_plan(addr, "2025-26 regular", true);

        assert!(!plan.auto_open);
        assert_eq!(
            plan.stdout_lines.first().map(String::as_str),
            Some("→ http://127.0.0.1:8000/  (active season: 2025-26 regular)")
        );
    }

    #[test]
    fn l0_launch_plan_lan_bind_warns() {
        let addr = resolve_bind(8000, Some("0.0.0.0")).unwrap();
        let plan = build_launch_plan(addr, "2025-26 regular", true);

        assert!(is_lan_bind(addr));
        assert!(plan
            .stderr_lines
            .iter()
            .any(|line| line.contains("WARNING: LAN mode")));
        assert!(plan
            .stderr_lines
            .iter()
            .any(|line| line.contains("Bind to 127.0.0.1")));
    }
}
