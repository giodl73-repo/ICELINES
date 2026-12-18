use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
mod support;
use icelines_web::WebState;
use support::router;
use tower::ServiceExt;
#[tokio::test]
async fn entry_and_invalid_external_selector_are_local_and_safe() {
    let app = router(WebState::new());
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/goal-analysis")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = String::from_utf8(
        to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(body.contains("Analyze a goal") && body.contains("goal-analysis-data"));
    let response = app
        .oneshot(
            Request::builder()
                .uri("/goal-analysis?target=https%3A%2F%2Fevil.test%2Fgoal%2F1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}
#[tokio::test]
async fn disabled_live_api_cannot_invent_a_missing_goal() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = WebState::new();
    state.goal_analysis_root = std::sync::Arc::new(Some(dir.path().into()));
    let response = router(state)
        .oneshot(
            Request::builder()
                .uri("/api/v1/goal-analysis?target=2025021167%2F996")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = String::from_utf8(
        to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(body.contains("disabled") && !body.contains("\"audit\""));
}

#[tokio::test]
async fn json_route_uses_the_injected_goal_provider() {
    use icelines_source_contract::goal_analysis::{
        GoalAnalysisProvider, GoalAnalysisResponse, GoalTarget, GoalVisualizerGoal,
    };
    use serde_json::{json, Value};

    struct FixtureProvider;
    impl GoalAnalysisProvider for FixtureProvider {
        fn prepare(&self, target: GoalTarget) -> GoalAnalysisResponse<'_, Value> {
            Box::pin(async move { Ok(json!({"fixture_target": target.key()})) })
        }

        fn discover(&self, _game: u64) -> GoalAnalysisResponse<'_, Vec<GoalVisualizerGoal>> {
            Box::pin(async { Ok(Vec::new()) })
        }
    }

    let app = router(WebState {
        goal_analysis_provider: Some(std::sync::Arc::new(FixtureProvider)),
        ..WebState::new()
    });
    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/goal-analysis?target=2025021167%2F996")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let value: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(value, json!({"fixture_target": "2025021167/996"}));
}
