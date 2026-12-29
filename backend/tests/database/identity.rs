use super::{PgPool, TestResult, Uuid};
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{HeaderMap, Request, StatusCode},
};
use campus_api::auth::Settings;
use ring::hmac;
use serde_json::{Value, json};
use tower::ServiceExt;

const EMAIL: &str = "1234567890123456@qq.com";
const PASSWORD: &str = "synthetic-password-3";
const SECRET: [u8; 32] = [19; 32];
const ORIGIN: &str = "http://127.0.0.1:5173";

fn app(pool: &PgPool) -> Result<Router, Box<dyn std::error::Error>> {
    Ok(campus_api::router(
        pool.clone(),
        Settings::local_test(SECRET)?,
    ))
}

async fn seed(pool: &PgPool, purpose: &str) -> TestResult {
    let msg = format!("code:{purpose}:{EMAIL}:002815");
    let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &SECRET), msg.as_bytes());
    sqlx::query("INSERT INTO verification_codes(email_key,purpose,code_mac) VALUES($1,$2,$3)")
        .bind(EMAIL)
        .bind(purpose)
        .bind(tag.as_ref())
        .execute(pool)
        .await?;
    Ok(())
}
struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    bytes: Vec<u8>,
}
impl Reply {
    fn json(&self) -> serde_json::Result<Value> {
        serde_json::from_slice(&self.bytes)
    }
}
async fn call(
    app: &Router,
    path: &str,
    body: Value,
    cookie: &str,
    csrf: &str,
) -> Result<Reply, Box<dyn std::error::Error>> {
    let method = if body.is_null() {
        "GET"
    } else if path == "/me" {
        "PATCH"
    } else {
        "POST"
    };
    request_as(app, method, path, body, cookie, csrf).await
}

#[path = "activities.rs"]
mod activities;
#[path = "actors.rs"]
mod actors;
#[path = "teams.rs"]
mod teams;
#[path = "tools.rs"]
mod tools;

async fn request_as(
    app: &Router,
    method: &str,
    path: &str,
    body: Value,
    cookie: &str,
    csrf: &str,
) -> Result<Reply, Box<dyn std::error::Error>> {
    let request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("Origin", ORIGIN)
        .header("Content-Type", "application/json")
        .header("Cookie", cookie)
        .header("X-CSRF-Token", csrf)
        .extension(ConnectInfo(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            12345,
        ))))
        .body(Body::from(body.to_string()))?;
    let r = app.clone().oneshot(request).await?;
    let (parts, body) = r.into_parts();
    let bytes = to_bytes(body, 65536).await?.to_vec();
    assert!(!String::from_utf8_lossy(&bytes).contains("1234567890123456"));
    assert!(!String::from_utf8_lossy(&bytes).contains(PASSWORD));
    Ok(Reply {
        status: parts.status,
        headers: parts.headers,
        bytes,
    })
}
fn signup() -> Value {
    json!({"email":EMAIL,"nickname":"林同学","password":PASSWORD,"code":"002815"})
}
async fn registered(pool: &PgPool) -> Result<Router, Box<dyn std::error::Error>> {
    let app = app(pool)?;
    seed(pool, "register").await?;
    assert_eq!(
        call(&app, "/auth/register", signup(), "", "").await?.status,
        201
    );
    Ok(app)
}
async fn login(app: &Router) -> Result<(String, String), Box<dyn std::error::Error>> {
    let r = call(
        app,
        "/auth/login",
        json!({"email":EMAIL,"password":PASSWORD}),
        "",
        "",
    )
    .await?;
    assert_eq!(r.status, 204);
    let value = r.headers["set-cookie"].to_str()?;
    assert!(value.contains("HttpOnly") && value.contains("SameSite=Lax"));
    let cookie = value.split(';').next().ok_or("no cookie")?.to_owned();
    let me = call(app, "/me", Value::Null, &cookie, "").await?;
    assert_eq!(me.status, 200);
    let profile = me.json()?;
    let data = &profile["data"];
    assert_eq!(data["role"], "member");
    assert_eq!(data["email_verified"], true);
    assert!(data.get("email").is_none() && data.get("student_id").is_none());
    let csrf = data["csrf_token"].as_str().ok_or("no csrf")?;
    Ok((cookie, csrf.to_owned()))
}

#[sqlx::test]
async fn concurrent_registration_is_single_use_and_password_is_hashed(pool: PgPool) -> TestResult {
    let app = app(&pool)?;
    seed(&pool, "register").await?;
    let (a, b) = tokio::join!(
        call(&app, "/auth/register", signup(), "", ""),
        call(&app, "/auth/register", signup(), "", "")
    );
    let mut states = [a?.status.as_u16(), b?.status.as_u16()];
    states.sort();
    assert_eq!(states, [201, 422]);
    let rows = sqlx::query_scalar::<_, String>("SELECT password_hash FROM users")
        .fetch_all(&pool)
        .await?;
    assert_eq!(rows.len(), 1);
    assert!(rows[0].starts_with("$argon2id$") && !rows[0].contains(PASSWORD));
    assert_eq!(
        call(&app, "/auth/register", signup(), "", "").await?.status,
        422
    );
    let mut conn = pool.acquire().await?.detach();
    assert!(super::MIGRATOR.undo(&mut conn, 2).await.is_err());
    Ok(())
}

