use super::*;
use futures_util::{SinkExt, StreamExt};
use std::{net::SocketAddr, time::Duration as Wait};
use tokio::{
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream, client_async,
    tungstenite::{Message, client::IntoClientRequest},
};
type Wire = WebSocketStream<TcpStream>;

async fn listen(user: &User) -> R<(SocketAddr, tokio::task::JoinHandle<()>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let app = user
        .app
        .clone()
        .into_make_service_with_connect_info::<SocketAddr>();
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok((addr, task))
}
async fn wire(user: &User, addr: SocketAddr, origin: &str, path: &str) -> R<Wire> {
    let mut req = format!("ws://{addr}/api/v1/ws{path}").into_client_request()?;
    req.headers_mut()
        .insert("Sec-WebSocket-Protocol", "campus.v1".parse()?);
    req.headers_mut().insert("Cookie", user.cookie.parse()?);
    req.headers_mut().insert("Origin", origin.parse()?);
    let (ws, _) = client_async(req, TcpStream::connect(addr).await?).await?;
    Ok(ws)
}
async fn recv(ws: &mut Wire, kind: &str) -> R<Value> {
    timeout(Wait::from_secs(4), async {
        while let Some(frame) = ws.next().await {
            if let Message::Text(body) = frame? {
                let row: Value = serde_json::from_str(&body)?;
                assert!(!body.contains("@qq.com"));
                if row["type"] == kind {
                    return Ok(row);
                }
                if row["type"] == "error" {
                    return Err(format!("unexpected code {}", row["code"]).into());
                }
            }
        }
        Err("stream closed".into())
    })
    .await?
}
async fn send(ws: &mut Wire, mut v: Value) -> TestResult {
    v["request_id"] = json!("test");
    ws.send(Message::Text(v.to_string().into())).await?;
    Ok(())
}
async fn connect(user: &User, addr: SocketAddr) -> R<Wire> {
    let mut ws = wire(user, addr, ORIGIN, "").await?;
    recv(&mut ws, "hello").await?;
    send(&mut ws, json!({"type":"auth","csrf_token":user.csrf})).await?;
    recv(&mut ws, "ready").await?;
    Ok(ws)
}
fn sub(r: &Value, n: &str) -> Value {
    json!({"type":"room.subscribe","room_id":r,"after_seq":n})
}
fn msg(r: &Value, body: &str) -> Value {
    json!({"type":"message.send","room_id":r,"client_id":Uuid::new_v4(),"data":{"body":body}})
}
async fn admit(c: &User, b: &User, team: &str) -> TestResult {
    let id = b
        .create(&format!("/teams/{team}/applications"), application())
        .await?;
    c.ok("POST", &format!("/applications/{id}/decision"), approve())
        .await
}

#[sqlx::test]
async fn handshake_limits_and_logout(pool: PgPool) -> TestResult {
    let [c, _, _, _] = setup(&pool).await?;
    let (addr, server) = listen(&c).await?;
    assert!(wire(&c, addr, "https://other.invalid", "").await.is_err());
    assert!(wire(&c, addr, ORIGIN, "?x=1").await.is_err());
    let mut bad = wire(&c, addr, ORIGIN, "").await?;
    recv(&mut bad, "hello").await?;
    send(&mut bad, json!({"type":"auth","csrf_token":"invalid"})).await?;
    assert!(
        matches!(bad.next().await,Some(Ok(Message::Close(Some(f)))) if u16::from(f.code)==4403)
    );
    let (mut a, mut b, mut d) = (
        connect(&c, addr).await?,
        connect(&c, addr).await?,
        connect(&c, addr).await?,
    );
    assert!(wire(&c, addr, ORIGIN, "").await.is_err());
    assert_eq!(c.send("POST", "/auth/logout", json!({})).await?.status, 204);
    for ws in [&mut a, &mut b, &mut d] {
        recv(ws, "session.revoked").await?;
    }
    server.abort();
    Ok(())
}

