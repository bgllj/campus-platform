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

const MODULES: &str = "/admin/tool-modules";
fn settings(name: &str, enabled: bool, version: Option<i64>) -> Value {
    json!({"name":name,"description":"图片排版与配色","position":2,"enabled":enabled,"version":version})
}

#[sqlx::test]
async fn tool_modules_are_admin_only_versioned_and_audited(pool: PgPool) -> TestResult {
    let [a, _, _, admin] = setup(&pool).await?;
    let body = settings("设计", true, None);
    assert_eq!(a.send("GET", MODULES, Value::Null).await?.status, 403);
    assert_eq!(a.keyed(MODULES, body.clone(), Uuid::new_v4()).await?.0, 403);
    assert_eq!(
        request_as(&admin.app, "POST", MODULES, body.clone(), &admin.cookie, "")
            .await?
            .status,
        403
    );
    assert_eq!(
        admin
            .keyed(MODULES, settings("全部", true, None), Uuid::new_v4())
            .await?
            .0,
        422
    );
    let key = Uuid::new_v4();
    let (status, item) = admin.keyed(MODULES, body.clone(), key).await?;
    assert_eq!(status, 200);
    assert_eq!(admin.keyed(MODULES, body.clone(), key).await?.1, item);
    assert_eq!(admin.keyed(MODULES, body, Uuid::new_v4()).await?.0, 409);
    let code = item["data"].as_str().ok_or("module code")?;
    let path = format!("{MODULES}/{code}");
    let public = a.get("/tool-modules").await?;
    assert_eq!(public[0]["code"], code);
    assert!(public[0].get("tool_count").is_none());
    assert_eq!(admin.get(MODULES).await?[0]["tool_count"], 0);
    let update = settings("视觉设计", true, Some(1));
    assert_eq!(a.send("PUT", &path, update.clone()).await?.status, 403);
    let (x, y) = tokio::join!(
        admin.send("PUT", &path, update.clone()),
        admin.send("PUT", &path, update)
    );
    let mut statuses = [x?.status.as_u16(), y?.status.as_u16()];
    statuses.sort();
    assert_eq!(statuses, [200, 409]);
    let remove = format!("{path}?version=2");
    assert_eq!(a.send("DELETE", &remove, json!({})).await?.status, 403);
    assert_eq!(
        admin
            .send("DELETE", &format!("{path}?version=1"), json!({}))
            .await?
            .status,
        409
    );
    admin.ok("DELETE", &remove, json!({})).await?;
    assert_eq!(
        admin.get(MODULES).await?.as_array().ok_or("modules")?.len(),
        3
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM audit_events WHERE resource_type='tool_module'"
        )
        .fetch_one(&pool)
        .await?,
        3
    );
    Ok(())
}

