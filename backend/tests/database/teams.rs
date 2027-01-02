use super::*;
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

use super::actors::*;
fn draft() -> Value {
    json!({"title":"Qt 图形项目","category":"project","capacity":2,"skills":"Rust","tasks":"可视化","schedule":"周六下午","deadline":(OffsetDateTime::now_utc()+Duration::days(2)).format(&Rfc3339).ok()})
}
fn application() -> Value {
    json!({"intro":"介绍","skills":"Rust","reason":"一起学习"})
}
fn approve() -> Value {
    json!({"decision":"approve","version":1})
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
    assert!(admin.get("/admin/reports").await?[0]["excerpt"].is_null());
    admin
        .ok(
            "POST",
            &format!("/admin/reports/{report}/assign"),
            json!({"action":"claim","version":1}),
        )
        .await?;
    assert_eq!(admin.get("/admin/reports").await?[0]["excerpt"], "想报名");
    admin
        .ok(
            "POST",
            &format!("/admin/reports/{report}/resolution"),
            json!({"action":"remove","reason":"垃圾广告","version":2}),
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

#[sqlx::test]
async fn newest_open_page_skips_non_public_and_closed_teams(pool: PgPool) -> TestResult {
    let [c, b, d, _] = setup(&pool).await?;
    let earlier = c.create("/teams", draft()).await?;
    let later = b.create("/teams", draft()).await?;
    let closed = d.create("/teams", draft()).await?;
    sqlx::query("UPDATE recruitments SET closed_at=now() WHERE team_id=$1")
        .bind(Uuid::parse_str(&closed)?)
        .execute(&pool)
        .await?;
    let path = "/teams?q=qt&category=project&page_size=1";
    assert_eq!(c.get(path).await?[0]["id"], later);
    assert_eq!(c.get(&format!("{path}&page=2")).await?[0]["id"], earlier);
    sqlx::query("UPDATE users SET status='banned' WHERE nickname='同学2'")
        .execute(&pool)
        .await?;
    assert_eq!(c.get(path).await?[0]["id"], earlier);
    assert_eq!(c.get(&format!("{path}&page=2")).await?, json!([]));
    assert_eq!(
        c.send("GET", "/teams?q=%00", Value::Null).await?.status,
        422
    );
    Ok(())
}

fn ride(start: &str, end: &str, date: &str) -> Value {
    json!({"category":"carpool","capacity":2,"deadline":date,"tasks":"仅小件行李",
        "ride":{"origin":start,"destination":end,"mode":"taxi","cost":20}})
}

#[sqlx::test]
async fn carpool_routes_use_beijing_dates_and_current_revisions(pool: PgPool) -> TestResult {
    let [c, b, _, admin] = setup(&pool).await?;
    let mut v = ride("West Gate", "Station", "2099-01-02T15:59:00Z");
    let id = c.create("/teams", v.clone()).await?;
    let url = format!("/teams/{id}");
    let earlier = c
        .create(
            "/teams",
            ride("West Gate", "Station", "2099-01-01T16:00:00Z"),
        )
        .await?;
    c.create(
        "/teams",
        ride("Station", "West Gate", "2099-01-02T07:00:00Z"),
    )
    .await?;
    c.create(
        "/teams",
        ride("West Gate", "Station", "2099-01-02T16:00:00Z"),
    )
    .await?;
    c.create("/teams", draft()).await?;
    let path = "/teams?category=carpool&day=2099-01-02&origin=west&destination=STA&mode=taxi";
    let result = call(&c.app, path, Value::Null, "", "").await?.json()?;
    let items = result["data"].as_array().ok_or("missing trips")?;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], earlier);
    assert_eq!(items[1]["id"], id);
    assert_eq!(items[1]["vacancies"], 1);
    assert_eq!(items[1]["title"], "West Gate → Station");
    assert_eq!(items[1]["ride"], v["ride"]);
    assert_eq!(b.get("/teams?category=carpool&mode=car").await?, json!([]));
    assert_eq!(
        admin
            .get("/admin/recruitments")
            .await?
            .as_array()
            .ok_or("queue")?
            .len(),
        5
    );
    assert_eq!(
        b.get("/teams?category=project").await?[0]["ride"],
        Value::Null
    );
    v["version"] = json!(1);
    v["ride"]["mode"] = json!("car");
    v["ride"]["cost"] = Value::Null;
    c.ok("PATCH", &url, v.clone()).await?;
    assert_eq!(b.get(path).await?.as_array().ok_or("old")?.len(), 1);
    let updated = b.get(&url).await?;
    assert_eq!(updated["review"], "pending");
    assert_eq!(updated["ride"], v["ride"]);
    assert_eq!(updated["schedule"], "按实际费用平摊");
    assert_eq!(updated["revision"], 2);
    for q in [
        "category=carpool&day=2099-02-29",
        "category=project&origin=a",
        "category=carpool&mode=invalid",
    ] {
        assert_eq!(
            c.send("GET", &format!("/teams?{q}"), Value::Null)
                .await?
                .status,
            422
        );
    }
    Ok(())
}

