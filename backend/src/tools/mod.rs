//! Tool suggestions, curated entries and broken-link reports are separate resources.
mod catalogue;
mod feedback;
mod model;
mod modules;
mod review;
use crate::{
    access::Admin,
    audit::{self, AuditEvent},
    auth::{Auth, authenticate, writer},
    common::{Data, Page, Paging, claim},
    error::ApiError::{self, *},
    teams::check,
    telemetry::RequestId,
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post, put},
};
use model::*;
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use time::OffsetDateTime;
use utoipa::{IntoParams, OpenApi, ToSchema};
use uuid::Uuid;
type Result<T> = std::result::Result<T, ApiError>;
type Tx = Transaction<'static, Postgres>;
type Saved = Result<Json<Data<Uuid>>>;
fn data<T>(data: T) -> Json<Data<T>> {
    Json(Data { data })
}

fn constraint(e: sqlx::Error) -> ApiError {
    match e.as_database_error().and_then(|e| e.constraint()) {
        Some("tools_url_key_key" | "one_pending_tool") => DuplicateTool,
        Some("tools_featured_rank_key") => RankTaken,
        Some("one_tool_feedback") => FeedbackPending,
        _ => e.into(),
    }
}
async fn reviewer(s: &Auth, h: &HeaderMap) -> Result<i64> {
    Ok(authenticate(s, h, false).await?.actor.require_admin()?.id())
}
pub(crate) fn routes() -> Router<Auth> {
    Router::new()
        .route("/api/v1/tool-modules", get(modules::active))
        .route(
            "/api/v1/admin/tool-modules",
            get(modules::all).post(modules::create),
        )
        .route(
            "/api/v1/admin/tool-modules/{code}",
            put(modules::update).delete(modules::remove),
        )
        .route("/api/v1/tools", get(catalogue::list_tools))
        .route("/api/v1/tools/{id}", get(catalogue::tool_detail))
        .route("/api/v1/tools/{id}/visit", get(catalogue::visit_tool))
        .route("/api/v1/tool-submissions", post(review::suggest_tool))
        .route("/api/v1/me/tool-submissions", get(review::mine))
        .route(
            "/api/v1/me/tool-submissions/{id}",
            put(review::resubmit_tool),
        )
        .route("/api/v1/admin/tool-submissions", get(review::queue))
        .route(
            "/api/v1/admin/tool-submissions/{id}/reviews",
            post(review::review_tool),
        )
        .route("/api/v1/admin/tools", get(catalogue::managed_tools))
        .route("/api/v1/admin/tools/{id}", put(review::edit_tool))
        .route("/api/v1/tools/{id}/feedback", post(feedback::report_tool))
        .route("/api/v1/me/tool-feedback", get(feedback::my_tool_feedback))
        .route("/api/v1/admin/tool-feedback", get(feedback::tool_issues))
        .route(
            "/api/v1/admin/tool-feedback/{id}/resolution",
            post(feedback::resolve_tool_issue),
        )
}
#[derive(OpenApi)]
#[openapi(
    paths(
        modules::active,
        modules::all,
        modules::create,
        modules::update,
        modules::remove,
        catalogue::list_tools,
        catalogue::tool_detail,
        catalogue::visit_tool,
        catalogue::managed_tools,
        review::suggest_tool,
        review::resubmit_tool,
        review::mine,
        review::queue,
        review::review_tool,
        review::edit_tool,
        feedback::report_tool,
        feedback::my_tool_feedback,
        feedback::tool_issues,
        feedback::resolve_tool_issue
    ),
    components(schemas(
        ToolCard,
        ToolDetail,
        ToolProposal,
        ToolSubmission,
        ToolPublication,
        ToolDecision,
        ToolProblem,
        ToolReceipt,
        ToolIssue,
        ToolResolution
    ))
)]
pub(crate) struct ToolDoc;
