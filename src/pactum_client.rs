//! Pactum consent-check client stub. Render requests for documents
//! that require consent gating must pass before Scriptor proceeds.

use crate::config::PactumConfig;

#[derive(Clone)]
pub struct PactumClient {
    pub base_url: String,
}

impl PactumClient {
    pub fn new(cfg: &PactumConfig) -> Self {
        Self {
            base_url: cfg.base_url.clone(),
        }
    }

    /// TODO: GET `/consent/{subject_id}/{license_id}` and return the
    /// acceptance state. v0 always allows.
    pub async fn has_active_consent(&self, _subject_id: &str, _license_id: &str) -> bool {
        true
    }
}
