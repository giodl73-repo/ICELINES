//! Query execution context and exports for the shared provider contract.

use std::marker::PhantomData;

use crate::plan::StrictMode;
use icelines_query_contract::clock::Clock;

pub use icelines_query_contract::query_provider::{
    DataProvider, DateRange, FetchError, FetchEvent, PlanRequirement, StrictEligibility,
};

// ── EvalCtx ─────────────────────────────────────────────────────

/// The execution context handed to `materialize` and `execute`.
/// `EvalCtx` is `!Send` because it holds a `&StatsRepository`
/// reference (which is `!Send` per Hart). Async callers must run
/// it via `spawn_local`, never `tokio::spawn`. The compile_fail
/// doctest below pins this.
///
/// ```compile_fail
/// use icelines_query::data_provider::EvalCtx;
/// fn assert_send<T: Send>() {}
/// fn require_send_eval_ctx() {
///     assert_send::<EvalCtx<'_>>();
/// }
/// ```
pub struct EvalCtx<'a> {
    pub provider: &'a dyn DataProvider,
    pub strict: StrictMode,
    pub no_fetch: bool,
    /// Active season-id for the query.
    pub season: u32,
    /// Anchor date for calendar windows. **Required parameter on
    /// the constructor — Phase Art Ross A.2.5 review (forge + keel)
    /// removed the implicit `Utc::now()` default that bypassed
    /// Foster's `Clock` injection seam.** Surfaces inject either
    /// `clock.now().date_naive()` (production) or a `MockClock`
    /// fixed time (tests).
    pub today: chrono::NaiveDate,
    /// Marker forcing `!Send` so async accidents (`tokio::spawn`)
    /// fail at compile time, not at runtime.
    _not_send: PhantomData<*const ()>,
}

impl<'a> EvalCtx<'a> {
    /// Construct an `EvalCtx`. `today` and `season` are explicit —
    /// the surface owns the time-source choice (production wraps
    /// a `Clock`, tests pass a fixed `NaiveDate`).
    pub fn new(
        provider: &'a dyn DataProvider,
        strict: StrictMode,
        no_fetch: bool,
        today: chrono::NaiveDate,
        season: u32,
    ) -> Self {
        Self {
            provider,
            strict,
            no_fetch,
            season,
            today,
            _not_send: PhantomData,
        }
    }

    /// Convenience: build an `EvalCtx` from a `Clock` reference.
    /// CLI / web / TUI all hold a `&dyn Clock` (per Foster F.0)
    /// and call this. The clock's `now()` is read once at
    /// construction so the context is stable for the query.
    pub fn from_clock(
        provider: &'a dyn DataProvider,
        strict: StrictMode,
        no_fetch: bool,
        clock: &dyn Clock,
        season: u32,
    ) -> Self {
        Self::new(provider, strict, no_fetch, clock.now().date_naive(), season)
    }

    /// Override the anchor date. Builder-style for tests that want
    /// to perturb a base ctx.
    pub fn with_today(mut self, today: chrono::NaiveDate) -> Self {
        self.today = today;
        self
    }

    /// Override the active season.
    pub fn with_season(mut self, season: u32) -> Self {
        self.season = season;
        self
    }

    /// Run the strict-eligibility gate against this context's
    /// `StrictMode`. Called between `requirements()` and the first
    /// `provider.ensure()` (R12).
    pub fn strict_check(&self, eligibility: &StrictEligibility) -> Result<(), FetchError> {
        if !eligibility.satisfies(self.strict) {
            let reason = if !eligibility.fallback_seasons.is_empty() {
                format!(
                    "fallback seasons would be used: {:?}",
                    eligibility.fallback_seasons
                )
            } else {
                "plan would produce partial answers".to_string()
            };
            return Err(FetchError::StrictRejected {
                mode: self.strict,
                reason,
            });
        }
        Ok(())
    }
}

// ── Tests ───────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// A no-op DataProvider for unit-test purposes.
    struct MockProvider;
    impl DataProvider for MockProvider {
        fn ensure(
            &self,
            _req: &PlanRequirement,
            _events: &mut dyn FnMut(FetchEvent),
        ) -> Result<(), FetchError> {
            Ok(())
        }
    }

    #[test]
    fn l0_strict_off_always_satisfies() {
        let elig = StrictEligibility {
            fallback_seasons: vec![19891990],
            ..Default::default()
        };
        assert!(elig.satisfies(StrictMode::Off));
    }

    #[test]
    fn l0_strict_reject_partial_seasons_blocks_fallback() {
        let elig = StrictEligibility {
            fallback_seasons: vec![19891990],
            ..Default::default()
        };
        assert!(!elig.satisfies(StrictMode::RejectPartialSeasons));
        assert!(!elig.satisfies(StrictMode::RejectAll));
    }

    #[test]
    fn l0_strict_passes_when_no_fallbacks() {
        let elig = StrictEligibility {
            fallback_seasons: vec![],
            ..Default::default()
        };
        assert!(elig.satisfies(StrictMode::RejectPartialSeasons));
        assert!(elig.satisfies(StrictMode::RejectAll));
    }

    fn fixed_today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 5, 7).unwrap()
    }

    #[test]
    fn l0_eval_ctx_strict_check_errors_on_violation() {
        let provider = MockProvider;
        let ctx = EvalCtx::new(
            &provider,
            StrictMode::RejectAll,
            false,
            fixed_today(),
            20252026,
        );
        let elig = StrictEligibility {
            fallback_seasons: vec![19891990],
            ..Default::default()
        };
        let err = ctx.strict_check(&elig).unwrap_err();
        assert!(matches!(err, FetchError::StrictRejected { .. }));
    }

    #[test]
    fn l0_eval_ctx_strict_check_passes_on_clean_plan() {
        let provider = MockProvider;
        let ctx = EvalCtx::new(
            &provider,
            StrictMode::RejectAll,
            false,
            fixed_today(),
            20252026,
        );
        let elig = StrictEligibility::default();
        assert!(ctx.strict_check(&elig).is_ok());
    }

    /// A.2.5 review (keel) — `from_clock` reads the clock once at
    /// construction so the ctx is time-stable for the query.
    #[test]
    fn l0_eval_ctx_from_clock_reads_once() {
        use icelines_core::freshness::MockClock;
        let provider = MockProvider;
        let clock = MockClock::new(
            chrono::DateTime::parse_from_rfc3339("2026-05-07T12:00:00Z")
                .unwrap()
                .with_timezone(&chrono::Utc),
        );
        let ctx = EvalCtx::from_clock(&provider, StrictMode::Off, false, &clock, 20252026);
        assert_eq!(ctx.today, fixed_today());
        assert_eq!(ctx.season, 20252026);
    }
}
