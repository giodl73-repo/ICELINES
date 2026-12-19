//! Default decoder composition for direct library callers.

use super::{
    acquire_draft_pick_value_curve_with_decoder, DraftPickCurveAcquisitionView,
    DraftPickOutcomeBuildConfig, DraftPickOutcomeBuildError, NhlApiClient,
};
use chrono::{DateTime, Utc};
use icelines_sources::nhl::draft_picks::decode_official_draft_class;

/// Acquire and model historical drafts using the official NHL decoder.
pub async fn acquire_draft_pick_value_curve(
    client: &NhlApiClient,
    config: DraftPickOutcomeBuildConfig,
    annual_future_discount: f64,
    generated_at: DateTime<Utc>,
) -> Result<DraftPickCurveAcquisitionView, DraftPickOutcomeBuildError> {
    acquire_draft_pick_value_curve_with_decoder(
        decode_official_draft_class,
        client,
        config,
        annual_future_discount,
        generated_at,
    )
    .await
}
