use super::{ApiError, Auth, Client, Result, Settings, avatar, codes::random, credentials};
use crate::{
    access::{Actor, Role},
    error::ErrorResponse,
};
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use ring::{digest, hmac};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Login {
    email: String,
    #[schema(write_only, min_length = 12, max_length = 128)]
    password: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Update {
    #[schema(min_length = 1, max_length = 24)]
    nickname: Option<String>,
    avatar_consent: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub struct Profile {
    id: Uuid,
    nickname: String,
    avatar_path: Option<String>,
    avatar_consent: bool,
    email_verified: bool,
    role: String,
    csrf_token: String,
}
#[derive(Serialize, ToSchema)]
pub struct Account {
    data: Profile,
}

fn token(headers: &HeaderMap, settings: &Settings) -> Result<String> {
    let mut values = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|s| s.trim().split_once('='))
        .filter_map(|(k, v)| (k == settings.cookie_name()).then_some(v));
    let raw = values.next().ok_or(ApiError::Unauthenticated)?;
    if values.next().is_some() || raw.len() != 64 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ApiError::Unauthenticated);
    }
    Ok(raw.to_owned())
}
fn fingerprint(raw: &str) -> Vec<u8> {
    digest::digest(&digest::SHA256, raw.as_bytes())
        .as_ref()
        .to_vec()
}
fn with_cookie(s: &Auth, raw: &str) -> Result<Response> {
    let age = if raw.is_empty() { 0 } else { 604800 };
    let secure = if s.settings.secure { "; Secure" } else { "" };
    let value = format!(
        "{}={raw}; Path=/; Max-Age={age}; HttpOnly; SameSite=Lax{secure}",
        s.settings.cookie_name()
    );
    let mut header = HeaderValue::from_str(&value).map_err(|_| ApiError::Internal)?;
    header.set_sensitive(true);
    Ok(([(header::SET_COOKIE, header)], StatusCode::NO_CONTENT).into_response())
}

/// 登录成功后设置不透明 HttpOnly Cookie，使用 GET /me 获取个人资料和 CSRF 令牌。
#[utoipa::path(post,path="/api/v1/auth/login",request_body=Login,responses(
    (status=204,description="登录成功",headers(("Set-Cookie"=String))),
    (status=401,description="凭据无效或账号不可用",body=ErrorResponse),
    (status=403,description="来源不符",body=ErrorResponse),
    (status=422,description="字段无效",body=ErrorResponse),
    (status=429,description="请求过于频繁",body=ErrorResponse)))]
pub(super) async fn login(
    State(s): State<Auth>,
    Extension(Client(ip)): Extension<Client>,
    headers: HeaderMap,
    Json(input): Json<Login>,
) -> Result<Response> {
    let email = credentials::email(&input.email)?;
    s.limits.attempt(ip, &email, "login")?;
    let hash = sqlx::query_scalar::<_, String>(
        "SELECT password_hash FROM users WHERE email_key=$1 AND status='active'",
    )
    .bind(&email)
    .fetch_optional(&s.pool)
    .await?;
    let hash = credentials::verify(&s, input.password, hash).await?;
    let raw = hex::encode(random::<32>()?);
    let mut tx = s.pool.begin().await?;
    // A reset or ban while Argon2 runs invalidates the optimistic password check.
    let user=sqlx::query_scalar::<_,i64>("SELECT id FROM users WHERE email_key=$1 AND password_hash=$2 AND status='active' FOR UPDATE")
        .bind(email).bind(hash).fetch_optional(&mut *tx).await?.ok_or(ApiError::Unauthenticated)?;
    let mut previous = None;
    if let Ok(old) = token(&headers, &s.settings) {
        previous=sqlx::query_scalar::<_,i64>(
            "UPDATE sessions SET revoked_at=now() WHERE token_digest=$1 AND revoked_at IS NULL RETURNING user_id",
        )
        .bind(fingerprint(&old))
        .fetch_optional(&mut *tx)
        .await?;
    }
    sqlx::query("INSERT INTO sessions(user_id,token_digest) VALUES($1,$2)")
        .bind(user)
        .bind(fingerprint(&raw))
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE sessions SET revoked_at=now() WHERE id IN
        (SELECT id FROM sessions WHERE user_id=$1 AND revoked_at IS NULL ORDER BY id DESC OFFSET 10)")
        .bind(user).execute(&mut *tx).await?;
    tx.commit().await?;
    s.hub.session(user);
    if let Some(old) = previous {
        s.hub.session(old);
    }
    with_cookie(&s, &raw)
}

