use super::*;
use time::{Duration as TimeDelta, OffsetDateTime, format_description::well_known::Rfc3339};

type Setup = (Router, String, String);
async fn setup(pool: &PgPool) -> Result<Setup, Box<dyn std::error::Error>> {
    let app = registered(pool).await?;
    let (cookie, csrf) = login(&app).await?;
    sqlx::query("UPDATE users SET role='admin'")
        .execute(pool)
        .await?;
    Ok((app, cookie, csrf))
}
fn form() -> Value {
    let now = OffsetDateTime::now_utc();
    json!({"title":"测试活动","version":0,"place":"实验室","eligibility":"校内同学","description":"介绍",
  "starts_at":(now+TimeDelta::days(1)).format(&Rfc3339).ok(),"ends_at":(now+TimeDelta::days(2)).format(&Rfc3339).ok(),"signup_start":(now-TimeDelta::hours(1)).format(&Rfc3339).ok(),
  "signup_end":(now+TimeDelta::hours(1)).format(&Rfc3339).ok(),"mode":"form","questions":[
   {"label":"方向","kind":"multiple","required":true,"options":["开发","算法"]},
   {"label":"备注","kind":"text","required":false,"options":[]}
  ],"signup_url":"","recap":"回顾内容","team_keyword":"算法","published":true})
}
async fn create(
    app: &Router,
    c: &str,
    t: &str,
    v: Value,
) -> Result<String, Box<dyn std::error::Error>> {
    let response = call(app, "/admin/activities", v, c, t).await?;
    assert_eq!(response.status, 200);
    Ok(response.json()?["data"]["id"]
        .as_str()
        .ok_or("missing id")?
        .to_string())
}
fn entry() -> Value {
    json!({"answers":[["开发","算法"],[" =SUM(1,2)"]],"version":1,"consent":true})
}