#[sqlx::test]
async fn idempotency_replay_read_and_private_evidence(pool: PgPool) -> TestResult {
    let [c, b, _, admin] = setup(&pool).await?;
    let (addr, server) = listen(&c).await?;
    let team = c.create("/teams", draft()).await?;
    let r = c.get("/rooms").await?["rooms"][0]["id"].clone();
    let path = format!("/rooms/{}/messages", r.as_str().ok_or("room")?);
    let mut a = connect(&c, addr).await?;
    send(&mut a, sub(&r, "0")).await?;
    recv(&mut a, "ack").await?;
    let mut first = msg(&r, "周六集合");
    send(&mut a, first.clone()).await?;
    assert_eq!(recv(&mut a, "ack").await?["seq"], "1");
    recv(&mut a, "message.created").await?;
    send(&mut a, first.clone()).await?;
    assert_eq!(recv(&mut a, "ack").await?["seq"], "1");
    first["data"]["body"] = json!("改为周日");
    send(&mut a, first).await?;
    assert_eq!(recv(&mut a, "error").await?["code"], "KEY_REUSED");
    send(&mut a, msg(&r, "先付押金")).await?;
    assert_eq!(recv(&mut a, "error").await?["code"], "CONTENT_BLOCKED");
    assert_eq!(admin.send("GET", &path, Value::Null).await?.status, 403);
    let mut other = connect(&admin, addr).await?;
    send(&mut other, sub(&r, "0")).await?;
    assert_eq!(recv(&mut other, "error").await?["code"], "NOT_MEMBER");
    admit(&c, &b, &team).await?;
    let member = b.get("/rooms").await?["rooms"][0].clone();
    assert_eq!(member["join_seq"], "1");
    assert_eq!(b.get(&path).await?["items"], json!([]));
    let mut reply = msg(&r, "准备好资料");
    reply["data"]["quote_seq"] = json!("1");
    send(&mut a, reply.clone()).await?;
    assert_eq!(recv(&mut a, "ack").await?["seq"], "2");
    assert_eq!(b.get("/rooms").await?["rooms"][0]["unread"], 1);
    let mut m = connect(&b, addr).await?;
    send(&mut m, sub(&r, "0")).await?;
    let replay = recv(&mut m, "message.created").await?;
    assert_eq!(replay["seq"], "2");
    assert!(replay["data"]["quote"].is_null());
    send(&mut m, reply).await?;
    assert_eq!(recv(&mut m, "error").await?["code"], "INVALID_QUOTE");
    send(&mut m, json!({"type":"room.read","room_id":r,"seq":"2"})).await?;
    recv(&mut m, "ack").await?;
    assert_eq!(b.get("/rooms").await?["rooms"][0]["unread"], 0);
    let detail = c.get(&format!("{path}?after_seq=1&limit=1")).await?;
    assert_eq!(detail["items"][0]["quote"]["body"], "周六集合");
    assert_eq!(
        c.get(&format!("{path}?before_seq=2")).await?["items"][0]["seq"],
        "1"
    );
    let report = json!({"kind":"abuse","membership_id":member["membership_id"]});
    assert_eq!(
        b.send("POST", &format!("{path}/1/reports"), report.clone())
            .await?
            .status,
        404
    );
    b.ok("POST", &format!("{path}/2/reports"), report.clone())
        .await?;
    assert_eq!(
        b.send("POST", &format!("{path}/2/reports"), report)
            .await?
            .status,
        409
    );
    let blob: Vec<u8> = sqlx::query_scalar("SELECT evidence FROM chat_reports")
        .fetch_one(&pool)
        .await?;
    assert!(!String::from_utf8_lossy(&blob).contains("准备好资料"));
    assert_eq!(admin.get("/me/chat-reports").await?, json!([]));
    assert_eq!(b.get("/me/chat-reports").await?[0]["kind"], "abuse");
    sqlx::query("UPDATE chat_messages SET sent_at=now()-interval '91 days' WHERE seq=1")
        .execute(&pool)
        .await?;
    assert!(c.get(&path).await?["items"][0]["quote"].is_null());
    server.abort();
    Ok(())
}