#[sqlx::test]
async fn paused_tool_module_hides_all_public_paths_until_restored(pool: PgPool) -> TestResult {
    let [a, b, _, admin] = setup(&pool).await?;
    let code = admin.create(MODULES, settings("设计", true, None)).await?;
    let path_module = format!("{MODULES}/{code}");
    let review = path(&a.create("/tool-submissions", draft_tool(URL)).await?);
    let mut approve = decision(URL);
    approve["publication"]["category"] = json!(Uuid::new_v4());
    assert_eq!(
        admin.send("POST", &review, approve.clone()).await?.status,
        422
    );
    approve["publication"]["category"] = json!(code);
    let id = admin.create(&review, approve).await?;
    let item = format!("/tools/{id}");
    let visit = format!("{item}/visit?version=1");
    let filtered = format!("/tools?category={code}&q=JSON");
    assert_eq!(b.get(&filtered).await?[0]["module_name"], "设计");
    assert_eq!(admin.get(MODULES).await?[0]["tool_count"], 1);
    admin
        .ok("PUT", &path_module, settings("排版设计", false, Some(1)))
        .await?;
    assert!(!b.get("/tool-modules").await?.to_string().contains(&code));
    for path in [&filtered, "/tools", "/tools?featured=true"] {
        assert_eq!(b.get(path).await?, json!([]));
    }
    for path in [&item, &visit] {
        assert_eq!(b.send("GET", path, Value::Null).await?.status, 404);
    }
    let managed = admin.get("/admin/tools").await?;
    assert_eq!(managed[0]["listed"], true);
    assert_eq!(managed[0]["module_enabled"], false);
    let mut edit = decision(URL);
    edit["action"] = json!("save");
    edit["publication"]["category"] = json!(code);
    let maintenance = format!("/admin/tools/{id}");
    assert_eq!(
        admin
            .send("PUT", &maintenance, edit.clone())
            .await?
            .json()?["error"]["code"],
        "TOOL_MODULE_DISABLED"
    );
    let delete = format!("{path_module}?version=2");
    assert_eq!(
        admin.send("DELETE", &delete, json!({})).await?.json()?["error"]["code"],
        "TOOL_MODULE_IN_USE"
    );
    admin
        .ok("PUT", &path_module, settings("排版设计", true, Some(2)))
        .await?;
    assert_eq!(b.get(&item).await?["module_name"], "排版设计");
    assert_eq!(b.send("GET", &visit, Value::Null).await?.status, 303);
    edit["publication"]["category"] = json!("development");
    admin.ok("PUT", &maintenance, edit).await?;
    admin
        .ok("DELETE", &format!("{path_module}?version=3"), json!({}))
        .await?;
    assert_eq!(b.get(&item).await?["module_name"], "开发调试");
    assert_eq!(b.send("GET", &visit, Value::Null).await?.status, 404);
    Ok(())
}

#[sqlx::test]
async fn tool_module_migration_preserves_legacy_links_and_detects_drift(
    pool: PgPool,
) -> TestResult {
    let [a, b, _, admin] = setup(&pool).await?;
    let id = approve_tool(&a, &admin).await?;
    let visit = format!("/tools/{id}/visit?version=1");
    let mut tx = pool.begin().await?;
    sqlx::raw_sql(include_str!("../../migrations/0011_tool_modules.down.sql"))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    assert_eq!(
        campus_api::db::check_schema(&pool).await,
        Err(campus_api::db::ReadinessError::Schema)
    );
    sqlx::raw_sql(include_str!("../../migrations/0011_tool_modules.up.sql"))
        .execute(&pool)
        .await?;
    assert_eq!(campus_api::db::check_schema(&pool).await, Ok(()));
    assert_eq!(b.send("GET", &visit, Value::Null).await?.status, 303);
    admin
        .ok(
            "PUT",
            "/admin/tool-modules/development",
            settings("开发工具", false, Some(1)),
        )
        .await?;
    let err = sqlx::raw_sql(include_str!("../../migrations/0011_tool_modules.down.sql"))
        .execute(&pool)
        .await
        .err()
        .ok_or("down must fail")?;
    assert!(
        err.to_string()
            .contains("cannot discard configured tool modules")
    );
    Ok(())
}

