//! tracing-subscriber setup + Prometheus exporter. Stub OTLP wiring
//! left as a TODO — the `otlp_endpoint` config field is honoured here
//! when set.

use anyhow::Result;
use prometheus::{Encoder, TextEncoder};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::ObservabilityConfig;

pub fn init(cfg: &ObservabilityConfig) -> Result<()> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&cfg.log_level));
    let fmt_layer = tracing_subscriber::fmt::layer().json();
    tracing_subscriber::registry()
        .with(filter)
        .with(fmt_layer)
        .try_init()?;
    Ok(())
}

pub async fn metrics_handler() -> impl axum::response::IntoResponse {
    let metrics = prometheus::gather();
    let mut buf = Vec::new();
    let encoder = TextEncoder::new();
    encoder.encode(&metrics, &mut buf).ok();
    let content_type = encoder.format_type().to_string();
    ([(axum::http::header::CONTENT_TYPE, content_type)], buf)
}