#[sqlx::test]
async fn ride_content_and_capacity_are_validated_on_server(pool: PgPool) -> TestResult {
    let [c, _, _, _] = setup(&pool).await?;
    let v = ride("东门", "机场", "2099-01-02T05:00:00Z");
    for (path, value) in [
        ("/ride/origin", json!("机 场")),
        ("/ride/destination", json!("  ")),
        ("/ride/origin", json!("微信联系")),
        ("/ride/cost", json!(-1)),
        ("/ride/cost", json!(1000)),
        ("/capacity", json!(8)),
        ("/capacity", json!(1)),
        ("/tasks", json!("先交押金")),
        ("/ride", Value::Null),
        ("/category", json!("project")),
    ] {
        let mut bad = v.clone();
        *bad.pointer_mut(path).ok_or("path")? = value;
        assert_eq!(
            c.keyed("/teams", bad, Uuid::new_v4()).await?.0,
            422,
            "{path}"
        );
    }
    let mut old = v.clone();
    old["deadline"] = json!("2020-01-01T08:00:00Z");
    assert_eq!(c.keyed("/teams", old, Uuid::new_v4()).await?.0, 409);
    assert_eq!(c.get("/teams?category=carpool").await?, json!([]));
    let id = c.create("/teams", v).await?;
    let mut ordinary = draft();
    ordinary["version"] = json!(1);
    assert_eq!(
        c.send("PATCH", &format!("/teams/{id}"), ordinary)
            .await?
            .status,
        422
    );
    let mut tx = pool.begin().await?;
    sqlx::raw_sql(include_str!("../../migrations/0010_team_modules.down.sql"))
        .execute(&mut *tx)
        .await?;
    let err = sqlx::raw_sql(include_str!("../../migrations/0009_carpool.down.sql"))
        .execute(&mut *tx)
        .await
        .err()
        .ok_or("lost itinerary")?;
    assert!(err.to_string().contains("populated carpool"));
    tx.rollback().await?;
    Ok(())
}

#[sqlx::test]
async fn carpool_reserves_one_seat_per_approval_and_locks_agreed_route(pool: PgPool) -> TestResult {
    let [c, b, d, _] = setup(&pool).await?;
    let mut v = ride("东门", "高铁站", "2099-01-02T06:00:00Z");
    let id = c.create("/teams", v.clone()).await?;
    let url = format!("/teams/{id}");
    let apply = format!("{url}/applications");
    let mut request = application();
    request["ride_revision"] = json!(2);
    assert_eq!(
        b.keyed(&apply, request.clone(), Uuid::new_v4()).await?.0,
        409
    );
    request["ride_revision"] = json!(1);
    let first = b.create(&apply, request.clone()).await?;
    let second = d.create(&apply, request).await?;
    assert_eq!(c.get(&url).await?["vacancies"], 1);
    assert_eq!(c.get(&apply).await?[0]["carpool"], true);
    v["version"] = c.get(&url).await?["version"].clone();
    v["ride"]["origin"] = json!("南门");
    assert_eq!(c.send("PATCH", &url, v.clone()).await?.status, 409);
    let x = format!("/applications/{first}/decision");
    let y = format!("/applications/{second}/decision");
    let (l, r) = tokio::join!(c.send("POST", &x, approve()), c.send("POST", &y, approve()));
    let pair = (l?.status.as_u16(), r?.status.as_u16());
    assert!(matches!(pair, (200, 409) | (409, 200)));
    let winner = if pair.0 == 200 { &b } else { &d };
    let loser = if pair.0 == 200 { &d } else { &b };
    assert_eq!(winner.get("/rooms").await?["rooms"][0]["team_id"], id);
    assert_eq!(loser.get("/rooms").await?["rooms"], json!([]));
    assert_eq!(c.get("/teams?category=carpool").await?, json!([]));
    let team = c.get(&url).await?;
    v["version"] = team["version"].clone();
    assert_eq!(c.send("PATCH", &url, v).await?.status, 409);
    winner
        .ok(
            "POST",
            &format!("{url}/leave"),
            json!({"version":team["version"]}),
        )
        .await?;
    assert_eq!(winner.get("/rooms").await?["rooms"], json!([]));
    assert_eq!(c.get("/teams?category=carpool").await?[0]["vacancies"], 1);
    sqlx::query(
        "UPDATE recruitment_revisions SET deadline=now()-interval '1 minute' WHERE team_id=$1",
    )
    .bind(Uuid::parse_str(&id)?)
    .execute(&pool)
    .await?;
    assert_eq!(c.get("/teams?category=carpool").await?, json!([]));
    assert_eq!(c.get(&url).await?["state"], "expired");
    Ok(())
}

