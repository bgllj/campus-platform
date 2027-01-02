//! Role changes are explicit, versioned, and revoke every session of the target.
use crate::{
    audit::{self, AuditEvent},
    auth::{Auth, authenticate, writer},
    common::{Data, Page, Paging},
    error::ApiError::{self, *},
    telemetry::RequestId,
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, OpenApi, ToSchema};
use uuid::Uuid;

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Serialize, ToSchema, sqlx::FromRow)]
struct UserRole {
    id: Uuid,
    nickname: String,
    role: String,
    status: String,
    version: i64,
}
#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
struct Search {
    q: Option<String>,
    page: Option<i64>,
    page_size: Option<i64>,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Change {
    role: String,
    version: i64,
    confirm_id: Option<Uuid>,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
struct RoleEvent {
    id: i64,
    actor: String,
    actor_id: Uuid,
    version: Option<i64>,
    subject: String,
    subject_id: Uuid,
    action: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: time::OffsetDateTime,
}

#[utoipa::path(get,tag="roles",path="/api/v1/admin/users",params(Search),security(("session"=[])),responses((status=200,description="仅超级管理员，可按昵称或公开编号搜索",body=Page<UserRole>)))]
async fn users(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(input): Query<Search>,
) -> Result<Json<Page<UserRole>>> {
    authenticate(&s, &h, false).await?.actor.require_super()?;
    let pg = Paging {
        page: input.page,
        page_size: input.page_size,
    };
    let (offset, limit) = pg.bounds()?;
    let term = input.q.unwrap_or_default();
    if term.chars().count() > 64 || term.contains('\0') {
        return Err(ValidationFailed);
    }
    let rows=sqlx::query_as("SELECT public_id AS id,nickname,role,status,version FROM users
         WHERE strpos(lower(nickname),lower($1))>0 OR public_id::text=lower($1)
         ORDER BY CASE role WHEN 'super_admin' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END,id OFFSET $2 LIMIT $3")
        .bind(term.trim()).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}

#[utoipa::path(get,tag="roles",path="/api/v1/admin/role-events",params(Paging),security(("session"=[])),responses((status=200,description="仅超级管理员，查看角色变更记录",body=Page<RoleEvent>)))]
async fn role_events(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<RoleEvent>>> {
    authenticate(&s, &h, false).await?.actor.require_super()?;
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as("SELECT e.id,a.nickname AS actor,a.public_id AS actor_id,e.resource_version AS version,u.nickname AS subject,u.public_id AS subject_id,e.action,e.created_at
        FROM audit_events e JOIN users a ON e.actor_id=a.id JOIN users u ON e.resource_id=u.id
        WHERE e.resource_type='user' AND (e.action LIKE 'role.%' OR e.action='admin.bootstrap')
        ORDER BY e.id DESC OFFSET $1 LIMIT $2")
        .bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}

#[utoipa::path(put,tag="roles",path="/api/v1/admin/users/{id}/role",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=Change,responses((status=200,description="任免他人，涉及超级管理员须再次提供目标公开编号，变更后旧会话全部撤销",body=Data<Uuid>)))]
async fn change(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Change>,
) -> Result<Json<Data<Uuid>>> {
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let admin = actor.require_super()?;
    // The actor stays share-locked. Never wait for a competing cross-demotion.
    let (target, old, version, status): (i64, String, i64, String) = sqlx::query_as(
        "SELECT id,role,version,status FROM users WHERE public_id=$1 FOR UPDATE NOWAIT",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("55P03") {
            Conflict
        } else {
            e.into()
        }
    })?
    .ok_or(NotFound)?;
    if target == admin.id() {
        return Err(Forbidden);
    }
    if version != v.version {
        return Err(StaleVersion);
    }
    if status != "active" || old == v.role {
        return Err(Conflict);
    }
    if (old == "super_admin" || v.role == "super_admin") && v.confirm_id != Some(id) {
        return Err(ValidationFailed);
    }
    let action = match (old.as_str(), v.role.as_str()) {
        ("member", "admin") => "role.member.admin",
        ("admin", "member") => "role.admin.member",
        ("member", "super_admin") => "role.member.super",
        ("admin", "super_admin") => "role.admin.super",
        ("super_admin", "admin") => "role.super.admin",
        ("super_admin", "member") => "role.super.member",
        _ => return Err(ValidationFailed),
    };
    if v.role != "member" {
        crate::governance::may_post(&mut tx, target).await?;
    }
    sqlx::query(
        "UPDATE users SET role=$2,version=version+1,updated_at=clock_timestamp() WHERE id=$1",
    )
    .bind(target)
    .bind(&v.role)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE sessions SET revoked_at=clock_timestamp() WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(target)
    .execute(&mut *tx)
    .await?;
    audit::append(
        &mut tx,
        admin,
        AuditEvent {
            request_id: r.0,
            action,
            resource_type: "user",
            resource_id: target,
            resource_version: Some(version + 1),
            case_id: None,
            reason_code: "ROLE_CHANGE",
        },
    )
    .await?;
    tx.commit().await?;
    s.hub.session(target);
    Ok(Json(Data { data: id }))
}
pub(crate) fn routes() -> Router<Auth> {
    Router::new()
        .route("/api/v1/admin/users", get(users))
        .route("/api/v1/admin/role-events", get(role_events))
        .route("/api/v1/admin/users/{id}/role", put(change))
}
#[derive(OpenApi)]
#[openapi(
    paths(users, role_events, change),
    components(schemas(UserRole, RoleEvent, Change))
)]
pub(crate) struct RoleDoc;
