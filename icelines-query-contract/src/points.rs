//! Point totals and leaderboard scoring shared by query consumers.

pub trait PlayerPoints {
    fn points_by_situation(&self) -> SituationPoints;
}

pub struct SituationPoints {
    pub total: u32,
    pub power_play: u32,
    pub shorthanded: u32,
}

/// Which season points a leaderboard counts. Other explicitly named metrics
/// retain their own definitions; the source repository is never rewritten.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PointsMode {
    #[default]
    All,
    EvenStrength,
}

impl PointsMode {
    pub fn points(self, player: &impl PlayerPoints) -> u32 {
        let totals = player.points_by_situation();
        match self {
            Self::All => totals.total,
            Self::EvenStrength => totals
                .total
                .saturating_sub(totals.power_play)
                .saturating_sub(totals.shorthanded),
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::EvenStrength => "even-strength",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All situations",
            Self::EvenStrength => "Even strength",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Totals(u32, u32, u32);

    impl PlayerPoints for Totals {
        fn points_by_situation(&self) -> SituationPoints {
            SituationPoints {
                total: self.0,
                power_play: self.1,
                shorthanded: self.2,
            }
        }
    }

    #[test]
    fn all_and_even_strength_use_the_same_totals() {
        let player = Totals(20, 5, 2);
        assert_eq!(PointsMode::All.points(&player), 20);
        assert_eq!(PointsMode::EvenStrength.points(&player), 13);
        assert_eq!(PointsMode::EvenStrength.points(&Totals(1, 2, 3)), 0);
    }
}
