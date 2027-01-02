//! Assigned moderation cases. Evidence never enters an index, a list DTO, or the audit log.
mod decisions;
mod evidence;
mod queue;
use crate::{
    access::Admin,
    audit::{self, AuditEvent},
    auth::{Auth, authenticate, writer},
    common::{Data, Page, Paging, claim},
    error::ApiError::{self, *},
    teams::{self, check},
    telemetry::RequestId,
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use time::OffsetDateTime;
use utoipa::{OpenApi, ToSchema};
use uuid::Uuid;
type Tx = Transaction<'static, Postgres>;
type Result<T> = std::result::Result<T, ApiError>;
type Saved = Result<Json<Data<Uuid>>>;
fn data<T>(data: T) -> Json<Data<T>> {
    Json(Data { data })
}

// The authenticated writer holds a shared user lock. Sanctions take the exclusive lock.
pub(crate) async fn may_post(tx: &mut Tx, uid: i64) -> Result<()> {
    if sqlx::query("SELECT FROM sanctions WHERE subject_id=$1 AND revoked_at IS NULL AND expires_at>clock_timestamp()").bind(uid).fetch_optional(&mut **tx).await?.is_some(){return Err(AccountMuted);}
    Ok(())
}
pub(crate) fn routes() -> Router<Auth> {
    Router::new()
        .route("/api/v1/feedback", post(queue::submit))
        .route("/api/v1/me/feedback", get(queue::mine))
        .route("/api/v1/admin/reports", get(queue::list))
        .route("/api/v1/admin/reports/{id}/assign", post(queue::assign))
        .route(
            "/api/v1/admin/reports/{id}/evidence-access",
            post(evidence::access),
        )
        .route("/api/v1/admin/reports/{id}/review", post(evidence::review))
        .route(
            "/api/v1/admin/reports/{id}/resolution",
            post(decisions::resolve),
        )
        .route("/api/v1/admin/sanctions", get(decisions::active))
        .route(
            "/api/v1/admin/sanctions/{id}/revoke",
            post(decisions::revoke),
        )
        .route("/api/v1/admin/case-events", get(queue::events))
}
#[derive(OpenApi)]
#[openapi(paths(
    queue::submit,
    queue::mine,
    queue::list,
    queue::assign,
    evidence::access,
    evidence::review,
    decisions::resolve,
    decisions::active,
    decisions::revoke,
    queue::events
))]
pub(crate) struct GovernanceDoc;

#[derive(sqlx::FromRow)]
struct File {
    id: Uuid,
    audit_id: i64,
    topic: String,
    team_id: Option<Uuid>,
    revision: Option<i32>,
    comment_id: Option<Uuid>,
    subject_id: Option<i64>,
    assigned_to: Option<i64>,
    version: i64,
    resolved_at: Option<OffsetDateTime>,
    current: bool,
    overdue: bool,
    available: bool,
}
impl File {
    fn assigned(&self, a: Admin) -> Result<()> {
        if self.assigned_to != Some(a.id()) {
            return Err(Forbidden);
        }
        if self.resolved_at.is_some() {
            return Err(Conflict);
        }
        Ok(())
    }
}
async fn locked(tx: &mut Tx, id: Uuid, a: Admin, version: i64) -> Result<File> {
    let team: Option<Uuid> = sqlx::query_scalar("SELECT team_id FROM case_files WHERE id=$1")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(NotFound)?;
    if let Some(t) = team {
        sqlx::query("SELECT FROM teams WHERE id=$1 FOR UPDATE")
            .bind(t)
            .fetch_one(&mut **tx)
            .await?;
    }
    sqlx::query("SELECT FROM case_files WHERE id=$1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    let file:File=sqlx::query_as("SELECT f.*,coalesce(v.current_target,false) AS current,coalesce(v.due_at<=clock_timestamp(),false) AS overdue,
 (f.assigned_to IS NULL OR f.assigned_at<=now()-interval '30 days'
 OR NOT EXISTS(SELECT FROM users u WHERE u.id=f.assigned_to AND u.status='active' AND u.role IN ('admin','super_admin') AND can_handle(f,u.id))) AS available
 FROM case_files f JOIN case_overview v ON v.id=f.id WHERE f.id=$1 AND can_handle(f,$2)")
 .bind(id).bind(a.id()).fetch_optional(&mut **tx).await?.ok_or(Forbidden)?;
    if file.version != version {
        return Err(StaleVersion);
    }
    Ok(file)
}
async fn log(
    tx: &mut Tx,
    r: RequestId,
    a: Admin,
    f: &File,
    action: &'static str,
    code: &'static str,
) -> Result<()> {
    audit::append(
        tx,
        a,
        AuditEvent {
            request_id: r.0,
            action,
            resource_type: "case_file",
            resource_id: f.audit_id,
            resource_version: Some(f.version),
            case_id: Some(f.audit_id),
            reason_code: code,
        },
    )
    .await?;
    Ok(())
}
async fn auth(s: &Auth, h: &HeaderMap) -> Result<i64> {
    Ok(authenticate(s, h, false).await?.actor.require_admin()?.id())
}
