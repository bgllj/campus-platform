use super::*;
use axum::{
    body::Body,
    http::header,
    response::{IntoResponse, Response},
};
use futures_util::stream;
use sqlx::types::Json as DbJson;
use tokio::sync::{Semaphore, SemaphorePermit};

#[utoipa::path(get,path="/api/v1/activities/{id}/registration",security(("session"=[])),params(("id"=Uuid,Path)),responses((status=200,description="仅本人站内报名回执，无报名时提交时间为空",body=ReceiptResponse),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse),(status=404,description="活动不可用",body=ErrorResponse)))]
pub(super) async fn receipt(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<ReceiptResponse>> {
    let who = authenticate(&s, &h, false).await?;
    let submitted_at = sqlx::query_scalar::<_, Option<OffsetDateTime>>(
        "SELECT r.submitted_at FROM activities a LEFT JOIN activity_registrations r
    ON a.id=r.activity_id AND r.user_id=$2 AND a.ends_at+interval '90 days'>now()
    WHERE a.public_id=$1 AND a.mode='form' AND a.published",
    )
    .bind(id)
    .bind(who.actor.user_id())
    .fetch_optional(&s.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(ReceiptResponse {
        data: Receipt { submitted_at },
    }))
}
#[utoipa::path(post,path="/api/v1/activities/{id}/registration",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Submission,responses((status=200,description="按题目次序提交，每题使用字符串数组，空数组表示跳过选填题",body=ReceiptResponse),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse),(status=404,description="活动不可用",body=ErrorResponse),(status=409,description="版本、状态或重复提交冲突",body=ErrorResponse),(status=422,description="内容无效",body=ErrorResponse)))]
pub(super) async fn submit(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<Submission>,
) -> Result<Json<ReceiptResponse>> {
    let (mut tx, actor, name) = writer(&s, &h).await?;
    let row = locked(&mut tx, id).await?;
    if !row.activity.published {
        return Err(ApiError::NotFound);
    }
    if row.activity.version != input.version || row.activity.mode != "form" {
        return Err(ApiError::Conflict);
    }
    row.activity.accepts(&input)?;
    // The statement begins after the row lock is acquired. A queued request cannot use its earlier transaction time.
    let submitted_at=sqlx::query_scalar::<_,OffsetDateTime>("INSERT INTO activity_registrations(activity_id,user_id,nickname,answers,submitted_at)
    SELECT id,$2,$3,$4,statement_timestamp() FROM activities WHERE id=$1 AND published AND mode='form'
    AND signup_start<=statement_timestamp() AND statement_timestamp()<signup_end
    ON CONFLICT(activity_id,user_id) DO NOTHING RETURNING submitted_at")
   .bind(row.id).bind(actor.user_id()).bind(name).bind(DbJson(input.answers)).fetch_optional(&mut *tx).await?.ok_or(ApiError::Conflict)?;
    if !row.locked {
        sqlx::query("UPDATE activities SET locked=true WHERE id=$1")
            .bind(row.id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(ReceiptResponse {
        data: Receipt {
            submitted_at: Some(submitted_at),
        },
    }))
}

fn cell(value: &str) -> String {
    let stripped = value.trim_start_matches(|c: char| {
        c.is_whitespace() || c.is_control() || c == '\u{feff}' || c == '\u{200b}'
    });
    let prefix = if stripped.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
        || value.starts_with(['\t', '\r', '\n'])
    {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", value.replace('"', "\"\""))
}
fn line(columns: impl Iterator<Item = String>) -> String {
    columns.map(|v| cell(&v)).collect::<Vec<_>>().join(",") + "\r\n"
}
static EXPORT: Semaphore = Semaphore::const_new(1);
struct Cursor {
    pool: PgPool,
    activity: i64,
    after: i64,
    through: i64,
    head: Option<String>,
    _permit: SemaphorePermit<'static>,
}
#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    nickname: String,
    submitted: String,
    answers: DbJson<Vec<Vec<String>>>,
}
async fn chunk(mut cursor: Cursor) -> std::result::Result<Option<(String, Cursor)>, sqlx::Error> {
    if let Some(head) = cursor.head.take() {
        return Ok(Some((head, cursor)));
    }
    if cursor.after >= cursor.through {
        return Ok(None);
    }
    let rows=sqlx::query_as::<_,Row>("SELECT id,nickname,to_char(submitted_at AT TIME ZONE 'Asia/Shanghai','YYYY-MM-DD HH24:MI:SS') AS submitted,answers
    FROM activity_registrations WHERE activity_id=$1 AND id>$2 AND id<=$3 ORDER BY id LIMIT 100")
   .bind(cursor.activity).bind(cursor.after).bind(cursor.through).fetch_all(&cursor.pool).await?;
    if rows.is_empty() {
        return Err(sqlx::Error::RowNotFound);
    }
    let mut text = String::new();
    for row in rows {
        cursor.after = row.id;
        text += &line(
            [row.nickname, row.submitted]
                .into_iter()
                .chain(row.answers.iter().map(|a| a.join("、"))),
        );
    }
    Ok(Some((text, cursor)))
}

#[utoipa::path(post,path="/api/v1/admin/activities/{id}/export",security(("session"=[])),params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),responses((status=200,description="导出站内报名 CSV，UTF-8 BOM，含列名，记录审计",body=String,content_type="text/csv"),(status=401,description="请先登录",body=ErrorResponse),(status=403,description="权限或安全校验未通过",body=ErrorResponse),(status=404,description="活动不可用",body=ErrorResponse),(status=409,description="版本、状态或重复提交冲突",body=ErrorResponse),(status=422,description="内容无效",body=ErrorResponse),(status=429,description="导出繁忙",body=ErrorResponse)))]
pub(super) async fn export(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let (mut tx, admin) = admin_write(&s, &h).await?;
    let permit = EXPORT.try_acquire().map_err(|_| ApiError::RateLimited)?;
    let row = locked(&mut tx, id).await?;
    if row.activity.mode != "form" {
        return Err(ApiError::Conflict);
    }
    let through = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE((SELECT max(id) FROM activity_registrations WHERE activity_id=$1),0)
   FROM activities WHERE id=$1 AND ends_at+interval '90 days'>clock_timestamp()",
    )
    .bind(row.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::Conflict)?;
    record(
        &mut tx,
        admin,
        req,
        "activity.export",
        row.id,
        row.activity.version,
    )
    .await?;
    tx.commit().await?;
    let head = "\u{feff}".to_owned()
        + &line(
            ["昵称".to_string(), "提交时间（北京时间）".to_string()]
                .into_iter()
                .chain(row.activity.questions.into_iter().map(|q| q.label)),
        );
    let cursor = Cursor {
        pool: s.pool.clone(),
        activity: row.id,
        after: 0,
        through,
        head: Some(head),
        _permit: permit,
    };
    let body = Body::from_stream(stream::try_unfold(cursor, chunk));
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"registrations-{id}.csv\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        body,
    )
        .into_response())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_escapes_quotes_and_formulas() {
        assert_eq!(cell("a,\"b\"\n"), "\"a,\"\"b\"\"\n\"");
        for value in ["=A1", " -1", "\t@abc", "+abc", "＝1", "\u{feff}=A1"] {
            assert!(cell(value).starts_with("\"'"))
        }
    }
}
