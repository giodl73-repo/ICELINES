//! Cache recency and provenance shared by manifest producers and consumers.

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::clock::Clock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Freshness {
    pub fetched_at: DateTime<Utc>,
    pub source: FetchSource,
    pub ttl: Ttl,
}

/// Where the dataset came from. Marked `#[non_exhaustive]` so future
/// sources (RSS, peer-shared bundles, etc.) can be added without
/// breaking downstream `match` blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum FetchSource {
    /// Shipped in the binary (`bundled.rs` `include_bytes!`).
    Bundle,
    /// Pulled by the setup wizard on first run.
    Setup,
    /// Lazy-fetched on read miss.
    Live,
    /// Legacy data-install source. Kept for old manifests; new installs fetch
    /// source snapshots through `icelines fetch all --type both`.
    DataInstall,
    /// Explicit `icelines fetch X` invocation.
    Manual,
}

impl FetchSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bundle => "Bundle",
            Self::Setup => "Setup",
            Self::Live => "Live",
            Self::DataInstall => "DataInstall",
            Self::Manual => "Manual",
        }
    }
}

/// Time-to-live policy. `Static` means "never stale on its own — only
/// `--force` invalidates it". `After(d)` means stale once
/// `fetched_at + d < now()`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Ttl {
    Static,
    After(#[serde(with = "duration_secs")] Duration),
}

/// `Duration` as integer seconds — JSON-friendly, avoids float drift
/// on round-trip (serde's default `Duration` impl emits a tagged
/// struct that's clunky in manifest JSON).
mod duration_secs {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(d: &Duration, ser: S) -> Result<S::Ok, S::Error> {
        ser.serialize_u64(d.as_secs())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<Duration, D::Error> {
        u64::deserialize(de).map(Duration::from_secs)
    }
}



impl Freshness {
    /// True if `now() > fetched_at + ttl`. `Ttl::Static` is never
    /// stale via TTL — only `--force` (out-of-band) invalidates.
    /// `DataInstall` source is also pinned regardless of `ttl` value
    /// (a user explicitly installed it; respect that until they
    /// `--force`).
    pub fn is_stale(&self, clock: &dyn Clock) -> bool {
        if matches!(self.source, FetchSource::DataInstall) {
            return false;
        }
        match self.ttl {
            Ttl::Static => false,
            Ttl::After(after) => {
                let deadline = self.fetched_at
                    + chrono::Duration::from_std(after).unwrap_or(chrono::Duration::zero());
                clock.now() > deadline
            }
        }
    }
}
