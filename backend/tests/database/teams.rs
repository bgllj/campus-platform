use super::*;
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

type R<T> = Result<T, Box<dyn std::error::Error>>;
struct User {
    app: Router,
    cookie: String,
    csrf: String,
}
async fn setup(pool: &PgPool) -> R<[User; 4]> {
    let app = app(pool)?;
    let mut people = vec![];
    for i in 1..=4 {
        let raw = hex::encode([i as u8; 32]);
        let digest = ring::digest::digest(&ring::digest::SHA256, raw.as_bytes());
        sqlx::query("WITH u AS (INSERT INTO users(public_id,email_key,password_hash,nickname,role) VALUES(gen_random_uuid(),$1,'$argon2id$test',$2,$3) RETURNING id)
 INSERT INTO sessions(user_id,token_digest) SELECT id,$4 FROM u")
 .bind(format!("123456789{i}@qq.com")).bind(format!("同学{i}")).bind(if i==4{"admin"}else{"member"}).bind(digest.as_ref()).execute(pool).await?;
        let cookie = format!("ca_session_dev={raw}");
        let me = call(&app, "/me", Value::Null, &cookie, "").await?.json()?;
        people.push(User {
            app: app.clone(),
            cookie,
            csrf: me["data"]["csrf_token"].as_str().ok_or("csrf")?.to_owned(),
        });
    }
    people.try_into().map_err(|_| "users".into())
}
fn draft() -> Value {
    json!({"title":"Qt 图形项目","category":"project","capacity":2,"skills":"Rust","tasks":"可视化","schedule":"周六下午","deadline":(OffsetDateTime::now_utc()+Duration::days(2)).format(&Rfc3339).ok()})
}
fn application() -> Value {
    json!({"intro":"介绍","skills":"Rust","reason":"一起学习"})
}
fn approve() -> Value {
    json!({"decision":"approve","version":1})
}
impl User {
    async fn keyed(&self, path: &str, v: Value, key: Uuid) -> R<(u16, Value)> {
        let req = Request::builder()
            .method("POST")
            .uri(format!("/api/v1{path}"))
            .header("Origin", ORIGIN)
            .header("Content-Type", "application/json")
            .header("Cookie", &self.cookie)
            .header("X-CSRF-Token", &self.csrf)
            .header("Idempotency-Key", key.to_string())
            .extension(ConnectInfo(std::net::SocketAddr::from((
                [127, 0, 0, 1],
                12345,
            ))))
            .body(Body::from(v.to_string()))?;
        let res = self.app.clone().oneshot(req).await?;
        let status = res.status().as_u16();
        Ok((
            status,
            serde_json::from_slice(&to_bytes(res.into_body(), 65536).await?)?,
        ))
    }
    async fn create(&self, path: &str, v: Value) -> R<String> {
        let (status, d) = self.keyed(path, v, Uuid::new_v4()).await?;
        assert_eq!(status, 200, "{path}: {d}");
        Ok(d["data"].as_str().ok_or("no id")?.into())
    }
    async fn send(&self, method: &str, path: &str, v: Value) -> R<Reply> {
        request_as(&self.app, method, path, v, &self.cookie, &self.csrf).await
    }
    async fn get(&self, path: &str) -> R<Value> {
        let reply = self.send("GET", path, Value::Null).await?;
        assert_eq!(reply.status, 200, "{path}");
        let json = reply.json()?;
        assert!(!json.to_string().contains("@qq.com"));
        Ok(json["data"].clone())
    }
    async fn ok(&self, method: &str, path: &str, v: Value) -> TestResult {
        let r = self.send(method, path, v).await?;
        assert_eq!(r.status, 200, "{path}: {:?}", r.json()?);
        Ok(())
    }
}

#[sqlx::test]
async fn publication_replay_and_review(pool: PgPool) -> TestResult {
    let [c, b, _, admin] = setup(&pool).await?;
    let k = Uuid::new_v4();
    let v = draft();
    let (l, r) = tokio::join!(
        c.keyed("/teams", v.clone(), k),
        c.keyed("/teams", v.clone(), k)
    );
    let (status, data) = l?;
    assert_eq!(status, 200);
    assert_eq!(r?.1, data);
    let id = data["data"].as_str().ok_or("id")?;
    let url = format!("/teams/{id}");
    let mut different = v.clone();
    different["title"] = json!("新");
    assert_eq!(c.keyed("/teams", different, k).await?.0, 409);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM chat_rooms")
            .fetch_one(&pool)
            .await?,
        1
    );
    let hit = call(&c.app, "/teams?category=project&q=qt", Value::Null, "", "")
        .await?
        .json()?;
    assert_eq!(hit["data"][0]["id"], id);
    assert_eq!(hit["data"][0]["vacancies"], 1);
    assert_eq!(hit["data"][0]["review"], "pending");
    assert!(hit["data"][0].get("captain_id").is_none());
    assert_eq!(b.get("/teams?category=study&q=qt").await?, json!([]));
    let mut edit = v.clone();
    edit["version"] = json!(1);
    edit["title"] = json!("新标题");
    assert_eq!(b.send("PATCH", &url, edit.clone()).await?.status, 403);
    c.ok("PATCH", &url, edit.clone()).await?;
    let path = format!("/admin/recruitments/{id}/reviews");
    let mut review = json!({"action":"remove","revision":1,"version":1,"reason":"垃圾广告"});
    assert_eq!(admin.send("POST", &path, review.clone()).await?.status, 409);
    review["revision"] = json!(2);
    review["version"] = json!(2);
    let apply_url = format!("{url}/applications");
    b.create(&apply_url, application()).await?;
    admin.ok("POST", &path, review.clone()).await?;
    assert_eq!(b.get("/me/applications").await?[0]["state"], "cancelled");
    assert_eq!(b.send("GET", &url, json!(null)).await?.status, 404);
    edit["version"] = json!(3);
    c.ok("PATCH", &url, edit).await?;
    assert_eq!(b.get("/teams").await?, json!([]));
    assert_eq!(admin.get("/admin/recruitments").await?[0]["revision"], 3);
    admin
        .ok(
            "POST",
            &path,
            json!({"action":"approve","version":4,"revision":3,"reason":"已核实"}),
        )
        .await?;
    assert_eq!(b.get(&url).await?["review"], "approved");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit_events")
            .fetch_one(&pool)
            .await?,
        2
    );
    Ok(())
}