#[sqlx::test]
async fn removal_invalidates_all_periods_mutes_and_queues(pool: PgPool) -> TestResult {
    let [c, b, _, _] = setup(&pool).await?;
    let (addr, server) = listen(&c).await?;
    let t = c.create("/teams", draft()).await?;
    admit(&c, &b, &t).await?;
    let room = b.get("/rooms").await?["rooms"][0].clone();
    let r = &room["id"];
    let path = format!("/rooms/{}/messages", r.as_str().ok_or("id")?);
    let members = format!(
        "/teams/{t}/members/{}",
        room["membership_id"].as_str().ok_or("mid")?
    );
    let mut a = connect(&b, addr).await?;
    let mut d = connect(&b, addr).await?;
    for ws in [&mut a, &mut d] {
        send(ws, sub(r, "0")).await?;
        recv(ws, "ack").await?;
    }
    let version = c.get(&format!("/teams/{t}")).await?["version"].clone();
    let mute = json!({"version":version,"minutes":10});
    assert_eq!(
        b.send("PUT", &format!("{members}/mute"), mute.clone())
            .await?
            .status,
        403
    );
    c.ok("PUT", &format!("{members}/mute"), mute).await?;
    send(&mut a, msg(r, "你好")).await?;
    assert_eq!(recv(&mut a, "error").await?["code"], "MUTED");
    c.ok("DELETE", &members, json!({})).await?;
    for ws in [&mut a, &mut d] {
        recv(ws, "room.revoked").await?;
        send(ws, msg(r, "已退出")).await?;
        assert_eq!(recv(ws, "error").await?["code"], "NOT_MEMBER");
    }
    assert_eq!(b.send("GET", &path, Value::Null).await?.status, 403);
    admit(&c, &b, &t).await?;
    assert_ne!(
        b.get("/rooms").await?["rooms"][0]["membership_id"],
        room["membership_id"]
    );
    send(&mut a, msg(r, "旧订阅")).await?;
    assert_eq!(recv(&mut a, "error").await?["code"], "NOT_MEMBER");
    let mut old = sub(r, "0");
    old["membership_id"] = room["membership_id"].clone();
    send(&mut a, old).await?;
    assert_eq!(recv(&mut a, "error").await?["code"], "NOT_MEMBER");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM chat_messages")
            .fetch_one(&pool)
            .await?,
        0
    );
    server.abort();
    Ok(())
}

