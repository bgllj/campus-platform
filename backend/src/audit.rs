//! Structured codes only: no free text, request payloads or user credentials.
use crate::access::Admin;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

pub struct AuditEvent {
    pub request_id: Uuid,
    pub action: &'static str,
    pub resource_type: &'static str,
    pub resource_id: i64,
    pub resource_version: Option<i64>,
    pub case_id: Option<i64>,
    pub reason_code: &'static str,
}

/// The caller owns the business transaction. An insert error must abort that transaction.
pub async fn append(
    tx: &mut Transaction<'_, Postgres>,
    actor: Admin,
    event: AuditEvent,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO audit_events
         (request_id, actor_id, action, resource_type, resource_id, resource_version, case_id, reason_code)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)"
    ).bind(event.request_id).bind(actor.id()).bind(event.action).bind(event.resource_type)
      .bind(event.resource_id).bind(event.resource_version).bind(event.case_id)
      .bind(event.reason_code).execute(&mut **tx).await?;
    Ok(())
}