pub struct SignedIn {
    pub actor: Actor,
    user: i64,
    pub(crate) session: i64,
    csrf: String,
}

/// Shared server-side identity check. Protected writes must also check the CSRF header.
pub(crate) async fn authenticate(s: &Auth, headers: &HeaderMap, write: bool) -> Result<SignedIn> {
    let raw = token(headers, &s.settings)?;
    let csrf_payload = format!("csrf:{raw}");
    if write {
        let tag = headers
            .get("x-csrf-token")
            .and_then(|v| hex::decode(v.as_bytes()).ok())
            .ok_or(ApiError::Forbidden)?;
        hmac::verify(&s.settings.secret, csrf_payload.as_bytes(), &tag)
            .map_err(|_| ApiError::Forbidden)?;
    }
    let (session,user,role)=sqlx::query_as::<_,(i64,i64,String)>(
        "UPDATE sessions s SET last_seen_at=clock_timestamp() FROM users u
         WHERE s.token_digest=$1 AND s.user_id=u.id AND u.status='active' AND s.revoked_at IS NULL
           AND s.expires_at>clock_timestamp() AND s.last_seen_at>clock_timestamp()-interval '30 minutes'
         RETURNING s.id,s.user_id,u.role")
        .bind(fingerprint(&raw)).fetch_optional(&s.pool).await?.ok_or(ApiError::Unauthenticated)?;
    let role = match role.as_str() {
        "super_admin" => Role::SuperAdmin,
        "admin" => Role::Admin,
        "member" => Role::Member,
        _ => return Err(ApiError::Forbidden),
    };
    Ok(SignedIn {
        actor: Actor::new(user, role)?,
        user,
        session,
        csrf: hex::encode(hmac::sign(&s.settings.secret, csrf_payload.as_bytes()).as_ref()),
    })
}

#[derive(sqlx::FromRow)]
struct PrivateProfile {
    public_id: Uuid,
    nickname: String,
    role: String,
    consent: bool,
    opaque_key: Option<Uuid>,
}
async fn profile(s: &Auth, who: SignedIn) -> Result<Json<Account>> {
    let info=sqlx::query_as::<_,PrivateProfile>("SELECT u.public_id,u.nickname,u.role,u.avatar_permission IS NOT NULL AS consent,a.opaque_key
        FROM users u JOIN sessions s ON s.user_id=u.id
        LEFT JOIN avatar_cache a ON a.user_id=u.id AND a.permission=u.avatar_permission AND a.expires_at>now()
        WHERE u.id=$1 AND u.status='active' AND s.id=$2 AND s.revoked_at IS NULL AND s.expires_at>now()")
        .bind(who.user).bind(who.session).fetch_optional(&s.pool).await?.ok_or(ApiError::Unauthenticated)?;
    Ok(Json(Account {
        data: Profile {
            id: info.public_id,
            nickname: info.nickname,
            role: info.role,
            avatar_consent: info.consent,
            avatar_path: info.opaque_key.map(|k| format!("/api/v1/avatars/{k}")),
            email_verified: true,
            csrf_token: who.csrf,
        },
    }))
}

/// 读取本人资料和绑定当前会话的 CSRF 令牌。
#[utoipa::path(get,path="/api/v1/me",security(("session"=[])),responses(
    (status=200,description="当前账号",body=Account),
    (status=401,description="请登录",body=ErrorResponse)))]
pub(super) async fn me(State(s): State<Auth>, headers: HeaderMap) -> Result<Json<Account>> {
    let who = authenticate(&s, &headers, false).await?;
    avatar::refresh(&s, who.user).await;
    profile(&s, who).await
}

/// 仅修改本人昵称或 QQ 头像授权。撤回同时删除缓存。
#[utoipa::path(patch,path="/api/v1/me",security(("session"=[])),params(("X-CSRF-Token"=String,Header)),request_body=Update,responses(
    (status=200,description="已更新",body=Account),
    (status=401,description="请登录",body=ErrorResponse),
    (status=403,description="来源或 CSRF 校验未通过",body=ErrorResponse),
    (status=422,description="字段无效",body=ErrorResponse)))]