#[sqlx::test]
async fn large_gap_http_recovery_and_simultaneous_retries(pool: PgPool) -> TestResult {
    let [c, _, _, _] = setup(&pool).await?;
    c.create("/teams", draft()).await?;
    let r = c.get("/rooms").await?["rooms"][0]["id"].clone();
    let path = format!("/rooms/{}/messages", r.as_str().ok_or("room")?);
    sqlx::query("INSERT INTO chat_messages(room_id,team_id,membership_id,seq,client_id,body)
      SELECT r.id,r.team_id,m.id,seq,gen_random_uuid(),'测试消息'
      FROM chat_rooms r JOIN team_memberships m ON m.team_id=r.team_id CROSS JOIN generate_series(1,51) seq")
        .execute(&pool).await?;
    sqlx::query("UPDATE chat_rooms SET last_seq=51")
        .execute(&pool)
        .await?;
    let (addr, server) = listen(&c).await?;
    let (mut a, mut b) = (connect(&c, addr).await?, connect(&c, addr).await?);
    send(&mut a, sub(&r, "0")).await?;
    assert_eq!(recv(&mut a, "sync.required").await?["after_seq"], "0");
    let page = c.get(&format!("{path}?after_seq=0&limit=50")).await?;
    assert_eq!(page["items"][49]["seq"], "50");
    assert_eq!(page["more"], true);
    let next = c.get(&format!("{path}?after_seq=50&limit=50")).await?;
    assert_eq!(next["items"][0]["seq"], "51");
    assert_eq!(next["more"], false);
    for stream in [&mut a, &mut b] {
        send(stream, sub(&r, "51")).await?;
        recv(stream, "ack").await?;
    }
    let retry = msg(&r, "重试只能落一条");
    tokio::try_join!(send(&mut a, retry.clone()), send(&mut b, retry))?;
    for stream in [&mut a, &mut b] {
        assert_eq!(recv(stream, "ack").await?["seq"], "52");
    }
    assert_eq!(c.get(&path).await?["high"], "52");
    server.abort();
    Ok(())
}

#[sqlx::test]
async fn queued_delivery_rechecks_membership_after_concurrent_exit(pool: PgPool) -> TestResult {
    let [c, b, _, _] = setup(&pool).await?;
    let (addr, server) = listen(&c).await?;
    let team = c.create("/teams", draft()).await?;
    admit(&c, &b, &team).await?;
    let room = b.get("/rooms").await?["rooms"][0].clone();
    let r = &room["id"];
    let mid = Uuid::parse_str(room["membership_id"].as_str().ok_or("period")?)?;
    let (mut author, mut reader) = (connect(&c, addr).await?, connect(&b, addr).await?);
    for stream in [&mut author, &mut reader] {
        send(stream, sub(r, "0")).await?;
        recv(stream, "ack").await?;
    }
    // Hold the departing member's row across an unrelated sender commit. There is
    // deliberately no hub notification for the exit: the delivery itself must fence it.
    let mut exit = pool.begin().await?;
    sqlx::query("UPDATE team_memberships SET ended_at=now(),end_reason='left' WHERE id=$1")
        .bind(mid)
        .execute(&mut *exit)
        .await?;
    send(&mut author, msg(r, "退出后不能看到")).await?;
    recv(&mut author, "ack").await?;
    exit.commit().await?;
    let frame = timeout(Wait::from_secs(4), reader.next())
        .await?
        .ok_or("closed")??;
    let event: Value = serde_json::from_str(frame.to_text()?)?;
    assert_eq!(event["type"], "room.revoked");
    assert!(event["data"].is_null());
    server.abort();
    Ok(())
}

#[sqlx::test]
async fn closing_recruitment_keeps_chat_until_dissolution(pool: PgPool) -> TestResult {
    let [c, b, _, _] = setup(&pool).await?;
    let (addr, server) = listen(&c).await?;
    let team = c.create("/teams", draft()).await?;
    admit(&c, &b, &team).await?;
    let info = b.get("/rooms").await?["rooms"][0].clone();
    let r = &info["id"];
    let mut reader = connect(&b, addr).await?;
    send(&mut reader, sub(r, "0")).await?;
    recv(&mut reader, "ack").await?;
    let url = format!("/teams/{team}");
    c.ok(
        "POST",
        &format!("{url}/close"),
        json!({"version":info["version"]}),
    )
    .await?;
    send(&mut reader, msg(r, "停招后继续沟通")).await?;
    assert_eq!(recv(&mut reader, "message.created").await?["seq"], "1");
    let other = c.create("/teams", draft()).await?;
    let another = c.get("/rooms").await?["rooms"]
        .as_array()
        .ok_or("rooms")?
        .iter()
        .find(|room| room["team_id"] == other)
        .ok_or("other room")?["id"]
        .clone();
    let mut captain = connect(&c, addr).await?;
    send(&mut captain, sub(&another, "0")).await?;
    recv(&mut captain, "ack").await?;
    let mut quote = msg(&another, "另一个群的内容");
    quote["data"]["quote_seq"] = json!("1");
    send(&mut captain, quote).await?;
    assert_eq!(recv(&mut captain, "error").await?["code"], "INVALID_QUOTE");
    let v = c.get(&url).await?["version"].clone();
    c.ok("POST", &format!("{url}/dissolve"), json!({"version":v}))
        .await?;
    assert_eq!(recv(&mut reader, "room.revoked").await?["room_id"], *r);
    let history = format!("/rooms/{}/messages", r.as_str().ok_or("room")?);
    assert_eq!(b.send("GET", &history, Value::Null).await?.status, 403);
    send(&mut captain, msg(&another, "其他群不受影响")).await?;
    assert_eq!(recv(&mut captain, "message.created").await?["seq"], "1");
    server.abort();
    Ok(())
}

#[path = "governance.rs"]
mod governance;
