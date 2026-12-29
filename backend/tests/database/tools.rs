use super::{actors::*, *};

const URL: &str = "https://tools.example.org/format";
fn draft_tool(url: &str) -> Value {
    json!({"name":"JSON 助手","url":url,"experience":"私有投稿体验"})
}
fn publication(url: &str) -> Value {
    json!({"name":"JSON 助手","url":url,"category":"development","summary":"快速查看字段层级","tags":["JSON","接口测试"],"scenario":"调试接口","steps":"粘贴测试数据再选择格式化","fee":"免费","requires_login":false,"featured_rank":1,"verified":true})
}
fn decision(url: &str) -> Value {
    json!({"action":"approve","reason":"已核对访问说明","version":1,"publication":publication(url)})
}
fn path(id: &str) -> String {
    format!("/admin/tool-submissions/{id}/reviews")
}
async fn approve_tool(author: &User, admin: &User) -> R<String> {
    let id = author.create("/tool-submissions", draft_tool(URL)).await?;
    admin.create(&path(&id), decision(URL)).await
}

#[sqlx::test]
async fn private_until_review_resubmission_role_and_csrf(pool: PgPool) -> TestResult {
    let [a, b, _, admin] = setup(&pool).await?;
    let key = Uuid::new_v4();
    let draft = draft_tool(URL);
    let id = a.create("/tool-submissions", draft.clone()).await?;
    assert_eq!(
        a.keyed("/tool-submissions", draft.clone(), key).await?.0,
        409
    );
    assert_eq!(b.get("/me/tool-submissions").await?, json!([]));
    assert_eq!(b.get("/tools").await?, json!([]));
    assert_eq!(
        b.send("GET", "/admin/tool-submissions", Value::Null)
            .await?
            .status,
        403
    );
    assert_eq!(a.send("POST", &path(&id), decision(URL)).await?.status, 403);
    assert_eq!(
        request_as(
            &admin.app,
            "POST",
            &path(&id),
            decision(URL),
            &admin.cookie,
            ""
        )
        .await?
        .status,
        403
    );
    let own = admin
        .create(
            "/tool-submissions",
            draft_tool("https://tools.example.org/check"),
        )
        .await?;
    assert_eq!(
        admin.send("POST", &path(&own), decision(URL)).await?.status,
        403
    );
    assert_eq!(
        admin
            .get("/admin/tool-submissions")
            .await?
            .as_array()
            .ok_or("queue")?
            .len(),
        1
    );
    let mut unverified = decision(URL);
    unverified["publication"]["verified"] = json!(false);
    assert_eq!(
        admin.send("POST", &path(&id), unverified).await?.status,
        422
    );
    assert_eq!(
        admin
            .send("POST", &path(&id), decision("https://other.example.org/"))
            .await?
            .status,
        422
    );
    admin
        .ok(
            "POST",
            &path(&id),
            json!({"action":"return","version":1,"reason":"请补充体验"}),
        )
        .await?;
    let mine = a.get("/me/tool-submissions").await?;
    assert_eq!(mine[0]["reason"], "请补充体验");
    let mut update = draft;
    update["version"] = json!(2);
    update["experience"] = json!("适合快速验证格式");
    let own_path = format!("/me/tool-submissions/{id}");
    assert_eq!(b.send("PUT", &own_path, update.clone()).await?.status, 404);
    a.ok("PUT", &own_path, update).await?;
    assert_eq!(
        admin.send("POST", &path(&id), decision(URL)).await?.status,
        409
    );
    let mut latest = decision(URL);
    latest["version"] = json!(3);
    admin.ok("POST", &path(&id), latest).await?;
    assert_eq!(a.get("/me/tool-submissions").await?[0]["state"], "approved");
    Ok(())
}

#[sqlx::test]
async fn duplicate_url_and_rank_are_atomic(pool: PgPool) -> TestResult {
    let [a, b, _, admin] = setup(&pool).await?;
    let u = "https://Tools.example.org/format/?utm_source=test";
    let x = a.create("/tool-submissions", draft_tool(URL)).await?;
    let y = b.create("/tool-submissions", draft_tool(u)).await?;
    assert_eq!(
        admin.get("/admin/tool-submissions").await?[0]["duplicate"],
        true
    );
    let (p, q) = (path(&x), path(&y));
    let (r, s) = tokio::join!(
        admin.send("POST", &p, decision(URL)),
        admin.send("POST", &q, decision(u))
    );
    let mut codes = [r?.status.as_u16(), s?.status.as_u16()];
    codes.sort();
    assert_eq!(codes, [200, 409]);
    let v = "https://tools.example.org/other";
    let id = a.create("/tool-submissions", draft_tool(v)).await?;
    assert_eq!(
        admin.send("POST", &path(&id), decision(v)).await?.json()?["error"]["code"],
        "RANK_TAKEN"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tool_submissions WHERE state='pending'")
            .fetch_one(&pool)
            .await?,
        2
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_events WHERE action='tool.approve'"
        )
        .fetch_one(&pool)
        .await?,
        1
    );
    Ok(())
}

