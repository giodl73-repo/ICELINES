//! Compatibility exports for the shared scenario registry contract.

pub use icelines_query_contract::scenario_registry::{
    scenario_content_sha256, validate_scenario_id, ScenarioRegistryContractError,
    ScenarioRegistryEntryView, ScenarioRegistryReferenceView, ScenarioRegistryView,
    ScenarioScopeView, SCENARIO_REGISTRY_ENTRY_SCHEMA, SCENARIO_REGISTRY_SCHEMA,
};
