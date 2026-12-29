use super::*;
/// 本人通知
#[utoipa::path(get,tag="teams",path="/api/v1/notifications",params(Inbox),security(("session"=[])),responses((status=200,description="本人通知",body=Page<Notification>))) ]
pub(super) async fn notifications(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(q): Query<Inbox>,
) -> Result<Json<Page<Notification>>> {
    let uid = user(&s, &h).await?;
    let rows=sqlx::query_as("SELECT n.id,n.kind,n.team_id,CASE WHEN c.removed THEN '已下架招募' ELSE c.title END title,n.created_at,n.read_at IS NOT NULL seen
 FROM notifications n JOIN team_catalogue c ON c.id=n.team_id WHERE n.recipient_id=$1 AND
 ($2::uuid IS NULL OR (n.created_at,n.id)<(SELECT created_at,id FROM notifications WHERE id=$2 AND recipient_id=$1))
 ORDER BY n.created_at DESC,n.id DESC LIMIT 13")
 .bind(uid).bind(q.before).fetch_all(&s.pool).await?;
    Ok(Paging::default().page(rows))
}
/// 标记已读
#[utoipa::path(put,tag="teams",path="/api/v1/notifications/{id}/read",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),responses((status=200,description="标记已读",body=Data<Uuid>))) ]
pub(super) async fn read(State(s): State<Auth>, h: HeaderMap, Path(id): Path<Uuid>) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    sqlx::query("UPDATE notifications SET read_at=coalesce(read_at,now()) WHERE recipient_id=$1 AND id=$2 RETURNING id")
 .bind(a.user_id()).bind(id).fetch_optional(&mut *tx).await?.ok_or(NotFound)?;
    tx.commit().await?;
    s.hub.notice(a.user_id());
    Ok(data(id))
}