#[sqlx::test]
async fn codes_are_purpose_bound_expiring_and_limited(pool: PgPool) -> TestResult {
    let service = app(&pool)?;
    seed(&pool, "register").await?;
    assert_eq!(
        call(
            &service,
            "/auth/password-resets",
            json!({"email":EMAIL,"new_password":PASSWORD,"code":"002815"}),
            "",
            ""
        )
        .await?
        .status,
        422
    );
    let mut invalid = signup();
    invalid["code"] = json!("888888");
    for _ in 0..5 {
        assert_eq!(
            call(&service, "/auth/register", invalid.clone(), "", "")
                .await?
                .status,
            422
        );
    }
    assert_eq!(
        call(&service, "/auth/register", signup(), "", "")
            .await?
            .status,
        429
    );
    assert_eq!(
        call(&app(&pool)?, "/auth/register", signup(), "", "")
            .await?
            .status,
        422
    );
    sqlx::query("UPDATE verification_codes SET attempts=0,created_at=now()-interval '10 minutes',expires_at=now()-interval '1 minute'").execute(&pool).await?;
    assert_eq!(
        call(&app(&pool)?, "/auth/register", signup(), "", "")
            .await?
            .status,
        422
    );
    Ok(())
}

#[sqlx::test]
async fn reset_revokes_every_session_and_prevents_replay(pool: PgPool) -> TestResult {
    let app = registered(&pool).await?;
    let (a, _) = login(&app).await?;
    let (b, _) = login(&app).await?;
    assert_ne!(a, b);
    seed(&pool, "reset").await?;
    let reset = json!({"email":EMAIL,"code":"002815","new_password":"updated-password-example"});
    assert_eq!(
        call(&app, "/auth/password-resets", reset.clone(), "", "")
            .await?
            .status,
        204
    );
    assert_eq!(
        call(&app, "/auth/password-resets", reset, "", "")
            .await?
            .status,
        422
    );
    for old in [a, b] {
        assert_eq!(call(&app, "/me", Value::Null, &old, "").await?.status, 401);
    }
    assert_eq!(
        call(
            &app,
            "/auth/login",
            json!({"email":EMAIL,"password":PASSWORD}),
            "",
            ""
        )
        .await?
        .status,
        401
    );
    assert_eq!(
        call(
            &app,
            "/auth/login",
            json!({"email":EMAIL,"password":"updated-password-example"}),
            "",
            ""
        )
        .await?
        .status,
        204
    );
    Ok(())
}

#[sqlx::test]
async fn edit_csrf_avatar_revocation_and_logout(pool: PgPool) -> TestResult {
    let app = registered(&pool).await?;
    let (a, csrf) = login(&app).await?;
    let (b, csrf_b) = login(&app).await?;
    assert_eq!(
        call(&app, "/me", json!({"role":"admin"}), &a, &csrf)
            .await?
            .status,
        422
    );
    for bad in ["", csrf_b.as_str()] {
        assert_eq!(
            call(&app, "/me", json!({"nickname":"别名"}), &a, bad)
                .await?
                .status,
            403
        );
    }
    let reply = call(
        &app,
        "/me",
        json!({"avatar_consent":true,"nickname":"新名字"}),
        &a,
        &csrf,
    )
    .await?;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.json()?["data"]["nickname"], "新名字");
    assert!(reply.json()?["data"]["avatar_path"].is_null());
    let key = Uuid::new_v4();
    sqlx::query("INSERT INTO avatar_cache(user_id,permission,opaque_key,jpeg) SELECT id,avatar_permission,$1,$2 FROM users")
        .bind(key).bind([255u8,216,255,217].to_vec()).execute(&pool).await?;
    let path = format!("/avatars/{key}");
    assert_eq!(call(&app, &path, Value::Null, "", "").await?.status, 200);
    assert_eq!(
        call(&app, "/me", Value::Null, &a, "").await?.json()?["data"]["avatar_path"],
        format!("/api/v1{path}")
    );
    assert_eq!(
        call(&app, "/me", json!({"avatar_consent":false}), &a, &csrf)
            .await?
            .status,
        200
    );
    assert_eq!(call(&app, &path, Value::Null, "", "").await?.status, 404);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM avatar_cache")
            .fetch_one(&pool)
            .await?,
        0
    );
    assert_eq!(
        call(&app, "/auth/logout", json!({}), &a, &csrf)
            .await?
            .status,
        204
    );
    assert_eq!(call(&app, "/me", Value::Null, &a, "").await?.status, 401);
    assert_eq!(call(&app, "/me", Value::Null, &b, "").await?.status, 200);
    Ok(())
}

#[sqlx::test]
async fn missing_origin_idle_absolute_ban_and_throttle(pool: PgPool) -> TestResult {
    let app = registered(&pool).await?;
    let rejected = app
        .clone()
        .oneshot(Request::post("/api/v1/auth/login").body(Body::empty())?)
        .await?;
    assert_eq!(rejected.status(), 403);
    for stmt in [
        "UPDATE sessions SET last_seen_at=now()-interval '31 minutes'",
        "UPDATE sessions SET created_at=now()-interval '9 days',expires_at=now()-interval '1 day'",
        "UPDATE users SET status='banned'",
    ] {
        let (cookie, _) = login(&app).await?;
        sqlx::query(stmt).execute(&pool).await?;
        assert_eq!(
            call(&app, "/me", Value::Null, &cookie, "").await?.status,
            401
        );
    }
    for expected in [401, 401, 429] {
        let resp = call(
            &app,
            "/auth/login",
            json!({"email":EMAIL,"password":PASSWORD}),
            "",
            "",
        )
        .await?;
        assert_eq!(resp.status, expected);
        if expected == 429 {
            assert!(resp.headers.contains_key("retry-after"));
        }
    }
    Ok(())
}
