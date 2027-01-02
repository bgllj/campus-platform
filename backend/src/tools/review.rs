use super::*;

// Keep direct publication on the same validation, duplicate and audit path as reviewed tools.
fn publication(actor: crate::access::Actor, v: &ToolProposal) -> Result<Option<&ToolPublication>> {
    match (actor.is_super(), v.publication.as_ref()) {
        (false, None) => Ok(None),
        (false, Some(_)) => Err(Forbidden),
        (true, Some(p)) if p.name.trim() == v.name.trim() => Ok(Some(p)),
        _ => Err(ValidationFailed),
    }
}
async fn exempt(
    tx: &mut Tx,
    admin: Admin,
    r: RequestId,
    id: Uuid,
    version: i64,
    p: &ToolPublication,
    url: &str,
) -> Result<()> {
    publish(tx, id, admin, p, Some(url)).await?;
    let done = sqlx::query(
        "UPDATE tool_submissions SET state='exempt',version=version+1,updated_at=clock_timestamp()
        WHERE id=$1 AND author_id=$2 AND state='pending' AND version=$3",
    )
    .bind(id)
    .bind(admin.id())
    .bind(version)
    .execute(&mut **tx)
    .await?;
    if done.rows_affected() != 1 {
        return Err(StaleVersion);
    }
    decision(
        tx,
        admin,
        r,
        id,
        version,
        "exempt",
        "负责人已核验并免审发布",
    )
    .await
}

