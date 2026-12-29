use super::*;
/// 公开讨论
#[utoipa::path(get,tag="teams",path="/api/v1/teams/{id}/comments",params(("id"=Uuid,Path),Thread),responses((status=200,description="公开讨论",body=Page<Comment>))) ]
pub(super) async fn comments(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(q): Query<Thread>,
) -> Result<Json<Page<Comment>>> {
    let uid = viewer(&s, &h).await?;
    let pg = Paging {
        page: q.page,
        page_size: q.page_size,
    };
    let (offset, limit) = pg.bounds()?;
    let mut tx = s.pool.begin().await?;
    sqlx::query("SELECT FROM teams WHERE id=$1 FOR SHARE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(NotFound)?;
    sqlx::query(
        "SELECT FROM team_catalogue WHERE id=$1 AND state NOT IN ('dissolved','removed','paused')",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(NotFound)?;
    let rows=sqlx::query_as("SELECT c.id,c.root_id,c.reply_to_id,c.created_at,c.pinned_at IS NOT NULL pinned,
 CASE WHEN c.state='visible' THEN u.nickname END nickname, CASE WHEN c.state='visible' THEN c.body END body,
 CASE WHEN c.state='visible' AND p.state='visible' THEN reply.nickname END replying_to,
 c.author_id=$2 AND c.state='visible' mine,
 (SELECT count(*) FROM comment_likes l WHERE l.comment_id=c.id) likes,
 EXISTS(SELECT FROM comment_likes l WHERE l.comment_id=c.id AND l.user_id=$2) liked,
 (SELECT count(*) FROM comments child WHERE child.root_id=c.id AND child.state='visible') replies
 FROM comments c JOIN users u ON u.id=c.author_id LEFT JOIN comments p ON p.id=c.reply_to_id LEFT JOIN users reply ON reply.id=p.author_id
 WHERE c.team_id=$1 AND c.root_id IS NOT DISTINCT FROM $3 AND (c.root_id IS NULL OR c.state='visible')
 ORDER BY c.pinned_at DESC NULLS LAST,c.created_at DESC,c.id DESC OFFSET $4 LIMIT $5")
 .bind(id).bind(uid).bind(q.root_id).bind(offset).bind(limit).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(pg.page(rows))
}
/// 发表或回复
#[utoipa::path(post,tag="teams",path="/api/v1/teams/{id}/comments",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),request_body=PublishComment,security(("session"=[])),responses((status=200,description="发表或回复",body=Data<Uuid>))) ]
pub(super) async fn comment(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(v): Json<PublishComment>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    crate::governance::may_post(&mut tx, a.user_id()).await?;
    let uid = a.user_id();
    let (cid, new) = claim(&mut tx, &h, uid, "comment", (id, &v)).await?;
    if !new {
        return Ok(data(cid));
    }
    check(&v.body, 1000)?;
    lock(&mut tx, id, uid).await?.public()?;
    let root: Option<Uuid> = if let Some(reply) = v.reply_to {
        Some(sqlx::query_scalar("SELECT coalesce(root_id,id) FROM comments WHERE team_id=$1 AND id=$2 AND state='visible'")
 .bind(id).bind(reply).fetch_optional(&mut *tx).await?.ok_or(NotFound)?)
    } else {
        None
    };
    sqlx::query("INSERT INTO comments(id,team_id,author_id,root_id,reply_to_id,body) VALUES($1,$2,$3,$4,$5,$6)")
 .bind(cid).bind(id).bind(uid).bind(root).bind(v.reply_to).bind(v.body.trim()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(data(cid))
}
enum Action {
    Delete,
    Pin(bool),
    Like(bool),
}
async fn change(s: Auth, h: HeaderMap, id: Uuid, action: Action) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.user_id();
    let team: Uuid = sqlx::query_scalar("SELECT team_id FROM comments WHERE id=$1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(NotFound)?;
    let t = lock(&mut tx, team, uid).await?;
    t.public()?;
    let (author, root): (i64, Option<Uuid>) =
        sqlx::query_as("SELECT author_id,root_id FROM comments WHERE id=$1 AND state='visible'")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(NotFound)?;
    match action {
        Action::Delete => {
            a.require_owner(author)?;
            hide(&mut tx, id, "deleted").await?;
        }
        Action::Pin(value) => {
            t.captain(uid)?;
            if root.is_some() {
                return Err(ValidationFailed);
            }
            sqlx::query("UPDATE comments SET pinned_at=CASE WHEN $2 THEN coalesce(pinned_at,clock_timestamp()) END WHERE id=$1")
 .bind(id).bind(value).execute(&mut *tx).await?;
        }
        Action::Like(value) => {
            let sql = if value {
                "INSERT INTO comment_likes(comment_id,user_id) VALUES($1,$2) ON CONFLICT DO NOTHING"
            } else {
                "DELETE FROM comment_likes WHERE comment_id=$1 AND user_id=$2"
            };
            sqlx::query(sql)
                .bind(id)
                .bind(uid)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(data(id))
}
pub(super) async fn hide(tx: &mut Tx, id: Uuid, state: &str) -> Result<()> {
    sqlx::query(
        "UPDATE comments SET state=$2,pinned_at=NULL WHERE id=$1 AND state='visible' RETURNING id",
    )
    .bind(id)
    .bind(state)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StaleVersion)?;
    sqlx::query("DELETE FROM comment_likes WHERE comment_id=$1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
/// 删除本人评论
#[utoipa::path(delete,tag="teams",path="/api/v1/comments/{id}",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),responses((status=200,description="删除本人评论",body=Data<Uuid>))) ]
pub(super) async fn erase(State(s): State<Auth>, h: HeaderMap, Path(id): Path<Uuid>) -> Saved {
    change(s, h, id, Action::Delete).await
}
/// 置顶或解除置顶
#[utoipa::path(put,tag="teams",path="/api/v1/comments/{id}/pin",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),request_body=Pin,security(("session"=[])),responses((status=200,description="置顶或解除置顶",body=Data<Uuid>))) ]
pub(super) async fn pin(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(v): Json<Pin>,
) -> Saved {
    change(s, h, id, Action::Pin(v.pinned)).await
}
/// 点赞
#[utoipa::path(put,tag="teams",path="/api/v1/comments/{id}/like",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),responses((status=200,description="点赞",body=Data<Uuid>))) ]
pub(super) async fn like(State(s): State<Auth>, h: HeaderMap, Path(id): Path<Uuid>) -> Saved {
    change(s, h, id, Action::Like(true)).await
}
/// 取消点赞
#[utoipa::path(delete,tag="teams",path="/api/v1/comments/{id}/like",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),responses((status=200,description="取消点赞",body=Data<Uuid>))) ]
pub(super) async fn unlike(State(s): State<Auth>, h: HeaderMap, Path(id): Path<Uuid>) -> Saved {
    change(s, h, id, Action::Like(false)).await
}
