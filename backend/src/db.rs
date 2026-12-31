use crate::config::Config;
use sqlx::{Connection, PgConnection, PgPool, migrate::Migrator, postgres::PgPoolOptions};
use std::time::Duration;
use tokio::time::timeout;

pub static MIGRATOR: Migrator = sqlx::migrate!();
const DB_TIMEOUT: Duration = Duration::from_secs(2);

pub fn pool(config: &Config) -> PgPool {
    PgPoolOptions::new()
        .acquire_time_level(if std::env::var("POOL_TIMING").as_deref() == Ok("1") {
            log::LevelFilter::Info
        } else {
            log::LevelFilter::Off
        })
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
         AND to_regclass('club_profile') IS NOT NULL AND to_regclass('activities') IS NOT NULL
         AND to_regclass('activity_registrations') IS NOT NULL
         AND NOT EXISTS (SELECT FROM unnest(ARRAY['teams','chat_rooms','team_memberships','recruitments',
             'recruitment_revisions','review_events','applications','notifications','comments',
             'comment_likes','reports','idempotency_keys','team_catalogue','chat_messages','chat_reports','tool_submissions','tools','tool_events','tool_feedback','case_files','case_overview','sanctions','team_modules','tool_modules']) AS rel WHERE to_regclass(rel) IS NULL)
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

/// Purge at most one batch. In-flight maintenance in other transactions is skipped.
pub async fn purge_registrations(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let removed = sqlx::query("DELETE FROM activity_registrations WHERE id IN (SELECT r.id FROM activity_registrations r JOIN activities a ON a.id=r.activity_id WHERE a.locked AND a.ends_at + interval '90 days' <= now() LIMIT 500 FOR UPDATE OF r SKIP LOCKED)").execute(pool).await?;
    Ok(removed.rows_affected())
}

/// Bound periodic housekeeping to small batches. Expiry is enforced on every read.
pub async fn maintain(pool: PgPool) {
    let mut timer = tokio::time::interval(Duration::from_secs(300));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    timer.tick().await;
    loop {
        timer.tick().await;
        if purge_registrations(&pool).await.is_err() {
            tracing::warn!("registration cleanup deferred");
        }
        if crate::teams::expire_pending(&pool).await.is_err() {
            tracing::warn!("team expiry deferred");
        }
        for statement in [
            "DELETE FROM chat_messages WHERE (room_id,seq) IN (SELECT room_id,seq FROM chat_messages WHERE sent_at<=now()-interval '90 days' ORDER BY sent_at LIMIT 500 FOR UPDATE SKIP LOCKED)",
            "UPDATE chat_reports SET evidence=NULL WHERE id IN (SELECT id FROM chat_reports WHERE resolved_at<=now()-interval '90 days' AND evidence IS NOT NULL LIMIT 500 FOR UPDATE SKIP LOCKED)",
            "DELETE FROM idempotency_keys WHERE (user_id,operation,key) IN (SELECT user_id,operation,key FROM idempotency_keys WHERE expires_at<now() LIMIT 500 FOR UPDATE SKIP LOCKED)",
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
