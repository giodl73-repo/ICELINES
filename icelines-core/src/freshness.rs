//! Compatibility exports for cache freshness and local clock implementations.

use std::time::Duration;

use chrono::{DateTime, Utc};

pub use icelines_query_contract::freshness::{FetchSource, Freshness, Ttl};
pub use icelines_query_contract::clock::Clock;

#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// Test-only clock — set the wall time explicitly, advance with
/// `tick`. Lives in production code (not behind `#[cfg(test)]`) so
/// downstream test crates (icelines-fetch, icelines-cli) can drive
/// sync-engine tests against the same trait the production paths
/// use.
#[derive(Debug)]
pub struct MockClock {
    inner: std::sync::Mutex<DateTime<Utc>>,
}

impl MockClock {
    pub fn new(start: DateTime<Utc>) -> Self {
        Self {
            inner: std::sync::Mutex::new(start),
        }
    }

    pub fn tick(&self, by: Duration) {
        let mut t = self.inner.lock().expect("MockClock poisoned");
        *t += chrono::Duration::from_std(by).expect("tick out of range");
    }

    pub fn set(&self, when: DateTime<Utc>) {
        *self.inner.lock().expect("MockClock poisoned") = when;
    }
}

impl Clock for MockClock {
    fn now(&self) -> DateTime<Utc> {
        *self.inner.lock().expect("MockClock poisoned")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn freshness(source: FetchSource, ttl: Ttl, fetched_at: DateTime<Utc>) -> Freshness {
        Freshness {
            fetched_at,
            source,
            ttl,
        }
    }

    fn t(year: i32, month: u32, day: u32, hour: u32) -> DateTime<Utc> {
        chrono::TimeZone::with_ymd_and_hms(&Utc, year, month, day, hour, 0, 0).unwrap()
    }

    #[test]
    fn l0_foster02_fresh_within_ttl() {
        let f = freshness(
            FetchSource::Live,
            Ttl::After(Duration::from_secs(3600)),
            t(2026, 1, 15, 10),
        );
        let clock = MockClock::new(t(2026, 1, 15, 10) + chrono::Duration::minutes(30));
        assert!(!f.is_stale(&clock), "30 min < 1 h TTL");
    }

    #[test]
    fn l0_foster02_stale_past_ttl() {
        let f = freshness(
            FetchSource::Live,
            Ttl::After(Duration::from_secs(3600)),
            t(2026, 1, 15, 10),
        );
        let clock = MockClock::new(t(2026, 1, 15, 12)); // 2 h later
        assert!(f.is_stale(&clock), "2 h > 1 h TTL");
    }

    #[test]
    fn l0_foster02_static_never_stale() {
        let f = freshness(FetchSource::Bundle, Ttl::Static, t(1990, 1, 1, 0));
        // Decades later — still fresh.
        let clock = MockClock::new(t(2050, 1, 1, 0));
        assert!(!f.is_stale(&clock), "Ttl::Static is never stale");
    }

    #[test]
    fn l0_foster02_clock_skew_just_before_deadline() {
        // Off-by-one: if deadline is exactly equal to now, NOT stale yet.
        let f = freshness(
            FetchSource::Live,
            Ttl::After(Duration::from_secs(60)),
            t(2026, 1, 15, 10),
        );
        let exact_deadline = MockClock::new(t(2026, 1, 15, 10) + chrono::Duration::seconds(60));
        assert!(!f.is_stale(&exact_deadline), "exact-deadline still fresh");

        let one_sec_past = MockClock::new(t(2026, 1, 15, 10) + chrono::Duration::seconds(61));
        assert!(f.is_stale(&one_sec_past), "1s past deadline is stale");
    }

    #[test]
    fn l0_foster02_data_install_pinned_regardless_of_ttl() {
        // User explicitly ran `icelines data install`. Respect that:
        // even with a tight TTL, never auto-refresh.
        let f = freshness(
            FetchSource::DataInstall,
            Ttl::After(Duration::from_secs(60)),
            t(2026, 1, 15, 10),
        );
        let way_past = MockClock::new(t(2027, 1, 1, 0));
        assert!(!f.is_stale(&way_past), "DataInstall is pinned");
    }

    #[test]
    fn l0_foster02_mock_clock_tick() {
        let clock = MockClock::new(t(2026, 1, 15, 10));
        clock.tick(Duration::from_secs(3600));
        assert_eq!(clock.now(), t(2026, 1, 15, 11));
    }

    #[test]
    fn l0_foster02_serde_round_trip_freshness() {
        let f = freshness(
            FetchSource::Live,
            Ttl::After(Duration::from_secs(86400)),
            t(2026, 1, 15, 10),
        );
        let s = serde_json::to_string(&f).unwrap();
        // Ttl::After serializes as a tagged variant with seconds.
        assert!(
            s.contains("\"After\":86400"),
            "Ttl::After is integer seconds: {s}"
        );
        let back: Freshness = serde_json::from_str(&s).unwrap();
        assert_eq!(back.fetched_at, f.fetched_at);
        assert_eq!(back.source, f.source);
        match back.ttl {
            Ttl::After(d) => assert_eq!(d.as_secs(), 86400),
            Ttl::Static => panic!("Ttl::After round-tripped to Static"),
        }
    }

    #[test]
    fn l0_foster02_serde_static_round_trip() {
        let f = freshness(FetchSource::Bundle, Ttl::Static, t(1990, 1, 1, 0));
        let s = serde_json::to_string(&f).unwrap();
        let back: Freshness = serde_json::from_str(&s).unwrap();
        assert!(matches!(back.ttl, Ttl::Static));
    }
}
