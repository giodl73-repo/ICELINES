//! Local SQLite implementation of the Poach data contract.

use icelines_core::view_model::WatchRule;
use icelines_query_contract::poach::{FantasyRosterKeys, PoachStore};

use crate::fantasy_db::{open_existing_sqlite_read_only_path, FantasyDb};

pub struct LocalPoachStore;

impl PoachStore<WatchRule> for LocalPoachStore {
    fn watch_rules(&self) -> Vec<WatchRule> {
        let Some(db_path) = watch_db_path() else {
            return Vec::new();
        };
        if !db_path.exists() {
            return Vec::new();
        }
        let Ok(conn) = open_existing_sqlite_read_only_path(&db_path) else {
            return Vec::new();
        };
        let latest_fired = read_watch_rule_last_fired(&conn);
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, label, enabled, trigger_json, unsupported_sources_json \
                 FROM watch_rules \
                 ORDER BY id",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            let id: String = r.get(0)?;
            let label: String = r.get(1)?;
            let enabled: i64 = r.get(2)?;
            let trigger_json: String = r.get(3)?;
            let unsupported_sources_json: String = r.get(4)?;
            let trigger = serde_json::from_str(&trigger_json)
                .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
            let unsupported_sources = serde_json::from_str(&unsupported_sources_json)
                .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
            Ok(WatchRule {
                last_fired: latest_fired.get(&id).copied(),
                id,
                label,
                enabled: enabled != 0,
                trigger,
                unsupported_sources,
            })
        })
        .ok()
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    fn watchlist_player_keys(&self) -> Vec<String> {
        let Some(db_path) = watch_db_path() else {
            return Vec::new();
        };
        if !db_path.exists() {
            return Vec::new();
        }
        let Ok(conn) = open_existing_sqlite_read_only_path(&db_path) else {
            return Vec::new();
        };
        let Ok(mut stmt) = conn.prepare(
            "SELECT entity_ref FROM group_members \
                 WHERE group_name = 'Watchlist' \
                 ORDER BY entity_ref",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |r| r.get::<_, String>(0))
            .ok()
            .map(|rows| {
                rows.filter_map(Result::ok)
                    .filter_map(|entity_ref| match entity_ref.split_once(':') {
                        Some(("player", key)) => Some(key.to_string()),
                        Some(("team", _)) => None,
                        _ => Some(entity_ref),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn set_watch_rule_enabled(&self, id: &str, enabled: bool) -> Result<bool, String> {
        let db_path = watch_db_path().ok_or_else(|| "HOME / USERPROFILE not set.".to_string())?;
        if !db_path.exists() {
            return Ok(false);
        }
        let conn = rusqlite::Connection::open(&db_path).map_err(|err| format!("open db: {err}"))?;
        let changed = conn
            .execute(
                "UPDATE watch_rules
             SET enabled = ?2, updated_at = datetime('now')
             WHERE id = ?1",
                rusqlite::params![id, if enabled { 1 } else { 0 }],
            )
            .map_err(|err| format!("update watch rule: {err}"))?;
        Ok(changed > 0)
    }

    fn delete_watch_rule(&self, id: &str) -> Result<bool, String> {
        let db_path = watch_db_path().ok_or_else(|| "HOME / USERPROFILE not set.".to_string())?;
        if !db_path.exists() {
            return Ok(false);
        }
        let conn = rusqlite::Connection::open(&db_path).map_err(|err| format!("open db: {err}"))?;
        let changed = conn
            .execute(
                "DELETE FROM watch_rules WHERE id = ?1",
                rusqlite::params![id],
            )
            .map_err(|err| format!("delete watch rule: {err}"))?;
        Ok(changed > 0)
    }

    fn save_watch_rule(&self, rule: &WatchRule) -> Result<(), String> {
        let db_path = watch_db_path().ok_or_else(|| "HOME / USERPROFILE not set.".to_string())?;
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("create {}: {err}", parent.display()))?;
        }
        let conn = rusqlite::Connection::open(&db_path).map_err(|err| format!("open db: {err}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS watch_rules (
            id TEXT PRIMARY KEY,
            label TEXT NOT NULL,
            enabled INTEGER NOT NULL DEFAULT 1,
            trigger_json TEXT NOT NULL,
            unsupported_sources_json TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
         );",
        )
        .map_err(|err| format!("create watch_rules table: {err}"))?;
        let trigger_json =
            serde_json::to_string(&rule.trigger).map_err(|err| format!("encode trigger: {err}"))?;
        let unsupported_sources_json = serde_json::to_string(&rule.unsupported_sources)
            .map_err(|err| format!("encode unsupported sources: {err}"))?;
        conn.execute(
            "INSERT INTO watch_rules (
            id, label, enabled, trigger_json, unsupported_sources_json, created_at, updated_at
         )
         VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'), datetime('now'))
         ON CONFLICT(id) DO UPDATE SET
            label = excluded.label,
            enabled = excluded.enabled,
            trigger_json = excluded.trigger_json,
            unsupported_sources_json = excluded.unsupported_sources_json,
            updated_at = excluded.updated_at",
            rusqlite::params![
                rule.id,
                rule.label,
                if rule.enabled { 1_i64 } else { 0_i64 },
                trigger_json,
                unsupported_sources_json,
            ],
        )
        .map_err(|err| format!("upsert watch rule '{}': {err}", rule.id))?;
        Ok(())
    }

    fn fantasy_roster_keys(&self, league_name: Option<&str>) -> Option<FantasyRosterKeys> {
        let db_path = watch_db_path()?;
        if !db_path.exists() {
            return None;
        }

        let db = FantasyDb::open_existing_read_only_path(db_path).ok()?;
        let league = if let Some(name) = league_name {
            db.list_leagues()
                .ok()?
                .into_iter()
                .find(|league| league.name == name)?
        } else {
            db.get_active_league().ok()??
        };

        let user_team_id = db.get_user_team(&league.id).ok()?.map(|team| team.id);
        let mut all_rostered = Vec::new();
        let mut user_rostered = Vec::new();
        for team in db.list_teams(&league.id).ok()? {
            let roster = db.list_roster(&team.id).ok()?;
            if Some(team.id.as_str()) == user_team_id.as_deref() {
                user_rostered.extend(roster.iter().cloned());
            }
            all_rostered.extend(roster);
        }

        Some(FantasyRosterKeys {
            all_rostered,
            user_rostered,
        })
    }
}

fn read_watch_rule_last_fired(
    conn: &rusqlite::Connection,
) -> std::collections::HashMap<String, chrono::DateTime<chrono::Utc>> {
    let Ok(mut stmt) = conn.prepare(
        "SELECT rule_id, MAX(fired_at)
                 FROM watch_rule_events
                 GROUP BY rule_id",
    ) else {
        return std::collections::HashMap::new();
    };
    stmt.query_map([], |r| {
        let rule_id: String = r.get(0)?;
        let fired_at: String = r.get(1)?;
        Ok((rule_id, fired_at))
    })
    .ok()
    .map(|rows| {
        rows.filter_map(Result::ok)
            .filter_map(|(rule_id, fired_at)| {
                chrono::DateTime::parse_from_rfc3339(&fired_at)
                    .ok()
                    .map(|dt| (rule_id, dt.with_timezone(&chrono::Utc)))
            })
            .collect()
    })
    .unwrap_or_default()
}

fn watch_db_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home| {
            std::path::PathBuf::from(&home)
                .join(".icelines")
                .join("icelines.db")
        })
}
