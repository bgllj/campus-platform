use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use campus_api::{
    access::{Actor, Admin, Role},
    audit::{self, AuditEvent},
    db::{self, MIGRATOR, ReadinessError},
    router,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;
use uuid::Uuid;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn admin() -> Result<Admin, &'static str> {
    Actor::new(1, Role::Admin)
        .and_then(Actor::require_admin)
        .map_err(|_| "invalid admin")
}

fn event() -> AuditEvent {
    AuditEvent {
        request_id: Uuid::new_v4(),
        action: "content.hide",
        resource_type: "comment",
        resource_id: 7,
        resource_version: Some(2),
        case_id: Some(3),
        reason_code: "REPORTED",
    }
}

async fn count(pool: &PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(pool)
        .await
}

#[sqlx::test(migrations = false)]
async fn empty_upgrade_repeat_and_revert(pool: PgPool) -> TestResult {
    assert_eq!(db::check_schema(&pool).await, Err(ReadinessError::Database));
    MIGRATOR.run_to(1, &pool).await?;
    assert_eq!(db::check_schema(&pool).await, Err(ReadinessError::Schema));
    MIGRATOR.run(&pool).await?;
    MIGRATOR.run(&pool).await?;
    assert_eq!(db::check_schema(&pool).await, Ok(()));
    MIGRATOR.undo(&pool, 0).await?;
    assert!(db::check_schema(&pool).await.is_err());
    MIGRATOR.run(&pool).await?;
    assert_eq!(db::check_schema(&pool).await, Ok(()));
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn upgrade_preserves_existing_events_and_revert_protects_them(pool: PgPool) -> TestResult {
    MIGRATOR.run_to(1, &pool).await?;
    let mut tx = pool.begin().await?;
    audit::append(&mut tx, admin()?, event()).await?;
    tx.commit().await?;
    MIGRATOR.run(&pool).await?;
    assert_eq!(count(&pool).await?, 1);
    // SQLx reverts one migration at a time. Use a dedicated session on errors.
    let mut connection = pool.acquire().await?.detach();
    MIGRATOR.undo(&mut connection, 1).await?;
    assert!(MIGRATOR.undo(&mut connection, 0).await.is_err());
    drop(connection);
    assert_eq!(count(&pool).await?, 1);
    MIGRATOR.run(&pool).await?;
    assert_eq!(db::check_schema(&pool).await, Ok(()));
    Ok(())
}

#[sqlx::test]
async fn schema_drift_fails_closed(pool: PgPool) -> TestResult {
    sqlx::query("UPDATE _sqlx_migrations SET checksum='x'::bytea WHERE version=1")
        .execute(&pool)
        .await?;
    assert_eq!(db::check_schema(&pool).await, Err(ReadinessError::Schema));
    let mut conn = pool.acquire().await?.detach();
    assert!(matches!(
        MIGRATOR.run(&mut conn).await,
        Err(sqlx::migrate::MigrateError::VersionMismatch(1))
    ));
    Ok(())
}

#[sqlx::test]
async fn audit_is_append_only_and_has_no_free_text(pool: PgPool) -> TestResult {
    let mut tx = pool.begin().await?;
    let data = event();
    let id = data.request_id;
    audit::append(&mut tx, admin()?, data).await?;
    tx.commit().await?;
    let row: (i64, String, i64) = sqlx::query_as(
        "SELECT actor_id, action, resource_id FROM audit_events WHERE request_id=$1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await?;
    assert_eq!(row, (1, "content.hide".to_owned(), 7));
    for command in [
        "UPDATE audit_events SET actor_id=2",
        "DELETE FROM audit_events",
        "TRUNCATE audit_events",
    ] {
        let Err(error) = sqlx::query(command).execute(&pool).await else {
            panic!("audit mutation succeeded")
        };
        assert_eq!(
            error.as_database_error().and_then(|e| e.code()).as_deref(),
            Some("42501")
        );
    }
    assert_eq!(count(&pool).await?, 1);
    Ok(())
}

#[sqlx::test]
async fn audit_and_business_write_rollback_together(pool: PgPool) -> TestResult {
    sqlx::query("CREATE TABLE test_resource(id bigint PRIMARY KEY)")
        .execute(&pool)
        .await?;
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO test_resource VALUES (1)")
        .execute(&mut *tx)
        .await?;
    audit::append(&mut tx, admin()?, event()).await?;
    tx.rollback().await?;
    assert_eq!(count(&pool).await?, 0);
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO test_resource VALUES (1)")
        .execute(&mut *tx)
        .await?;
    let bad = AuditEvent {
        reason_code: "arbitrary text",
        ..event()
    };
    assert!(audit::append(&mut tx, admin()?, bad).await.is_err());
    tx.rollback().await?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM test_resource")
            .fetch_one(&pool)
            .await?,
        0
    );
    assert_eq!(count(&pool).await?, 0);
    Ok(())
}

#[sqlx::test]
async fn readiness_reflects_pool_exhaustion_and_recovery(pool: PgPool) -> TestResult {
    let one = PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await?;
    let app = router(
        one.clone(),
        campus_api::auth::Settings::local_test([1; 32])?,
    );
    let held = one.acquire().await?;
    let request = || Request::get("/api/v1/health/ready").body(Body::empty());
    let response = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        app.clone().oneshot(request()?),
    )
    .await??;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    drop(held);
    let response = app.oneshot(request()?).await?;
    assert_eq!(response.status(), StatusCode::OK);
    one.close().await;
    Ok(())
}

#[path = "database/identity.rs"]
mod identity;
