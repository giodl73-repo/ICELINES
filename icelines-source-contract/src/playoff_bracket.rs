//! Shared playoff bracket and game records.

// ── Playoff bracket types (Phase 7e) ──────────────────────────────────────────

/// One series in a playoff round.
#[derive(Debug, Clone)]
pub struct PlayoffSeries {
    pub letter: Option<String>, // e.g. "A" — used as a stable key
    pub top_seed_abbrev: String,
    pub top_seed_name: String,
    pub top_seed_wins: u8,
    pub top_seed_rank: Option<String>, // e.g. "A1", "WC1"
    pub bottom_seed_abbrev: String,
    pub bottom_seed_name: String,
    pub bottom_seed_wins: u8,
    pub bottom_seed_rank: Option<String>,
    pub winner_abbrev: Option<String>, // None until series concludes
    pub conference: Option<String>,    // "Eastern" | "Western" | None
    /// Per-game results for this series. Empty when the live API source
    /// does not include game logs; populated for historical bundles.
    /// Phase 8c.
    pub games: Vec<PlayoffGameResult>,
}

/// One game inside a playoff series. Sourced from bundled `playoffs.json`
/// for historical seasons (Phase 8c). The live `/v1/playoff-bracket/{year}`
/// endpoint does not include per-game logs, so for current-season series
/// this vector is empty.
#[derive(Debug, Clone)]
pub struct PlayoffGameResult {
    pub date: String, // ISO 8601 (YYYY-MM-DD)
    pub home_abbrev: String,
    pub away_abbrev: String,
    pub home_score: u8,
    pub away_score: u8,
    pub series_after: String, // e.g. "TBL 1-0", "tied 2-2"
    pub goals: Vec<PlayoffGoal>,
}

/// One goal scored in a playoff game. v1 of the bundle records scorer name
/// and team abbrev only; assists and timestamps may be added in v2.
#[derive(Debug, Clone)]
pub struct PlayoffGoal {
    pub scorer: String,
    pub team: String,
}

impl PlayoffSeries {
    /// True when one side has 4 wins and the other has fewer.
    pub fn is_complete(&self) -> bool {
        self.top_seed_wins == 4 || self.bottom_seed_wins == 4
    }

    /// Total number of games played so far in the series.
    pub fn games_played(&self) -> u8 {
        self.top_seed_wins + self.bottom_seed_wins
    }

    /// One-line summary like "FLA 4-2 TBL · FLA wins" (or "tied 2-2", "FLA leads 3-1").
    pub fn summary(&self) -> String {
        let (t, b) = (self.top_seed_wins, self.bottom_seed_wins);
        if let Some(w) = &self.winner_abbrev {
            format!(
                "{} {t}-{b} {} · {w} wins",
                self.top_seed_abbrev, self.bottom_seed_abbrev
            )
        } else if t > b {
            format!("{} leads {t}-{b}", self.top_seed_abbrev)
        } else if b > t {
            format!("{} leads {b}-{t}", self.bottom_seed_abbrev)
        } else if t == 0 {
            format!(
                "{} vs {} · series begins",
                self.top_seed_abbrev, self.bottom_seed_abbrev
            )
        } else {
            format!("Tied {t}-{b}")
        }
    }
}

/// One round of a playoff bracket.
#[derive(Debug, Clone)]
pub struct PlayoffRound {
    pub round_number: u8, // 1..=4
    pub label: String,    // "First Round", "Second Round", "Conf Final", "Stanley Cup Final"
    pub series: Vec<PlayoffSeries>,
}

/// Full playoff bracket for one season.
#[derive(Debug, Clone)]
pub struct PlayoffBracket {
    pub season: String,
    pub current_round: Option<u8>,
    pub rounds: Vec<PlayoffRound>,
}

impl PlayoffBracket {
    /// Find a series by its letter (e.g. "A").
    pub fn find_series(&self, letter: &str) -> Option<&PlayoffSeries> {
        for r in &self.rounds {
            for s in &r.series {
                if s.letter.as_deref() == Some(letter) {
                    return Some(s);
                }
            }
        }
        None
    }

    /// True if every round is empty (no series yet — pre-playoffs / off-season).
    pub fn is_empty(&self) -> bool {
        self.rounds.iter().all(|r| r.series.is_empty())
    }
}
