//! Render-job repository.

use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::ScriptorResult;
use crate::db::models::RenderJobRow;
use crate::models::{RecipientRef, RenderJob};
use crate::types::RenderStatus;

#[derive(Clone)]
pub struct RenderJobRepo {
    pool: PgPool,
}

#[derive(Debug, Clone)]
pub struct NewRenderJob {
    pub document_id: String,
    pub document_version: String,
    pub style: String,
    pub requested_by: String,
    pub recipient: Option<RecipientRef>,
}

impl RenderJobRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, new: NewRenderJob) -> ScriptorResult<RenderJob> {
        let id = Uuid::new_v4();
        let row = sqlx::query_as::<_, RenderJobRow>(
            r#"INSERT INTO render_jobs
                (id, document_id, document_version, style, status, requested_by,
                 recipient_identifier, recipient_name, recipient_email, created_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
               RETURNING *"#,
        )
        .bind(id)
        .bind(&new.document_id)
        .bind(&new.document_version)
        .bind(&new.style)
        .bind(RenderStatus::Pending)
        .bind(&new.requested_by)
        .bind(new.recipient.as_ref().map(|r| r.identifier.as_str()))
        .bind(new.recipient.as_ref().map(|r| r.name.as_str()))
        .bind(new.recipient.as_ref().and_then(|r| r.email.as_deref()))
        .bind(Utc::now())
        .fetch_one(&self.pool)
        .await?;
        Ok(row.into())
    }

    pub async fn get(&self, id: Uuid) -> ScriptorResult<Option<RenderJob>> {
        let row = sqlx::query_as::<_, RenderJobRow>("SELECT * FROM render_jobs WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(Into::into))
    }

    pub async fn mark_running(&self, id: Uuid) -> ScriptorResult<()> {
        sqlx::query("UPDATE render_jobs SET status = $1, started_at = $2 WHERE id = $3")
            .bind(RenderStatus::Running)
            .bind(Utc::now())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn mark_succeeded(&self, id: Uuid, output_asset_id: &str) -> ScriptorResult<()> {
        sqlx::query(
            "UPDATE render_jobs SET status = $1, completed_at = $2, output_asset_id = $3 WHERE id = $4",
        )
        .bind(RenderStatus::Succeeded)
        .bind(Utc::now())
        .bind(output_asset_id)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn mark_failed(&self, id: Uuid, error: &str) -> ScriptorResult<()> {
        sqlx::query(
            "UPDATE render_jobs SET status = $1, completed_at = $2, error = $3 WHERE id = $4",
        )
        .bind(RenderStatus::Failed)
        .bind(Utc::now())
        .bind(error)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
