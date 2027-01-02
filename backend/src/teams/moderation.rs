use super::*;

// This never clears a moderation removal or approves another author's work.
pub(super) async fn exempt(
    tx: &mut Tx,
    id: Uuid,
    revision: i32,
    uid: i64,
    r: RequestId,
) -> Result<()> {
    let result = sqlx::query(
        "UPDATE recruitment_revisions v SET review='exempt'
        FROM recruitments r JOIN teams t ON t.id=r.team_id
        WHERE v.team_id=r.team_id AND v.team_id=$1 AND v.revision=$2 AND r.current_revision=$2
        AND v.review='pending' AND v.editor_id=$3 AND r.creator_id=$3 AND t.captain_id=$3
        AND t.dissolved_at IS NULL AND r.removed_at IS NULL",
    )
    .bind(id)
    .bind(revision)
    .bind(uid)
    .execute(&mut **tx)
    .await?;
    if result.rows_affected() != 1 {
        return Err(Conflict);
    }
    sqlx::query("INSERT INTO review_events(team_id,revision,actor_id,action,reason) VALUES($1,$2,$3,'exempt','负责人本人发布')")
        .bind(id).bind(revision).bind(uid).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO audit_events(request_id,actor_id,resource_type,resource_id,resource_version,action,reason_code)
        SELECT $1,$2,'team',audit_id,$3,'team.exempt','SELF_PUBLICATION' FROM teams WHERE id=$4")
        .bind(r.0).bind(uid).bind(i64::from(revision)).bind(id).execute(&mut **tx).await?;
    Ok(())
}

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
    let rows=sqlx::query_as(select_sql!("WHERE c.state<>'dissolved' AND c.review<>'exempt' AND $1 NOT IN (c.captain_id,c.editor_id,c.creator_id)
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
    if v.action == "exempt" {
        a.require_super()?;
        if !t.own_revision || t.removed {
            return Err(Forbidden);
        }
        crate::governance::may_post(&mut tx, uid).await?;
        exempt(&mut tx, id, t.revision, uid, r).await?;
        bump(&mut tx, id).await?;
        tx.commit().await?;
        s.hub.team(id);
        return Ok(data(id));
    }
    if t.review == "exempt" && v.action == "approve" {
        return Err(Conflict);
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
    sqlx::query("INSERT INTO case_files(id,topic,reporter_id,subject_id,team_id,revision,comment_id,explanation)
 SELECT r.id,CASE WHEN r.comment_id IS NULL THEN 'recruitment' ELSE 'comment' END,
 r.reporter_id,coalesce(c.author_id,v.editor_id),r.team_id,r.revision,r.comment_id,r.explanation
 FROM reports r JOIN recruitment_revisions v USING(team_id,revision) LEFT JOIN comments c ON c.id=r.comment_id
 WHERE r.id=$1 RETURNING id").bind(id).fetch_one(&mut *tx).await?;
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

// Called under the team and case locks after the assigned reviewer has been verified.
pub(crate) async fn remove_reported(
    tx: &mut Tx,
    team: Uuid,
    revision: i32,
    comment: Option<Uuid>,
    uid: i64,
    reason: &str,
) -> Result<()> {
    let t = lock(tx, team, uid).await?;
    independent(&t, uid)?;
    t.public()?;
    if let Some(cid) = comment {
        discussion::hide(tx, cid, "hidden").await
    } else {
        if revision != t.revision {
            return Err(StaleVersion);
        }
        moderate(tx, &t, uid, false, reason).await
    }
}
