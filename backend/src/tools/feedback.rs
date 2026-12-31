use super::*;

#[utoipa::path(post,tag="tools",path="/api/v1/tools/{id}/feedback",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),request_body=ToolProblem,responses((status=200,description="冻结本人所见版本的名称和地址，返回反馈编号",body=Data<Uuid>)))]
pub(super) async fn report_tool(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<ToolProblem>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    check(&input.problem, 300)?;
    let (case, fresh) = claim(&mut tx, &h, a.user_id(), "tool.feedback", (id, &input)).await?;
    if fresh {
        let tool = review::lock(&mut tx, id).await?;
        if !tool.listed {
            return Err(NotFound);
        }
        modules::require_enabled(&mut tx, &tool.category).await?;
        if tool.version != input.version {
            return Err(StaleVersion);
        }
        sqlx::query(
            "INSERT INTO tool_feedback(id,tool_id,version,reporter_id,name,url,problem)
           VALUES($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(case)
        .bind(id)
        .bind(tool.version)
        .bind(a.user_id())
        .bind(tool.name)
        .bind(tool.url)
        .bind(input.problem.trim())
        .execute(&mut *tx)
        .await
        .map_err(constraint)?;
    }
    tx.commit().await?;
    Ok(data(case))
}
#[utoipa::path(get,tag="tools",path="/api/v1/me/tool-feedback",security(("session"=[])),params(Paging),responses((status=200,description="本人的工具反馈进度，无历史外链",body=Page<ToolReceipt>)))]
pub(super) async fn my_tool_feedback(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<ToolReceipt>>> {
    let uid = authenticate(&s, &h, false).await?.actor.user_id();
    let (offset, limit) = pg.bounds()?;
    let rows = sqlx::query_as(
        "SELECT id,name,created_at,outcome FROM tool_feedback WHERE reporter_id=$1
        ORDER BY created_at DESC,id OFFSET $2 LIMIT $3",
    )
    .bind(uid)
    .bind(offset)
    .bind(limit)
    .fetch_all(&s.pool)
    .await?;
    Ok(pg.page(rows))
}
#[utoipa::path(get,tag="tools",path="/api/v1/admin/tool-feedback",security(("session"=[])),params(Paging),responses((status=200,description="工具失效反馈对比当时和当前版本",body=Page<ToolIssue>)))]
pub(super) async fn tool_issues(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<ToolIssue>>> {
    let uid = reviewer(&s, &h).await?;
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as("SELECT f.*,t.url AS current_url,t.version AS current_version,t.listed
        FROM tool_feedback f JOIN tools t ON t.id=f.tool_id JOIN tool_submissions p ON p.id=t.submission_id
        WHERE f.resolved_at IS NULL AND f.reporter_id<>$1 AND p.author_id<>$1
        ORDER BY f.created_at,f.id OFFSET $2 LIMIT $3")
        .bind(uid).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}
#[utoipa::path(post,tag="tools",path="/api/v1/admin/tool-feedback/{id}/resolution",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=ToolResolution,responses((status=200,description="反馈结案，只有原版本可以同时下架",body=Data<Uuid>)))]
pub(super) async fn resolve_tool_issue(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(input): Json<ToolResolution>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let admin = a.require_admin()?;
    check(&input.outcome, 300)?;
    let target: Uuid = sqlx::query_scalar("SELECT tool_id FROM tool_feedback WHERE id=$1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(NotFound)?;
    let tool = review::lock(&mut tx, target).await?;
    tool.independent(admin)?;
    let (version, reporter, case): (i64, i64, i64) = sqlx::query_as(
        "SELECT version,reporter_id,audit_id FROM tool_feedback
        WHERE id=$1 AND resolved_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Conflict)?;
    if reporter == admin.id() {
        return Err(Forbidden);
    }
    if tool.version != input.version {
        return Err(StaleVersion);
    }
    let action = match input.action.as_str() {
        "resolve" => "tool.resolve",
        "unlist" => {
            if version != tool.version {
                return Err(StaleVersion);
            }
            review::unlist(&mut tx, target).await?;
            "tool.resolve_unlist"
        }
        _ => return Err(ValidationFailed),
    };
    sqlx::query("UPDATE tool_feedback SET outcome=$2,resolved_at=clock_timestamp(),resolved_by=$3 WHERE id=$1")
        .bind(id).bind(input.outcome.trim()).bind(admin.id()).execute(&mut *tx).await?;
    audit::append(
        &mut tx,
        admin,
        AuditEvent {
            request_id: req.0,
            action,
            resource_type: "tool",
            resource_id: tool.audit_id,
            resource_version: Some(tool.version),
            case_id: Some(case),
            reason_code: "TOOL_FEEDBACK",
        },
    )
    .await?;
    tx.commit().await?;
    Ok(data(id))
}
