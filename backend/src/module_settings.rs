//! Shared administrator writes. Only the closed enum chooses SQL identifiers.
use crate::{
    auth::{Auth, writer},
    common::claim,
    error::ApiError::{self, *},
    teams::check,
    telemetry::RequestId,
};
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
type Result<T> = std::result::Result<T, ApiError>;
type Tx = sqlx::Transaction<'static, sqlx::Postgres>;

#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModuleInput {
    name: String,
    description: String,
    position: i32,
    enabled: bool,
    version: Option<i64>,
}

impl ModuleInput {
    fn prepare(&mut self) -> Result<()> {
        self.name = self.name.split_whitespace().collect::<Vec<_>>().join(" ");
        self.description = self.description.trim().to_owned();
        check(&self.name, 12)?;
        if self.name == "全部" || !(0..=9999).contains(&self.position) {
            return Err(ValidationFailed);
        }
        if !self.description.is_empty() {
            check(&self.description, 100)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ModuleKind {
    Team,
    Tool,
}

fn db_error(e: sqlx::Error) -> ApiError {
    match e.as_database_error().and_then(|e| e.constraint()) {
        Some("team_module_names" | "tool_module_names") => DuplicateModule,
        _ => e.into(),
    }
}
// SQLx requires static query literals. Never interpolate a request value.
macro_rules! module_sql {
    ($kind:expr, $start:literal, $end:literal) => {
        match $kind {
            ModuleKind::Team => concat!($start, "team_modules", $end),
            ModuleKind::Tool => concat!($start, "tool_modules", $end),
        }
    };
}

impl ModuleKind {
    fn resource(self) -> &'static str {
        match self {
            Self::Team => "team_module",
            Self::Tool => "tool_module",
        }
    }
    pub(crate) async fn audit(
        self,
        tx: &mut Tx,
        r: RequestId,
        uid: i64,
        id: i64,
        version: i64,
        action: &str,
    ) -> Result<()> {
        sqlx::query("INSERT INTO audit_events(request_id,actor_id,resource_type,resource_id,resource_version,action,reason_code)
            VALUES ($1,$2,$3,$4,$5,$6,'MODULE_SETTINGS')")
            .bind(r.0).bind(uid).bind(self.resource()).bind(id).bind(version).bind(action)
            .execute(&mut **tx).await?;
        Ok(())
    }

    pub(crate) async fn create(
        self,
        s: &Auth,
        h: &HeaderMap,
        r: RequestId,
        mut v: ModuleInput,
    ) -> Result<Uuid> {
        let (mut tx, a, _) = writer(s, h).await?;
        let uid = a.require_admin()?.id();
        if v.version.is_some() {
            return Err(ValidationFailed);
        }
        v.prepare()?;
        let (code, new) = claim(&mut tx, h, uid, self.resource(), &v).await?;
        if !new {
            return Ok(code);
        }
        let id = sqlx::query_scalar(module_sql!(
            self,
            "INSERT INTO ",
            "(code,name,description,position,enabled)
        VALUES ($1,$2,$3,$4,$5) RETURNING id"
        ))
        .bind(code.to_string())
        .bind(v.name)
        .bind(v.description)
        .bind(v.position)
        .bind(v.enabled)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        self.audit(&mut tx, r, uid, id, 1, "module.create").await?;
        tx.commit().await?;
        Ok(code)
    }

    pub(crate) async fn update(
        self,
        s: &Auth,
        h: &HeaderMap,
        r: RequestId,
        code: &str,
        mut v: ModuleInput,
    ) -> Result<()> {
        let (mut tx, a, _) = writer(s, h).await?;
        let uid = a.require_admin()?.id();
        v.prepare()?;
        let (id, version, was_enabled): (i64, i64, bool) = sqlx::query_as(module_sql!(
            self,
            "SELECT id,version,enabled FROM ",
            " WHERE code=$1 FOR UPDATE"
        ))
        .bind(code)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(NotFound)?;
        if v.version != Some(version) {
            return Err(StaleVersion);
        }
        sqlx::query(module_sql!(
            self,
            "UPDATE ",
            " SET name=$2,description=$3,position=$4,enabled=$5,version=version+1 WHERE id=$1"
        ))
        .bind(id)
        .bind(v.name)
        .bind(v.description)
        .bind(v.position)
        .bind(v.enabled)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        let action = match (was_enabled, v.enabled) {
            (true, false) => "module.disable",
            (false, true) => "module.enable",
            _ => "module.edit",
        };
        self.audit(&mut tx, r, uid, id, version + 1, action).await?;
        tx.commit().await?;
        Ok(())
    }
}
