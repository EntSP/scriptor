//! Cross-cutting types used by handlers, GraphQL, and the bus contract.

use serde::{Deserialize, Serialize};

/// Subject context extracted from the `X-Subject-Id` header by the
/// auth middleware. Carried through to handlers/GraphQL so audit
/// records and Keto checks have a consistent identity.
#[derive(Debug, Clone)]
pub struct SubjectContext {
    pub subject_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "render_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum RenderStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl RenderStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}
