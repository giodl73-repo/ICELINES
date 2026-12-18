//! Normalized player identity, independent of any season or storage.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use icelines_domain_kit::identity::PlayerId;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerBio {
    #[serde(default)]
    pub birth_date: Option<String>,
    #[serde(default)]
    pub birth_country: Option<String>,
    #[serde(default)]
    pub nationality_code: Option<String>,
    /// Birth city (legacy `Player.birth_city`). Hart.3.2 — restored.
    #[serde(default)]
    pub birth_city: Option<String>,
    /// Birth state/province code (e.g. "ON", "CA"). Hart.3.2 — restored.
    #[serde(default)]
    pub birth_state_province: Option<String>,
    #[serde(default)]
    pub height_in_inches: Option<u32>,
    #[serde(default)]
    pub weight_lbs: Option<u32>,
    #[serde(default)]
    pub draft_year: Option<u16>,
    #[serde(default)]
    pub draft_round: Option<u8>,
    #[serde(default)]
    pub draft_overall: Option<u16>,
    #[serde(default)]
    pub shoots_catches: Option<String>,
    /// First NHL season ever, in `YYYYZZZZ` form (e.g. "20212022").
    /// Immutable once set — used for reissue detection.
    #[serde(default)]
    pub rookie_season: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerIdentity {
    pub id: PlayerId,
    pub full_name: String,
    pub name_normalized: String,
    /// Stable canonical CDN headshot
    /// (`assets.nhle.com/mugs/nhl/default/{nhl_id}.png`). Season-agnostic.
    /// Per-season+team URLs are computed at render time from
    /// `SeasonStats.team_stints.last()`.
    #[serde(default)]
    pub headshot_canonical_url: Option<String>,
    pub bio: PlayerBio,
}

const WEIGHT_FLOOR_LBS: u32 = 100;
const WEIGHT_CEIL_LBS: u32 = 350;
const HEIGHT_FLOOR_IN: u32 = 60;
const HEIGHT_CEIL_IN: u32 = 84;

#[derive(Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum IdentityMergeError {
    #[error(
        "likely PlayerId reissue: {id} prior_rookie={prior_rookie_season:?} \
         incoming={incoming_rookie_season:?}"
    )]
    LikelyIdReissue {
        id: PlayerId,
        prior_rookie_season: Option<String>,
        incoming_rookie_season: Option<String>,
    },
}

impl PlayerIdentity {
    /// Merge a freshly-parsed identity over the persisted one.
    ///
    /// Policy: most-recent-non-null-wins, with sanity floors. Birth dates,
    /// draft details, and rookie season are immutable after first capture
    /// (later API rows that contradict them are rejected, not applied).
    /// Out-of-range height/weight readings are dropped — keep prior.
    /// A `rookie_season` mismatch with a prior non-null value triggers
    /// `LikelyIdReissue`: the loader treats this as a hard error rather
    /// than silently overwriting an established player's identity.
    pub fn merge_with(&mut self, incoming: PlayerIdentity) -> Result<(), IdentityMergeError> {
        // Reissue check first — runs before any field mutation so a
        // rejected merge leaves `self` unchanged.
        if let (Some(prior), Some(new)) = (
            self.bio.rookie_season.as_deref(),
            incoming.bio.rookie_season.as_deref(),
        ) {
            if prior != new {
                return Err(IdentityMergeError::LikelyIdReissue {
                    id: self.id,
                    prior_rookie_season: Some(prior.to_string()),
                    incoming_rookie_season: Some(new.to_string()),
                });
            }
        }

        let PlayerIdentity {
            id: _,
            full_name,
            name_normalized,
            headshot_canonical_url,
            bio,
        } = incoming;

        // Names + headshot: most-recent-wins (these are intentionally
        // mutable — name changes, CDN moves).
        if !full_name.is_empty() {
            self.full_name = full_name;
        }
        if !name_normalized.is_empty() {
            self.name_normalized = name_normalized;
        }
        if headshot_canonical_url.is_some() {
            self.headshot_canonical_url = headshot_canonical_url;
        }

        // Bio: immutable fields keep prior; mutable-with-floor fields
        // accept new only when within range.
        let PlayerBio {
            birth_date,
            birth_country,
            nationality_code,
            birth_city,
            birth_state_province,
            height_in_inches,
            weight_lbs,
            draft_year,
            draft_round,
            draft_overall,
            shoots_catches,
            rookie_season,
        } = bio;

        // Birth date is immutable. Only set if prior is None.
        if self.bio.birth_date.is_none() {
            self.bio.birth_date = birth_date;
        }

        // Birth country / nationality / birth_city / birth_state_province:
        // most-recent-non-null-wins (rare but legit corrections — ISO
        // code refreshes, nationality updates after a player swaps
        // federations, city/province typo fixes).
        if birth_country.is_some() {
            self.bio.birth_country = birth_country;
        }
        if nationality_code.is_some() {
            self.bio.nationality_code = nationality_code;
        }
        if birth_city.is_some() {
            self.bio.birth_city = birth_city;
        }
        if birth_state_province.is_some() {
            self.bio.birth_state_province = birth_state_province;
        }
        // shoots_catches: naturally immutable. Fill if prior is None;
        // silent keep-prior on mismatch (Hart.3 attaches tracing::warn
        // on the mismatch arm so loader logs surface the divergence).
        match (self.bio.shoots_catches.as_deref(), shoots_catches) {
            (None, incoming @ Some(_)) => {
                self.bio.shoots_catches = incoming;
            }
            (Some(prior), Some(new)) if prior != new => {
                // TODO(Hart.3): tracing::warn!(
                //     id = %self.id, prior, new,
                //     "shoots_catches mismatch on identity merge — keeping prior",
                // );
            }
            _ => {}
        }

        // Height / weight: accept only if within plausible NHL range.
        if let Some(h) = height_in_inches {
            if (HEIGHT_FLOOR_IN..=HEIGHT_CEIL_IN).contains(&h) {
                self.bio.height_in_inches = Some(h);
            }
        }
        if let Some(w) = weight_lbs {
            if (WEIGHT_FLOOR_LBS..=WEIGHT_CEIL_LBS).contains(&w) {
                self.bio.weight_lbs = Some(w);
            }
        }

        // Draft details: immutable. Only set if prior is None.
        if self.bio.draft_year.is_none() {
            self.bio.draft_year = draft_year;
        }
        if self.bio.draft_round.is_none() {
            self.bio.draft_round = draft_round;
        }
        if self.bio.draft_overall.is_none() {
            self.bio.draft_overall = draft_overall;
        }

        // Rookie season: immutable; same-value re-set is a no-op,
        // mismatched rookie season was caught by the reissue guard.
        if self.bio.rookie_season.is_none() {
            self.bio.rookie_season = rookie_season;
        }

        Ok(())
    }
}
