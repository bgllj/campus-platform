//! One team is the serialization boundary for roster, recruitment and discussion changes.
macro_rules! select_sql {
    ($tail:literal) => { select_sql!(@from " FROM team_catalogue c JOIN team_modules tm ON tm.code=c.category ", $tail) };
    (@from $($source:literal),+) => { concat!("SELECT c.*,tm.name AS module_name,tm.enabled AS module_enabled,
 CASE WHEN c.category='carpool' THEN (
   SELECT jsonb_build_object('origin',v.ride_origin,'destination',v.ride_destination,
      'mode',v.ride_mode,'cost',v.ride_cost)
   FROM recruitment_revisions v WHERE v.team_id=c.id AND v.revision=c.revision
 ) END AS ride,
 (c.creator_id=$1 AND c.editor_id=$1 AND c.captain_id=$1) AS own_revision,
 EXISTS(SELECT FROM team_memberships m WHERE m.team_id=c.id AND m.user_id=$1 AND m.ended_at IS NULL) member,
 EXISTS(SELECT FROM applications a WHERE a.team_id=c.id AND a.applicant_id=$1 AND a.state='pending' AND NOT c.expired) pending
 ", $($source),+) };
}
mod carpool;
mod discussion;
mod inbox;
mod members;
mod model;
pub(crate) use model::check;
mod moderation;
mod modules;
pub(crate) use moderation::remove_reported;
mod recruitment;
use crate::common::{Data, Page, Paging, claim};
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
        .route("/api/v1/team-modules", get(modules::active))
        .route(
            "/api/v1/admin/team-modules",
            get(modules::all).post(modules::create),
        )
        .route("/api/v1/admin/team-modules/{code}", put(modules::update))
        .route("/api/v1/admin/recruitments", get(moderation::queue))
        .route(
            "/api/v1/admin/recruitments/{id}/reviews",
            post(moderation::review),
        )
        .route("/api/v1/reports", post(moderation::report))
        .route("/api/v1/me/reports", get(moderation::my_reports))
        .route("/api/v1/notifications", get(inbox::notifications))
        .route("/api/v1/notifications/{id}/read", put(inbox::read))
}
#[derive(OpenApi)]
#[openapi(paths(
    modules::active,
    modules::all,
    modules::create,
    modules::update,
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
    inbox::notifications,
    inbox::read
))]
pub(crate) struct TeamsDoc;