#[sqlx::test]
async fn final_slot_and_membership_lifecycle(pool: PgPool) -> TestResult {
    let [c, b, d, a] = setup(&pool).await?;
    let id = c.create("/teams", draft()).await?;
    let url = format!("/teams/{id}");
    let apply = format!("{url}/applications");
    let first = b.create(&apply, application()).await?;
    let second = d.create(&apply, application()).await?;
    assert_eq!(b.keyed(&apply, application(), Uuid::new_v4()).await?.0, 409);
    assert_eq!(a.send("GET", &apply, json!(null)).await?.status, 403);
    assert_eq!(c.get(&apply).await?.as_array().ok_or("apps")?.len(), 2);
    let p1 = format!("/applications/{first}/decision");
    let p2 = format!("/applications/{second}/decision");
    let (l, r) = tokio::join!(
        c.send("POST", &p1, approve()),
        c.send("POST", &p2, approve())
    );
    let pair = (l?.status.as_u16(), r?.status.as_u16());
    assert!(matches!(pair, (200, 409) | (409, 200)), "{pair:?}");
    let (winner, loser, other) = if pair.0 == 200 {
        (b, d, p2)
    } else {
        (d, b, p1)
    };
    assert_eq!(c.get(&url).await?["state"], "full");
    assert_eq!(c.get("/teams?category=project&q=qt").await?, json!([]));
    let roster = format!("{url}/members");
    assert_eq!(loser.send("GET", &roster, Value::Null).await?.status, 403);
    assert_eq!(
        winner.get(&roster).await?.as_array().ok_or("roster")?.len(),
        2
    );
    let inbox = winner.get("/notifications").await?;
    assert_eq!(inbox[0]["kind"], "approved");
    let read = format!(
        "/notifications/{}/read",
        inbox[0]["id"].as_str().ok_or("notification")?
    );
    assert_eq!(loser.send("PUT", &read, json!({})).await?.status, 404);
    winner.ok("PUT", &read, json!({})).await?;
    assert_eq!(winner.get("/notifications").await?[0]["seen"], true);
    let leave = format!("{url}/leave");
    assert_eq!(c.send("POST", &leave, json!({})).await?.status, 409);
    winner.ok("POST", &leave, json!({})).await?;
    assert_eq!(c.get(&url).await?["vacancies"], 1);
    let (l, r) = tokio::join!(
        c.send("POST", &other, approve()),
        c.send("POST", &other, approve())
    );
    assert!(matches!(
        (l?.status.as_u16(), r?.status.as_u16()),
        (200, 409) | (409, 200)
    ));
    let m = c.get(&roster).await?[1]["id"].clone();
    c.ok(
        "POST",
        &format!("{url}/transfer"),
        json!({"member_id":m,"version":1}),
    )
    .await?;
    let close = format!("{url}/close");
    assert_eq!(
        c.send("POST", &close, json!({"version":2})).await?.status,
        403
    );
    loser.ok("POST", &close, json!({"version":2})).await?;
    c.ok("POST", &leave, json!({})).await?;
    assert_eq!(loser.get(&url).await?["state"], "closed");
    loser
        .ok("POST", &format!("{url}/reopen"), json!({"version":3}))
        .await?;
    loser
        .ok("POST", &format!("{url}/dissolve"), json!({"version":4}))
        .await?;
    assert_eq!(c.send("GET", &url, json!(null)).await?.status, 404);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM chat_rooms WHERE archived_at IS NOT NULL"
        )
        .fetch_one(&pool)
        .await?,
        1
    );
    Ok(())
}
#[sqlx::test]
async fn public_discussion_and_reports(pool: PgPool) -> TestResult {
    let [c, b, d, admin] = setup(&pool).await?;
    let id = c.create("/teams", draft()).await?;
    let url = format!("/teams/{id}/comments");
    let root = b.create(&url, json!({"body":"还招人吗"})).await?;
    let answer = c
        .create(&url, json!({"body":"欢迎加入","reply_to":root}))
        .await?;
    let nested = d
        .create(&url, json!({"body":"想报名","reply_to":answer}))
        .await?;
    let thread = format!("{url}?root_id={root}");
    let pin = format!("/comments/{root}/pin");
    let like = format!("/comments/{root}/like");
    assert_eq!(
        b.send("PUT", &pin, json!({"pinned":true})).await?.status,
        403
    );
    c.ok("PUT", &pin, json!({"pinned":true})).await?;
    for _ in 0..2 {
        d.ok("PUT", &like, json!({})).await?;
    }
    let visible = call(&c.app, &url, json!(null), "", "").await?.json()?;
    assert_eq!(visible["data"][0]["likes"], 1);
    assert_eq!(visible["data"][0]["pinned"], true);
    assert_eq!(visible["data"][0]["replies"], 2);
    assert_eq!(b.get(&thread).await?[0]["id"], nested);
    let del = format!("/comments/{root}");
    assert_eq!(c.send("DELETE", &del, json!({})).await?.status, 404);
    b.ok("DELETE", &del, json!({})).await?;
    let list = c.get(&url).await?;
    assert_eq!(list[0]["body"], Value::Null);
    assert_eq!(list[0]["pinned"], false);
    assert_eq!(list[0]["replies"], 2);
    let report = b
        .create(
            "/reports",
            json!({"team_id":id,"revision":1,"comment_id":nested,"explanation":"其他违规"}),
        )
        .await?;
    assert_eq!(admin.get("/admin/reports").await?[0]["excerpt"], "想报名");
    admin
        .ok(
            "POST",
            &format!("/admin/reports/{report}/resolution"),
            json!({"action":"remove","reason":"垃圾广告"}),
        )
        .await?;
    assert_eq!(b.get(&thread).await?.as_array().ok_or("replies")?.len(), 1);
    assert!(b.get("/me/reports").await?[0]["excerpt"].is_null());
    assert_eq!(
        d.keyed(&url, json!({"body":"请先交押金"}), Uuid::new_v4())
            .await?
            .0,
        422
    );
    Ok(())
}

