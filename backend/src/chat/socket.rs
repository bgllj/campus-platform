use super::hub::{Lease, Wake};
use super::*;
use axum::{
    extract::{
        OriginalUri,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    http::header,
    response::Response,
};
use std::collections::HashMap;
use time::format_description::well_known::Rfc3339;
use tokio::time::{Duration, Instant, interval_at, timeout};

const HEARTBEAT: Duration = Duration::from_secs(25);
const FRAME: usize = 8192;

#[utoipa::path(get,tag="chat",path="/api/v1/ws",security(("session"=[])),params(("Origin"=String,Header),("Sec-WebSocket-Protocol"=String,Header)),responses((status=101,description="campus.v1，5 秒内以 auth 帧提交会话 CSRF"),(status=400,description="升级请求无效"),(status=429,description="连接数超限")))]
pub(super) async fn upgrade(
    State(s): State<Auth>,
    OriginalUri(uri): OriginalUri,
    h: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response> {
    let mut origins = h.get_all(header::ORIGIN).iter();
    if uri.query().is_some()
        || origins.next().map(|v| v.as_bytes()) != Some(s.origin().as_bytes())
        || origins.next().is_some()
    {
        return Err(Forbidden);
    }
    let ws = ws
        .protocols(["campus.v1"])
        .max_frame_size(FRAME)
        .max_message_size(FRAME)
        .write_buffer_size(0)
        .max_write_buffer_size(16384);
    if ws.selected_protocol().is_none() {
        return Err(BadRequest);
    }
    let auth = authenticate(&s, &h, false).await?;
    let id = Identity {
        uid: auth.actor.user_id(),
        session: auth.session,
    };
    s.chat_rate(format!("open:{}", id.uid), 30, 60)?;
    let lease = s.hub.acquire(id.uid)?;
    Ok(ws.on_upgrade(move |socket| async move {
        let mut conn = Connection {
            s,
            id,
            lease,
            socket,
            rooms: HashMap::new(),
            subs: HashMap::new(),
            notices: 0,
        };
        let code = match conn.run(h).await {
            Ok(()) => return,
            Err(Unauthenticated) => {
                let _ = conn.write(json!({"type":"session.revoked"})).await;
                4401
            }
            Err(Forbidden) => 4403,
            Err(BadRequest) => 1008,
            Err(BodyTooLarge) => 1009,
            Err(_) => 1013,
        };
        let _ = conn
            .frame(Message::Close(Some(CloseFrame {
                code,
                reason: "".into(),
            })))
            .await;
    }))
}

struct Connection {
    s: Auth,
    id: Identity,
    lease: Lease,
    socket: WebSocket,
    rooms: HashMap<Uuid, Uuid>,
    subs: HashMap<Uuid, (Uuid, i64)>,
    notices: i64,
}

fn number(v: &Value) -> Result<i64> {
    v.as_str()
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse().ok())
        .ok_or(BadRequest)
}
fn uuid(v: &Value) -> Result<Uuid> {
    v.as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(BadRequest)
}
fn request(v: &Value) -> Result<&str> {
    v["request_id"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 64
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .ok_or(BadRequest)
}
fn error_code(e: ApiError) -> &'static str {
    match e {
        Forbidden | NotFound => "NOT_MEMBER",
        UnsafeContent => "CONTENT_BLOCKED",
        ValidationFailed => "INVALID_QUOTE",
        RateLimited => "RATE_LIMITED",
        KeyReused => "KEY_REUSED",
        Conflict => "MUTED",
        _ => "INVALID_COMMAND",
    }
}

impl Connection {
    async fn frame(&mut self, frame: Message) -> Result<()> {
        timeout(Duration::from_millis(300), self.socket.send(frame))
            .await
            .map_err(|_| Unavailable)?
            .map_err(|_| Unavailable)
    }
    async fn write(&mut self, value: Value) -> Result<()> {
        self.frame(Message::Text(value.to_string().into())).await
    }
    async fn handshake(&mut self, mut h: HeaderMap) -> Result<()> {
        self.write(json!({"type":"hello","heartbeat_ms":25000,"max_bytes":FRAME,"max_text":1000}))
            .await?;
        let Ok(Some(Ok(Message::Text(text)))) =
            timeout(Duration::from_secs(5), self.socket.recv()).await
        else {
            return Err(Unauthenticated);
        };
        let v: Value = serde_json::from_str(&text).map_err(|_| BadRequest)?;
        if v["type"] != "auth" {
            return Err(Unauthenticated);
        }
        let req = request(&v)?;
        let csrf = v["csrf_token"].as_str().ok_or(Unauthenticated)?;
        h.insert("x-csrf-token", csrf.parse().map_err(|_| Unauthenticated)?);
        let who = authenticate(&self.s, &h, true).await?;
        if who.session != self.id.session {
            return Err(Unauthenticated);
        }
        self.reconcile(false, false).await?;
        self.write(json!({"type":"ready","request_id":req})).await
    }
    async fn run(&mut self, h: HeaderMap) -> Result<()> {
        self.handshake(h).await?;
        let mut timer = interval_at(Instant::now() + HEARTBEAT, HEARTBEAT);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let pool = self.s.pool.clone();
        let mut missed = 0;
        loop {
            if self.lease.rx.is_closed() {
                return Err(Unavailable);
            }
            tokio::select! {
              _=pool.close_event()=>{
                return self.frame(Message::Close(Some(CloseFrame {code:1012, reason:"".into()}))).await;
              },
              _=timer.tick()=>{
                if missed>=2{return Err(Unavailable);}
                missed+=1;
                self.frame(Message::Ping(Default::default())).await?;
                self.reconcile(true,false).await?;
                self.write(json!({"type":"heartbeat"})).await?;
              },
              signal=self.lease.rx.recv()=>match signal.ok_or(Unavailable)?{
                Wake::Message(room,seq)=>{
                  if let Some((_,last))=self.subs.get(&room){
                      if seq>*last{self.checked_replay(room).await?;}
                  }else if let Some(period)=self.rooms.get(&room).copied(){
                      let mut tx=self.id.begin(&self.s).await?;
                      match permit(&mut tx,self.id.uid,room,Some(period)).await{
                        Ok(_)=>self.write(json!({"type":"room.unread","room_id":room})).await?,
                        Err(Forbidden)=>self.revoke(room).await?,
                        Err(e)=>return Err(e)
                      }
                      tx.commit().await?;
                  }
                }
                Wake::Hidden(room)=>{
                    self.reconcile(true,true).await?;
                    if let Some(period)=self.rooms.get(&room).copied(){
                        let mut tx=self.id.begin(&self.s).await?;
                        match permit(&mut tx,self.id.uid,room,Some(period)).await{
                            Ok(_)=>self.write(json!({"type":"message.hidden","room_id":room})).await?,
                            Err(Forbidden)=>self.revoke(room).await?,
                            Err(e)=>return Err(e)
                        }
                        tx.commit().await?;
                    }
                }
                Wake::Session=>self.id.begin(&self.s).await?.commit().await?,
                Wake::Refresh=>self.reconcile(true,true).await?,
              },
              incoming=self.socket.recv()=>match incoming{
                None|Some(Ok(Message::Close(_)))=>return Ok(()),
                Some(Err(_))=>return Err(BodyTooLarge),
                Some(Ok(Message::Pong(_)))=>missed=0,
                Some(Ok(Message::Ping(_)))=>{},
                Some(Ok(Message::Binary(_)))=>return Err(BadRequest),
                Some(Ok(Message::Text(text)))=>{
                  let v:Value=serde_json::from_str(&text).map_err(|_|BadRequest)?;
                  let req=request(&v)?;
                  self.s.chat_rate(format!("cmd:{}",self.id.uid),180,10)?;
                  if let Err(e)=self.command(&v,req).await{
                    if matches!(e,Unauthenticated|Unavailable|Internal){return Err(e);}
                    if e==Forbidden && let Ok(room)=uuid(&v["room_id"]) && self.subs.contains_key(&room){self.revoke(room).await?;}
                    self.write(json!({"type":"error","request_id":req,"code":error_code(e),"retry_after_ms":(e==RateLimited).then_some(10000)})).await?;
                  }
                }
              }
            }
        }
    }
    async fn reconcile(&mut self, emit: bool, changed: bool) -> Result<()> {
        let mut tx = self.id.begin(&self.s).await?;
        let info = index(&mut tx, self.id.uid).await?;
        self.lease
            .follow(info.rooms.iter().map(|r| r.team_id).collect());
        tx.commit().await?;
        let updated = info
            .rooms
            .iter()
            .map(|r| (r.id, r.membership_id))
            .collect::<HashMap<_, _>>();
        let old = std::mem::replace(&mut self.rooms, updated);
        let notice = info.notifications != self.notices;
        self.notices = info.notifications;
        if !emit {
            return Ok(());
        }
        for (room, period) in &old {
            if self.rooms.get(room) != Some(period) {
                self.revoke(*room).await?;
            }
        }
        if notice {
            self.write(json!({"type":"notification.created"})).await?;
        }
        if changed || self.rooms != old {
            self.write(json!({"type":"room.updated"})).await?;
        }
        for room in info.rooms {
            if let Some((_, last)) = self.subs.get(&room.id)
                && room.last_seq != last.to_string()
            {
                self.checked_replay(room.id).await?;
            }
        }
        Ok(())
    }
    async fn revoke(&mut self, room: Uuid) -> Result<()> {
        self.subs.remove(&room);
        self.write(json!({"type":"room.revoked","room_id":room}))
            .await
    }
    async fn checked_replay(&mut self, room: Uuid) -> Result<()> {
        match self.replay(room).await {
            Err(Forbidden) => self.revoke(room).await,
            other => other,
        }
    }
    async fn replay(&mut self, r: Uuid) -> Result<()> {
        let (period, last) = *self.subs.get(&r).ok_or(Forbidden)?;
        let mut tx = self.id.begin(&self.s).await?;
        let g = permit(&mut tx, self.id.uid, r, Some(period)).await?;
        if last > g.high {
            return Err(BadRequest);
        }
        let page = history(&mut tx, r, &g, None, Some(last), 50).await?;
        tx.commit().await?;
        if page.more || g.high - last != page.items.len() as i64 {
            self.subs.remove(&r);
            return self
                .write(json!({"type":"sync.required","room_id":r,"after_seq":last.to_string()}))
                .await;
        }
        for item in page.items {
            let mut tx = self.id.begin(&self.s).await?;
            permit(&mut tx, self.id.uid, r, Some(period)).await?;
            if self.lease.rx.is_closed() {
                return Err(Unavailable);
            }
            self.write(json!({"type":"message.created","room_id":r,"seq":item.seq,"data":item}))
                .await?;
            tx.commit().await?;
        }
        self.subs.insert(r, (period, g.high));
        Ok(())
    }
    async fn command(&mut self, v: &Value, req: &str) -> Result<()> {
        let r = uuid(&v["room_id"])?;
        let uid = self.id.uid;
        let cmd = v["type"].as_str().ok_or(BadRequest)?;
        if cmd == "room.unsubscribe" {
            self.subs.remove(&r);
            return self
                .write(json!({"type":"ack","room_id":r,"request_id":req}))
                .await;
        }
        let mut tx = self.id.begin(&self.s).await?;
        if cmd == "room.subscribe" {
            if self.subs.len() >= 16 && !self.subs.contains_key(&r) {
                return Err(RateLimited);
            }
            let expected = if v["membership_id"].is_null() {
                None
            } else {
                Some(uuid(&v["membership_id"])?)
            };
            let g = permit(&mut tx, uid, r, expected).await?;
            let after = number(&v["after_seq"])?;
            if after > g.high {
                return Err(BadRequest);
            }
            self.rooms.insert(r, g.period);
            self.lease.follow_team(g.team);
            self.subs.insert(r, (g.period, after.max(g.joined)));
            self.write(json!({"type":"ack","request_id":req,"room_id":r,"membership_id":g.period,"high":g.high.to_string()})).await?;
            tx.commit().await?;
            return self.replay(r).await;
        }
        let (period, last) = *self.subs.get(&r).ok_or(Forbidden)?;
        if cmd == "message.send" {
            // Team writes and approvals serialize on the same row before reading the membership boundary.
            sqlx::query("SELECT t.id FROM teams t JOIN chat_rooms r ON r.team_id=t.id WHERE r.id=$1 AND t.dissolved_at IS NULL FOR UPDATE OF t")
      .bind(r).fetch_optional(&mut *tx).await?.ok_or(Forbidden)?;
            let g = permit(&mut tx, uid, r, Some(period)).await?;
            if g.muted {
                return Err(Conflict);
            }
            let body = v["data"]["body"].as_str().ok_or(BadRequest)?.trim();
            if body.is_empty() || body.chars().count() > 1000 || body.contains('\0') {
                return Err(BadRequest);
            }
            let quote = if v["data"]["quote_seq"].is_null() {
                None
            } else {
                Some(number(&v["data"]["quote_seq"])?)
            };
            let client = uuid(&v["client_id"])?;
            self.s.chat_rate(format!("send:{uid}"), 20, 10)?;
            self.s.chat_rate(format!("room:{r}"), 100, 10)?;
            let sent = persist(&mut tx, r, &g, client, body, quote).await?;
            tx.commit().await?;
            if sent.fresh {
                self.s.hub.sent(g.team, r, sent.seq);
            }
            self.write(json!({"type":"ack","request_id":req,"room_id":r,"client_id":client,"seq":sent.seq.to_string(),"sent_at":sent.time.format(&Rfc3339).map_err(|_|Internal)?})).await
        } else if cmd == "room.read" {
            let n = number(&v["seq"])?;
            // Lock the membership exclusively up front to avoid two readers upgrading shared locks.
            let (changed,valid)=sqlx::query_as::<_,(bool,bool)>("WITH current AS (SELECT m.id,m.last_read_seq,m.join_seq FROM team_memberships m JOIN chat_rooms r ON m.team_id=r.team_id
       WHERE m.id=$1 AND m.user_id=$2 AND m.ended_at IS NULL AND r.id=$3 AND r.archived_at IS NULL AND $4<=least(r.last_seq,$5) FOR UPDATE OF m)
       UPDATE team_memberships m SET last_read_seq=greatest(m.last_read_seq,$4)
       FROM current c WHERE m.id=c.id RETURNING c.last_read_seq<$4,c.join_seq<=$4").bind(period).bind(uid).bind(r).bind(n).bind(last)
       .fetch_optional(&mut *tx).await?.ok_or(if n>last{BadRequest}else{Forbidden})?;
            if !valid {
                return Err(BadRequest);
            }
            tx.commit().await?;
            if changed {
                self.s.hub.notice(uid);
            }
            self.write(json!({"type":"ack","request_id":req,"room_id":r,"seq":n.to_string()}))
                .await
        } else {
            Err(BadRequest)
        }
    }
}
