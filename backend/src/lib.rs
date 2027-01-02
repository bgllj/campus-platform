pub mod access;
pub mod audit;
pub mod auth;
mod chat;
mod club;
mod common;
pub mod config;
pub mod db;
pub mod error;
mod evidence_store;
mod governance;
mod module_settings;
pub use evidence_store::rotate_evidence;
mod roles;
mod teams;
pub mod telemetry;
mod tools;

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
        document.merge(auth::AuthDoc::openapi());
        document.merge(roles::RoleDoc::openapi());
        document.merge(club::ClubDoc::openapi());
        document.merge(teams::TeamsDoc::openapi());
        document.merge(chat::ChatDoc::openapi());
        document.merge(tools::ToolDoc::openapi());
        document.merge(governance::GovernanceDoc::openapi());
        use utoipa::openapi::{
            Ref, RefOr,
            content::Content,
            header::Header,
            response::Response,
            schema::{KnownFormat, Object, SchemaFormat, Type},
            security::{ApiKey, ApiKeyValue, SecurityScheme},
        };
        document
            .components
            .get_or_insert_default()
            .add_security_scheme(
                "session",
                SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::with_description(
                    "__Host-ca_session",
                    "仅本机 HTTP 开发环境使用 ca_session_dev",
                ))),
            );
        for item in document.paths.paths.values_mut() {
            for op in [
                &mut item.get,
                &mut item.post,
                &mut item.patch,
                &mut item.put,
                &mut item.delete,
            ]
            .into_iter()
            .flatten()
            {
                let teams = op.tags.as_ref().is_some_and(|tags| {
                    tags.iter().any(|v| {
                        v.starts_with("teams")
                            || v == "chat"
                            || v == "tools"
                            || v == "governance"
                            || v == "roles"
                    })
                });
                let mut error = |code: &str, description: &str| {
                    op.responses
                        .responses
                        .entry(code.into())
                        .or_insert_with(|| {
                            let mut response = Response::new(description);
                            response.content.insert(
                                "application/json".into(),
                                Content::new(Some(Ref::from_schema_name("ErrorResponse"))).into(),
                            );
                            RefOr::T(response)
                        });
                };
                if teams {
                    error("404", "内容不可见");
                    error("422", "请检查输入及内容安全");
                    if op.security.is_some() {
                        error("401", "请先登录");
                        error("403", "权限或来源校验失败");
                        error("409", "状态冲突，请刷新");
                    }
                }
                if op.parameters.is_some() {
                    error("400", "请求参数错误");
                }
                if op.request_body.is_some() {
                    error("400", "请求格式错误");
                    error("413", "请求内容过大");
                    error("415", "请求必须是 JSON");
                }
                if !matches!(
                    op.operation_id.as_deref(),
                    Some("spec" | "live" | "version")
                ) {
                    error("503", "服务暂不可用");
                }
                for (status, response) in &mut op.responses.responses {
                    if let RefOr::T(value) = response {
                        value.headers.insert(
                            "X-Request-ID".to_string(),
                            Header::new(Object::with_type(Type::String)).into(),
                        );
                        if let Some(RefOr::T(content)) = value.content.get_mut("image/jpeg") {
                            let mut schema = Object::with_type(Type::String);
                            schema.format = Some(SchemaFormat::KnownFormat(KnownFormat::Binary));
                            content.schema = Some(schema.into());
                        }
                        if status == "429" {
                            value.headers.insert(
                                "Retry-After".into(),
                                Header::new(Object::with_type(Type::Integer)).into(),
                            );
                        }
                    }
                }
            }
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "计算机协会", description = "系统端点、账号、协会、活动、报名、组队、讨论、实时群聊、工具分享与反馈治理服务。所有写入须携带精确匹配的 Origin。每个响应均附服务端生成的 X-Request-ID。"),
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

pub fn router(pool: PgPool, settings: auth::Settings) -> Router {
    Router::new()
        .route("/api/v1/version", get(version))
        .route("/api/v1/health/live", get(live))
        .route("/api/v1/health/ready", get(ready))
        .route("/api/v1/openapi.json", get(spec))
        .with_state(pool.clone())
        .merge(auth::routes(pool, settings))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn(telemetry::observe))
}
