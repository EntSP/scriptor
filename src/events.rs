//! NATS JetStream publisher for service-emitted events.

use async_nats::Client;
use serde::Serialize;

use crate::ScriptorResult;
use crate::config::NatsConfig;

#[derive(Clone)]
pub struct EventPublisher {
    client: Client,
    stream: String,
}

impl EventPublisher {
    pub async fn connect(cfg: &NatsConfig) -> ScriptorResult<Self> {
        let client = async_nats::connect(&cfg.url).await?;
        Ok(Self {
            client,
            stream: cfg.events_stream.clone(),
        })
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Best-effort publish. Caller spawns this in fire-and-forget
    /// fashion; we never want event publishing to block a request.
    pub async fn publish<E: Serialize>(
        &self,
        subject_suffix: &str,
        event: &E,
    ) -> ScriptorResult<()> {
        let subject = format!("{}.{}", self.stream.to_lowercase(), subject_suffix);
        let body = serde_json::to_vec(event)
            .map_err(|e| crate::error::ScriptorError::Internal(e.to_string()))?;
        self.client
            .publish(subject, body.into())
            .await
            .map_err(|e| crate::error::ScriptorError::Nats(e.to_string()))?;
        Ok(())
    }
}