#[sqlx::test]
async fn rollback_and_withdrawal_race(pool: PgPool) -> TestResult {
    let [c, b, d, _] = setup(&pool).await?;
    sqlx::query("ALTER TABLE chat_rooms ADD CHECK(false)")
        .execute(&pool)
        .await?;
    assert_eq!(c.keyed("/teams", draft(), Uuid::new_v4()).await?.0, 503);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM teams")
            .fetch_one(&pool)
            .await?,
        0
    );
    sqlx::query("ALTER TABLE chat_rooms DROP CONSTRAINT chat_rooms_check")
        .execute(&pool)
        .await?;
    let id = c.create("/teams", draft()).await?;
    let url = format!("/teams/{id}");
    let apply = format!("{url}/applications");
    let app = b.create(&apply, application()).await?;
    let p = format!("/applications/{app}/decision");
    let w = format!("/applications/{app}/withdraw");
    sqlx::query("ALTER TABLE notifications ADD CONSTRAINT deny_approval CHECK(kind<>'approved')")
        .execute(&pool)
        .await?;
    assert_eq!(c.send("POST", &p, approve()).await?.status, 503);
    assert_eq!(c.get(&url).await?["member_count"], 1);
    sqlx::query("ALTER TABLE notifications DROP CONSTRAINT deny_approval")
        .execute(&pool)
        .await?;
    let (l, r) = tokio::join!(
        b.send("POST", &w, json!({"version":1})),
        c.send("POST", &p, approve())
    );
    assert!(matches!(
        (l?.status.as_u16(), r?.status.as_u16()),
        (200, 409) | (409, 200)
    ));
    if b.get(&url).await?["member"] == true {
        b.ok("POST", &format!("{url}/leave"), json!({})).await?;
    }
    d.create(&apply, application()).await?;
    sqlx::query("UPDATE recruitment_revisions SET deadline=now()")
        .execute(&pool)
        .await?;
    assert_eq!(d.get("/me/applications").await?[0]["state"], "expired");
    let mut edit = draft();
    edit["version"] = json!(1);
    c.ok("PATCH", &url, edit).await?;
    assert_eq!(d.get("/me/applications").await?[0]["state"], "expired");
    assert_eq!(d.get("/notifications").await?[0]["kind"], "expired");
    let mut conn = pool.acquire().await?.detach();
    assert!(campus_api::db::MIGRATOR.undo(&mut conn, 4).await.is_err());
    Ok(())
}

