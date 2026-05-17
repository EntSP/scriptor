//! Ory Keto permission check stub. Mirrors Arca's KetoClient shape.

use crate::config::KetoConfig;

#[derive(Clone)]
pub struct KetoClient {
    pub read_url: String,
    pub write_url: String,
    pub namespace: String,
}

impl KetoClient {
    pub fn new(cfg: &KetoConfig) -> Self {
        Self {
            read_url: cfg.read_url.clone(),
            write_url: cfg.write_url.clone(),
            namespace: cfg.namespace.clone(),
        }
    }

    /// TODO: hit Keto's `/relation-tuples/check` and return whether
    /// `subject_id` has `relation` on `object`. v0 is permissive.
    pub async fn check(&self, _subject_id: &str, _relation: &str, _object: &str) -> bool {
        true
    }
}
