use super::*;

fn independent(t: &Team, uid: i64) -> Result<()> {
    if t.member || [t.editor_id, t.creator_id, t.captain_id].contains(&uid) {
        return Err(Forbidden);
    }
    Ok(())
}
/// 招募后审队列
#[utoipa::path(get,tag="teams",path="/api/v1/admin/recruitments",params(Paging),security(("session"=[])),responses((status=200,description="招募后审队列",body=Page<Team>))) ]
pub(super) async fn queue(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<Team>>> {
    let uid = authenticate(&s, &h, false)
        .await?
        .actor
        .require_admin()?
        .id();
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as(select_sql!("WHERE c.state<>'dissolved' AND $1 NOT IN (c.captain_id,c.editor_id,c.creator_id)
 AND NOT EXISTS (SELECT FROM team_memberships m WHERE m.team_id=c.id AND m.user_id=$1 AND m.ended_at IS NULL)
 ORDER BY (c.review='pending') DESC,c.updated_at DESC,c.id OFFSET $2 LIMIT $3"))
 .bind(uid).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}
async fn moderate(tx: &mut Tx, t: &Team, uid: i64, approve: bool, reason: &str) -> Result<()> {
    independent(t, uid)?;
    let action = if approve { "approved" } else { "removed" };
    if t.review == action {
        return Err(Conflict);
    }
    sqlx::query(
        "INSERT INTO review_events(team_id,revision,actor_id,action,reason) VALUES($1,$2,$3,$4,$5)",
    )
    .bind(t.id)
    .bind(t.revision)
    .bind(uid)
    .bind(action)
    .bind(reason)
    .execute(&mut **tx)
    .await?;
    sqlx::query("UPDATE recruitment_revisions SET review=$3 WHERE team_id=$1 AND revision=$2")
        .bind(t.id)
        .bind(t.revision)
        .bind(action)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "UPDATE recruitments SET removed_at=CASE WHEN NOT $2 THEN now() END,
 removal_reason=CASE WHEN NOT $2 THEN $3::text END WHERE team_id=$1",
    )
    .bind(t.id)
    .bind(approve)
    .bind(reason)
    .execute(&mut **tx)
    .await?;
    if !approve {
        settle(tx, t.id, if t.expired { "expired" } else { "cancelled" }).await?;
    }
    bump(tx, t.id).await?;
    note(
        tx,
        t.id,
        t.captain_id,
        if approve { "reviewed" } else { "unlisted" },
    )
    .await
}
/// 审核或下架
#[utoipa::path(post,tag="teams",path="/api/v1/admin/recruitments/{id}/reviews",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Review,security(("session"=[])),responses((status=200,description="审核或下架",body=Data<Uuid>))) ]
pub(super) async fn review(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Review>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.require_admin()?.id();
    let t = lock(&mut tx, id, uid).await?;
    t.version(v.version)?;
    if t.revision != v.revision {
        return Err(StaleVersion);
    }
    if !matches!(v.action.as_str(), "approve" | "remove") {
        return Err(ValidationFailed);
    }
    reason(&v.reason)?;
    moderate(&mut tx, &t, uid, v.action == "approve", &v.reason).await?;
    record(
        &mut tx,
        r,
        uid,
        &t,
        if v.action == "approve" {
            "team.approve"
        } else {
            "team.unlist"
        },
        None,
    )
    .await?;
    tx.commit().await?;
    s.hub.team(id);
    Ok(data(id))
}
// Reports may name a risk category. Never require a reporter to copy offending material.
fn reason(v: &str) -> Result<()> {
    let label = v.trim();
    if matches!(
        label,
        "索要押金" | "诱导转账" | "站外引流" | "外部联系方式" | "垃圾广告" | "其他违规"
    ) {
        return Ok(());
    }
    check(v, 300)
}
/// 举报招募或评论
#[utoipa::path(post,tag="teams",path="/api/v1/reports",params(("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),request_body=ReportInput,security(("session"=[])),responses((status=200,description="举报招募或评论",body=Data<Uuid>))) ]
pub(super) async fn report(
    State(s): State<Auth>,
    h: HeaderMap,
    Json(v): Json<ReportInput>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.user_id();
    let (id, new) = claim(&mut tx, &h, uid, "report", &v).await?;
    if !new {
        return Ok(data(id));
    }
    let t = lock(&mut tx, v.team_id, uid).await?;
    t.public()?;
    if t.revision != v.revision {
        return Err(StaleVersion);
    }
    reason(&v.explanation)?;
    if let Some(cid) = v.comment_id {
        sqlx::query(
            "SELECT FROM comments WHERE team_id=$1 AND id=$2 AND state='visible' AND author_id<>$3",
        )
        .bind(v.team_id)
        .bind(cid)
        .bind(uid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(NotFound)?;
    } else if t.editor_id == uid {
        return Err(Forbidden);
    }
    let res = sqlx::query(
        "INSERT INTO reports(id,team_id,revision,comment_id,reporter_id,explanation)
 VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(v.team_id)
    .bind(v.revision)
    .bind(v.comment_id)
    .bind(uid)
    .bind(v.explanation.trim())
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(Conflict);
    }
    tx.commit().await?;
    Ok(data(id))
}
/// 本人举报
#[utoipa::path(get,tag="teams",path="/api/v1/me/reports",params(Paging),security(("session"=[])),responses((status=200,description="本人举报",body=Page<TeamReport>))) ]
pub(super) async fn my_reports(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<TeamReport>>> {
    let uid = user(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    let rows = sqlx::query_as(
        "SELECT id,team_id,revision,comment_id,explanation,outcome,NULL::text excerpt FROM reports
 WHERE reporter_id=$1 ORDER BY created_at DESC,id DESC OFFSET $2 LIMIT $3",
    )
    .bind(uid)
    .bind(offset)
    .bind(limit)
    .fetch_all(&s.pool)
    .await?;
    Ok(pg.page(rows))
}
/// 组队举报队列
#[utoipa::path(get,tag="teams",path="/api/v1/admin/reports",params(Paging),security(("session"=[])),responses((status=200,description="组队举报队列",body=Page<TeamReport>))) ]
pub(super) async fn reports(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<TeamReport>>> {
    let uid = authenticate(&s, &h, false)
        .await?
        .actor
        .require_admin()?
        .id();
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as("SELECT r.id,r.team_id,r.revision,r.comment_id,r.explanation,r.outcome,
 CASE WHEN c.state IN ('paused','removed','dissolved') THEN NULL
 WHEN r.comment_id IS NULL AND r.revision=c.revision THEN c.title WHEN m.state='visible' THEN m.body END excerpt
 FROM reports r JOIN team_catalogue c ON c.id=r.team_id LEFT JOIN comments m ON m.id=r.comment_id
 JOIN recruitment_revisions v ON v.team_id=r.team_id AND v.revision=r.revision
 WHERE r.resolved_at IS NULL AND $1 NOT IN (r.reporter_id,v.editor_id,c.editor_id,c.creator_id,c.captain_id,coalesce(m.author_id,0))
 AND NOT EXISTS(SELECT FROM team_memberships a WHERE a.team_id=r.team_id AND a.user_id=$1 AND a.ended_at IS NULL)
 ORDER BY r.created_at,r.id OFFSET $2 LIMIT $3").bind(uid).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}
/// 处理组队举报
#[utoipa::path(post,tag="teams",path="/api/v1/admin/reports/{id}/resolution",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Resolution,security(("session"=[])),responses((status=200,description="处理组队举报",body=Data<Uuid>))) ]
pub(super) async fn resolve(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Resolution>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.require_admin()?.id();
    if !matches!(v.action.as_str(), "remove" | "dismiss") {
        return Err(ValidationFailed);
    }
    reason(&v.reason)?;
    let team: Uuid = sqlx::query_scalar("SELECT team_id FROM reports WHERE id=$1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(NotFound)?;
    sqlx::query("SELECT FROM teams WHERE id=$1 FOR UPDATE")
        .bind(team)
        .fetch_one(&mut *tx)
        .await?;
    let t: Team = sqlx::query_as(select_sql!("WHERE c.id=$2"))
        .bind(uid)
        .bind(team)
        .fetch_one(&mut *tx)
        .await?;
    independent(&t, uid)?;
    let (case_id,rev,cid):(i64,i32,Option<Uuid>)=sqlx::query_as("SELECT r.audit_id,r.revision,r.comment_id FROM reports r
 JOIN recruitment_revisions v ON v.team_id=r.team_id AND v.revision=r.revision LEFT JOIN comments m ON m.id=r.comment_id
 WHERE r.id=$1 AND r.resolved_at IS NULL AND $2 NOT IN(r.reporter_id,v.editor_id,coalesce(m.author_id,0)) FOR UPDATE OF r")
 .bind(id).bind(uid).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    if v.action == "remove" {
        t.public()?;
        if let Some(cid) = cid {
            discussion::hide(&mut tx, cid, "hidden").await?;
        } else {
            if rev != t.revision {
                return Err(StaleVersion);
            }
            moderate(&mut tx, &t, uid, false, &v.reason).await?;
        }
    }
    let outcome = format!(
        "{} · {}",
        if v.action == "remove" {
            "已处理"
        } else {
            "已核查"
        },
        v.reason.trim()
    );
    sqlx::query("UPDATE reports SET outcome=$2,resolved_at=now(),resolved_by=$3 WHERE id=$1")
        .bind(id)
        .bind(outcome)
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    record(
        &mut tx,
        r,
        uid,
        &t,
        if v.action == "remove" {
            "report.remove"
        } else {
            "report.dismiss"
        },
        Some(case_id),
    )
    .await?;
    tx.commit().await?;
    s.hub.team(team);
    Ok(data(id))
}
