use super::*;

/// 公开招募
#[utoipa::path(get,tag="teams",path="/api/v1/teams",operation_id="list_teams",params(Search),responses((status=200,description="公开招募",body=Page<Team>))) ]
pub(super) async fn list(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(q): Query<Search>,
) -> Result<Json<Page<Team>>> {
    let uid = viewer(&s, &h).await?;
    let pg = Paging {
        page: q.page,
        page_size: q.page_size,
    };
    let (offset, limit) = pg.bounds()?;
    let term = q.q.as_deref().unwrap_or_default();
    if term.chars().count() > 64
        || term.contains('\0')
        || q.category.as_deref().is_some_and(|c| !category(c))
    {
        return Err(ValidationFailed);
    }
    if q.category.as_deref() == Some("carpool") {
        return Ok(pg.page(carpool::search(&s.pool, uid, &q, offset, limit).await?));
    }
    if q.origin.is_some() || q.destination.is_some() || q.day.is_some() || q.mode.is_some() {
        return Err(ValidationFailed);
    }
    // Search the current revision in feed order. Only qualifying candidates need
    // the catalogue's live roster, account and avatar lookups. Paginate after state.
    let rows = sqlx::query_as(select_sql!(
        @from "FROM recruitments r
 JOIN recruitment_revisions s ON (s.team_id,s.revision)=(r.team_id,r.current_revision)
 JOIN team_modules tm ON tm.code=s.category AND tm.enabled
 CROSS JOIN LATERAL (SELECT * FROM team_catalogue t WHERE t.id=r.team_id LIMIT 1) c
 WHERE r.closed_at IS NULL AND r.removed_at IS NULL AND c.state='open'
 AND ($2::text IS NULL OR s.category=$2)
 AND ($3='' OR strpos(lower(s.title),lower($3))>0 OR strpos(lower(s.tasks),lower($3))>0 OR strpos(lower(s.skills),lower($3))>0)
 ORDER BY r.published_at DESC,r.team_id DESC OFFSET $4 LIMIT $5"
    ))
    .bind(uid)
    .bind(q.category)
    .bind(term.trim())
    .bind(offset)
    .bind(limit)
    .fetch_all(&s.pool)
    .await?;
    Ok(pg.page(rows))
}
/// 我的队伍
#[utoipa::path(get,tag="teams",path="/api/v1/me/teams",params(Paging),security(("session"=[])),responses((status=200,description="我的队伍",body=Page<Team>))) ]
pub(super) async fn mine(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<Team>>> {
    let uid = user(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as(select_sql!(" JOIN team_memberships mine ON mine.team_id=c.id AND mine.user_id=$1 AND mine.ended_at IS NULL ORDER BY mine.joined_at DESC,c.id DESC OFFSET $2 LIMIT $3"))
 .bind(uid).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}
/// 招募详情
#[utoipa::path(get,tag="teams",path="/api/v1/teams/{id}",operation_id="team_detail",params(("id"=Uuid,Path)),responses((status=200,description="招募详情",body=Data<Team>))) ]
pub(super) async fn detail(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Data<Team>>> {
    let uid = viewer(&s, &h).await?;
    let team: Team = sqlx::query_as(select_sql!("WHERE c.id=$2"))
        .bind(uid)
        .bind(id)
        .fetch_optional(&s.pool)
        .await?
        .ok_or(NotFound)?;
    if !team.member {
        team.public()?;
    }
    Ok(data(team))
}
async fn revision(tx: &mut Tx, id: Uuid, n: i32, uid: i64, v: &Recruitment) -> Result<()> {
    let inserted=sqlx::query("INSERT INTO recruitment_revisions(team_id,revision,editor_id,title,category,skills,tasks,schedule,deadline,capacity_snapshot,ride_origin,ride_destination,ride_mode,ride_cost)
 SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14 WHERE $9>clock_timestamp()")
 .bind(id).bind(n).bind(uid).bind(v.title.trim()).bind(&v.category).bind(v.skills.trim()).bind(v.tasks.trim()).bind(v.schedule.trim()).bind(v.deadline).bind(v.capacity)
 .bind(v.ride.as_ref().map(|r| &r.origin)).bind(v.ride.as_ref().map(|r| &r.destination))
 .bind(v.ride.as_ref().map(|r| r.mode.code())).bind(v.ride.as_ref().and_then(|r|r.cost))
 .execute(&mut **tx).await?;
    if inserted.rows_affected() == 0 {
        return Err(DeadlinePassed);
    }
    Ok(())
}
/// 发布招募
#[utoipa::path(post,tag="teams",path="/api/v1/teams",params(("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),request_body=Recruitment,security(("session"=[])),responses((status=200,description="发布招募",body=Data<Uuid>))) ]
pub(super) async fn publish(
    State(s): State<Auth>,
    Extension(r): Extension<RequestId>,
    h: HeaderMap,
    Json(mut v): Json<Recruitment>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    crate::governance::may_post(&mut tx, a.user_id()).await?;
    let uid = a.user_id();
    let (id, new) = claim(&mut tx, &h, uid, "publish", &v).await?;
    if !new {
        return Ok(data(id));
    }
    v.prepare()?;
    modules::require_enabled(&mut tx, &v.category).await?;
    sqlx::query("INSERT INTO teams(id,captain_id,capacity) VALUES($1,$2,$3)")
        .bind(id)
        .bind(uid)
        .bind(v.capacity)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO team_memberships(team_id,user_id) VALUES($1,$2)")
        .bind(id)
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO chat_rooms(team_id) VALUES($1)")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO recruitments(team_id,creator_id) VALUES($1,$2)")
        .bind(id)
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    revision(&mut tx, id, 1, uid, &v).await?;
    if a.is_super() {
        moderation::exempt(&mut tx, id, 1, uid, r).await?;
    }
    tx.commit().await?;
    s.hub.notice(uid);
    Ok(data(id))
}
/// 更新招募并重新后审
#[utoipa::path(patch,tag="teams",path="/api/v1/teams/{id}",operation_id="edit_team",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Recruitment,security(("session"=[])),responses((status=200,description="更新招募并重新后审",body=Data<Uuid>))) ]
pub(super) async fn edit(
    State(s): State<Auth>,
    Extension(r): Extension<RequestId>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(mut v): Json<Recruitment>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    crate::governance::may_post(&mut tx, a.user_id()).await?;
    let uid = a.user_id();
    let t = lock(&mut tx, id, uid).await?;
    t.captain(uid)?;
    t.version(v.version.ok_or(ValidationFailed)?)?;
    v.prepare()?;
    modules::require_enabled(&mut tx, &v.category).await?;
    if t.category != v.category {
        modules::require_enabled(&mut tx, &t.category).await?;
    }
    carpool::check_change(&mut tx, &t, &v).await?;
    if v.capacity < t.member_count {
        return Err(Conflict);
    }
    if t.expired {
        settle(&mut tx, id, "expired").await?;
    }
    revision(&mut tx, id, t.revision + 1, uid, &v).await?;
    sqlx::query("UPDATE recruitments SET current_revision=current_revision+1 WHERE team_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE teams SET version=version+1,capacity=$2 WHERE id=$1")
        .bind(id)
        .bind(v.capacity)
        .execute(&mut *tx)
        .await?;
    if a.is_super() && t.creator_id == uid && !t.removed {
        moderation::exempt(&mut tx, id, t.revision + 1, uid, r).await?;
    }
    tx.commit().await?;
    s.hub.team(id);
    Ok(data(id))
}
/// 关闭招募
#[utoipa::path(post,tag="teams",path="/api/v1/teams/{id}/close",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=TeamVersion,security(("session"=[])),responses((status=200,description="关闭招募",body=Data<Uuid>))) ]
pub(super) async fn close(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(v): Json<TeamVersion>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let t = lock(&mut tx, id, a.user_id()).await?;
    t.captain(a.user_id())?;
    t.version(v.version)?;
    if t.closed {
        return Err(Conflict);
    }
    sqlx::query("UPDATE recruitments SET closed_at=clock_timestamp() WHERE team_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    settle(&mut tx, id, if t.expired { "expired" } else { "cancelled" }).await?;
    bump(&mut tx, id).await?;
    tx.commit().await?;
    s.hub.team(id);
    Ok(data(id))
}
/// 重新招募
#[utoipa::path(post,tag="teams",path="/api/v1/teams/{id}/reopen",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=TeamVersion,security(("session"=[])),responses((status=200,description="重新招募",body=Data<Uuid>))) ]
pub(super) async fn reopen(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(v): Json<TeamVersion>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    crate::governance::may_post(&mut tx, a.user_id()).await?;
    let t = lock(&mut tx, id, a.user_id()).await?;
    t.captain(a.user_id())?;
    t.version(v.version)?;
    modules::require_enabled(&mut tx, &t.category).await?;
    if t.state != "closed" || t.vacancies <= 0 {
        return Err(Conflict);
    }
    if t.expired {
        return Err(DeadlinePassed);
    }
    sqlx::query("UPDATE recruitments SET closed_at=NULL WHERE team_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    bump(&mut tx, id).await?;
    tx.commit().await?;
    s.hub.team(id);
    Ok(data(id))
}
