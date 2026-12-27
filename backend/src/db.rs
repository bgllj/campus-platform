use crate::config::Config;
use sqlx::{Connection, PgConnection, PgPool, migrate::Migrator, postgres::PgPoolOptions};
use std::time::Duration;
use tokio::time::timeout;

pub static MIGRATOR: Migrator = sqlx::migrate!();
const DB_TIMEOUT: Duration = Duration::from_secs(2);

pub fn pool(config: &Config) -> PgPool {
    PgPoolOptions::new()
        .min_connections(0)
        .max_connections(config.max_connections)
        .acquire_timeout(DB_TIMEOUT)
        .idle_timeout(Duration::from_secs(300))
        .max_lifetime(Duration::from_secs(1800))
        .connect_lazy_with(config.database.clone())
}

// A dedicated connection releases the SQLx advisory lock even on migration error.
pub async fn migrate(config: &Config) -> Result<(), &'static str> {
    let mut connection = timeout(
        Duration::from_secs(5),
        PgConnection::connect_with(&config.database),
    )
    .await
    .map_err(|_| "迁移连接超时")?
    .map_err(|_| "迁移连接失败")?;
    timeout(Duration::from_secs(60), MIGRATOR.run(&mut connection))
        .await
        .map_err(|_| "迁移超时，请核对数据库锁和迁移状态")?
        .map_err(|error| {
            use sqlx::migrate::MigrateError::*;
            match error {
                VersionMismatch(_) => "已执行的迁移校验失败",
                VersionMissing(_) => "本地缺少已执行的迁移",
                Dirty(_) => "存在未完成的迁移",
                _ => "迁移失败，请核对数据库权限和结构",
            }
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadinessError {
    Timeout,
    Database,
    Schema,
}

// One round trip verifies connectivity, audit table existence and the migration ledger.
// Bound the entire operation, including pool acquisition and server response.
pub async fn check_schema(pool: &PgPool) -> Result<(), ReadinessError> {
    let rows = timeout(
        DB_TIMEOUT,
        sqlx::query_as::<_, (i64, Vec<u8>, bool)>(
            "SELECT version, checksum, success AND to_regclass('audit_events') IS NOT NULL
         AND to_regclass('users') IS NOT NULL AND to_regclass('sessions') IS NOT NULL
         AND to_regclass('verification_codes') IS NOT NULL AND to_regclass('avatar_cache') IS NOT NULL
         FROM _sqlx_migrations ORDER BY version",
        )
        .fetch_all(pool),
    )
    .await
    .map_err(|_| ReadinessError::Timeout)?
    .map_err(|_| ReadinessError::Database)?;
    let mut applied = rows.iter();
    for migration in MIGRATOR
        .iter()
        .filter(|m| !m.migration_type.is_down_migration())
    {
        match applied.next() {
            Some((version, checksum, true))
                if *version == migration.version
                    && checksum.as_slice() == migration.checksum.as_ref() => {}
            _ => return Err(ReadinessError::Schema),
        }
    }
    if applied.next().is_some() {
        return Err(ReadinessError::Schema);
    }
    Ok(())
}

/// Bound periodic housekeeping to small batches. Expiry is enforced on every read.
pub async fn maintain(pool: PgPool) {
    let mut timer = tokio::time::interval(Duration::from_secs(300));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    timer.tick().await;
    loop {
        timer.tick().await;
        for statement in [
            "DELETE FROM verification_codes WHERE (email_key,purpose) IN (SELECT email_key,purpose FROM verification_codes WHERE expires_at<now() LIMIT 500 FOR UPDATE SKIP LOCKED)",
            "DELETE FROM sessions WHERE id IN (SELECT id FROM sessions WHERE expires_at<now() OR revoked_at IS NOT NULL OR last_seen_at<now()-interval '30 minutes' LIMIT 500 FOR UPDATE SKIP LOCKED)",
            "DELETE FROM avatar_cache WHERE opaque_key IN (SELECT opaque_key FROM avatar_cache WHERE expires_at<now() LIMIT 500 FOR UPDATE SKIP LOCKED)",
        ] {
            if sqlx::query(statement).execute(&pool).await.is_err() {
                tracing::warn!("maintenance deferred");
                break;
            }
        }
    }
}
