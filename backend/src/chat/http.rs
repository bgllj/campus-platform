use super::*;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use utoipa::IntoParams;

async fn viewer(s: &Auth, h: &HeaderMap) -> Result<(Tx, i64)> {
    let who = authenticate(s, h, false).await?;
    let id = Identity {
        uid: who.actor.user_id(),
        session: who.session,
    };
    Ok((id.begin(s).await?, id.uid))
}
#[utoipa::path(get,tag="chat",path="/api/v1/rooms",security(("session"=[])),responses((status=200,description="本人有效群聊、未读和通知计数",body=Data<Index>)))]
pub(super) async fn rooms(State(s): State<Auth>, h: HeaderMap) -> Result<Json<Data<Index>>> {
    let (mut tx, uid) = viewer(&s, &h).await?;
    let value = index(&mut tx, uid).await?;
    tx.commit().await?;
    Ok(data(value))
}
#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(super) struct Cursor {
    before_seq: Option<i64>,
    after_seq: Option<i64>,
    limit: Option<i64>,
    membership_id: Option<Uuid>,
}
#[utoipa::path(get,tag="chat",path="/api/v1/rooms/{id}/messages",params(("id"=Uuid,Path),Cursor),security(("session"=[])),responses((status=200,description="当前成员期间的群消息，按序号升序",body=Data<History>)))]
pub(super) async fn messages(
    State(s): State<Auth>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(q): Query<Cursor>,
) -> Result<Json<Data<History>>> {
    let (mut tx, uid) = viewer(&s, &h).await?;
    let g = permit(&mut tx, uid, id, q.membership_id).await?;
    let value = history(
        &mut tx,
        id,
        &g,
        q.before_seq,
        q.after_seq,
        q.limit.unwrap_or(30),
    )
    .await?;
    tx.commit().await?;
    Ok(data(value))
}
async fn audit(
    tx: &mut Tx,
    req: RequestId,
    uid: i64,
    team: Uuid,
    action: &str,
    case: Option<i64>,
) -> Result<()> {
    sqlx::query("INSERT INTO audit_events(request_id,actor_id,resource_type,resource_id,resource_version,action,reason_code,case_id)
 SELECT $1,$2,'team',audit_id,version,$4,'CHAT_OPERATION',$5 FROM teams WHERE id=$3")
 .bind(req.0).bind(uid).bind(team).bind(action).bind(case).execute(&mut **tx).await?;
    Ok(())
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Announcement {
    body: String,
    version: i64,
}
#[utoipa::path(put,tag="chat",path="/api/v1/rooms/{id}/announcement",params(("id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=Announcement,responses((status=200,description="队长修改公告，空字符串清除",body=Data<Uuid>)))]
pub(super) async fn announcement(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Path(id): Path<Uuid>,
    Json(input): Json<Announcement>,
) -> Result<Json<Data<Uuid>>> {
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let body = input.body.trim();
    if !body.is_empty() {
        check(body, 500)?;
    }
    let uid = actor.user_id();
    let team:Uuid=sqlx::query_scalar("SELECT t.id FROM teams t JOIN chat_rooms r ON r.team_id=t.id WHERE r.id=$1 AND t.captain_id=$2 AND t.dissolved_at IS NULL FOR UPDATE OF t")
 .bind(id).bind(uid).fetch_optional(&mut *tx).await?.ok_or(Forbidden)?;
    let g = permit(&mut tx, uid, id, None).await?;
    if g.muted {
        return Err(Forbidden);
    }
    let result=sqlx::query("UPDATE chat_rooms SET announcement=nullif($2,''),announcement_version=announcement_version+1 WHERE id=$1 AND announcement_version=$3")
 .bind(id).bind(body).bind(input.version).execute(&mut *tx).await?;
    if result.rows_affected() != 1 {
        return Err(StaleVersion);
    }
    audit(&mut tx, req, uid, team, "chat.announcement", None).await?;
    tx.commit().await?;
    s.hub.team(team);
    Ok(data(id))
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Mute {
    minutes: i32,
    version: i64,
}
#[utoipa::path(put,tag="chat",path="/api/v1/teams/{id}/members/{member_id}/mute",params(("id"=Uuid,Path),("member_id"=Uuid,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=Mute,responses((status=200,description="队长禁言 1–10080 分钟，0 为解除",body=Data<Uuid>)))]
pub(super) async fn mute(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Path((team, mid)): Path<(Uuid, Uuid)>,
    Json(input): Json<Mute>,
) -> Result<Json<Data<Uuid>>> {
    if !(0..=10080).contains(&input.minutes) {
        return Err(ValidationFailed);
    }
    let (mut tx, actor, _) = writer(&s, &h).await?;
    let uid = actor.user_id();
    let version:i64=sqlx::query_scalar("SELECT version FROM teams WHERE id=$1 AND captain_id=$2 AND dissolved_at IS NULL FOR UPDATE")
 .bind(team).bind(uid).fetch_optional(&mut *tx).await?.ok_or(Forbidden)?;
    if version != input.version {
        return Err(StaleVersion);
    }
    let changed=sqlx::query("UPDATE team_memberships SET muted_until=CASE WHEN $4::int>0 THEN clock_timestamp()+$4::int*interval '1 minute' END
 WHERE team_id=$1 AND id=$2 AND user_id<>$3 AND ended_at IS NULL").bind(team).bind(mid).bind(uid).bind(input.minutes).execute(&mut *tx).await?;
    if changed.rows_affected() != 1 {
        return Err(NotFound);
    }
    sqlx::query("UPDATE teams SET version=version+1 WHERE id=$1")
        .bind(team)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        req,
        uid,
        team,
        if input.minutes == 0 {
            "chat.unmute"
        } else {
            "chat.mute"
        },
        None,
    )
    .await?;
    tx.commit().await?;
    s.hub.team(team);
    Ok(data(mid))
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Report {
    kind: String,
    membership_id: Uuid,
}
fn seal(s: &Auth, id: Uuid, mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    let key = aead::UnboundKey::new(&aead::AES_256_GCM, &s.evidence_key()).map_err(|_| Internal)?;
    let mut nonce = [0u8; 12];
    SystemRandom::new().fill(&mut nonce).map_err(|_| Internal)?;
    aead::LessSafeKey::new(key)
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(id.as_bytes()),
            &mut bytes,
        )
        .map_err(|_| Internal)?;
    let mut sealed = nonce.to_vec();
    sealed.extend(bytes);
    Ok(sealed)
}
#[utoipa::path(post,tag="chat",operation_id="report_chat_message",path="/api/v1/rooms/{id}/messages/{seq}/reports",params(("id"=Uuid,Path),("seq"=i64,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=Report,responses((status=200,description="按当前可见的单条消息留证",body=Data<Uuid>)))]
pub(super) async fn report(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(req): Extension<RequestId>,
    Path((id, n)): Path<(Uuid, i64)>,
    Json(input): Json<Report>,
) -> Result<Json<Data<Uuid>>> {
    if !matches!(input.kind.as_str(), "fraud" | "contact" | "abuse" | "other") {
        return Err(ValidationFailed);
    }
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.user_id();
    let g = permit(&mut tx, uid, id, Some(input.membership_id)).await?;
    let snapshot:Value=sqlx::query_scalar("SELECT jsonb_build_object('room_id',room_id,'seq',seq,'author_period',membership_id,'body',body,'sent_at',sent_at)
 FROM chat_messages WHERE room_id=$1 AND seq=$2 AND seq>$3 AND membership_id<>$4 AND hidden_at IS NULL AND sent_at>now()-interval '90 days' FOR SHARE")
 .bind(id).bind(n).bind(g.joined).bind(g.period).fetch_optional(&mut *tx).await?.ok_or(NotFound)?;
    let case = Uuid::new_v4();
    let evidence = seal(
        &s,
        case,
        serde_json::to_vec(&snapshot).map_err(|_| Internal)?,
    )?;
    let audit_id:i64=sqlx::query_scalar("INSERT INTO chat_reports(id,room_id,seq,reporter_id,kind,evidence) VALUES($1,$2,$3,$4,$5,$6)
 ON CONFLICT DO NOTHING RETURNING audit_id").bind(case).bind(id).bind(n).bind(uid).bind(input.kind).bind(evidence).fetch_optional(&mut *tx).await?.ok_or(Conflict)?;
    audit(&mut tx, req, uid, g.team, "chat.report", Some(audit_id)).await?;
    tx.commit().await?;
    Ok(data(case))
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct Case {
    id: Uuid,
    kind: String,
    outcome: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}
#[utoipa::path(get,tag="chat",path="/api/v1/me/chat-reports",security(("session"=[])),responses((status=200,description="本人最近 50 条消息举报进度，无证据正文",body=Data<Vec<Case>>)))]
pub(super) async fn cases(State(s): State<Auth>, h: HeaderMap) -> Result<Json<Data<Vec<Case>>>> {
    let (mut tx, uid) = viewer(&s, &h).await?;
    let rows=sqlx::query_as("SELECT id,kind,outcome,created_at FROM chat_reports WHERE reporter_id=$1 ORDER BY created_at DESC LIMIT 50")
 .bind(uid).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(data(rows))
}
