use super::{
    ApiError, Auth, Client, Result,
    codes::{Purpose, VerifiedCode},
};
use crate::error::ErrorResponse;
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier},
};
use axum::{Extension, Json, extract::State, http::StatusCode};
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;
use utoipa::ToSchema;
use uuid::Uuid;

pub(super) fn email(input: &str) -> Result<String> {
    let email = input.trim().to_ascii_lowercase();
    let number = email
        .strip_suffix("@qq.com")
        .ok_or(ApiError::ValidationFailed)?;
    if !(1..=64).contains(&number.len())
        || number.starts_with('0')
        || !number.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(ApiError::ValidationFailed);
    }
    Ok(email)
}

pub(super) fn nickname(input: &str) -> Result<String> {
    let name: String = input.trim().nfkc().collect();
    let compact: String = name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    if !(1..=24).contains(&name.chars().count())
        || compact.is_empty()
        || name
            .chars()
            .any(|c| !(c.is_alphabetic() || c.is_ascii_digit() || " _-·".contains(c)))
        || name.chars().filter(char::is_ascii_digit).count() >= 5
        || ["qq", "微信", "wechat", "http", "加群"]
            .iter()
            .any(|s| compact.contains(s))
    {
        return Err(ApiError::ValidationFailed);
    }
    Ok(name)
}

enum PasswordJob {
    Hash,
    Verify(Option<String>),
}
async fn compute(s: &Auth, password: String, job: PasswordJob) -> Result<String> {
    if !(12..=128).contains(&password.chars().count()) {
        return Err(ApiError::ValidationFailed);
    }
    let permit = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        s.hashing.clone().acquire_owned(),
    )
    .await
    .map_err(|_| ApiError::RateLimited)?
    .map_err(|_| ApiError::Internal)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let engine = Argon2::default();
        if let PasswordJob::Verify(Some(hash)) = job {
            engine
                .verify_password(password.as_bytes(), hash.as_str())
                .map_err(|_| ApiError::Unauthenticated)?;
            return Ok(hash);
        }
        // Unknown users pay the same Argon2id cost before a generic login failure.
        let hash = engine
            .hash_password(password.as_bytes())
            .map_err(|_| ApiError::Internal)?
            .to_string();
        match job {
            PasswordJob::Hash => Ok(hash),
            PasswordJob::Verify(_) => Err(ApiError::Unauthenticated),
        }
    })
    .await
    .map_err(|_| ApiError::Internal)?
}
pub(super) async fn verify(s: &Auth, password: String, hash: Option<String>) -> Result<String> {
    compute(s, password, PasswordJob::Verify(hash)).await
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    email: String,
    #[schema(min_length = 6, max_length = 6)]
    code: String,
    #[schema(min_length = 12, max_length = 128, write_only)]
    password: String,
    #[schema(min_length = 1, max_length = 24)]
    nickname: String,
    #[serde(default)]
    avatar_consent: bool,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Reset {
    email: String,
    #[schema(min_length = 6, max_length = 6)]
    code: String,
    #[schema(min_length = 12, max_length = 128, write_only)]
    new_password: String,
}

/// 使用注册验证码创建普通账号，成功后请登录。
#[utoipa::path(post,path="/api/v1/auth/register",request_body=Registration,responses(
    (status=201,description="注册完成"),(status=403,description="来源不符",body=ErrorResponse),
    (status=422,description="字段或验证码无效",body=ErrorResponse),
    (status=429,description="请求过于频繁",body=ErrorResponse)))]
pub(super) async fn register(
    State(s): State<Auth>,
    Extension(Client(ip)): Extension<Client>,
    Json(input): Json<Registration>,
) -> Result<StatusCode> {
    let email = email(&input.email)?;
    let name = nickname(&input.nickname)?;
    s.limits.attempt(ip, &email, "register")?;
    let verified = VerifiedCode::check(&s, email, Purpose::Register, &input.code).await?;
    let hash = compute(&s, input.password, PasswordJob::Hash).await?;
    let mut tx = s.pool.begin().await?;
    let email = verified.consume(&mut tx).await?;
    let permission = input.avatar_consent.then(Uuid::new_v4);
    let id=sqlx::query_scalar::<_,i64>("INSERT INTO users(public_id,email_key,password_hash,nickname,avatar_permission,avatar_consent_at)
        VALUES($1,$2,$3,$4,$5,CASE WHEN $5::uuid IS NOT NULL THEN now() END)
        ON CONFLICT(email_key) DO NOTHING RETURNING id")
        .bind(Uuid::new_v4()).bind(email).bind(hash).bind(name).bind(permission)
        .fetch_optional(&mut *tx).await?.ok_or(ApiError::ValidationFailed)?;
    tx.commit().await?;
    if permission.is_some() {
        super::avatar::refresh(&s, id).await;
    }
    Ok(StatusCode::CREATED)
}

/// 使用找回专用验证码更新密码，同时撤销该账号的全部会话。
#[utoipa::path(post,path="/api/v1/auth/password-resets",request_body=Reset,responses(
    (status=204,description="重置成功，请重新登录"),(status=403,description="来源不符",body=ErrorResponse),
    (status=422,description="字段或验证码无效",body=ErrorResponse),
    (status=429,description="请求过于频繁",body=ErrorResponse)))]
pub(super) async fn reset(
    State(s): State<Auth>,
    Extension(Client(ip)): Extension<Client>,
    Json(input): Json<Reset>,
) -> Result<StatusCode> {
    let email = email(&input.email)?;
    s.limits.attempt(ip, &email, "reset")?;
    let verified = VerifiedCode::check(&s, email, Purpose::Reset, &input.code).await?;
    let hash = compute(&s, input.new_password, PasswordJob::Hash).await?;
    let mut tx = s.pool.begin().await?;
    let email = verified.consume(&mut tx).await?;
    let id = sqlx::query_scalar::<_, i64>(
        "UPDATE users SET password_hash=$2,updated_at=now(),version=version+1
        WHERE email_key=$1 RETURNING id",
    )
    .bind(email)
    .bind(hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::ValidationFailed)?;
    sqlx::query("UPDATE sessions SET revoked_at=now() WHERE user_id=$1 AND revoked_at IS NULL")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    s.hub.session(id);
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qq_only_and_normalized() {
        assert_eq!(email(" 123456@QQ.COM ").as_deref(), Ok("123456@qq.com"));
        for value in [
            "@qq.com",
            "123@other.test",
            "１２３@qq.com",
            "0123@qq.com",
            "abc@qq.com",
            "123+test@qq.com",
            "1@qq.com@qq.com",
        ] {
            assert!(email(value).is_err());
        }
    }
    #[test]
    fn nickname_does_not_publish_contact_details() {
        for name in [
            "",
            "张同学@群",
            "一二 １２３-４５",
            "QQ 123",
            "a.b",
            "微信",
            "abc\u{200b}def",
        ] {
            assert!(nickname(name).is_err());
        }
        assert_eq!(nickname(" 林同学07 ").as_deref(), Ok("林同学07"));
    }
}
