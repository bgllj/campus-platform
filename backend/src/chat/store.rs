use super::*;
#[derive(Clone, Copy)]
pub(super) struct Identity {
    pub uid: i64,
    pub session: i64,
}
impl Identity {
    // All revocations take an exclusive row lock. Keep these shared locks through each
    // bounded socket write, including replay. Never retain a connection while idle.
    pub async fn begin(self, s: &Auth) -> Result<Tx> {
        let mut tx = s.pool.begin().await?;
        sqlx::query("SELECT 1 FROM sessions s JOIN users u ON u.id=s.user_id
         WHERE s.id=$1 AND s.user_id=$2 AND u.status='active' AND s.revoked_at IS NULL
         AND s.expires_at>clock_timestamp() AND s.last_seen_at>clock_timestamp()-interval '30 minutes'
         FOR SHARE OF u,s").bind(self.session).bind(self.uid).fetch_optional(&mut *tx).await?.ok_or(Unauthenticated)?;
        Ok(tx)
    }
}
#[derive(sqlx::FromRow, Serialize, ToSchema)]
pub(super) struct Room {
    pub id: Uuid,
    pub team_id: Uuid,
    pub membership_id: Uuid,
    title: String,
    captain: bool,
    member_count: i32,
    version: i64,
    announcement: Option<String>,
    announcement_version: i64,
    join_seq: String,
    last_read_seq: String,
    pub last_seq: String,
    unread: i64,
    #[serde(with = "time::serde::rfc3339::option")]
    muted_until: Option<OffsetDateTime>,
}
#[derive(Serialize, ToSchema)]
pub(super) struct Index {
    pub rooms: Vec<Room>,
    pub notifications: i64,
}
pub(super) async fn index(tx: &mut Tx, uid: i64) -> Result<Index> {
    let rooms=sqlx::query_as("SELECT r.id,r.team_id,m.id AS membership_id,c.title,c.version,c.captain_id=$1 AS captain,
 c.member_count::int4 member_count,r.announcement,r.announcement_version,
 m.join_seq::text,m.last_read_seq::text,r.last_seq::text,
 greatest(CASE WHEN m.muted_until>now() THEN m.muted_until END,
 (SELECT max(expires_at) FROM sanctions WHERE subject_id=$1 AND revoked_at IS NULL AND expires_at>now())) AS muted_until,
 (SELECT count(*) FROM chat_messages x WHERE x.room_id=r.id AND x.seq>m.last_read_seq
 AND x.membership_id<>m.id AND x.hidden_at IS NULL AND x.sent_at>now()-interval '90 days') AS unread
 FROM team_memberships m JOIN chat_rooms r ON r.team_id=m.team_id JOIN team_catalogue c ON c.id=m.team_id
 WHERE m.user_id=$1 AND m.ended_at IS NULL AND r.archived_at IS NULL
 ORDER BY (SELECT sent_at FROM chat_messages WHERE room_id=r.id AND seq=r.last_seq) DESC NULLS LAST,m.joined_at DESC
 FOR SHARE OF m").bind(uid).fetch_all(&mut **tx).await?;
    let notifications = sqlx::query_scalar(
        "SELECT count(*) FROM notifications WHERE recipient_id=$1 AND read_at IS NULL",
    )
    .bind(uid)
    .fetch_one(&mut **tx)
    .await?;
    Ok(Index {
        rooms,
        notifications,
    })
}
#[derive(sqlx::FromRow)]
pub(super) struct Grant {
    pub period: Uuid,
    pub team: Uuid,
    pub joined: i64,
    pub high: i64,
    pub muted: bool,
}
pub(super) async fn permit(
    tx: &mut Tx,
    uid: i64,
    room: Uuid,
    period: Option<Uuid>,
) -> Result<Grant> {
    sqlx::query_as(
        "SELECT m.id AS period,r.team_id AS team,m.join_seq AS joined,r.last_seq AS high,
 (coalesce(m.muted_until>clock_timestamp(),false) OR EXISTS
 (SELECT FROM sanctions WHERE subject_id=$2 AND revoked_at IS NULL AND expires_at>clock_timestamp())) AS muted
 FROM chat_rooms r JOIN team_memberships m ON m.team_id=r.team_id
 WHERE r.id=$1 AND m.user_id=$2 AND m.ended_at IS NULL AND r.archived_at IS NULL
 AND ($3::uuid IS NULL OR m.id=$3) FOR SHARE OF m",
    )
    .bind(room)
    .bind(uid)
    .bind(period)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Forbidden)
}
#[derive(Serialize, ToSchema)]
pub(super) struct Author {
    id: Uuid,
    nickname: String,
}
#[derive(Serialize, ToSchema)]
pub(super) struct Quote {
    nickname: String,
    body: String,
}
#[derive(Serialize, ToSchema)]
pub(super) struct Entry {
    pub seq: String,
    author: Option<Author>,
    body: Option<String>,
    client_id: Option<Uuid>,
    quote_seq: Option<String>,
    quote: Option<Quote>,
    #[serde(with = "time::serde::rfc3339")]
    sent_at: OffsetDateTime,
}
#[derive(sqlx::FromRow)]
struct Record {
    seq: i64,
    public_id: Uuid,
    nickname: String,
    body: String,
    hidden: bool,
    client_id: Option<Uuid>,
    quote_seq: Option<i64>,
    quoted: Option<String>,
    quoted_by: Option<String>,
    sent_at: OffsetDateTime,
}
impl From<Record> for Entry {
    fn from(m: Record) -> Self {
        let visible = !m.hidden;
        Self {
            seq: m.seq.to_string(),
            author: visible.then_some(Author {
                id: m.public_id,
                nickname: m.nickname,
            }),
            body: visible.then_some(m.body),
            client_id: m.client_id,
            quote_seq: if visible {
                m.quote_seq.map(|v| v.to_string())
            } else {
                None
            },
            quote: if visible {
                m.quoted
                    .zip(m.quoted_by)
                    .map(|(body, nickname)| Quote { body, nickname })
            } else {
                None
            },
            sent_at: m.sent_at,
        }
    }
}
#[derive(Serialize, ToSchema)]
pub(super) struct History {
    pub membership_id: Uuid,
    pub high: String,
    pub items: Vec<Entry>,
    pub more: bool,
}
pub(super) async fn history(
    tx: &mut Tx,
    r: Uuid,
    g: &Grant,
    before: Option<i64>,
    after: Option<i64>,
    limit: i64,
) -> Result<History> {
    if !(1..=50).contains(&limit)
        || (before.is_some() && after.is_some())
        || before.is_some_and(|n| n <= 0)
        || after.is_some_and(|n| n < 0 || n > g.high)
    {
        return Err(BadRequest);
    }
    let mut rows:Vec<Record>=sqlx::query_as("SELECT x.seq,u.public_id,u.nickname,x.body,x.hidden_at IS NOT NULL AS hidden,
 CASE WHEN x.membership_id=$5 THEN x.client_id END client_id,x.quote_seq,x.sent_at,
 left(q.body,100) quoted,qu.nickname quoted_by
 FROM chat_messages x JOIN team_memberships m ON m.id=x.membership_id JOIN users u ON u.id=m.user_id
 LEFT JOIN chat_messages q ON q.room_id=x.room_id AND x.quote_seq=q.seq AND q.seq>$2 AND q.hidden_at IS NULL AND q.sent_at>now()-interval '90 days'
 LEFT JOIN team_memberships qm ON qm.id=q.membership_id LEFT JOIN users qu ON qu.id=qm.user_id
 WHERE x.room_id=$1 AND x.seq>greatest($2,coalesce($3::bigint,0)) AND x.seq<=$4 AND x.sent_at>now()-interval '90 days'
 ORDER BY CASE WHEN $3 IS NOT NULL THEN x.seq END ASC,x.seq DESC LIMIT $6")
 .bind(r).bind(g.joined).bind(after).bind(g.high.min(before.map_or(g.high,|v|v-1))).bind(g.period).bind(limit+1).fetch_all(&mut **tx).await?;
    let more = rows.len() > limit as usize;
    rows.truncate(limit as usize);
    if after.is_none() {
        rows.reverse();
    }
    Ok(History {
        membership_id: g.period,
        high: g.high.to_string(),
        items: rows.into_iter().map(Into::into).collect(),
        more,
    })
}
pub(super) struct Sent {
    pub seq: i64,
    pub time: OffsetDateTime,
    pub fresh: bool,
}
pub(super) async fn persist(
    tx: &mut Tx,
    r: Uuid,
    g: &Grant,
    client: Uuid,
    body: &str,
    quote: Option<i64>,
) -> Result<Sent> {
    check(body, 1000)?;
    if let Some((seq,at,same))=sqlx::query_as::<_,(i64,OffsetDateTime,bool)>("SELECT seq,sent_at,body=$3 AND quote_seq IS NOT DISTINCT FROM $4 AS same FROM chat_messages
 WHERE membership_id=$1 AND client_id=$2").bind(g.period).bind(client).bind(body).bind(quote).fetch_optional(&mut **tx).await?{
    if !same{return Err(KeyReused);}
    return Ok(Sent{seq,time:at,fresh:false});
 }
    if let Some(n) = quote {
        sqlx::query("SELECT FROM chat_messages WHERE room_id=$1 AND seq=$2 AND seq>$3 AND hidden_at IS NULL AND sent_at>now()-interval '90 days' FOR SHARE")
    .bind(r).bind(n).bind(g.joined).fetch_optional(&mut **tx).await?.ok_or(ValidationFailed)?;
    }
    let seq=sqlx::query_scalar("UPDATE chat_rooms SET last_seq=last_seq+1 WHERE id=$1 AND archived_at IS NULL RETURNING last_seq").bind(r).fetch_one(&mut **tx).await?;
    let time=sqlx::query_scalar("INSERT INTO chat_messages(room_id,team_id,membership_id,seq,client_id,body,quote_seq) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING sent_at")
 .bind(r).bind(g.team).bind(g.period).bind(seq).bind(client).bind(body).bind(quote).fetch_one(&mut **tx).await?;
    Ok(Sent {
        seq,
        time,
        fresh: true,
    })
}
