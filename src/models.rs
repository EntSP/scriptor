//! Domain models — Serialize/Deserialize, NOT FromRow. DB row types
//! live in `db/models.rs`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::types::RenderStatus;

/// One render request, persisted from creation through completion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderJob {
    pub id: Uuid,
    /// Adeptus document id this render is for. Source content is
    /// fetched at render time — Scriptor does not store the source.
    pub document_id: String,
    /// Frozen document version at submission time. Drives the
    /// freshness-check stamp injected into personalised outputs.
    pub document_version: String,
    /// Identifier of the style preset (e.g. `"technical-manual"`).
    /// Resolved server-side against the styles store.
    pub style: String,
    pub status: RenderStatus,
    /// Subject who requested the render (X-Subject-Id at submission).
    pub requested_by: String,
    /// Optional recipient identity. When present Scriptor pipes the
    /// canonical output through pdf-stamp before publishing the
    /// result; absent means "render only, don't personalise".
    pub recipient: Option<RecipientRef>,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    /// Output asset id once published — typically an Arca asset id
    /// the consumer can fetch.
    pub output_asset_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientRef {
    pub identifier: String,
    pub name: String,
    pub email: Option<String>,
}