#[sqlx::test]
async fn capacity_and_revoked_membership_period(pool: PgPool) -> TestResult {
    let [captain, first, second, visitor] = setup(&pool).await?;
    let mut body = draft();
    body["capacity"] = json!(3);
    let id = captain.create("/teams", body).await?;
    let url = format!("/teams/{id}");
    let roster = format!("{url}/members");
    let join = format!("{url}/applications");
    for member in [&first, &second] {
        let app = member.create(&join, application()).await?;
        captain
            .ok("POST", &format!("/applications/{app}/decision"), approve())
            .await?;
    }
    let mut shrink = draft();
    shrink["version"] = json!(1);
    assert_eq!(captain.send("PATCH", &url, shrink).await?.status, 409);
    assert_eq!(first.get(&url).await?["revision"], 1);
    let old_id = first.get(&roster).await?[1]["id"]
        .as_str()
        .ok_or("missing membership")?
        .to_owned();
    let remove = format!("{roster}/{old_id}");
    assert_eq!(second.send("DELETE", &remove, json!({})).await?.status, 403);
    captain.ok("DELETE", &remove, json!({})).await?;
    assert_eq!(first.send("GET", &roster, Value::Null).await?.status, 403);
    assert_eq!(first.get("/notifications").await?[0]["kind"], "removed");
    assert_eq!(visitor.get(&url).await?["state"], "open");
    let app = first.create(&join, application()).await?;
    captain
        .ok("POST", &format!("/applications/{app}/decision"), approve())
        .await?;
    assert_eq!(
        captain.send("DELETE", &remove, json!({})).await?.status,
        404
    );
    assert_eq!(first.get(&url).await?["member_count"], 3);
    sqlx::query("UPDATE users SET status='banned' WHERE nickname='同学1'")
        .execute(&pool)
        .await?;
    assert_eq!(visitor.send("GET", &url, Value::Null).await?.status, 404);
    assert_eq!(second.get(&url).await?["state"], "paused");
    assert_eq!(visitor.get("/teams").await?, json!([]));
    Ok(())
}

#[path = "chat.rs"]
mod chat;
