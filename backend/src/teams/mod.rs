//! One team is the serialization boundary for roster, recruitment and discussion changes.
macro_rules! select_sql { ($tail:literal)=>{concat!("SELECT c.*,
 EXISTS(SELECT FROM team_memberships m WHERE m.team_id=c.id AND m.user_id=$1 AND m.ended_at IS NULL) member,
 EXISTS(SELECT FROM applications a WHERE a.team_id=c.id AND a.applicant_id=$1 AND a.state='pending' AND NOT c.expired) pending
 FROM team_catalogue c ",$tail)}; }
mod discussion;
mod inbox;
mod members;
mod model;
pub(crate) use model::check;
mod moderation;
mod recruitment;
use crate::{
    auth::{Auth, authenticate, writer},
    error::ApiError::{self, *},
    telemetry::RequestId,
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{delete, get, post, put},
};
use model::*;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use time::OffsetDateTime;
use utoipa::{OpenApi, ToSchema};
use uuid::Uuid;
type Tx = Transaction<'static, Postgres>;
type Result<T> = std::result::Result<T, ApiError>;
type Saved = Result<Json<Data<Uuid>>>;
fn data<T>(value: T) -> Json<Data<T>> {
    Json(Data { data: value })
}
async fn viewer(s: &Auth, h: &HeaderMap) -> Result<i64> {
    match authenticate(s, h, false).await {
        Ok(w) => Ok(w.actor.user_id()),
        Err(Unauthenticated) => Ok(0),
        Err(e) => Err(e),
    }
}
async fn user(s: &Auth, h: &HeaderMap) -> Result<i64> {
    Ok(authenticate(s, h, false).await?.actor.user_id())
}

async fn lock(tx: &mut Tx, id: Uuid, uid: i64) -> Result<Team> {
    sqlx::query("SELECT FROM teams WHERE id=$1 AND dissolved_at IS NULL FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(NotFound)?;
    // New statement after the row lock: include any approvals that committed while we waited.
    Ok(sqlx::query_as(select_sql!("WHERE c.id=$2"))
        .bind(uid)
        .bind(id)
        .fetch_one(&mut **tx)
        .await?)
}
async fn bump(tx: &mut Tx, id: Uuid) -> Result<()> {
    sqlx::query("UPDATE teams SET version=version+1 WHERE id=$1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
async fn note(tx: &mut Tx, id: Uuid, to: i64, kind: &str) -> Result<()> {
    sqlx::query("INSERT INTO notifications(team_id,recipient_id,kind) VALUES($1,$2,$3)")
        .bind(id)
        .bind(to)
        .bind(kind)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
async fn record(
    tx: &mut Tx,
    r: RequestId,
    uid: i64,
    team: &Team,
    action: &str,
    case_id: Option<i64>,
) -> Result<()> {
    sqlx::query("INSERT INTO audit_events(request_id,actor_id,resource_type,resource_id,resource_version,action,reason_code,case_id)
 VALUES($1,$2,'team',$3,$4,$5,'TEAM_OPERATION',$6)").bind(r.0).bind(uid).bind(team.audit_id).bind(team.version).bind(action).bind(case_id).execute(&mut **tx).await?;
    Ok(())
}
// Claim a key before locking business rows. A failed operation rolls back the claim too.
async fn claim(
    tx: &mut Tx,
    h: &HeaderMap,
    uid: i64,
    op: &str,
    input: impl Serialize,
) -> Result<(Uuid, bool)> {
    let key = h
        .get("Idempotency-Key")
        .and_then(|k| k.to_str().ok())
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or(BadRequest)?;
    let raw = serde_json::to_vec(&input).map_err(|_| BadRequest)?;
    let hash = ring::digest::digest(&ring::digest::SHA256, &raw);
    let id = Uuid::new_v4();
    let (stored,digest):(Uuid,Vec<u8>)=sqlx::query_as("INSERT INTO idempotency_keys(user_id,operation,key,body_digest,resource_id)
 VALUES($1,$2,$3,$4,$5) ON CONFLICT(user_id,operation,key) DO UPDATE SET key=excluded.key RETURNING resource_id,body_digest")
 .bind(uid).bind(op).bind(key).bind(hash.as_ref()).bind(id).fetch_one(&mut **tx).await?;
    if digest != hash.as_ref() {
        return Err(KeyReused);
    }
    Ok((stored, stored == id))
}
async fn settle(tx: &mut Tx, id: Uuid, kind: &str) -> Result<()> {
    sqlx::query("WITH done AS (UPDATE applications SET state=$2,version=version+1,decided_at=clock_timestamp()
 WHERE team_id=$1 AND state='pending' RETURNING applicant_id)
 INSERT INTO notifications(team_id,recipient_id,kind) SELECT $1,applicant_id,$2 FROM done")
 .bind(id).bind(kind).execute(&mut **tx).await?;
    Ok(())
}
pub(crate) async fn expire_pending(pool: &PgPool) -> Result<()> {
    let mut tx = pool.begin().await?;
    let ids:Vec<Uuid>=sqlx::query_scalar("SELECT t.id FROM teams t JOIN recruitments r ON t.id=r.team_id
 JOIN recruitment_revisions v ON (v.team_id,v.revision)=(t.id,r.current_revision)
 WHERE v.deadline<=now() AND EXISTS (SELECT FROM applications a WHERE a.team_id=t.id AND a.state='pending')
 ORDER BY t.id LIMIT 50 FOR UPDATE OF t SKIP LOCKED").fetch_all(&mut *tx).await?;
    for id in ids {
        if lock(&mut tx, id, 0).await?.expired {
            settle(&mut tx, id, "expired").await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

pub(crate) fn routes() -> Router<Auth> {
    Router::new()
        .route(
            "/api/v1/teams",
            get(recruitment::list).post(recruitment::publish),
        )
        .route("/api/v1/me/teams", get(recruitment::mine))
        .route(
            "/api/v1/teams/{id}",
            get(recruitment::detail).patch(recruitment::edit),
        )
        .route("/api/v1/teams/{id}/close", post(recruitment::close))
        .route("/api/v1/teams/{id}/reopen", post(recruitment::reopen))
        .route(
            "/api/v1/teams/{id}/applications",
            post(members::apply).get(members::waiting),
        )
        .route("/api/v1/me/applications", get(members::submitted))
        .route(
            "/api/v1/applications/{id}/withdraw",
            post(members::withdraw),
        )
        .route("/api/v1/applications/{id}/decision", post(members::decide))
        .route("/api/v1/teams/{id}/members", get(members::roster))
        .route("/api/v1/teams/{id}/transfer", post(members::transfer))
        .route("/api/v1/teams/{id}/leave", post(members::leave))
        .route(
            "/api/v1/teams/{id}/members/{member_id}",
            delete(members::remove),
        )
        .route("/api/v1/teams/{id}/dissolve", post(members::dissolve))
        .route(
            "/api/v1/teams/{id}/comments",
            get(discussion::comments).post(discussion::comment),
        )
        .route("/api/v1/comments/{id}", delete(discussion::erase))
        .route("/api/v1/comments/{id}/pin", put(discussion::pin))
        .route(
            "/api/v1/comments/{id}/like",
            put(discussion::like).delete(discussion::unlike),
        )
        .route("/api/v1/admin/recruitments", get(moderation::queue))
        .route(
            "/api/v1/admin/recruitments/{id}/reviews",
            post(moderation::review),
        )
        .route("/api/v1/reports", post(moderation::report))
        .route("/api/v1/me/reports", get(moderation::my_reports))
        .route("/api/v1/admin/reports", get(moderation::reports))
        .route(
            "/api/v1/admin/reports/{id}/resolution",
            post(moderation::resolve),
        )
        .route("/api/v1/notifications", get(inbox::notifications))
        .route("/api/v1/notifications/{id}/read", put(inbox::read))
}
#[derive(OpenApi)]
#[openapi(paths(
    recruitment::list,
    recruitment::mine,
    recruitment::detail,
    recruitment::publish,
    recruitment::edit,
    recruitment::close,
    recruitment::reopen,
    members::apply,
    members::waiting,
    members::submitted,
    members::withdraw,
    members::decide,
    members::roster,
    members::transfer,
    members::leave,
    members::remove,
    members::dissolve,
    discussion::comments,
    discussion::comment,
    discussion::erase,
    discussion::pin,
    discussion::like,
    discussion::unlike,
    moderation::queue,
    moderation::review,
    moderation::report,
    moderation::my_reports,
    moderation::reports,
    moderation::resolve,
    inbox::notifications,
    inbox::read
))]
pub(crate) struct TeamsDoc;
