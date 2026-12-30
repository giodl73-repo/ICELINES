use crate::adapter::{
    AbsenceSemantics, AdapterDisposition, AdapterError, AdapterErrorCategory, AdditiveFieldPolicy,
    HistoricalAvailability, SourceAdapter, SourceDescriptor, SourceInput,
};
use chrono::{DateTime, TimeZone, Utc};
use icelines_domain_kit::identity::PlayerId;
use icelines_source_contract::source_facts::{
    AdapterId, AdapterVersion, EffectivePrecision, EffectiveTime, FactAssertion, FactAuthority,
    FactId, FactSubject, FreshnessClass, OrganizationId, PlayerOrganizationEvent, ProviderId,
    SourceEvidence, SourceFact, SourceUrl,
};
use serde_json::Value;

pub use icelines_source_contract::player_landing::parse_player_landing_contract;

pub use icelines_domain_kit::error::CareerParseError;
pub use icelines_query_contract::career_history::parse_career_history;
pub use icelines_source_contract::player_awards::parse_player_award_rows;
pub use icelines_source_contract::player_landing::{
    parse_official_nhl_organization_fact, OfficialNhlOrganizationFact,
};

/// Parses the official NHL player landing document into an immutable draft
/// assertion. A missing `draftDetails` object is an authoritative empty result,
/// not a parse failure and not evidence of current organization control.
#[derive(Debug, Clone)]
pub struct OfficialNhlDraftAdapter {
    player_id: PlayerId,
    captured_at: DateTime<Utc>,
}

impl OfficialNhlDraftAdapter {
    pub fn new(player_id: u32, captured_at: DateTime<Utc>) -> Result<Self, CareerParseError> {
        let player_id = PlayerId::try_new(player_id).map_err(|_| {
            CareerParseError::InvalidOrganizationFact("player id must be non-zero".to_owned())
        })?;
        Ok(Self {
            player_id,
            captured_at,
        })
    }
}

impl SourceAdapter for OfficialNhlDraftAdapter {
    type Output = Option<FactAssertion<SourceFact>>;

    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor {
            source_id: icelines_source_contract::source_facts::SourceId::try_new(format!(
                "nhl-player-landing:{}",
                self.player_id.0
            ))
            .expect("non-zero numeric player id is a valid source id"),
            provider: ProviderId::try_new("official_nhl_api").expect("static provider id is valid"),
            adapter_id: AdapterId::try_new("nhl.player_landing.draft")
                .expect("static adapter id is valid"),
            adapter_version: AdapterVersion::try_new("v1")
                .expect("static adapter version is valid"),
            payload_family: "official_nhl_player_landing",
            supported_layouts: &["nhl_player_landing.v1"],
            required_identity_keys: &["playerId"],
            additive_field_policy: AdditiveFieldPolicy::IgnoreReviewed,
            freshness_class: FreshnessClass::Static,
            historical_availability: HistoricalAvailability::CallerSuppliedArchive,
            absence_semantics: AbsenceSemantics::AuthoritativeEmpty,
            output_fact_families: &["player_organization.drafted"],
        }
    }

    fn parse(&self, input: SourceInput<'_>) -> Result<Self::Output, AdapterError> {
        let descriptor = self.descriptor();
        let raw: Value = serde_json::from_slice(input.bytes()).map_err(|error| AdapterError {
            source_id: input.source_id().clone(),
            adapter_id: descriptor.adapter_id.clone(),
            input_hash: input.content_hash().clone(),
            category: AdapterErrorCategory::UnsupportedLayout,
            disposition: AdapterDisposition::FatalSource,
            message: format!("invalid JSON: {error}"),
        })?;
        let found_player_id = raw.get("playerId").and_then(Value::as_u64);
        if found_player_id != Some(u64::from(self.player_id.0)) {
            return Err(AdapterError {
                source_id: input.source_id().clone(),
                adapter_id: descriptor.adapter_id.clone(),
                input_hash: input.content_hash().clone(),
                category: AdapterErrorCategory::SemanticValidation,
                disposition: AdapterDisposition::FatalSource,
                message: format!(
                    "landing playerId {:?} does not match requested player {}",
                    found_player_id, self.player_id.0
                ),
            });
        }
        let Some(draft) = raw.get("draftDetails") else {
            return Ok(None);
        };
        let parsed = parse_draft_details(draft).map_err(|message| AdapterError {
            source_id: input.source_id().clone(),
            adapter_id: descriptor.adapter_id.clone(),
            input_hash: input.content_hash().clone(),
            category: AdapterErrorCategory::MalformedRecord,
            disposition: AdapterDisposition::QuarantinedRecord,
            message,
        })?;
        let source_url = SourceUrl::try_new(format!(
            "https://api-web.nhle.com/v1/player/{}/landing",
            self.player_id.0
        ))
        .expect("official NHL player URL is valid");
        let evidence = SourceEvidence::new(
            input.source_id().clone(),
            source_url,
            ProviderId::try_new("official_nhl_api").expect("static provider id is valid"),
            self.captured_at,
            input.content_hash().clone(),
            descriptor.adapter_version,
        );
        let occurred_at = EffectiveTime::new(
            Utc.with_ymd_and_hms(i32::from(parsed.year), 1, 1, 0, 0, 0)
                .single()
                .expect("valid draft year"),
            None,
            EffectivePrecision::Season,
        )
        .expect("single-ended effective time is valid");
        FactAssertion::new(
            FactId::try_new(format!("nhl-draft:{}:{}", self.player_id.0, parsed.year))
                .expect("numeric draft fact id is valid"),
            format!("player:{}:draft", self.player_id.0),
            FactSubject::Player(self.player_id),
            occurred_at,
            FactAuthority::Draft,
            SourceFact::PlayerOrganization(PlayerOrganizationEvent::Drafted {
                by: parsed.organization,
                year: parsed.year,
                round: parsed.round,
                overall: parsed.overall,
            }),
            vec![evidence],
        )
        .map(Some)
        .map_err(|error| AdapterError {
            source_id: input.source_id().clone(),
            adapter_id: descriptor.adapter_id,
            input_hash: input.content_hash().clone(),
            category: AdapterErrorCategory::SemanticValidation,
            disposition: AdapterDisposition::QuarantinedRecord,
            message: error.to_string(),
        })
    }
}

