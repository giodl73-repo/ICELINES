//! Local provider composition for router integration tests.

#[path = "../../../icelines-cli/src/commands/serve/local_web.rs"]
mod local_web;

pub fn router(mut state: icelines_web::WebState) -> axum::Router {
    local_web::configure_local_providers(&mut state);
    icelines_web::router(state)
}
