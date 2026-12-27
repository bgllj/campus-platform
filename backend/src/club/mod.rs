mod model;
mod registration;

use crate::{
    access::Admin,
    audit::{self, AuditEvent},
    auth::{Auth, authenticate},
    error::{ApiError, ErrorResponse},
    telemetry::RequestId,
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use model::*;
use serde::Deserialize;
use sqlx::{PgPool, Postgres, Transaction};
use time::OffsetDateTime;
use utoipa::OpenApi;
use uuid::Uuid;

type Result<T> = std::result::Result<T, ApiError>;
type Tx = Transaction<'static, Postgres>;
pub(crate) fn routes() -> Router<Auth> {
    Router::new()
        .route("/api/v1/club", get(club))
        .route("/api/v1/activities", get(feed))
        .route("/api/v1/activities/{id}", get(detail))
        .route(
            "/api/v1/activities/{id}/registration",
            get(registration::receipt).post(registration::submit),
        )
        .route("/api/v1/admin/club", get(admin_club).put(save_club))
        .route("/api/v1/admin/activities", get(list).post(create))
        .route("/api/v1/admin/activities/{id}", get(manage).put(edit))
        .route(
            "/api/v1/admin/activities/{id}/export",
            post(registration::export),
        )
}
#[derive(OpenApi)]
#[openapi(
    paths(
        club,
        feed,
        detail,
        admin_club,
        save_club,
        list,
        manage,
        create,
        edit,
        registration::receipt,
        registration::submit,
        registration::export
    ),
    components(schemas(
        Club,
        ClubResponse,
        Activity,
        PublicActivity,
        ActivityResponse,
        Managed,
        ManagedResponse,
        ListResponse,
        Feed,
        FeedResponse,
        Question,
        Submission,
        Receipt,
        ReceiptResponse
    ))
)]
pub(crate) struct ClubDoc;