#[sqlx::test]
async fn unlisted_tools_still_protect_their_module_and_empty_catalogue_can_reopen(
    pool: PgPool,
) -> TestResult {
    let [a, b, _, admin] = setup(&pool).await?;
    let id = approve_tool(&a, &admin).await?;
    let item = format!("/admin/tools/{id}");
    admin
        .ok(
            "PUT",
            &item,
            json!({"action":"unlist","reason":"已有替代","version":1}),
        )
        .await?;
    assert_eq!(
        admin
            .send(
                "DELETE",
                "/admin/tool-modules/development?version=1",
                json!({})
            )
            .await?
            .status,
        409
    );
    for code in ["collaboration", "contest"] {
        admin
            .ok("DELETE", &format!("{MODULES}/{code}?version=1"), json!({}))
            .await?;
    }
    admin
        .ok(
            "PUT",
            "/admin/tool-modules/development",
            settings("开发", false, Some(1)),
        )
        .await?;
    assert_eq!(a.get("/tool-modules").await?, json!([]));
    let url = "https://tools.example.org/design";
    let review = path(&a.create("/tool-submissions", draft_tool(url)).await?);
    assert_eq!(
        admin.send("POST", &review, decision(url)).await?.status,
        409
    );
    let code = admin.create(MODULES, settings("绘图", true, None)).await?;
    let mut approve = decision(url);
    approve["publication"]["category"] = json!(code);
    admin.ok("POST", &review, approve).await?;
    admin
        .ok(
            "PUT",
            "/admin/tool-modules/development",
            settings("开发", true, Some(2)),
        )
        .await?;
    assert_eq!(
        b.send("GET", &format!("/tools/{id}"), Value::Null)
            .await?
            .status,
        404
    );
    assert_eq!(b.get("/tools").await?[0]["module_name"], "绘图");
    Ok(())
}

async fn owner(pool: &PgPool) -> TestResult {
    sqlx::query("UPDATE users SET role='super_admin' WHERE nickname='同学3'")
        .execute(pool)
        .await?;
    Ok(())
}
fn direct(url: &str) -> Value {
    let mut v = draft_tool(url);
    v["publication"] = publication(url);
    v
}
#[sqlx::test]
async fn super_roles_conflicts_revocation_and_audit(pool: PgPool) -> TestResult {
    let [member, target, root, admin] = setup(&pool).await?;
    owner(&pool).await?;
    let root_id = root.get("/me").await?["id"]
        .as_str()
        .ok_or("id")?
        .to_owned();
    let id = target.get("/me").await?["id"]
        .as_str()
        .ok_or("id")?
        .to_owned();
    let url = format!("/admin/users/{id}/role");
    let assign = json!({"role":"admin","version":1});
    for u in [&admin, &member] {
        for path in ["/admin/users", "/admin/role-events"] {
            assert_eq!(u.send("GET", path, Value::Null).await?.status, 403);
        }
        assert_eq!(u.send("PUT", &url, assign.clone()).await?.status, 403);
    }
    assert_eq!(
        request_as(&root.app, "PUT", &url, assign.clone(), &root.cookie, "")
            .await?
            .status,
        403
    );
    assert_eq!(
        root.send(
            "PUT",
            &format!("/admin/users/{root_id}/role"),
            assign.clone()
        )
        .await?
        .status,
        403
    );
    assert_eq!(
        root.send("PUT", &url, json!({"role":"super_admin","version":1}))
            .await?
            .status,
        422
    );
    assert_eq!(
        root.get(&format!("/admin/users?q={id}")).await?[0]["nickname"],
        "同学2"
    );
    let (a, b) = tokio::join!(
        root.send("PUT", &url, assign.clone()),
        root.send("PUT", &url, assign)
    );
    let mut statuses = [a?.status.as_u16(), b?.status.as_u16()];
    statuses.sort();
    assert_eq!(statuses, [200, 409]);
    assert_eq!(target.send("GET", "/me", Value::Null).await?.status, 401);
    let changes = root.get("/admin/role-events").await?;
    assert_eq!(changes[0]["action"], "role.member.admin");
    assert_eq!(changes[0]["actor_id"], root_id);
    assert_eq!(changes[0]["version"], 2);
    assert_eq!(changes[0]["subject_id"], id);
    for path in [
        "/admin/team-modules",
        "/admin/tool-modules",
        "/admin/reports",
        "/admin/case-events",
    ] {
        root.get(path).await?;
    }
    root.ok(
        "PUT",
        &url,
        json!({"role":"super_admin","confirm_id":id,"version":2}),
    )
    .await?;
    root.ok(
        "PUT",
        &url,
        json!({"role":"member","confirm_id":id,"version":3}),
    )
    .await?;
    assert_eq!(
        root.get("/admin/role-events")
            .await?
            .as_array()
            .ok_or("events")?
            .len(),
        3
    );
    let admin_id = admin.get("/me").await?["id"]
        .as_str()
        .ok_or("id")?
        .to_owned();
    root.ok(
        "PUT",
        &format!("/admin/users/{admin_id}/role"),
        json!({"role":"member","version":1}),
    )
    .await?;
    assert_eq!(
        admin.send("GET", "/admin/tools", Value::Null).await?.status,
        401
    );
    Ok(())
}

