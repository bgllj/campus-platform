use super::*;

macro_rules! apps_sql { ($tail:literal)=>{concat!("SELECT a.id,a.team_id,c.category='carpool' AS carpool,CASE WHEN c.removed THEN '已下架招募' ELSE c.title END AS title,
 a.version,u.nickname,CASE WHEN c.expired AND a.state='pending' THEN 'expired' ELSE a.state END state,
 a.intro,a.skills,a.reason,a.created_at FROM applications a JOIN team_catalogue c ON c.id=a.team_id JOIN users u ON u.id=a.applicant_id ",$tail)}; }
/// 申请入队
#[utoipa::path(post,tag="teams",path="/api/v1/teams/{id}/applications",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),request_body=Apply,security(("session"=[])),responses((status=200,description="申请入队",body=Data<Uuid>))) ]
pub(super) async fn apply(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(v): Json<Apply>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    crate::governance::may_post(&mut tx, a.user_id()).await?;
    let uid = a.user_id();
    let (app, new) = claim(&mut tx, &h, uid, "apply", (id, &v)).await?;
    if !new {
        return Ok(data(app));
    }
    for s in [&v.intro, &v.skills, &v.reason] {
        check(s, 1000)?;
    }
    let t = lock(&mut tx, id, uid).await?;
    t.public()?;
    if t.member {
        return Err(AlreadyMember);
    }
    if t.pending {
        return Err(ApplicationPending);
    }
    t.open()?;
    modules::require_enabled(&mut tx, &t.category).await?;
    if t.ride.is_some() && v.ride_revision != Some(t.revision) {
        return Err(StaleVersion);
    }
    if t.ride.is_none() && v.ride_revision.is_some() {
        return Err(ValidationFailed);
    }
    let inserted = sqlx::query(
        "INSERT INTO applications(id,team_id,applicant_id,intro,skills,reason)
 SELECT $1,$2,$3,$4,$5,$6 WHERE clock_timestamp()<$7",
    )
    .bind(app)
    .bind(id)
    .bind(uid)
    .bind(v.intro.trim())
    .bind(v.skills.trim())
    .bind(v.reason.trim())
    .bind(t.deadline)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(DeadlinePassed);
    }
    note(&mut tx, id, t.captain_id, "application").await?;
    tx.commit().await?;
    s.hub.notice(t.captain_id);
    Ok(data(app))
}

/// 我的申请
#[utoipa::path(get,tag="teams",path="/api/v1/me/applications",params(Paging),security(("session"=[])),responses((status=200,description="我的申请",body=Page<Application>))) ]
pub(super) async fn submitted(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<Application>>> {
    let uid = user(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    let rows = sqlx::query_as(apps_sql!(
        "WHERE a.applicant_id=$1 ORDER BY a.created_at DESC,a.id DESC OFFSET $2 LIMIT $3"
    ))
    .bind(uid)
    .bind(offset)
    .bind(limit)
    .fetch_all(&s.pool)
    .await?;
    Ok(pg.page(rows))
}
/// 队长查看待审申请
#[utoipa::path(get,tag="teams",path="/api/v1/teams/{id}/applications",params(("id"=Uuid,Path),Paging),security(("session"=[])),responses((status=200,description="队长查看待审申请",body=Page<Application>))) ]
pub(super) async fn waiting(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<Application>>> {
    let uid = user(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    let mut tx = s.pool.begin().await?;
    let t = lock(&mut tx, id, uid).await?;
    t.captain(uid)?;
    let rows=sqlx::query_as(apps_sql!("WHERE a.team_id=$1 AND a.state='pending' AND NOT c.expired ORDER BY a.created_at,a.id OFFSET $2 LIMIT $3"))
 .bind(id).bind(offset).bind(limit).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(pg.page(rows))
}
async fn process(s: Auth, h: HeaderMap, r: RequestId, id: Uuid, v: i64, decision: &str) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.user_id();
    let (team, applicant): (Uuid, i64) =
        sqlx::query_as("SELECT team_id,applicant_id FROM applications WHERE id=$1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(NotFound)?;
    let approve = decision == "approve";
    if approve {
        sqlx::query("SELECT FROM users WHERE id=$1 AND status='active' FOR SHARE")
            .bind(applicant)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Conflict)?;
    }
    let t = lock(&mut tx, team, uid).await?;
    let state = match decision {
        "withdraw" => {
            a.require_owner(applicant)?;
            "withdrawn"
        }
        "approve" | "reject" => {
            t.captain(uid)?;
            if approve { "approved" } else { "rejected" }
        }
        _ => return Err(ValidationFailed),
    };
    sqlx::query(
        "SELECT FROM applications WHERE id=$1 AND version=$2 AND state='pending' FOR UPDATE",
    )
    .bind(id)
    .bind(v)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(StaleVersion)?;
    if t.expired {
        settle(&mut tx, team, "expired").await?;
        tx.commit().await?;
        return Err(DeadlinePassed);
    }
    let mut member = None;
    if approve {
        t.open()?;
        modules::require_enabled(&mut tx, &t.category).await?;
        let seq: i64 = sqlx::query_scalar(
            "SELECT last_seq FROM chat_rooms WHERE team_id=$1 AND archived_at IS NULL FOR UPDATE",
        )
        .bind(team)
        .fetch_one(&mut *tx)
        .await?;
        let added: Uuid = sqlx::query_scalar(
            "INSERT INTO team_memberships(team_id,user_id,join_seq,last_read_seq)
 VALUES($1,$2,$3,$3) ON CONFLICT DO NOTHING RETURNING id",
        )
        .bind(team)
        .bind(applicant)
        .bind(seq)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AlreadyMember)?;
        member = Some(added);
    }
    let changed=sqlx::query("UPDATE applications SET state=$2,membership_id=$3,version=version+1,decided_at=clock_timestamp(),decided_by=$4
 WHERE id=$1 AND clock_timestamp()<$5").bind(id).bind(state).bind(member).bind(uid).bind(t.deadline).execute(&mut *tx).await?;
    if changed.rows_affected() == 0 {
        return Err(DeadlinePassed);
    }
    if state != "withdrawn" {
        note(&mut tx, team, applicant, state).await?;
        record(
            &mut tx,
            r,
            uid,
            &t,
            if approve {
                "application.approve"
            } else {
                "application.reject"
            },
            None,
        )
        .await?;
    }
    tx.commit().await?;
    s.hub.team(team);
    s.hub.notice(applicant);
    Ok(data(id))
}
/// 撤回申请
#[utoipa::path(post,tag="teams",path="/api/v1/applications/{id}/withdraw",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=TeamVersion,security(("session"=[])),responses((status=200,description="撤回申请",body=Data<Uuid>))) ]
pub(super) async fn withdraw(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<TeamVersion>,
) -> Saved {
    process(s, h, r, id, v.version, "withdraw").await
}
/// 队长审批申请
#[utoipa::path(post,tag="teams",path="/api/v1/applications/{id}/decision",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Decision,security(("session"=[])),responses((status=200,description="队长审批申请",body=Data<Uuid>))) ]
pub(super) async fn decide(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Decision>,
) -> Saved {
    if !matches!(v.decision.as_str(), "approve" | "reject") {
        return Err(ValidationFailed);
    }
    process(s, h, r, id, v.version, &v.decision).await
}
/// 本队成员
#[utoipa::path(get,tag="teams",path="/api/v1/teams/{id}/members",params(("id"=Uuid,Path)),security(("session"=[])),responses((status=200,description="本队成员",body=Data<Vec<TeamMember>>))) ]
pub(super) async fn roster(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Data<Vec<TeamMember>>>> {
    let uid = user(&s, &h).await?;
    let mut tx = s.pool.begin().await?;
    let t = lock(&mut tx, id, uid).await?;
    if !t.member {
        return Err(Forbidden);
    }
    let rows=sqlx::query_as("SELECT m.id,u.nickname,u.public_id user_public,m.user_id=$2 captain,m.joined_at,CASE WHEN m.muted_until>now() THEN m.muted_until END muted_until
 FROM team_memberships m JOIN users u ON u.id=m.user_id WHERE team_id=$1 AND ended_at IS NULL ORDER BY captain DESC,joined_at")
 .bind(id).bind(t.captain_id).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(data(rows))
}
/// 转让队长
#[utoipa::path(post,tag="teams",path="/api/v1/teams/{id}/transfer",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Transfer,security(("session"=[])),responses((status=200,description="转让队长",body=Data<Uuid>))) ]
pub(super) async fn transfer(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Transfer>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.user_id();
    let t = lock(&mut tx, id, uid).await?;
    t.captain(uid)?;
    t.version(v.version)?;
    let target:i64=sqlx::query_scalar("SELECT u.id FROM team_memberships m JOIN users u ON m.user_id=u.id
 WHERE m.team_id=$1 AND m.id=$2 AND m.ended_at IS NULL AND u.status='active' AND u.id<>$3 FOR SHARE OF u")
 .bind(id).bind(v.member_id).bind(uid).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    sqlx::query("UPDATE teams SET captain_id=$2,version=version+1 WHERE id=$1")
        .bind(id)
        .bind(target)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE team_memberships SET muted_until=NULL WHERE team_id=$1 AND user_id=$2 AND ended_at IS NULL").bind(id).bind(target).execute(&mut *tx).await?;
    record(&mut tx, r, uid, &t, "team.transfer", None).await?;
    note(&mut tx, id, target, "captain").await?;
    tx.commit().await?;
    s.hub.team(id);
    s.hub.notice(target);
    Ok(data(id))
}
/// 退出队伍
#[utoipa::path(post,tag="teams",path="/api/v1/teams/{id}/leave",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),responses((status=200,description="退出队伍",body=Data<Uuid>))) ]
pub(super) async fn leave(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
) -> Saved {
    depart(s, h, r, id, None).await
}
/// 移除成员
#[utoipa::path(delete,tag="teams",path="/api/v1/teams/{id}/members/{member_id}",params(("id"=Uuid,Path),("member_id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),responses((status=200,description="移除成员",body=Data<Uuid>))) ]
pub(super) async fn remove(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path((id, member_id)): Path<(Uuid, Uuid)>,
) -> Saved {
    depart(s, h, r, id, Some(member_id)).await
}
async fn depart(s: Auth, h: HeaderMap, r: RequestId, id: Uuid, target: Option<Uuid>) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.user_id();
    let t = lock(&mut tx, id, uid).await?;
    if target.is_some() {
        t.captain(uid)?;
    } else if !t.member {
        return Err(Forbidden);
    } else if uid == t.captain_id {
        return Err(Conflict);
    }
    let who:i64=sqlx::query_scalar("UPDATE team_memberships SET ended_at=clock_timestamp(),end_reason=$4
 WHERE team_id=$1 AND ended_at IS NULL AND user_id<>$5 AND (($2::uuid IS NULL AND user_id=$3) OR id=$2) RETURNING user_id")
 .bind(id).bind(target).bind(uid).bind(if target.is_some(){"removed"}else{"left"}).bind(t.captain_id)
 .fetch_optional(&mut *tx).await?.ok_or(NotFound)?;
    if target.is_some() {
        note(&mut tx, id, who, "removed").await?;
        record(&mut tx, r, uid, &t, "team.remove", None).await?;
    }
    tx.commit().await?;
    s.hub.team(id);
    s.hub.notice(who);
    Ok(data(id))
}
/// 解散队伍
#[utoipa::path(post,tag="teams",path="/api/v1/teams/{id}/dissolve",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=TeamVersion,security(("session"=[])),responses((status=200,description="解散队伍",body=Data<Uuid>))) ]
pub(super) async fn dissolve(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<TeamVersion>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.user_id();
    let t = lock(&mut tx, id, uid).await?;
    t.captain(uid)?;
    t.version(v.version)?;
    settle(&mut tx, id, if t.expired { "expired" } else { "cancelled" }).await?;
    sqlx::query(
        "WITH ended AS (UPDATE team_memberships SET ended_at=now(),end_reason='dissolved'
 WHERE team_id=$1 AND ended_at IS NULL RETURNING user_id)
 INSERT INTO notifications(team_id,recipient_id,kind) SELECT $1,user_id,'dissolved' FROM ended",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE chat_rooms SET archived_at=now() WHERE team_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE teams SET dissolved_at=now(),version=version+1 WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    record(&mut tx, r, uid, &t, "team.dissolve", None).await?;
    tx.commit().await?;
    s.hub.team(id);
    Ok(data(id))
}