#[sqlx::test]
async fn team_modules_preserve_members_and_recruitment_history(pool: PgPool) -> TestResult {
    let [c, b, d, admin] = setup(&pool).await?;
    let path = "/admin/team-modules";
    let public = "/team-modules";
    let mut config =
        json!({"name":" 兴趣交流 ","description":"相约运动","position":2,"enabled":true});
    assert_eq!(c.send("GET", path, Value::Null).await?.status, 403);
    assert_eq!(c.keyed(path, config.clone(), Uuid::new_v4()).await?.0, 403);
    let key = Uuid::new_v4();
    let (status, res) = admin.keyed(path, config.clone(), key).await?;
    assert_eq!(status, 200);
    assert_eq!(admin.keyed(path, config.clone(), key).await?.1, res);
    assert_eq!(
        admin.keyed(path, config.clone(), Uuid::new_v4()).await?.0,
        409
    );
    let code = res["data"].as_str().ok_or("code")?;
    let url = format!("{path}/{code}");
    let list = c.get(public).await?;
    assert_eq!(list[0]["code"], code);
    assert_eq!(list[0]["name"], "兴趣交流");
    let mut v = draft();
    v["category"] = json!(code);
    v["capacity"] = json!(4);
    let id = c.create("/teams", v.clone()).await?;
    let team = format!("/teams/{id}");
    let apply = format!("{team}/applications");
    let app = b.create(&apply, application()).await?;
    let decision = format!("/applications/{app}/decision");
    config["version"] = json!(1);
    config["enabled"] = json!(false);
    config["name"] = json!("运动搭子");
    config["position"] = json!(100);
    assert_eq!(d.send("PUT", &url, config.clone()).await?.status, 403);
    admin.ok("PUT", &url, config.clone()).await?;
    assert_eq!(admin.send("PUT", &url, config.clone()).await?.status, 409);
    assert_eq!(c.get(public).await?.as_array().ok_or("active")?.len(), 4);
    assert_eq!(admin.get(path).await?[4]["name"], "运动搭子");
    assert_eq!(b.get("/teams").await?, json!([]));
    assert_eq!(c.get("/me/teams").await?[0]["module_enabled"], false);
    assert_eq!(c.get("/rooms").await?["rooms"][0]["team_id"], id);
    assert_eq!(c.keyed("/teams", v, Uuid::new_v4()).await?.0, 409);
    assert_eq!(d.keyed(&apply, application(), Uuid::new_v4()).await?.0, 409);
    assert_eq!(c.send("POST", &decision, approve()).await?.status, 409);
    config["version"] = json!(2);
    config["enabled"] = json!(true);
    admin.ok("PUT", &url, config).await?;
    c.ok("POST", &decision, approve()).await?;
    assert_eq!(b.get(&team).await?["module_name"], "运动搭子");
    assert_eq!(
        b.get(&format!("/teams?category={code}")).await?[0]["id"],
        id
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM audit_events WHERE resource_type='team_module'"
        )
        .fetch_one(&pool)
        .await?,
        3
    );
    let mut tx = pool.begin().await?;
    let err = sqlx::raw_sql(include_str!("../../migrations/0010_team_modules.down.sql"))
        .execute(&mut *tx)
        .await
        .err()
        .ok_or("lost configuration")?;
    assert!(err.to_string().contains("configured team modules"));
    tx.rollback().await?;
    Ok(())
}