#[utoipa::path(post,tag="tools",path="/api/v1/tool-submissions",security(("session"=[])),params(("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),request_body=ToolProposal,responses((status=200,description="会员和管理员待审，超级管理员须附完整 publication 并免审收录，返回投稿编号",body=Data<Uuid>)))]
pub(super) async fn suggest_tool(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Json(input): Json<ToolProposal>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    crate::governance::may_post(&mut tx, a.user_id()).await?;
    if input.version.is_some() {
        return Err(ValidationFailed);
    }
    let direct = publication(a, &input)?;
    let (url, key) = input.validate()?;
    let (id, fresh) = claim(&mut tx, &h, a.user_id(), "tool.suggest", &input).await?;
    if fresh {
        let added = sqlx::query(
            "INSERT INTO tool_submissions(id,author_id,name,url,url_key,experience)
            SELECT $1,$2,$3,$4,$5,$6 WHERE NOT EXISTS(SELECT FROM tools WHERE url_key=$5)",
        )
        .bind(id)
        .bind(a.user_id())
        .bind(input.name.trim())
        .bind(&url)
        .bind(key)
        .bind(input.experience.trim())
        .execute(&mut *tx)
        .await
        .map_err(constraint)?;
        if added.rows_affected() == 0 {
            return Err(DuplicateTool);
        }
        if let Some(p) = direct {
            exempt(&mut tx, a.require_super()?, r, id, 1, p, &url).await?;
        }
    }
    tx.commit().await?;
    Ok(data(id))
}
#[utoipa::path(put,tag="tools",path="/api/v1/me/tool-submissions/{id}",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=ToolProposal,responses((status=200,description="本人退回稿按当前版本重新提交",body=Data<Uuid>)))]
pub(super) async fn resubmit_tool(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Extension(r): Extension<RequestId>,
    Json(input): Json<ToolProposal>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    crate::governance::may_post(&mut tx, a.user_id()).await?;
    let version = input.version.ok_or(ValidationFailed)?;
    let direct = publication(a, &input)?;
    let (url, key) = input.validate()?;
    let current:i64=sqlx::query_scalar("SELECT version FROM tool_submissions WHERE id=$1 AND author_id=$2 AND state='returned' FOR UPDATE")
        .bind(id).bind(a.user_id()).fetch_optional(&mut *tx).await?.ok_or(NotFound)?;
    if current != version {
        return Err(StaleVersion);
    }
    let changed = sqlx::query(
        "UPDATE tool_submissions SET name=$2,url=$3,url_key=$4,experience=$5,version=version+1,
        state='pending',reason=NULL,updated_at=clock_timestamp()
        WHERE id=$1 AND NOT EXISTS(SELECT FROM tools WHERE url_key=$4)",
    )
    .bind(id)
    .bind(input.name.trim())
    .bind(&url)
    .bind(key)
    .bind(input.experience.trim())
    .execute(&mut *tx)
    .await
    .map_err(constraint)?;
    if changed.rows_affected() == 0 {
        return Err(DuplicateTool);
    }
    if let Some(p) = direct {
        exempt(&mut tx, a.require_super()?, r, id, version + 1, p, &url).await?;
    }
    tx.commit().await?;
    Ok(data(id))
}
#[utoipa::path(get,tag="tools",operation_id="my_tool_suggestions",path="/api/v1/me/tool-submissions",security(("session"=[])),params(Paging),responses((status=200,description="本人投稿状态和退回说明",body=Page<ToolSubmission>)))]
pub(super) async fn mine(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<ToolSubmission>>> {
    let uid = authenticate(&s, &h, false).await?.actor.user_id();
    let (offset, limit) = pg.bounds()?;
    let rows = sqlx::query_as(
        "SELECT p.*,t.id tool_id,false AS duplicate FROM tool_submissions p
        LEFT JOIN tools t ON t.submission_id=p.id AND t.listed
        WHERE p.author_id=$1 ORDER BY p.updated_at DESC,p.id OFFSET $2 LIMIT $3",
    )
    .bind(uid)
    .bind(offset)
    .bind(limit)
    .fetch_all(&s.pool)
    .await?;
    Ok(pg.page(rows))
}
#[utoipa::path(get,tag="tools",operation_id="tool_review_queue",path="/api/v1/admin/tool-submissions",security(("session"=[])),params(Paging),responses((status=200,description="待审稿与同址查重提示，排除本人",body=Page<ToolSubmission>)))]
pub(super) async fn queue(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<ToolSubmission>>> {
    let uid = reviewer(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as("SELECT p.*,t.id AS tool_id,t.id IS NOT NULL OR EXISTS(
        SELECT FROM tool_submissions x WHERE x.url_key=p.url_key AND x.id<>p.id AND x.state='pending') AS duplicate
        FROM tool_submissions p LEFT JOIN tools t ON t.url_key=p.url_key
        WHERE p.state='pending' AND p.author_id<>$1 ORDER BY p.updated_at,p.id OFFSET $2 LIMIT $3")
        .bind(uid).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}

async fn decision(
    tx: &mut Tx,
    admin: Admin,
    request: RequestId,
    submission: Uuid,
    version: i64,
    action: &'static str,
    reason: &str,
) -> Result<()> {
    let (resource, resource_id): (String, i64) = sqlx::query_as(
        "SELECT 'tool_submission',audit_id FROM tool_submissions WHERE id=$1 AND $2
        UNION ALL SELECT 'tool',audit_id FROM tools WHERE submission_id=$1 AND NOT $2",
    )
    .bind(submission)
    .bind(matches!(action, "approved" | "returned" | "exempt"))
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query("INSERT INTO tool_events(submission_id,actor_id,version,action,reason) VALUES($1,$2,$3,$4,$5)")
        .bind(submission).bind(admin.id()).bind(version).bind(action).bind(reason.trim()).execute(&mut **tx).await?;
    audit::append(
        tx,
        admin,
        AuditEvent {
            request_id: request.0,
            action: match action {
                "exempt" => "tool.exempt",
                "self_updated" => "tool.self_update",
                "approved" => "tool.approve",
                "returned" => "tool.return",
                "restored" => "tool.restore",
                "unlisted" => "tool.unlist",
                _ => "tool.update",
            },
            resource_type: if resource == "tool" {
                "tool"
            } else {
                "tool_submission"
            },
            resource_id,
            resource_version: Some(version),
            case_id: None,
            reason_code: if matches!(action, "exempt" | "self_updated") {
                "SELF_PUBLICATION"
            } else {
                "TOOL_REVIEW"
            },
        },
    )
    .await?;
    Ok(())
}

// The caller holds the submission (initial approval) or tool lock (reverification).
// Unique indexes arbitrate simultaneous reviews for a URL or a featured slot.
async fn publish(
    tx: &mut Tx,
    submission: Uuid,
    admin: Admin,
    p: &ToolPublication,
    original: Option<&str>,
) -> Result<Uuid> {
    let (url, key) = p.validate()?;
    modules::require_enabled(tx, &p.category).await?;
    if original.is_some_and(|expected| expected != url) {
        return Err(ValidationFailed);
    }
    sqlx::query_scalar("INSERT INTO tools(submission_id,checked_by,name,url,url_key,category,summary,tags,scenario,steps,fee,requires_login,featured_rank)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
        ON CONFLICT(submission_id) DO UPDATE SET checked_by=excluded.checked_by,checked_at=clock_timestamp(),
        name=excluded.name,url=excluded.url,url_key=excluded.url_key,category=excluded.category,summary=excluded.summary,
        tags=excluded.tags,scenario=excluded.scenario,steps=excluded.steps,fee=excluded.fee,
        requires_login=excluded.requires_login,featured_rank=excluded.featured_rank,listed=true,version=tools.version+1
        RETURNING id")
        .bind(submission).bind(admin.id()).bind(p.name.trim()).bind(url).bind(key).bind(&p.category)
        .bind(p.summary.trim()).bind(&p.tags).bind(p.scenario.trim()).bind(p.steps.trim()).bind(p.fee.trim())
        .bind(p.requires_login).bind(p.featured_rank).fetch_one(&mut **tx).await.map_err(constraint)
}

#[utoipa::path(post,tag="tools",path="/api/v1/admin/tool-submissions/{id}/reviews",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=ToolDecision,responses((status=200,description="通过返回公开工具编号，退回或本人旧稿免审返回投稿编号",body=Data<Uuid>)))]
pub(super) async fn review_tool(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(input): Json<ToolDecision>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let admin = a.require_admin()?;
    check(&input.reason, 300)?;
    let (author, url, version, state): (i64, String, i64, String) = sqlx::query_as(
        "SELECT author_id,url,version,state FROM tool_submissions WHERE id=$1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(NotFound)?;
    if input.action == "exempt" {
        a.require_super()?;
        a.require_owner(author)?;
        if version != input.version || state != "pending" {
            return Err(StaleVersion);
        }
        crate::governance::may_post(&mut tx, author).await?;
        exempt(
            &mut tx,
            admin,
            req,
            id,
            version,
            input.publication.as_ref().ok_or(ValidationFailed)?,
            &url,
        )
        .await?;
        tx.commit().await?;
        return Ok(data(id));
    }
    if admin.id() == author {
        return Err(Forbidden);
    }
    if version != input.version || state != "pending" {
        return Err(StaleVersion);
    }
    let (next, result) = match (input.action.as_str(), input.publication.as_ref()) {
        ("approve", Some(p)) => (
            "approved",
            publish(&mut tx, id, admin, p, Some(&url)).await?,
        ),
        ("return", None) => ("returned", id),
        _ => return Err(ValidationFailed),
    };
    sqlx::query("UPDATE tool_submissions SET state=$2,reason=CASE WHEN $2='returned' THEN $3 END,version=version+1,updated_at=clock_timestamp() WHERE id=$1")
        .bind(id).bind(next).bind(input.reason.trim()).execute(&mut *tx).await?;
    decision(&mut tx, admin, req, id, version, next, &input.reason).await?;
    tx.commit().await?;
    Ok(data(result))
}
#[derive(sqlx::FromRow)]
pub(super) struct LockedTool {
    pub category: String,
    pub submission_id: Uuid,
    pub version: i64,
    pub listed: bool,
    pub audit_id: i64,
    pub name: String,
    pub url: String,
    author_id: i64,
}
impl LockedTool {
    pub fn independent(&self, admin: Admin) -> Result<()> {
        if self.author_id == admin.id() {
            return Err(Forbidden);
        }
        Ok(())
    }
}
pub(super) async fn lock(tx: &mut Tx, id: Uuid) -> Result<LockedTool> {
    sqlx::query_as("SELECT t.*,p.author_id FROM tools t JOIN tool_submissions p ON p.id=t.submission_id WHERE t.id=$1 FOR UPDATE OF t")
        .bind(id).fetch_optional(&mut **tx).await?.ok_or(NotFound)
}
pub(super) async fn unlist(tx: &mut Tx, id: Uuid) -> Result<()> {
    let result = sqlx::query(
        "UPDATE tools SET listed=false,featured_rank=NULL,version=version+1 WHERE id=$1 AND listed",
    )
    .bind(id)
    .execute(&mut **tx)
    .await?;
    if result.rows_affected() != 1 {
        return Err(Conflict);
    }
    Ok(())
}
#[utoipa::path(put,tag="tools",path="/api/v1/admin/tools/{id}",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=ToolDecision,responses((status=200,description="复核更新或下架，清除推荐位",body=Data<Uuid>)))]
pub(super) async fn edit_tool(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(input): Json<ToolDecision>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let admin = a.require_admin()?;
    let tool = lock(&mut tx, id).await?;
    let own = admin.id() == tool.author_id;
    if own {
        a.require_super()?;
        if !tool.listed {
            return Err(Forbidden);
        }
        crate::governance::may_post(&mut tx, admin.id()).await?;
    }
    if tool.version != input.version {
        return Err(StaleVersion);
    }
    check(&input.reason, 300)?;
    let action = match (input.action.as_str(), input.publication.as_ref()) {
        ("save", Some(p)) => {
            publish(&mut tx, tool.submission_id, admin, p, None).await?;
            if own {
                "self_updated"
            } else if tool.listed {
                "updated"
            } else {
                "restored"
            }
        }
        ("unlist", None) => {
            unlist(&mut tx, id).await?;
            "unlisted"
        }
        _ => return Err(ValidationFailed),
    };
    decision(
        &mut tx,
        admin,
        req,
        tool.submission_id,
        tool.version,
        action,
        &input.reason,
    )
    .await?;
    tx.commit().await?;
    Ok(data(id))
}