// Recheck and lock account and session in the same order as profile edits.
async fn writer(s: &Auth, h: &HeaderMap) -> Result<(Tx, crate::access::Actor, String)> {
    let who = authenticate(s, h, true).await?;
    let mut tx = s.pool.begin().await?;
    let id = who.actor.user_id();
    let (role, name) = sqlx::query_as::<_, (String, String)>(
        "SELECT role,nickname FROM users WHERE id=$1 AND status='active' FOR SHARE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::Unauthenticated)?;
    sqlx::query("SELECT 1 FROM sessions WHERE id=$1 AND user_id=$2 AND revoked_at IS NULL AND expires_at>clock_timestamp()
   AND last_seen_at>clock_timestamp()-interval '30 minutes' FOR SHARE")
   .bind(who.session).bind(id).fetch_optional(&mut *tx).await?.ok_or(ApiError::Unauthenticated)?;
    if role != "admin" && who.actor.require_admin().is_ok() {
        return Err(ApiError::Forbidden);
    }
    Ok((tx, who.actor, name))
}
async fn admin_write(s: &Auth, h: &HeaderMap) -> Result<(Tx, Admin)> {
    let (tx, actor, _) = writer(s, h).await?;
    Ok((tx, actor.require_admin()?))
}
async fn record(
    tx: &mut Tx,
    admin: Admin,
    request: RequestId,
    action: &'static str,
    id: i64,
    version: i64,
) -> Result<()> {
    audit::append(
        tx,
        admin,
        AuditEvent {
            request_id: request.0,
            action,
            resource_type: if action == "club.update" {
                "club"
            } else {
                "activity"
            },
            resource_id: id,
            resource_version: Some(version),
            case_id: None,
            reason_code: if action == "activity.export" {
                "REGISTRATION_EXPORT"
            } else {
                "CLUB_MAINTENANCE"
            },
        },
    )
    .await?;
    Ok(())
}
async fn profile(pool: &PgPool) -> Result<Json<ClubResponse>> {
    let data = sqlx::query_as::<_, Club>("SELECT * FROM club_profile WHERE id=1")
        .fetch_one(pool)
        .await?;
    Ok(Json(ClubResponse { data }))
}
#[utoipa::path(get,path="/api/v1/club",responses((status=200,description="公开协会资料与招新状态",body=ClubResponse),))]
async fn club(State(s): State<Auth>) -> Result<Json<ClubResponse>> {
    profile(&s.pool).await
}
#[utoipa::path(get,path="/api/v1/admin/club",security(("session"=[])),responses((status=200,description="编辑协会资料",body=ClubResponse),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse)))]
async fn admin_club(State(s): State<Auth>, h: HeaderMap) -> Result<Json<ClubResponse>> {
    authenticate(&s, &h, false).await?.actor.require_admin()?;
    profile(&s.pool).await
}
#[utoipa::path(put,path="/api/v1/admin/club",security(("session"=[])),params(("X-CSRF-Token"=String,Header)),request_body=Club,responses((status=200,description="更新后的协会资料",body=ClubResponse),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse),(status=409,description="版本、状态或重复提交冲突",body=ErrorResponse),(status=422,description="内容无效",body=ErrorResponse)))]
async fn save_club(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Json(input): Json<Club>,
) -> Result<Json<ClubResponse>> {
    let (mut tx, admin) = admin_write(&s, &h).await?;
    input.check()?;
    let data=sqlx::query_as::<_,Club>("UPDATE club_profile SET intro=$1,directions=$2,recruiting=$3,steps=$4,channel=$5,channel_url=$6,version=version+1 WHERE id=1 AND version=$7 RETURNING *")
  .bind(input.intro).bind(input.directions).bind(input.recruiting).bind(input.steps).bind(input.channel).bind(input.channel_url).bind(input.version)
  .fetch_optional(&mut *tx).await?.ok_or(ApiError::Conflict)?;
    record(&mut tx, admin, req, "club.update", 1, data.version).await?;
    tx.commit().await?;
    Ok(Json(ClubResponse { data }))
}
async fn clock(pool: &PgPool) -> Result<OffsetDateTime> {
    Ok(sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await?)
}
#[utoipa::path(get,path="/api/v1/activities",responses((status=200,description="按时间展示至多六场近期活动，无活动时回退到最近三条回顾",body=FeedResponse),))]
async fn feed(State(s): State<Auth>) -> Result<Json<FeedResponse>> {
    let now = clock(&s.pool).await?;
    let mut rows = sqlx::query_as::<_, Stored>(
        "SELECT * FROM activities WHERE published AND ends_at>$1 ORDER BY starts_at,id LIMIT 6",
    )
    .bind(now)
    .fetch_all(&s.pool)
    .await?;
    let retrospective = rows.is_empty();
    if retrospective {
        rows=sqlx::query_as("SELECT * FROM activities WHERE published AND ends_at<=$1 AND btrim(recap)<>'' ORDER BY ends_at DESC,id DESC LIMIT 3").bind(now).fetch_all(&s.pool).await?;
    }
    let items = rows.into_iter().map(|r| r.publish(now)).collect();
    Ok(Json(FeedResponse {
        data: Feed {
            items,
            retrospective,
        },
    }))
}
#[utoipa::path(get,path="/api/v1/activities/{id}",params(("id"=Uuid,Path)),responses((status=200,description="已发布活动及服务端报名状态",body=ActivityResponse),(status=404,description="活动不可用",body=ErrorResponse)))]
async fn detail(State(s): State<Auth>, Path(id): Path<Uuid>) -> Result<Json<ActivityResponse>> {
    let row =
        sqlx::query_as::<_, Stored>("SELECT * FROM activities WHERE public_id=$1 AND published")
            .bind(id)
            .fetch_optional(&s.pool)
            .await?
            .ok_or(ApiError::NotFound)?;
    Ok(Json(ActivityResponse {
        data: row.publish(clock(&s.pool).await?),
    }))
}
#[derive(Deserialize)]
struct Page {
    page: Option<u32>,
}
#[utoipa::path(get,path="/api/v1/admin/activities",security(("session"=[])),params(("page"=Option<u32>,Query)),responses((status=200,description="每页 20 条，含草稿与报名数量",body=ListResponse),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse)))]
async fn list(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(q): Query<Page>,
) -> Result<Json<ListResponse>> {
    authenticate(&s, &h, false).await?.actor.require_admin()?;
    let offset = i64::from(q.page.unwrap_or(1).saturating_sub(1)) * 20;
    let data=sqlx::query_as::<_,Managed>("SELECT a.*,(SELECT count(*) FROM activity_registrations r WHERE r.activity_id=a.id AND a.ends_at+interval '90 days'>now()) registrations FROM activities a ORDER BY id DESC LIMIT 20 OFFSET $1")
   .bind(offset).fetch_all(&s.pool).await?;
    Ok(Json(ListResponse { data }))
}
#[utoipa::path(get,path="/api/v1/admin/activities/{id}",security(("session"=[])),params(("id"=Uuid,Path)),responses((status=200,description="活动配置与报名数量",body=ManagedResponse),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse),(status=404,description="活动不可用",body=ErrorResponse)))]
async fn manage(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<ManagedResponse>> {
    authenticate(&s, &h, false).await?.actor.require_admin()?;
    let data=sqlx::query_as::<_,Managed>("SELECT a.*,(SELECT count(*) FROM activity_registrations r WHERE r.activity_id=a.id AND a.ends_at+interval '90 days'>now()) registrations FROM activities a WHERE a.public_id=$1")
   .bind(id).fetch_optional(&s.pool).await?.ok_or(ApiError::NotFound)?;
    Ok(Json(ManagedResponse { data }))
}
async fn locked(tx: &mut Tx, id: Uuid) -> Result<Stored> {
    sqlx::query_as::<_, Stored>("SELECT * FROM activities WHERE public_id=$1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(ApiError::NotFound)
}
#[utoipa::path(post,path="/api/v1/admin/activities",security(("session"=[])),params(("X-CSRF-Token"=String,Header)),request_body=Activity,responses((status=200,description="创建活动，version 传 0",body=ManagedResponse),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse),(status=409,description="版本、状态或重复提交冲突",body=ErrorResponse),(status=422,description="内容无效",body=ErrorResponse)))]
async fn create(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Json(input): Json<Activity>,
) -> Result<Json<ManagedResponse>> {
    save(&s, &h, req, None, input).await
}
#[utoipa::path(put,path="/api/v1/admin/activities/{id}",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Activity,responses((status=200,description="按版本保存，收件后锁定题目、方式和活动结束时间",body=ManagedResponse),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse),(status=404,description="活动不可用",body=ErrorResponse),(status=409,description="版本、状态或重复提交冲突",body=ErrorResponse),(status=422,description="内容无效",body=ErrorResponse)))]
async fn edit(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(input): Json<Activity>,
) -> Result<Json<ManagedResponse>> {
    save(&s, &h, req, Some(id), input).await
}
async fn save(
    s: &Auth,
    h: &HeaderMap,
    req: RequestId,
    id: Option<Uuid>,
    input: Activity,
) -> Result<Json<ManagedResponse>> {
    let (mut tx, admin) = admin_write(s, h).await?;
    input.check()?;
    let key = id.unwrap_or_else(Uuid::new_v4);
    let (query, action) = if id.is_some() {
        let old = locked(&mut tx, key).await?;
        if old.activity.version != input.version
            || (old.locked
                && (old.activity.questions != input.questions
                    || input.mode != "form"
                    || old.activity.ends_at != input.ends_at))
        {
            return Err(ApiError::Conflict);
        }
        (sqlx::query_as::<_,Stored>("UPDATE activities SET title=$2, description=$3, place=$4, eligibility=$5, starts_at=$6, ends_at=$7,
    mode=$8,signup_start=$9,signup_end=$10,signup_url=$11,questions=$12,team_keyword=$13,recap=$14,published=$15,
    version=version+1 WHERE public_id=$1 RETURNING *"),if input.published{"activity.publish"}else{"activity.draft"})
    } else {
        if input.version != 0 {
            return Err(ApiError::Conflict);
        }
        (sqlx::query_as::<_,Stored>("INSERT INTO activities(public_id,title,description,place,eligibility,starts_at,ends_at,mode,signup_start,signup_end,signup_url,questions,team_keyword,recap,published)
    VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15) RETURNING *"),"activity.create")
    };
    let saved = query
        .bind(key)
        .bind(input.title)
        .bind(input.description)
        .bind(input.place)
        .bind(input.eligibility)
        .bind(input.starts_at)
        .bind(input.ends_at)
        .bind(input.mode)
        .bind(input.signup_start)
        .bind(input.signup_end)
        .bind(input.signup_url)
        .bind(sqlx::types::Json(input.questions))
        .bind(input.team_keyword)
        .bind(input.recap)
        .bind(input.published)
        .fetch_one(&mut *tx)
        .await?;
    record(
        &mut tx,
        admin,
        req,
        action,
        saved.id,
        saved.activity.version,
    )
    .await?;
    let registrations=sqlx::query_scalar("SELECT count(*) FROM activity_registrations r JOIN activities a ON a.id=r.activity_id WHERE a.id=$1 AND a.ends_at+interval '90 days'>now()")
   .bind(saved.id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(ManagedResponse {
        data: Managed {
            id: key,
            activity: saved.activity,
            locked: saved.locked,
            registrations,
        },
    }))
}