#[sqlx::test]
async fn built_in_modules_keep_their_form_and_validate_settings(pool: PgPool) -> TestResult {
    let [c, _, _, admin] = setup(&pool).await?;
    let path = "/admin/team-modules/carpool";
    let mut config =
        json!({"name":"顺路出行","description":"找同伴","position":0,"enabled":true,"version":1});
    for (key, value, expected) in [
        ("name", json!("比赛"), 409),
        ("name", json!("全部"), 422),
        ("description", json!("先交押金"), 422),
        ("position", json!(-1), 422),
        ("code", json!("study"), 422),
    ] {
        let mut bad = config.clone();
        bad[key] = value;
        assert_eq!(
            admin.send("PUT", path, bad).await?.status,
            expected,
            "{key}"
        );
    }
    admin.ok("PUT", path, config.clone()).await?;
    let mut bad = draft();
    bad["category"] = json!("carpool");
    assert_eq!(c.keyed("/teams", bad, Uuid::new_v4()).await?.0, 422);
    c.create("/teams", ride("东门", "西站", "2099-01-01T07:00:00Z"))
        .await?;
    assert_eq!(
        c.get("/teams?category=carpool").await?[0]["module_name"],
        "顺路出行"
    );
    config["enabled"] = json!(false);
    config["version"] = json!(2);
    admin.ok("PUT", path, config).await?;
    assert_eq!(c.get("/teams?category=carpool").await?, json!([]));
    assert_eq!(c.get("/teams").await?, json!([]));
    Ok(())
}

#[sqlx::test]
async fn super_recruitment_exemption_is_own_revision_only(pool: PgPool) -> TestResult {
    let [member, _, root, admin] = setup(&pool).await?;
    let prior = root.create("/teams", draft()).await?;
    let other = member.create("/teams", draft()).await?;
    sqlx::query("UPDATE users SET role='super_admin' WHERE nickname='同学3'")
        .execute(&pool)
        .await?;
    let decide = |id: &str| format!("/admin/recruitments/{id}/reviews");
    let confirm = json!({"action":"exempt","version":1,"revision":1,"reason":"本人确认"});
    assert_eq!(
        root.get(&format!("/teams/{prior}")).await?["review"],
        "pending"
    );
    assert_eq!(
        root.send("POST", &decide(&other), confirm.clone())
            .await?
            .status,
        403
    );
    assert_eq!(
        admin
            .send("POST", &decide(&prior), confirm.clone())
            .await?
            .status,
        403
    );
    root.ok("POST", &decide(&prior), confirm.clone()).await?;
    assert_eq!(
        root.send("POST", &decide(&prior), confirm).await?.status,
        409
    );
    let id = root.create("/teams", draft()).await?;
    let url = format!("/teams/{id}");
    let t = root.get(&url).await?;
    assert_eq!(t["review"], "exempt");
    assert!(
        !admin
            .get("/admin/recruitments")
            .await?
            .to_string()
            .contains(&id)
    );
    let mut v = draft();
    v["version"] = t["version"].clone();
    root.ok("PATCH", &url, v.clone()).await?;
    let t = root.get(&url).await?;
    assert_eq!(t["review"], "exempt");
    assert_eq!(t["revision"], 2);
    admin
        .ok(
            "POST",
            &decide(&id),
            json!({"action":"remove","version":t["version"],"revision":2,"reason":"内容需修订"}),
        )
        .await?;
    v["version"] = root.get(&url).await?["version"].clone();
    root.ok("PATCH", &url, v).await?;
    assert_eq!(root.get(&url).await?["review"], "pending");
    assert_eq!(member.send("GET", &url, Value::Null).await?.status, 404);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_events WHERE action='team.exempt'"
        )
        .fetch_one(&pool)
        .await?,
        3
    );
    Ok(())
}
