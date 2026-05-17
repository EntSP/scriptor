//! sqlx FromRow types — DB representation of [`crate::models`].

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::types::RenderStatus;

#[derive(Debug, FromRow)]
pub struct RenderJobRow {
    pub id: Uuid,
    pub document_id: String,
    pub document_version: String,
    pub style: String,
    pub status: RenderStatus,
    pub requested_by: String,
    pub recipient_identifier: Option<String>,
    pub recipient_name: Option<String>,
    pub recipient_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub output_asset_id: Option<String>,
}

impl From<RenderJobRow> for crate::models::RenderJob {
    fn from(r: RenderJobRow) -> Self {
        let recipient = match (r.recipient_identifier, r.recipient_name) {
            (Some(id), Some(name)) => Some(crate::models::RecipientRef {
                identifier: id,
                name,
                email: r.recipient_email,
            }),
            _ => None,
        };
        Self {
            id: r.id,
            document_id: r.document_id,
            document_version: r.document_version,
            style: r.style,
            status: r.status,
            requested_by: r.requested_by,
            recipient,
            created_at: r.created_at,
            started_at: r.started_at,
            completed_at: r.completed_at,
            error: r.error,
            output_asset_id: r.output_asset_id,
        }
    }
}