#[sqlx::test]
async fn club_requires_admin_csrf_and_current_version(pool: PgPool) -> TestResult {
    let app = registered(&pool).await?;
    let (c, t) = login(&app).await?;
    let mut club = call(&app, "/club", Value::Null, "", "").await?.json()?["data"].clone();
    club["intro"] = json!("新简介");
    assert_eq!(
        request_as(&app, "PUT", "/admin/club", club.clone(), &c, &t)
            .await?
            .status,
        403
    );
    assert_eq!(
        call(&app, "/admin/activities", Value::Null, &c, "")
            .await?
            .status,
        403
    );
    sqlx::query("UPDATE users SET role='admin'")
        .execute(&pool)
        .await?;
    assert_eq!(
        request_as(&app, "PUT", "/admin/club", club.clone(), &c, "")
            .await?
            .status,
        403
    );
    assert_eq!(
        request_as(&app, "PUT", "/admin/club", club.clone(), &c, &t)
            .await?
            .status,
        200
    );
    assert_eq!(
        request_as(&app, "PUT", "/admin/club", club, &c, &t)
            .await?
            .status,
        409
    );
    assert_eq!(
        call(&app, "/club", Value::Null, "", "").await?.json()?["data"]["intro"],
        "新简介"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_events WHERE action='club.update'"
        )
        .fetch_one(&pool)
        .await?,
        1
    );
    Ok(())
}
#[sqlx::test]
async fn published_draft_window_and_recap(pool: PgPool) -> TestResult {
    let (app, c, t) = setup(&pool).await?;
    let mut a = form();
    a["published"] = json!(false);
    a["mode"] = json!("external");
    a["questions"] = json!([]);
    a["signup_url"] = json!("javascript:alert(1)");
    assert_eq!(
        call(&app, "/admin/activities", a.clone(), &c, &t)
            .await?
            .status,
        422
    );
    a["signup_url"] = json!("https://docs.qq.com/form/page/demo");
    let id = create(&app, &c, &t, a.clone()).await?;
    let path = format!("/activities/{id}");
    assert_eq!(call(&app, &path, Value::Null, "", "").await?.status, 404);
    assert_eq!(
        call(&app, "/activities", Value::Null, "", "")
            .await?
            .json()?["data"]["items"],
        json!([])
    );
    a["published"] = json!(true);
    a["version"] = json!(1);
    let manage = format!("/admin{path}");
    assert_eq!(
        request_as(&app, "PUT", &manage, a.clone(), &c, &t)
            .await?
            .status,
        200
    );
    assert_eq!(
        request_as(&app, "PUT", &manage, a, &c, &t).await?.status,
        409
    );
    let open = call(&app, &path, Value::Null, "", "").await?.json()?;
    assert_eq!(open["data"]["state"], "open");
    assert_eq!(open["data"]["activity"]["recap"], "");
    assert_eq!(
        open["data"]["activity"]["signup_url"],
        "https://docs.qq.com/form/page/demo"
    );
    sqlx::query("UPDATE activities SET signup_start=now()+interval '5 minutes'")
        .execute(&pool)
        .await?;
    let early = call(&app, "/activities", Value::Null, "", "")
        .await?
        .json()?;
    assert_eq!(early["data"]["items"][0]["state"], "upcoming");
    assert!(!early.to_string().contains("docs.qq.com"));
    sqlx::query("UPDATE activities SET starts_at=now()-interval '2 hours',ends_at=now(),signup_start=now()-interval '4 hours',signup_end=now()").execute(&pool).await?;
    let past = call(&app, "/activities", Value::Null, "", "")
        .await?
        .json()?;
    assert_eq!(past["data"]["retrospective"], true);
    assert_eq!(past["data"]["items"][0]["state"], "closed");
    assert_eq!(past["data"]["items"][0]["activity"]["recap"], "回顾内容");
    assert!(!past.to_string().contains("docs.qq.com"));
    Ok(())
}
#[sqlx::test]
async fn concurrent_registration_receipt_lock_and_csv(pool: PgPool) -> TestResult {
    let (app, c, t) = setup(&pool).await?;
    let id = create(&app, &c, &t, form()).await?;
    let manage = format!("/admin/activities/{id}");
    let path = format!("/activities/{id}/registration");
    let export = format!("{manage}/export");
    sqlx::query("UPDATE users SET role='member'")
        .execute(&pool)
        .await?;
    assert_eq!(call(&app, &path, entry(), "", "").await?.status, 401);
    assert_eq!(call(&app, &path, entry(), &c, "").await?.status, 403);
    for answers in [
        json!([]),
        json!([[], []]),
        json!([["开发"], ["123456789"]]),
        json!([["其他"], []]),
    ] {
        let mut bad = entry();
        bad["answers"] = answers;
        assert_eq!(call(&app, &path, bad, &c, &t).await?.status, 422);
    }
    let (a, b) = tokio::join!(
        call(&app, &path, entry(), &c, &t),
        call(&app, &path, entry(), &c, &t)
    );
    let mut states = [a?.status.as_u16(), b?.status.as_u16()];
    states.sort();
    assert_eq!(states, [200, 409]);
    let data = call(&app, &path, Value::Null, &c, "").await?.json()?;
    assert!(data["data"]["submitted_at"].is_string());
    assert!(!data.to_string().contains("SUM"));
    assert_eq!(call(&app, &export, json!({}), &c, &t).await?.status, 403);
    sqlx::query("UPDATE users SET role='admin'")
        .execute(&pool)
        .await?;
    let result = call(&app, &manage, Value::Null, &c, "").await?.json()?;
    assert_eq!(result["data"]["registrations"], 1);
    let mut changed = result["data"]["activity"].clone();
    changed["questions"][0]["label"] = json!("改题");
    assert_eq!(
        request_as(&app, "PUT", &manage, changed, &c, &t)
            .await?
            .status,
        409
    );
    assert_eq!(call(&app, &export, json!({}), &c, "").await?.status, 403);
    // Cross multiple 100-row export batches and the 500-row cleanup boundary.
    sqlx::query("WITH people AS (
        INSERT INTO users(public_id,email_key,password_hash,nickname)
        SELECT gen_random_uuid(),(900000+n)::text||'@qq.com',u.password_hash,'临时成员'
        FROM users u CROSS JOIN generate_series(1,500) n WHERE u.role='admin' RETURNING id
    ) INSERT INTO activity_registrations(activity_id,user_id,nickname,answers,submitted_at)
      SELECT a.id,p.id,'临时成员','[[\"算法\"],[]]'::jsonb,now() FROM people p CROSS JOIN activities a")
        .execute(&pool).await?;
    assert_eq!(campus_api::db::purge_registrations(&pool).await?, 0);
    let csv = call(&app, &export, json!({}), &c, &t).await?;
    assert_eq!(csv.status, 200);
    assert_eq!(csv.headers["content-type"], "text/csv; charset=utf-8");
    let text = String::from_utf8(csv.bytes)?;
    assert_eq!(text.lines().count(), 502);
    assert_eq!(text.matches("临时成员").count(), 500);
    assert!(
        text.starts_with('\u{feff}')
            && text.contains("林同学")
            && text.contains("开发、算法")
            && text.contains("' =SUM(1,2)")
            && !text.contains(EMAIL)
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit_events WHERE action='activity.export'"
        )
        .fetch_one(&pool)
        .await?,
        1
    );
    sqlx::query("UPDATE activities SET starts_at=now()-interval '100 days',ends_at=now()-interval '99 days',signup_start=now()-interval '102 days',signup_end=now()-interval '101 days'").execute(&pool).await?;
    assert_eq!(call(&app, &export, json!({}), &c, &t).await?.status, 409);
    assert_eq!(
        call(&app, &path, Value::Null, &c, "").await?.json()?["data"]["submitted_at"],
        Value::Null
    );
    assert_eq!(campus_api::db::purge_registrations(&pool).await?, 500);
    assert_eq!(campus_api::db::purge_registrations(&pool).await?, 1);
    assert_eq!(campus_api::db::purge_registrations(&pool).await?, 0);
    Ok(())
}
#[sqlx::test]
async fn stale_or_closed_form_rejects_submissions_and_down_migration(pool: PgPool) -> TestResult {
    let (app, c, t) = setup(&pool).await?;
    let mut a = form();
    a["questions"][0]["label"] = json!("学号");
    assert_eq!(
        call(&app, "/admin/activities", a, &c, &t).await?.status,
        422
    );
    let id = create(&app, &c, &t, form()).await?;
    let path = format!("/activities/{id}/registration");
    let mut stale = entry();
    stale["version"] = json!(2);
    assert_eq!(call(&app, &path, stale, &c, &t).await?.status, 409);
    let mut no = entry();
    no["consent"] = json!(false);
    assert_eq!(call(&app, &path, no, &c, &t).await?.status, 422);
    sqlx::query("UPDATE activities SET signup_end=now()")
        .execute(&pool)
        .await?;
    assert_eq!(call(&app, &path, entry(), &c, &t).await?.status, 409);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM activity_registrations")
            .fetch_one(&pool)
            .await?,
        0
    );
    let mut conn = pool.acquire().await?.detach();
    assert!(campus_api::db::MIGRATOR.undo(&mut conn, 3).await.is_err());
    Ok(())
}
