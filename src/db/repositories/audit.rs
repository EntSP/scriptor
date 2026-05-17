//! Append-only audit log — fire-and-forget from mutations.

use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::ScriptorResult;

#[derive(Clone)]
pub struct AuditRepo {
    pool: PgPool,
}

impl AuditRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn log(
        &self,
        actor: &str,
        action: &str,
        target: &str,
        details: serde_json::Value,
    ) -> ScriptorResult<()> {
        sqlx::query(
            "INSERT INTO audit_logs (id, actor, action, target, details, occurred_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(actor)
        .bind(action)
        .bind(target)
        .bind(details)
        .bind(Utc::now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
