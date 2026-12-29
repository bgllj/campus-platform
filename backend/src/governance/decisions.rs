use super::*;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
    version: i64,
    action: String,
    reason: String,
    sanction: Option<String>,
    minutes: Option<i32>,
}

// Ordinary writes lock the user before the team. Avoid waiting in the reverse order
// during moderation. The entire case decision rolls back if the subject is busy.
async fn lock_subject(tx: &mut Tx, uid: i64) -> Result<(String, String)> {
    sqlx::query_as("SELECT role,status FROM users WHERE id=$1 FOR UPDATE SKIP LOCKED")
        .bind(uid)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Conflict)
}

async fn impose(tx: &mut Tx, a: Admin, f: &File, input: &Decision, kind: &str) -> Result<i64> {
    let uid = f.subject_id.ok_or(ValidationFailed)?;
    let (role, status) = lock_subject(tx, uid).await?;
    if role != "member" || status != "active" {
        return Err(Forbidden);
    }
    match (kind, input.minutes) {
        ("mute", Some(1..=10080)) => {
            let active=sqlx::query(
                "SELECT FROM sanctions WHERE subject_id=$1 AND revoked_at IS NULL AND expires_at>clock_timestamp()",
            )
            .bind(uid)
            .fetch_optional(&mut **tx)
            .await?;
            if active.is_some() {
                return Err(Conflict);
            }
        }
        ("ban", None) => {
            sqlx::query("UPDATE users SET status='banned',version=version+1,updated_at=clock_timestamp() WHERE id=$1")
                .bind(uid)
                .execute(&mut **tx)
                .await?;
            sqlx::query("UPDATE sessions SET revoked_at=clock_timestamp() WHERE user_id=$1 AND revoked_at IS NULL")
                .bind(uid)
                .execute(&mut **tx)
                .await?;
        }
        _ => return Err(ValidationFailed),
    }
    sqlx::query(
        "INSERT INTO sanctions(case_id,subject_id,imposed_by,kind,reason,expires_at)
 VALUES($1,$2,$3,$4,$5,clock_timestamp()+$6::integer*interval '1 minute')",
    )
    .bind(f.id)
    .bind(uid)
    .bind(a.id())
    .bind(kind)
    .bind(input.reason.trim())
    .bind(input.minutes)
    .execute(&mut **tx)
    .await?;
    Ok(uid)
}