struct ParsedDraftDetails {
    organization: OrganizationId,
    year: u16,
    round: u8,
    overall: u16,
}

fn parse_draft_details(raw: &Value) -> Result<ParsedDraftDetails, String> {
    let object = raw
        .as_object()
        .ok_or_else(|| "draftDetails must be an object".to_owned())?;
    let number = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("draftDetails.{key} must be an unsigned integer"))
    };
    let year = u16::try_from(number("year")?)
        .map_err(|_| "draftDetails.year is outside u16 range".to_owned())?;
    if !(1917..=2200).contains(&year) {
        return Err("draftDetails.year is outside the supported NHL range".to_owned());
    }
    let round = u8::try_from(number("round")?)
        .map_err(|_| "draftDetails.round is outside u8 range".to_owned())?;
    let overall = u16::try_from(number("overallPick")?)
        .map_err(|_| "draftDetails.overallPick is outside u16 range".to_owned())?;
    if round == 0 || overall == 0 {
        return Err("draft round and overall pick must be non-zero".to_owned());
    }
    let team = object
        .get("teamAbbrev")
        .and_then(Value::as_str)
        .ok_or_else(|| "draftDetails.teamAbbrev must be a string".to_owned())?
        .trim()
        .to_ascii_uppercase();
    if !(2..=4).contains(&team.len()) || !team.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err("draftDetails.teamAbbrev must be a 2-4 letter abbreviation".to_owned());
    }
    Ok(ParsedDraftDetails {
        organization: OrganizationId::try_new(team).map_err(|error| error.to_string())?,
        year,
        round,
        overall,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_hints_preserve_absence_and_reviewed_future_fields() {
        let absent = parse_player_landing_contract(8478402, &serde_json::json!({}));
        assert_eq!(absent.player_id, 8478402);
        assert!(absent.expiry_year.is_none());
        assert!(absent.salary.is_none());

        let present = parse_player_landing_contract(
            8478402,
            &serde_json::json!({
                "currentContract": {
                    "expiryYear": 2031,
                    "expiryType": "UFA",
                    "capHit": 18_000_000
                }
            }),
        );
        assert_eq!(present.expiry_year, Some(2031));
        assert_eq!(present.expiry_type.as_deref(), Some("UFA"));
        assert_eq!(present.salary, Some(18_000_000));
    }

    #[test]
    fn awards_parser_keeps_provider_rows_ui_neutral() {
        let rows = parse_player_award_rows(&serde_json::json!({
            "awards": [{
                "trophy": {"default": "Art Ross Trophy"},
                "seasons": [{"seasonId": 20242025, "points": 100}]
            }]
        }));
        assert_eq!(rows[0].trophy, "Art Ross Trophy");
        assert_eq!(rows[0].seasons[0].points, Some(100));
    }
}