#[sqlx::test]
async fn direct_tools_are_verified_idempotent_and_never_self_restored(pool: PgPool) -> TestResult {
    let [a, _, root, admin] = setup(&pool).await?;
    owner(&pool).await?;
    for u in [&a, &admin] {
        assert_eq!(
            u.keyed("/tool-submissions", direct(URL), Uuid::new_v4())
                .await?
                .0,
            403
        );
    }
    let mut invalid = direct(URL);
    invalid["publication"]["verified"] = json!(false);
    assert_eq!(
        root.keyed("/tool-submissions", invalid, Uuid::new_v4())
            .await?
            .0,
        422
    );
    assert_eq!(root.get("/me/tool-submissions").await?, json!([]));
    let key = Uuid::new_v4();
    let (one, two) = tokio::join!(
        root.keyed("/tool-submissions", direct(URL), key),
        root.keyed("/tool-submissions", direct(URL), key)
    );
    let one = one?;
    assert_eq!(one.0, 200);
    assert_eq!(two?, one);
    assert_eq!(
        root.keyed("/tool-submissions", direct(URL), Uuid::new_v4())
            .await?
            .0,
        409
    );
    assert_eq!(
        root.get("/me/tool-submissions").await?[0]["state"],
        "exempt"
    );
    assert_eq!(admin.get("/admin/tool-submissions").await?, json!([]));
    let tools = a.get("/tools").await?;
    assert_eq!(tools[0]["exempt"], true);
    let id = tools[0]["id"].as_str().ok_or("published tool")?;
    assert_eq!(a.get(&format!("/tools/{id}")).await?["exempt"], true);
    assert_eq!(
        a.send("GET", &format!("/tools/{id}/visit?version=1"), Value::Null)
            .await?
            .status,
        303
    );
    let url = format!("/admin/tools/{id}");
    let mut edit = decision(URL);
    edit["action"] = json!("save");
    root.ok("PUT", &url, edit.clone()).await?;
    admin
        .ok(
            "PUT",
            &url,
            json!({"action":"unlist","reason":"已失效","version":2}),
        )
        .await?;
    edit["version"] = json!(3);
    assert_eq!(root.send("PUT", &url, edit).await?.status, 403);
    assert_eq!(a.get("/tools").await?, json!([]));
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_events WHERE action IN ('tool.exempt','tool.self_update')"
        )
        .fetch_one(&pool)
        .await?,
        2
    );
    Ok(())
}

#[sqlx::test]
async fn pending_tools_require_individual_super_confirmation(pool: PgPool) -> TestResult {
    let [a, _, root, admin] = setup(&pool).await?;
    let mine = path(&root.create("/tool-submissions", draft_tool(URL)).await?);
    let other = path(&a.create("/tool-submissions", draft_tool(URL)).await?);
    owner(&pool).await?;
    let mut input = decision(URL);
    input["action"] = json!("exempt");
    assert_eq!(root.get("/tools").await?, json!([]));
    assert_eq!(root.send("POST", &other, input.clone()).await?.status, 404);
    assert_eq!(admin.send("POST", &mine, input.clone()).await?.status, 403);
    root.ok("POST", &mine, input.clone()).await?;
    assert_eq!(root.send("POST", &mine, input).await?.status, 409);
    assert_eq!(
        root.get("/admin/tool-submissions").await?[0]["state"],
        "pending"
    );
    Ok(())
}
