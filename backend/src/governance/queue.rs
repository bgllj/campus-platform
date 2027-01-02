use super::*;
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Feedback {
    explanation: String,
    team_id: Option<Uuid>,
    revision: Option<i32>,
    comment_id: Option<Uuid>,
}
#[utoipa::path(post,tag="governance",path="/api/v1/feedback",operation_id="submit_feedback",security(("session"=[])),params(("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),request_body=Feedback,responses((status=200,description="从可见的招募或评论举报作者，无目标则为其他异常",body=Data<Uuid>)))]
pub(super) async fn submit(State(s): State<Auth>, h: HeaderMap, Json(v): Json<Feedback>) -> Saved {
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let uid = actor.user_id();
    let (id, new) = claim(&mut tx, &h, uid, "feedback", &v).await?;
    if new {
        s.chat_rate(format!("feedback:{uid}"), 10, 600)?;
        let (topic, subject) = match (v.team_id, v.revision, v.comment_id) {
            (None, None, None) => {
                check(&v.explanation, 300)?;
                ("other", None)
            }
            (Some(team), Some(rev), cid) => {
                if !matches!(
                    v.explanation.as_str(),
                    "站外引流" | "索要押金" | "诱导转账" | "外部联系方式" | "垃圾广告" | "其他违规"
                ) {
                    check(&v.explanation, 300)?;
                }
                sqlx::query("SELECT FROM teams WHERE id=$1 FOR UPDATE")
                    .bind(team)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or(NotFound)?;
                let (version,user):(i32,i64)=sqlx::query_as("SELECT t.revision,coalesce(c.author_id,t.editor_id)
 FROM team_catalogue t LEFT JOIN comments c ON c.team_id=t.id AND c.id=$2 AND c.state='visible'
 WHERE t.id=$1 AND t.state NOT IN ('dissolved','paused','removed') AND ($2 IS NULL OR c.id IS NOT NULL)")
 .bind(team).bind(cid).fetch_optional(&mut *tx).await?.ok_or(NotFound)?;
                if rev != version {
                    return Err(StaleVersion);
                }
                if user == uid {
                    return Err(Forbidden);
                }
                ("user", Some(user))
            }
            _ => return Err(ValidationFailed),
        };
        sqlx::query("INSERT INTO case_files(id,topic,reporter_id,subject_id,team_id,revision,comment_id,explanation)
 VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING RETURNING id").bind(id).bind(topic).bind(uid).bind(subject)
 .bind(v.team_id).bind(v.revision).bind(v.comment_id).bind(v.explanation.trim()).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    }
    tx.commit().await?;
    Ok(data(id))
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct Receipt {
    id: Uuid,
    topic: String,
    assigned: bool,
    outcome: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}
#[derive(Serialize, ToSchema)]
pub(super) struct Receipts {
    items: Vec<Receipt>,
    has_more: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    muted_until: Option<OffsetDateTime>,
}
#[utoipa::path(get,tag="governance",path="/api/v1/me/feedback",operation_id="my_case_progress",security(("session"=[])),params(Paging),responses((status=200,description="本人案件进度与有效账号禁言期限",body=Data<Receipts>)))]
pub(super) async fn mine(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Data<Receipts>>> {
    let uid = authenticate(&s, &h, false).await?.actor.user_id();
    let (offset, limit) = pg.bounds()?;
    let mut items: Vec<Receipt> = sqlx::query_as(
        "SELECT id,topic,assigned_to IS NOT NULL AS assigned,outcome,created_at FROM case_files
 WHERE reporter_id=$1 ORDER BY created_at DESC,id OFFSET $2 LIMIT $3",
    )
    .bind(uid)
    .bind(offset)
    .bind(limit)
    .fetch_all(&s.pool)
    .await?;
    let has_more = items.len() == limit as usize;
    if has_more {
        items.pop();
    }
    let muted_until=sqlx::query_scalar("SELECT max(expires_at) FROM sanctions WHERE subject_id=$1 AND revoked_at IS NULL AND expires_at>now()").bind(uid).fetch_one(&s.pool).await?;
    Ok(data(Receipts {
        items,
        has_more,
        muted_until,
    }))
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct CaseSummary {
    id: Uuid,
    topic: String,
    version: i64,
    mine: bool,
    subject: Option<String>,
    explanation: Option<String>,
    excerpt: Option<String>,
    current: bool,
    punishable: bool,
    overdue: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}
#[utoipa::path(get,tag="governance",path="/api/v1/admin/reports",operation_id="assigned_cases",security(("session"=[])),params(Paging),responses((status=200,description="可领取和本人经办的未结案件，队列不含群消息",body=Page<CaseSummary>)))]
pub(super) async fn list(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<CaseSummary>>> {
    let uid = auth(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    // Sort narrow keys, check recusal and assignment before LIMIT, then load
    // details for the visible page only. All three steps share one snapshot.
    let rows = sqlx::query_as(
        "WITH ordered AS MATERIALIZED (
 SELECT f.id, f.created_at, coalesce(f.assigned_to=$1,false) AS mine,
        coalesce(r.review_due_at<=now(),false) AS overdue
 FROM case_files f LEFT JOIN chat_reports r ON f.topic='message' AND r.id=f.id
 WHERE f.resolved_at IS NULL
 ORDER BY overdue DESC, mine DESC,f.created_at,f.id
), picked AS MATERIALIZED (
 SELECT o.* FROM ordered o
 CROSS JOIN LATERAL (
   SELECT f.id FROM case_files f WHERE f.id=o.id AND can_handle(f,$1)
     AND (f.assigned_to IS NULL OR f.assigned_to=$1 OR f.assigned_at<=now()-interval '30 days'
       OR NOT EXISTS(SELECT FROM users u WHERE u.id=f.assigned_to AND u.status='active'
                     AND u.role IN ('admin','super_admin') AND can_handle(f,u.id))) LIMIT 1
 ) allowed
 ORDER BY o.overdue DESC,o.mine DESC,o.created_at,o.id OFFSET $2 LIMIT $3
)
 SELECT p.id,v.topic,v.version,p.mine,
 CASE WHEN p.mine THEN v.subject END AS subject,
 CASE WHEN p.mine THEN v.explanation END AS explanation,
 CASE WHEN p.mine THEN v.excerpt END AS excerpt, coalesce(v.current_target,false) AS current,
 coalesce(v.punishable,false) AS punishable,p.overdue,p.created_at
 FROM picked p CROSS JOIN LATERAL (SELECT * FROM case_overview v WHERE v.id=p.id LIMIT 1) v
 ORDER BY p.overdue DESC,p.mine DESC,p.created_at,p.id",
    )
    .bind(uid)
    .bind(offset)
    .bind(limit)
    .fetch_all(&s.pool)
    .await?;
    Ok(pg.page(rows))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Assignment {
    version: i64,
    action: String,
}
#[utoipa::path(post,tag="governance",path="/api/v1/admin/reports/{id}/assign",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Assignment,responses((status=200,description="领取或交回案件",body=Data<Uuid>)))]
pub(super) async fn assign(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Assignment>,
) -> Saved {
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let a = actor.require_admin()?;
    let f = locked(&mut tx, id, a, v.version).await?;
    if f.resolved_at.is_some() {
        return Err(Conflict);
    }
    let (owner, action, code) = match v.action.as_str() {
        "claim" if f.available && f.assigned_to != Some(a.id()) => {
            (Some(a.id()), "case.assign", "CLAIM")
        }
        "release" if f.assigned_to == Some(a.id()) => (None, "case.release", "HANDOFF"),
        "claim" | "release" => return Err(Forbidden),
        _ => return Err(ValidationFailed),
    };
    sqlx::query("UPDATE case_files SET assigned_to=$2,assigned_at=CASE WHEN $2 IS NOT NULL THEN now() END,version=version+1 WHERE id=$1")
 .bind(id).bind(owner).execute(&mut *tx).await?;
    log(&mut tx, r, a, &f, action, code).await?;
    tx.commit().await?;
    Ok(data(id))
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct CaseEvent {
    id: Uuid,
    actor: String,
    action: String,
    reason_code: String,
    version: i64,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}
#[utoipa::path(get,tag="governance",path="/api/v1/admin/case-events",security(("session"=[])),params(Paging),responses((status=200,description="案件审计，排除本人关联案件，无正文和证据",body=Page<CaseEvent>)))]
pub(super) async fn events(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<CaseEvent>>> {
    let uid = auth(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as("SELECT f.id,u.nickname AS actor,e.action,e.reason_code,e.resource_version AS version,e.created_at
 FROM audit_events e JOIN case_files f ON f.audit_id=e.resource_id JOIN users u ON u.id=e.actor_id
 WHERE e.resource_type='case_file' AND can_handle(f,$1) ORDER BY e.id DESC OFFSET $2 LIMIT $3")
 .bind(uid).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}
