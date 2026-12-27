use axum::{Json, Router, routing::get};
use serde::Serialize;
use utoipa::{OpenApi, ToSchema};

#[derive(Serialize, ToSchema)]
struct BuildInfo {
    version: &'static str,
}

#[derive(Serialize, ToSchema)]
struct VersionResponse {
    data: BuildInfo,
}

/// Build metadata only. This probe makes no database readiness claim.
#[utoipa::path(get, path = "/api/v1/version", responses(
    (status = 200, description = "API build version", body = VersionResponse)
))]
async fn version() -> Json<VersionResponse> {
    Json(VersionResponse {
        data: BuildInfo {
            version: env!("CARGO_PKG_VERSION"),
        },
    })
}

#[derive(OpenApi)]
#[openapi(paths(version), components(schemas(BuildInfo, VersionResponse)))]
pub struct ApiDoc;

pub fn router() -> Router {
    Router::new().route("/api/v1/version", get(version))
}
