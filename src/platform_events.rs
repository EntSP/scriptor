//! Strongly-typed platform events emitted on `SCRIPTOR_EVENTS`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderRequested {
    pub job_id: Uuid,
    pub document_id: String,
    pub document_version: String,
    pub style: String,
    pub requested_by: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderSucceeded {
    pub job_id: Uuid,
    pub output_asset_id: String,
    pub byte_size: u64,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderFailed {
    pub job_id: Uuid,
    pub error: String,
    pub at: DateTime<Utc>,
}

/// Subjects published by Scriptor (suffixes appended to the base
/// stream name in `EventPublisher::publish`).
pub mod subject {
    pub const REQUESTED: &str = "render.requested";
    pub const SUCCEEDED: &str = "render.succeeded";
    pub const FAILED: &str = "render.failed";
}
