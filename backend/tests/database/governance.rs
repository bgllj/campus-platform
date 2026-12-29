use super::*;
async fn take(admin: &User, id: &str) -> TestResult {
    admin
        .ok(
            "POST",
            &format!("/admin/reports/{id}/assign"),
            json!({"action":"claim","version":1}),
        )
        .await
}
async fn lift(admin: &User) -> TestResult {
    let list = admin.get("/admin/sanctions").await?;
    let path = format!(
        "/admin/sanctions/{}/revoke",
        list[0]["id"].as_str().ok_or("missing sanction")?
    );
    let body = json!({"version":list[0]["version"],"reason":"复核解除"});
    admin.ok("POST", &path, body.clone()).await?;
    assert_eq!(admin.send("POST", &path, body).await?.status, 409);
    assert_eq!(admin.get("/admin/sanctions").await?, json!([]));
    Ok(())
}
#[sqlx::test]
async fn handoff_visibility_and_case_audit(pool: PgPool) -> TestResult {
    let [c, b, d, a] = setup(&pool).await?;
    sqlx::query("UPDATE users SET role='admin' WHERE nickname IN ('同学3','同学2')")
        .execute(&pool)
        .await?;
    let key = Uuid::new_v4();
    let input = json!({"explanation":"页面显示异常"});
    let (status, res) = b.keyed("/feedback", input.clone(), key).await?;
    assert_eq!(status, 200);
    assert_eq!(res, b.keyed("/feedback", input, key).await?.1);
    let base = format!("/admin/reports/{}", res["data"].as_str().ok_or("no id")?);
    let path = format!("{base}/assign");
    let claim = json!({"version":1,"action":"claim"});
    assert_eq!(c.send("POST", &path, claim.clone()).await?.status, 403);
    assert_eq!(b.get("/admin/reports").await?, json!([]));
    assert_eq!(b.send("POST", &path, claim.clone()).await?.status, 403);
    let (l, r) = tokio::join!(
        a.send("POST", &path, claim.clone()),
        d.send("POST", &path, claim.clone())
    );
    let pair = (l?.status.as_u16(), r?.status.as_u16());
    assert!(matches!(pair, (200, 409) | (409, 200)));
    let (owner, next) = if pair.0 == 200 { (&a, &d) } else { (&d, &a) };
    assert_eq!(
        owner.get("/admin/reports").await?[0]["explanation"],
        "页面显示异常"
    );
    assert_eq!(next.get("/admin/reports").await?, json!([]));
    let end = format!("{base}/resolution");
    assert_eq!(
        next.send(
            "POST",
            &end,
            json!({"version":2,"action":"resolve","reason":"已修复"})
        )
        .await?
        .status,
        403
    );
    owner
        .ok("POST", &path, json!({"version":2,"action":"release"}))
        .await?;
    next.ok("POST", &path, json!({"version":3,"action":"claim"}))
        .await?;
    next.ok(
        "POST",
        &end,
        json!({"version":4,"action":"resolve","reason":"已修复"}),
    )
    .await?;
    let events = a.get("/admin/case-events").await?;
    assert_eq!(events.as_array().ok_or("events")?.len(), 4);
    assert!(!events.to_string().contains("页面显示"));
    assert_eq!(
        b.get("/me/feedback").await?["items"][0]["outcome"],
        "已处理 · 已修复"
    );
    assert_eq!(c.get("/me/feedback").await?["items"], json!([]));
    Ok(())
}
#[sqlx::test]
async fn old_revision_and_admin_target_are_protected(pool: PgPool) -> TestResult {
    let [c, b, _, a] = setup(&pool).await?;
    let t = c.create("/teams", draft()).await?;
    let input = json!({"team_id":t,"revision":1,"explanation":"其他违规"});
    assert_eq!(
        c.keyed("/feedback", input.clone(), Uuid::new_v4()).await?.0,
        403
    );
    let id = b.create("/feedback", input.clone()).await?;
    assert_eq!(
        b.keyed("/feedback", input.clone(), Uuid::new_v4()).await?.0,
        409
    );
    take(&a, &id).await?;
    let mut changed = draft();
    changed["title"] = json!("新版本");
    changed["version"] = json!(1);
    c.ok("PATCH", &format!("/teams/{t}"), changed).await?;
    let path = format!("/admin/reports/{id}/resolution");
    let ban = json!({"action":"resolve","version":2,"sanction":"ban","reason":"已复核"});
    assert_eq!(a.send("POST", &path, ban.clone()).await?.status, 409);
    a.ok(
        "POST",
        &path,
        json!({"action":"dismiss","version":2,"reason":"旧版本已变更"}),
    )
    .await?;
    assert_eq!(b.keyed("/feedback", input, Uuid::new_v4()).await?.0, 409);
    let second = b
        .create(
            "/feedback",
            json!({"team_id":t,"revision":2,"explanation":"垃圾广告"}),
        )
        .await?;
    take(&a, &second).await?;
    sqlx::query("UPDATE users SET role='admin' WHERE nickname='同学1'")
        .execute(&pool)
        .await?;
    assert_eq!(
        a.send("POST", &format!("/admin/reports/{second}/resolution"), ban)
            .await?
            .status,
        403
    );
    assert_eq!(c.get("/admin/reports").await?, json!([]));
    Ok(())
}
#[sqlx::test]
async fn ban_revokes_all_sessions_pauses_captain_and_rolls_back(pool: PgPool) -> TestResult {
    let [c, b, _, a] = setup(&pool).await?;
    let t = c.create("/teams", draft()).await?;
    admit(&c, &b, &t).await?;
    let (addr, server) = listen(&c).await?;
    let mut w1 = connect(&c, addr).await?;
    let mut w2 = connect(&c, addr).await?;
    let id = b
        .create(
            "/feedback",
            json!({"team_id":t,"revision":1,"explanation":"垃圾广告"}),
        )
        .await?;
    take(&a, &id).await?;
    let path = format!("/admin/reports/{id}/resolution");
    let ban = json!({"action":"resolve","version":2,"sanction":"ban","reason":"反复违规"});
    let mut simultaneous = pool.begin().await?;
    sqlx::query("SELECT FROM users WHERE nickname='同学1' FOR SHARE")
        .execute(&mut *simultaneous)
        .await?;
    assert_eq!(a.send("POST", &path, ban.clone()).await?.status, 409);
    simultaneous.rollback().await?;
    sqlx::query("ALTER TABLE audit_events ADD CONSTRAINT fail_close CHECK(action<>'case.close')")
        .execute(&pool)
        .await?;
    assert_eq!(a.send("POST", &path, ban.clone()).await?.status, 503);
    assert_eq!(a.get("/admin/sanctions").await?, json!([]));
    assert!(c.get("/me").await?["id"].is_string());
    sqlx::query("ALTER TABLE audit_events DROP CONSTRAINT fail_close")
        .execute(&pool)
        .await?;
    a.ok("POST", &path, ban).await?;
    for ws in [&mut w1, &mut w2] {
        recv(ws, "session.revoked").await?;
    }
    assert_eq!(c.send("GET", "/me", Value::Null).await?.status, 401);
    let detail = format!("/teams/{t}");
    assert_eq!(b.get(&detail).await?["state"], "paused");
    assert_eq!(a.send("GET", &detail, Value::Null).await?.status, 404);
    lift(&a).await?;
    assert_eq!(b.get(&detail).await?["state"], "full");
    assert_eq!(c.send("GET", "/me", Value::Null).await?.status, 401);
    server.abort();
    Ok(())
}
#[sqlx::test]
async fn evidence_scope_retention_redaction_and_account_mute(pool: PgPool) -> TestResult {
    let [c, b, d, a] = setup(&pool).await?;
    sqlx::query("UPDATE users SET role='admin' WHERE nickname='同学3'")
        .execute(&pool)
        .await?;
    let team = c.create("/teams", draft()).await?;
    admit(&c, &b, &team).await?;
    let member = b.get("/rooms").await?["rooms"][0].clone();
    let r = &member["id"];
    let path = format!("/rooms/{}/messages", r.as_str().ok_or("room")?);
    let (addr, server) = listen(&c).await?;
    let mut w = connect(&c, addr).await?;
    send(&mut w, sub(r, "0")).await?;
    recv(&mut w, "ack").await?;
    for body in ["仅此消息", "无关内容"] {
        send(&mut w, msg(r, body)).await?;
        recv(&mut w, "ack").await?;
    }
    let mut cases = vec![];
    for n in 1..=2 {
        let res = b
            .send(
                "POST",
                &format!("{path}/{n}/reports"),
                json!({"kind":"abuse","membership_id":member["membership_id"]}),
            )
            .await?
            .json()?;
        cases.push(res["data"].as_str().ok_or("report")?.to_owned());
    }
    let base = format!("/admin/reports/{}", cases[0]);
    let view = format!("{base}/evidence-access");
    let purpose = json!({"version":2,"purpose":"verify"});
    take(&a, &cases[0]).await?;
    take(&d, &cases[1]).await?;
    assert!(
        !a.get("/admin/reports")
            .await?
            .to_string()
            .contains("仅此消息")
    );
    assert_eq!(d.send("POST", &view, purpose.clone()).await?.status, 403);
    assert_eq!(
        a.send("POST", &view, json!({"version":2,"purpose":""}))
            .await?
            .status,
        422
    );
    assert_eq!(a.send("GET", &path, Value::Null).await?.status, 403);
    sqlx::query("UPDATE chat_reports SET review_due_at=now()-interval '1 day'")
        .execute(&pool)
        .await?;
    assert_eq!(a.send("POST", &view, purpose).await?.status, 403);
    a.ok(
        "POST",
        &format!("{base}/review"),
        json!({"version":2,"purpose":"pending"}),
    )
    .await?;
    let req = json!({"version":3,"purpose":"verify"});
    let action =
        json!({"version":3,"action":"remove","reason":"已核实违规","sanction":"mute","minutes":15});
    let end = format!("{base}/resolution");
    assert_eq!(a.send("POST", &end, action.clone()).await?.status, 403);
    sqlx::query("ALTER TABLE audit_events ADD CONSTRAINT fail_read CHECK(action<>'case.evidence')")
        .execute(&pool)
        .await?;
    assert_eq!(a.send("POST", &view, req.clone()).await?.status, 503);
    sqlx::query("ALTER TABLE audit_events DROP CONSTRAINT fail_read")
        .execute(&pool)
        .await?;
    let out = a.send("POST", &view, req.clone()).await?.json()?;
    assert_eq!(out["data"]["body"], "仅此消息");
    assert_eq!(out["data"].as_object().ok_or("snapshot")?.len(), 2);
    a.ok("POST", &end, action).await?;
    recv(&mut w, "message.hidden").await?;
    assert_eq!(a.send("POST", &view, req).await?.status, 409);
    assert!(b.get(&path).await?["items"][0]["body"].is_null());
    assert_eq!(c.keyed("/teams", draft(), Uuid::new_v4()).await?.0, 403);
    assert_eq!(
        c.keyed(
            &format!("/teams/{team}/comments"),
            json!({"body":"测试"}),
            Uuid::new_v4()
        )
        .await?
        .0,
        403
    );
    assert!(c.get("/me/feedback").await?["muted_until"].is_string());
    c.create("/feedback", json!({"explanation":"申请复核"}))
        .await?;
    send(&mut w, msg(r, "测试发言")).await?;
    assert_eq!(recv(&mut w, "error").await?["code"], "MUTED");
    lift(&a).await?;
    send(&mut w, msg(r, "解除后发言")).await?;
    recv(&mut w, "ack").await?;
    server.abort();
    Ok(())
}

#[sqlx::test]
async fn recusal_and_assignment_precede_queue_pagination(pool: PgPool) -> TestResult {
    let [reporter, _, other, admin] = setup(&pool).await?;
    sqlx::query("UPDATE users SET role='admin' WHERE nickname='同学3'")
        .execute(&pool)
        .await?;
    let body = json!({"explanation":"小屏表单显示问题"});
    admin.create("/feedback", body.clone()).await?;
    let busy = reporter.create("/feedback", body.clone()).await?;
    take(&other, &busy).await?;
    let free = reporter.create("/feedback", body.clone()).await?;
    let mine = reporter.create("/feedback", body).await?;
    take(&admin, &mine).await?;
    let first = admin.get("/admin/reports?page_size=1").await?;
    assert_eq!(first[0]["id"], mine);
    assert_eq!(first[0]["explanation"], "小屏表单显示问题");
    let second = admin.get("/admin/reports?page=2&page_size=1").await?;
    assert_eq!(second[0]["id"], free);
    assert!(second[0]["explanation"].is_null());
    assert_eq!(
        admin.get("/admin/reports?page=3&page_size=1").await?,
        json!([])
    );
    Ok(())
}
