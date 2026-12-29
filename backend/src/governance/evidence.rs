use super::*;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Purpose {
    version: i64,
    purpose: String,
}
#[derive(Deserialize, Serialize, ToSchema)]
pub(super) struct Snapshot {
    body: String,
    sent_at: String,
}

#[utoipa::path(post,operation_id="case_evidence",tag="governance",path="/api/v1/admin/reports/{id}/evidence-access",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Purpose,responses((status=200,description="记入审计后仅返回所举报的一条消息和时间",body=Data<Snapshot>)))]
pub(super) async fn access(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Purpose>,
) -> Result<Json<Data<Snapshot>>> {
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let a = actor.require_admin()?;
    let code = match v.purpose.as_str() {
        "verify" => "VERIFY_VIOLATION",
        "risk" => "ASSESS_RISK",
        _ => return Err(ValidationFailed),
    };
    let f = locked(&mut tx, id, a, v.version).await?;
    f.assigned(a)?;
    if f.topic != "message" || f.overdue {
        return Err(Forbidden);
    }
    s.chat_rate(format!("evidence:{}", a.id()), 20, 60)?;
    let bytes=sqlx::query_scalar::<_,Vec<u8>>("SELECT evidence FROM chat_reports WHERE id=$1 AND resolved_at IS NULL AND review_due_at>clock_timestamp() AND evidence IS NOT NULL FOR SHARE")
 .bind(id).fetch_optional(&mut *tx).await?.ok_or(Forbidden)?;
    let plain = crate::evidence_store::open(&s.evidence_key(), id, bytes)?;
    let snapshot = serde_json::from_slice(&plain).map_err(|_| Unavailable)?;
    log(&mut tx, r, a, &f, "case.evidence", code).await?;
    tx.commit().await?;
    Ok(data(snapshot))
}

#[utoipa::path(post,operation_id="renew_evidence",tag="governance",path="/api/v1/admin/reports/{id}/review",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Purpose,responses((status=200,description="到期未结的消息案件复核，延长 30 天并记录理由码",body=Data<Uuid>)))]
pub(super) async fn review(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(v): Json<Purpose>,
) -> Saved {
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let a = actor.require_admin()?;
    let code = match v.purpose.as_str() {
        "pending" => "PENDING_VERIFICATION",
        "appeal" => "APPEAL_REVIEW",
        _ => return Err(ValidationFailed),
    };
    let f = locked(&mut tx, id, a, v.version).await?;
    f.assigned(a)?;
    if !f.overdue {
        return Err(Conflict);
    }
    sqlx::query("UPDATE chat_reports SET review_due_at=clock_timestamp()+interval '30 days' WHERE id=$1 AND resolved_at IS NULL RETURNING id")
 .bind(id).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    sqlx::query(
        "UPDATE case_files SET version=version+1,assigned_at=clock_timestamp() WHERE id=$1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    log(&mut tx, r, a, &f, "case.review", code).await?;
    tx.commit().await?;
    Ok(data(id))
}
