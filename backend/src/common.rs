//! Shared pagination, response shapes and transactional idempotency.
use crate::error::ApiError::{self, *};
use axum::{Json, http::HeaderMap};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;
type Result<T> = std::result::Result<T, ApiError>;
type Tx = sqlx::Transaction<'static, sqlx::Postgres>;
#[derive(Serialize, ToSchema)]
pub(crate) struct Data<T> {
    pub data: T,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Page<T> {
    pub data: Vec<T>,
    pub meta: TeamMeta,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct TeamMeta {
    page: i64,
    page_size: i64,
    has_more: bool,
    #[serde(with = "time::serde::rfc3339")]
    as_of: OffsetDateTime,
}
#[derive(Default, Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(crate) struct Paging {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}
impl Paging {
    pub fn bounds(&self) -> Result<(i64, i64)> {
        let n = self.page_size.unwrap_or(12);
        let p = self.page.unwrap_or(1);
        if !(1..=50).contains(&n) || !(1..=100000).contains(&p) {
            return Err(ValidationFailed);
        }
        Ok(((p - 1) * n, n + 1))
    }
    pub fn page<T>(&self, mut rows: Vec<T>) -> Json<Page<T>> {
        let n = self.page_size.unwrap_or(12);
        let more = rows.len() > n as usize;
        rows.truncate(n as usize);
        Json(Page {
            data: rows,
            meta: TeamMeta {
                page: self.page.unwrap_or(1),
                page_size: n,
                has_more: more,
                as_of: OffsetDateTime::now_utc(),
            },
        })
    }
}
// Claim a key before locking business rows. A failed operation rolls back the claim too.
pub(crate) async fn claim(
    tx: &mut Tx,
    h: &HeaderMap,
    uid: i64,
    op: &str,
    input: impl Serialize,
) -> Result<(Uuid, bool)> {
    let key = h
        .get("Idempotency-Key")
        .and_then(|k| k.to_str().ok())
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or(BadRequest)?;
    let raw = serde_json::to_vec(&input).map_err(|_| BadRequest)?;
    let hash = ring::digest::digest(&ring::digest::SHA256, &raw);
    let id = Uuid::new_v4();
    let (stored,digest):(Uuid,Vec<u8>)=sqlx::query_as("INSERT INTO idempotency_keys(user_id,operation,key,body_digest,resource_id)
 VALUES($1,$2,$3,$4,$5) ON CONFLICT(user_id,operation,key) DO UPDATE SET key=excluded.key RETURNING resource_id,body_digest")
 .bind(uid).bind(op).bind(key).bind(hash.as_ref()).bind(id).fetch_one(&mut **tx).await?;
    if digest != hash.as_ref() {
        return Err(KeyReused);
    }
    Ok((stored, stored == id))
}
