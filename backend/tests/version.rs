use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use campus_api::ApiDoc;
use tower::ServiceExt;
use utoipa::OpenApi;

fn router() -> Result<axum::Router, Box<dyn std::error::Error>> {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy_with(sqlx::postgres::PgConnectOptions::new());
    Ok(campus_api::router(
        pool,
        campus_api::auth::Settings::local_test([1; 32])?,
    ))
}

#[tokio::test]
async fn version_matches_build_and_openapi() -> Result<(), Box<dyn std::error::Error>> {
    let path = "/api/v1/version";
    let response = router()?
        .oneshot(Request::get(path).body(Body::empty())?)
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1024).await?;
    let body: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(
        body,
        serde_json::json!({"data":{"version":env!("CARGO_PKG_VERSION")}})
    );
    let spec = serde_json::to_value(ApiDoc::openapi())?;
    assert!(spec["paths"][path]["get"]["responses"]["200"].is_object());
    Ok(())
}

#[tokio::test]
async fn unknown_and_write_routes_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
    for (method, path, expected) in [
        (Method::GET, "/api/v1/unknown", StatusCode::NOT_FOUND),
        (
            Method::POST,
            "/api/v1/version",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
    ] {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())?;
        assert_eq!(router()?.oneshot(request).await?.status(), expected);
    }
    Ok(())
}