#[utoipa::path(post,operation_id="resolve_case",tag="governance",path="/api/v1/admin/reports/{id}/resolution",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Decision,responses((status=200,description="结案，按所见目标原子执行内容处置、账号处罚和审计",body=Data<Uuid>)))]
pub(super) async fn resolve(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Decision>,
) -> Saved {
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let a = actor.require_admin()?;
    check(&v.reason, 300)?;
    let f = locked(&mut tx, id, a, v.version).await?;
    f.assigned(a)?;
    let removing = match v.action.as_str() {
        "remove" if matches!(f.topic.as_str(), "comment" | "recruitment" | "message") => true,
        "dismiss" if v.sanction.is_none() => false,
        "resolve" => false,
        _ => return Err(ValidationFailed),
    };
    if v.sanction.is_none() && v.minutes.is_some() {
        return Err(ValidationFailed);
    }
    if removing || v.sanction.is_some() {
        if !f.current {
            return Err(StaleVersion);
        }
        if f.topic=="message" && (f.overdue || !sqlx::query_scalar::<_,bool>(
 "SELECT EXISTS(SELECT FROM audit_events WHERE resource_type='case_file' AND resource_id=$1 AND actor_id=$2 AND action='case.evidence' AND resource_version=$3)")
 .bind(f.audit_id).bind(a.id()).bind(f.version).fetch_one(&mut *tx).await?){return Err(Forbidden);}
    }
    let mut hidden = None;
    if removing {
        if f.topic == "message" {
            hidden=Some(sqlx::query_scalar::<_,Uuid>("UPDATE chat_messages x SET hidden_at=clock_timestamp() FROM chat_reports r
 WHERE r.id=$1 AND x.room_id=r.room_id AND x.seq=r.seq AND x.hidden_at IS NULL AND x.sent_at>clock_timestamp()-interval '90 days' RETURNING x.room_id")
 .bind(id).fetch_optional(&mut *tx).await?.ok_or(StaleVersion)?);
        } else {
            teams::remove_reported(
                &mut tx,
                f.team_id.ok_or(Internal)?,
                f.revision.ok_or(Internal)?,
                f.comment_id,
                a.id(),
                v.reason.trim(),
            )
            .await?;
        }
    }
    let target = if let Some(kind) = v.sanction.as_deref() {
        let uid = impose(&mut tx, a, &f, &v, kind).await?;
        log(
            &mut tx,
            RequestId(r.0),
            a,
            &f,
            if kind == "ban" {
                "case.ban"
            } else {
                "case.mute"
            },
            "POLICY_VIOLATION",
        )
        .await?;
        Some(uid)
    } else {
        None
    };
    let outcome = format!(
        "{} · {}",
        if v.action == "dismiss" {
            "已核查"
        } else {
            "已处理"
        },
        v.reason.trim()
    );
    if matches!(f.topic.as_str(), "comment" | "recruitment") {
        sqlx::query("UPDATE reports SET outcome=$2,resolved_at=now(),resolved_by=$3 WHERE id=$1 AND resolved_at IS NULL RETURNING id")
 .bind(id).bind(&outcome).bind(a.id()).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    } else if f.topic == "message" {
        sqlx::query("UPDATE chat_reports SET outcome=$2,resolved_at=now() WHERE id=$1 AND resolved_at IS NULL RETURNING id")
 .bind(id).bind(&outcome).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    }
    sqlx::query("UPDATE case_files SET outcome=$2,resolved_at=now(),version=version+1 WHERE id=$1")
        .bind(id)
        .bind(outcome)
        .execute(&mut *tx)
        .await?;
    log(
        &mut tx,
        r,
        a,
        &f,
        if removing {
            "case.remove"
        } else {
            "case.close"
        },
        if v.action == "dismiss" {
            "DISMISSED"
        } else {
            "RESOLVED"
        },
    )
    .await?;
    tx.commit().await?;
    if let Some(uid) = target {
        s.hub.session(uid);
        s.hub.notice(uid);
    }
    if let Some(team) = f.team_id {
        if let Some(room) = hidden {
            s.hub.hidden(team, room);
        } else {
            s.hub.team(team);
        }
    }
    Ok(data(id))
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct Penalty {
    id: Uuid,
    case_id: Uuid,
    version: i64,
    subject: String,
    kind: String,
    reason: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    expires_at: Option<OffsetDateTime>,
}
#[utoipa::path(get,tag="governance",path="/api/v1/admin/sanctions",security(("session"=[])),params(Paging),responses((status=200,description="可经办的有效处罚",body=Page<Penalty>)))]
pub(super) async fn active(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<Penalty>>> {
    let uid = auth(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as("SELECT p.id,p.case_id,f.version,u.nickname AS subject,p.kind,p.reason,p.created_at,p.expires_at
 FROM sanctions p JOIN users u ON u.id=p.subject_id JOIN case_files f ON f.id=p.case_id
 WHERE p.revoked_at IS NULL AND (p.expires_at IS NULL OR p.expires_at>now()) AND can_handle(f,$1)
 ORDER BY p.created_at DESC,p.id OFFSET $2 LIMIT $3")
 .bind(uid).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Reversal {
    version: i64,
    reason: String,
}
#[utoipa::path(post,tag="governance",path="/api/v1/admin/sanctions/{id}/revoke",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Reversal,responses((status=200,description="审计解除处罚，已注销会话不恢复",body=Data<Uuid>)))]
pub(super) async fn revoke(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Reversal>,
) -> Saved {
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let a = actor.require_admin()?;
    check(&v.reason, 300)?;
    let case = sqlx::query_scalar("SELECT case_id FROM sanctions WHERE id=$1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(NotFound)?;
    let f = locked(&mut tx, case, a, v.version).await?;
    let uid = f.subject_id.ok_or(Internal)?;
    lock_subject(&mut tx, uid).await?;
    let kind:String=sqlx::query_scalar("UPDATE sanctions SET revoked_at=clock_timestamp(),revoked_by=$2,revoke_reason=$3
 WHERE id=$1 AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>clock_timestamp()) RETURNING kind")
 .bind(id).bind(a.id()).bind(v.reason.trim()).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    if kind == "ban" {
        sqlx::query("UPDATE users SET status='active',version=version+1,updated_at=clock_timestamp() WHERE id=$1 AND status='banned' RETURNING id")
 .bind(uid).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    }
    sqlx::query("UPDATE case_files SET version=version+1 WHERE id=$1")
        .bind(case)
        .execute(&mut *tx)
        .await?;
    log(
        &mut tx,
        r,
        a,
        &f,
        "case.revoke",
        if kind == "ban" { "UNBAN" } else { "UNMUTE" },
    )
    .await?;
    tx.commit().await?;
    s.hub.notice(uid);
    if let Some(team) = f.team_id {
        s.hub.team(team);
    }
    Ok(data(id))
}
