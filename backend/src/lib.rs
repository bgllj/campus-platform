pub mod access;
pub mod audit;
pub mod config;
pub mod db;
pub mod error;
pub mod telemetry;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    middleware,
    routing::get,
};
use error::{ApiError, ErrorBody, ErrorResponse};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::{OpenApi, ToSchema};

#[derive(Serialize, ToSchema)]
struct BuildInfo {
    version: &'static str,
}

#[derive(Serialize, ToSchema)]
struct VersionResponse {
    data: BuildInfo,
}

#[derive(Serialize, ToSchema)]
struct Health {
    status: &'static str,
}

#[derive(Serialize, ToSchema)]
struct HealthResponse {
    data: Health,
}

#[utoipa::path(get,path="/api/v1/version",responses(
    (status=200,description="API 构建版本",body=VersionResponse,headers(("X-Request-ID"=String)))
))]
async fn version() -> Json<VersionResponse> {
    Json(VersionResponse {
        data: BuildInfo {
            version: env!("CARGO_PKG_VERSION"),
        },
    })
}

#[utoipa::path(get,path="/api/v1/health/live",responses(
    (status=200,description="服务进程可响应，不访问数据库",body=HealthResponse,headers(("X-Request-ID"=String)))
))]
async fn live() -> Json<HealthResponse> {
    Json(HealthResponse {
        data: Health { status: "ok" },
    })
}

#[utoipa::path(get,path="/api/v1/health/ready",responses(
    (status=200,description="数据库连接和迁移版本检查通过",body=HealthResponse,headers(("X-Request-ID"=String))),
    (status=503,description="数据库不可用或迁移状态不匹配",body=ErrorResponse,headers(("X-Request-ID"=String)))
))]
async fn ready(State(pool): State<PgPool>) -> Result<Json<HealthResponse>, ApiError> {
    db::check_schema(&pool).await.map_err(|reason| {
        tracing::warn!(?reason, "readiness failed");
        ApiError::Unavailable
    })?;
    Ok(Json(HealthResponse {
        data: Health { status: "ok" },
    }))
}

#[utoipa::path(get,path="/api/v1/openapi.json",responses(
    (status=200,description="当前服务的 OpenAPI 文档",body=Object,headers(("X-Request-ID"=String)))
))]
async fn spec() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

struct Metadata;

impl utoipa::Modify for Metadata {
    fn modify(&self, document: &mut utoipa::openapi::OpenApi) {
        // Cargo doesn't declare a distribution licence for this private application.
        document.info.license = None;
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "计算机协会校园服务平台", description = "公开系统端点。每个响应均附服务端生成的 X-Request-ID。"),
    modifiers(&Metadata),
    paths(version, live, ready, spec),
    components(schemas(
        BuildInfo,
        VersionResponse,
        Health,
        HealthResponse,
        ApiError,
        ErrorBody,
        ErrorResponse
    ))
)]
pub struct ApiDoc;

pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/api/v1/version", get(version))
        .route("/api/v1/health/live", get(live))
        .route("/api/v1/health/ready", get(ready))
        .route("/api/v1/openapi.json", get(spec))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn(telemetry::observe))
        .with_state(pool)
}
