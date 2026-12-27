use super::{ApiError, Auth, Client, Result, credentials};
use crate::error::ErrorResponse;
use axum::{Extension, Json, extract::State, http::StatusCode};
use ring::{
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use serde::Deserialize;
use sqlx::{Postgres, Transaction};
use utoipa::ToSchema;

#[derive(Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    Register,
    Reset,
}
impl Purpose {
    fn key(self) -> &'static str {
        match self {
            Self::Register => "register",
            Self::Reset => "reset",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Register => "注册",
            Self::Reset => "重置密码",
        }
    }
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CodeRequest {
    pub email: String,
    pub purpose: Purpose,
}

pub(super) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| ApiError::Internal)?;
    Ok(bytes)
}
fn new_code() -> Result<String> {
    loop {
        let n = u32::from_le_bytes(random()?);
        if n < 4_294_000_000 {
            return Ok(format!("{:06}", n % 1_000_000));
        }
    }
}
fn payload(email: &str, purpose: Purpose, code: &str) -> String {
    format!("code:{}:{email}:{code}", purpose.key())
}

/// 发送注册或密码重置邮件。邮箱是否存在不影响受理结果。
#[utoipa::path(post,path="/api/v1/auth/codes",request_body=CodeRequest,responses(
    (status=202,description="请求已受理，符合条件时发信"),
    (status=403,description="来源不符",body=ErrorResponse),
    (status=422,description="仅允许数字 QQ 邮箱",body=ErrorResponse),
    (status=429,description="请稍后再试",body=ErrorResponse),
    (status=503,description="服务暂不可用",body=ErrorResponse)))]
pub(super) async fn send(
    State(s): State<Auth>,
    Extension(Client(ip)): Extension<Client>,
    Json(input): Json<CodeRequest>,
) -> Result<StatusCode> {
    let email = credentials::email(&input.email)?;
    s.limits.mail(ip, &email)?;
    let permit = s
        .sending
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::RateLimited)?;
    let purpose = input.purpose;
    let code = new_code()?;
    let mac = hmac::sign(
        &s.settings.secret,
        payload(&email, purpose, &code).as_bytes(),
    );
    // Reserve the same cooldown row for ineligible requests. Never send or accept those codes.
    let eligible=sqlx::query_scalar::<_,bool>(
        "INSERT INTO verification_codes(email_key,purpose,code_mac,consumed_at)
         VALUES ($1,$2,$3,CASE WHEN EXISTS(SELECT 1 FROM users WHERE email_key=$1) = ($2='register')
          THEN statement_timestamp() END)
         ON CONFLICT(email_key,purpose) DO UPDATE SET code_mac=$3,attempts=0,
           created_at=EXCLUDED.created_at,expires_at=EXCLUDED.expires_at,consumed_at=EXCLUDED.consumed_at
         WHERE verification_codes.created_at <= statement_timestamp()-interval '60 seconds'
         RETURNING consumed_at IS NULL")
        .bind(&email).bind(purpose.key()).bind(mac.as_ref()).fetch_optional(&s.pool).await?
        .ok_or(ApiError::RateLimited)?;
    if eligible {
        tokio::spawn(async move {
            let _permit = permit;
            if s.settings
                .mail
                .deliver(&email, purpose.label(), &code)
                .await
                .is_none()
            {
                tracing::warn!("verification delivery failed");
                let _=sqlx::query("UPDATE verification_codes SET consumed_at=now() WHERE email_key=$1 AND purpose=$2 AND code_mac=$3")
                    .bind(email).bind(purpose.key()).bind(mac.as_ref()).execute(&s.pool).await;
            }
        });
    }
    Ok(StatusCode::ACCEPTED)
}

pub(super) struct VerifiedCode {
    email: String,
    purpose: Purpose,
    mac: Vec<u8>,
}
impl VerifiedCode {
    pub async fn check(s: &Auth, email: String, purpose: Purpose, code: &str) -> Result<Self> {
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ApiError::ValidationFailed);
        }
        let mac=sqlx::query_scalar::<_,Vec<u8>>("SELECT code_mac FROM verification_codes
            WHERE email_key=$1 AND purpose=$2 AND consumed_at IS NULL AND attempts<5 AND expires_at>now()")
            .bind(&email).bind(purpose.key()).fetch_optional(&s.pool).await?.ok_or(ApiError::ValidationFailed)?;
        if hmac::verify(
            &s.settings.secret,
            payload(&email, purpose, code).as_bytes(),
            &mac,
        )
        .is_err()
        {
            // Commit the failed attempt independently of any later business rollback.
            sqlx::query("UPDATE verification_codes SET attempts=attempts+1
              WHERE email_key=$1 AND purpose=$2 AND code_mac=$3 AND consumed_at IS NULL AND attempts<5")
                .bind(&email).bind(purpose.key()).bind(&mac).execute(&s.pool).await?;
            return Err(ApiError::ValidationFailed);
        }
        Ok(Self {
            email,
            purpose,
            mac,
        })
    }
    pub async fn consume(self, tx: &mut Transaction<'_, Postgres>) -> Result<String> {
        // Re-check expiration, attempts and replacement after the password hash.
        sqlx::query_scalar(
            "UPDATE verification_codes SET consumed_at=clock_timestamp()
            WHERE email_key=$1 AND purpose=$2 AND code_mac=$3 AND consumed_at IS NULL
              AND attempts<5 AND expires_at>clock_timestamp() RETURNING email_key",
        )
        .bind(self.email)
        .bind(self.purpose.key())
        .bind(self.mac)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(ApiError::ValidationFailed)
    }
}