#[sqlx::test]
async fn search_recheck_and_revoked_outbound_links(pool: PgPool) -> TestResult {
    let [a, b, _, admin] = setup(&pool).await?;
    let id = approve_tool(&a, &admin).await?;
    let url = format!("/tools/{id}");
    let visit = format!("{url}/visit?version=1");
    let hit = call(
        &a.app,
        "/tools?q=%E6%8E%A5%E5%8F%A3%E6%B5%8B%E8%AF%95&category=development",
        Value::Null,
        "",
        "",
    )
    .await?
    .json()?;
    assert_eq!(hit["data"][0]["id"], id);
    assert!(hit["data"][0].get("url").is_none());
    assert_eq!(
        b.get("/tools?q=json&category=collaboration").await?,
        json!([])
    );
    assert_eq!(b.get("/tools?q=json&featured=true").await?[0]["id"], id);
    assert!(!b.get(&url).await?.to_string().contains("私有投稿体验"));
    let out = call(&a.app, &visit, Value::Null, "", "").await?;
    assert_eq!(out.status, 303);
    assert_eq!(out.headers["location"], URL);
    let manage = format!("/admin/tools/{id}");
    let mut change = decision("https://tools.example.org/new");
    change["action"] = json!("save");
    change["publication"]["verified"] = json!(false);
    assert_eq!(
        admin.send("PUT", &manage, change.clone()).await?.status,
        422
    );
    change["publication"]["verified"] = json!(true);
    admin.ok("PUT", &manage, change).await?;
    assert_eq!(b.send("GET", &visit, Value::Null).await?.status, 404);
    assert_eq!(b.get(&url).await?["url"], "https://tools.example.org/new");
    admin
        .ok(
            "PUT",
            &manage,
            json!({"version":2,"action":"unlist","reason":"暂停访问"}),
        )
        .await?;
    for p in ["/tools?q=json", "/tools?featured=true", "/tools"] {
        assert_eq!(b.get(p).await?, json!([]));
    }
    for p in [&url, &format!("{url}/visit?version=2")] {
        let r = b.send("GET", p, Value::Null).await?;
        assert_eq!(r.status, 404);
        assert!(r.headers.get("location").is_none());
    }
    assert!(admin.get("/admin/tools").await?[0]["featured_rank"].is_null());
    Ok(())
}

#[sqlx::test]
async fn feedback_scoped_to_reporter_and_target_version(pool: PgPool) -> TestResult {
    let [a, b, c, admin] = setup(&pool).await?;
    let id = approve_tool(&a, &admin).await?;
    let target = format!("/tools/{id}/feedback");
    let mut problem = json!({"version":1,"problem":"页面打不开"});
    let key = Uuid::new_v4();
    let (_, response) = b.keyed(&target, problem.clone(), key).await?;
    let case = response["data"].as_str().ok_or("case")?;
    assert_eq!(b.keyed(&target, problem.clone(), key).await?.1, response);
    assert_eq!(
        b.keyed(&target, problem.clone(), Uuid::new_v4()).await?.0,
        409
    );
    assert_eq!(c.get("/me/tool-feedback").await?, json!([]));
    let mut edit = decision("https://tools.example.org/changed");
    edit["action"] = json!("save");
    admin.ok("PUT", &format!("/admin/tools/{id}"), edit).await?;
    let resolve = format!("/admin/tool-feedback/{case}/resolution");
    let mut result = json!({"version":2,"action":"unlist","outcome":"已核对"});
    assert_eq!(
        admin.send("POST", &resolve, result.clone()).await?.status,
        409
    );
    assert_eq!(admin.get("/admin/tool-feedback").await?[0]["url"], URL);
    result["action"] = json!("resolve");
    admin.ok("POST", &resolve, result.clone()).await?;
    assert_eq!(
        admin.send("POST", &resolve, result.clone()).await?.status,
        409
    );
    assert_eq!(b.get("/me/tool-feedback").await?[0]["outcome"], "已核对");
    assert_eq!(
        b.keyed(&target, problem.clone(), Uuid::new_v4()).await?.0,
        409
    );
    problem["version"] = json!(2);
    let current = b.create(&target, problem).await?;
    result["action"] = json!("unlist");
    admin
        .ok(
            "POST",
            &format!("/admin/tool-feedback/{current}/resolution"),
            result,
        )
        .await?;
    assert_eq!(a.get("/tools").await?, json!([]));
    Ok(())
}
#[sqlx::test]
async fn failed_audit_rolls_back_publication(pool: PgPool) -> TestResult {
    let [a, _, _, admin] = setup(&pool).await?;
    let id = a.create("/tool-submissions", draft_tool(URL)).await?;
    sqlx::query("ALTER TABLE audit_events ADD CHECK(action <> 'tool.approve')")
        .execute(&pool)
        .await?;
    assert_eq!(
        admin.send("POST", &path(&id), decision(URL)).await?.status,
        503
    );
    assert_eq!(a.get("/tools").await?, json!([]));
    assert_eq!(a.get("/me/tool-submissions").await?[0]["state"], "pending");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tool_events")
            .fetch_one(&pool)
            .await?,
        0
    );
    let mut tx = pool.begin().await?;
    assert!(
        sqlx::raw_sql(include_str!("../../migrations/0007_tools.down.sql"))
            .execute(&mut *tx)
            .await
            .is_err()
    );
    tx.rollback().await?;
    Ok(())
}