pub(super) async fn edit(
    State(s): State<Auth>,
    headers: HeaderMap,
    Json(input): Json<Update>,
) -> Result<Json<Account>> {
    let who = authenticate(&s, &headers, true).await?;
    if input.nickname.is_none() && input.avatar_consent.is_none() {
        return Err(ApiError::ValidationFailed);
    }
    let name = input
        .nickname
        .as_deref()
        .map(credentials::nickname)
        .transpose()?;
    let mut tx = s.pool.begin().await?;
    let existing=sqlx::query_scalar::<_,bool>("SELECT avatar_permission IS NOT NULL FROM users WHERE id=$1 AND status='active' FOR UPDATE")
        .bind(who.user).fetch_optional(&mut *tx).await?.ok_or(ApiError::Unauthenticated)?;
    let owner=sqlx::query_scalar::<_,i64>("SELECT user_id FROM sessions WHERE id=$1 AND revoked_at IS NULL AND expires_at>clock_timestamp() FOR UPDATE")
        .bind(who.session).fetch_optional(&mut *tx).await?.ok_or(ApiError::Unauthenticated)?;
    who.actor.require_owner(owner)?;
    if name.is_some() || input.avatar_consent == Some(true) {
        crate::governance::may_post(&mut tx, owner).await?;
    }
    if let Some(consent) = input.avatar_consent.filter(|v| *v != existing) {
        sqlx::query("DELETE FROM avatar_cache WHERE user_id=$1")
            .bind(owner)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE users SET avatar_permission=$2,avatar_consent_at=CASE WHEN $2::uuid IS NOT NULL THEN now() END,avatar_retry_at=NULL WHERE id=$1")
            .bind(owner).bind(consent.then(Uuid::new_v4)).execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE users SET nickname=COALESCE($2,nickname),updated_at=now(),version=version+1 WHERE id=$1")
        .bind(owner).bind(name).execute(&mut *tx).await?;
    tx.commit().await?;
    if input.avatar_consent == Some(true) {
        avatar::refresh(&s, owner).await;
    }
    profile(&s, who).await
}

/// 撤销当前会话并清除 Cookie。
#[utoipa::path(post,path="/api/v1/auth/logout",security(("session"=[])),params(("X-CSRF-Token"=String,Header)),responses(
    (status=204,description="已退出"),(status=401,description="会话已失效",body=ErrorResponse),
    (status=403,description="来源或 CSRF 校验未通过",body=ErrorResponse)))]
pub(super) async fn logout(State(s): State<Auth>, headers: HeaderMap) -> Result<Response> {
    let who = authenticate(&s, &headers, true).await?;
    sqlx::query("UPDATE sessions SET revoked_at=now() WHERE id=$1")
        .bind(who.session)
        .execute(&s.pool)
        .await?;
    s.hub.session(who.user);
    with_cookie(&s, "")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn https_cookie_is_host_only_and_duplicate_tokens_fail_closed()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let mut settings = Settings::local_test([9; 32])?;
        settings.secure = true;
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy_with(sqlx::postgres::PgConnectOptions::new());
        let state = crate::auth::service(pool, settings);
        let raw = hex::encode(random::<32>().map_err(|_| "randomness unavailable")?);
        let response = with_cookie(&state, &raw).map_err(|_| "invalid cookie")?;
        let header = response.headers()[header::SET_COOKIE].to_str()?;
        assert_eq!(
            header,
            format!(
                "__Host-ca_session={raw}; Path=/; Max-Age=604800; HttpOnly; SameSite=Lax; Secure"
            )
        );
        let mut headers = HeaderMap::new();
        let pair = HeaderValue::from_str(&format!("__Host-ca_session={raw}"))?;
        headers.append(header::COOKIE, pair.clone());
        assert_eq!(token(&headers, &state.settings), Ok(raw));
        headers.append(header::COOKIE, pair);
        assert_eq!(
            token(&headers, &state.settings),
            Err(ApiError::Unauthenticated)
        );
        Ok(())
    }
}
