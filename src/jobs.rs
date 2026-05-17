//! NATS JetStream consumer for `SCRIPTOR_JOBS`.
//!
//! Producers (Adeptus, the synchronous `/render` handler that wants
//! to enqueue rather than render inline) push `RenderJobMessage`
//! payloads onto the stream. The consumer fetches one at a time,
//! materialises inputs into the scratch dir, drives the render via
//! [`crate::render::RenderDriver`], and publishes a result event.

use std::path::Path;

use async_nats::jetstream;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::ScriptorResult;
use crate::arca_client::UploadedAsset;
use crate::config::NatsConfig;
use crate::error::ScriptorError;
use crate::models::RecipientRef;
use crate::render::{RenderDriver, RenderRequest};
use crate::{AppState, platform_events};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderJobMessage {
    pub job_id: Uuid,
    pub document_id: String,
    pub document_version: String,
    pub style: String,
    pub requested_by: String,
    #[serde(default)]
    pub recipient: Option<RecipientRef>,
}

pub struct JobConsumer {
    state: AppState,
    js: jetstream::Context,
    cfg: NatsConfig,
}

impl JobConsumer {
    pub async fn new(state: AppState, client: async_nats::Client) -> ScriptorResult<Self> {
        let js = jetstream::new(client);
        let cfg = state.config.nats.clone();
        // Best-effort: ensure the stream exists so a fresh deployment
        // doesn't have to be primed manually. Deletes/migrations are
        // ops territory.
        let _ = js
            .get_or_create_stream(jetstream::stream::Config {
                name: cfg.jobs_stream.clone(),
                subjects: vec![format!("{}.>", cfg.jobs_stream.to_lowercase())],
                ..Default::default()
            })
            .await
            .map_err(|e| ScriptorError::Nats(e.to_string()))?;
        Ok(Self { state, js, cfg })
    }

    pub async fn run(self) -> ScriptorResult<()> {
        let stream = self
            .js
            .get_stream(&self.cfg.jobs_stream)
            .await
            .map_err(|e| ScriptorError::Nats(e.to_string()))?;
        let consumer = stream
            .get_or_create_consumer(
                &self.cfg.jobs_consumer,
                jetstream::consumer::pull::Config {
                    durable_name: Some(self.cfg.jobs_consumer.clone()),
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| ScriptorError::Nats(e.to_string()))?;

        let mut messages = consumer
            .messages()
            .await
            .map_err(|e| ScriptorError::Nats(e.to_string()))?;
        info!(stream = %self.cfg.jobs_stream, consumer = %self.cfg.jobs_consumer, "JobConsumer ready");

        while let Some(msg) = messages.next().await {
            match msg {
                Ok(m) => {
                    if let Err(e) = self.handle(&m.payload).await {
                        error!(error = %e, "render job failed");
                    }
                    let _ = m.ack().await;
                }
                Err(e) => warn!(error = %e, "stream pull error"),
            }
        }
        Ok(())
    }

    async fn handle(&self, payload: &[u8]) -> ScriptorResult<()> {
        let req: RenderJobMessage = serde_json::from_slice(payload)
            .map_err(|e| ScriptorError::BadRequest(format!("bad job payload: {e}")))?;
        info!(job_id = %req.job_id, document = %req.document_id, "received render job");

        let _ = self.state.repos.render_jobs.mark_running(req.job_id).await;
        match self.process(&req).await {
            Ok(asset) => {
                let pdf_size = tokio::fs::metadata(asset_path_for_job(&req))
                    .await
                    .map(|m| m.len())
                    .unwrap_or(0);
                let _ = self
                    .state
                    .repos
                    .render_jobs
                    .mark_succeeded(req.job_id, &asset.asset_id)
                    .await;
                let event = platform_events::RenderSucceeded {
                    job_id: req.job_id,
                    output_asset_id: asset.asset_id.clone(),
                    byte_size: pdf_size,
                    at: chrono::Utc::now(),
                };
                self.state
                    .events
                    .publish(platform_events::subject::SUCCEEDED, &event)
                    .await?;
                Ok(())
            }
            Err(e) => {
                let msg = e.to_string();
                let _ = self
                    .state
                    .repos
                    .render_jobs
                    .mark_failed(req.job_id, &msg)
                    .await;
                let event = platform_events::RenderFailed {
                    job_id: req.job_id,
                    error: msg.clone(),
                    at: chrono::Utc::now(),
                };
                let _ = self
                    .state
                    .events
                    .publish(platform_events::subject::FAILED, &event)
                    .await;
                Err(e)
            }
        }
    }

    /// Per-job pipeline: materialise inputs → render canonical PDF →
    /// optionally personalise via pdf-stamp → upload to Arca → return
    /// the resulting asset record. Each step short-circuits on error;
    /// the caller maps the error onto a `RenderFailed` event and the
    /// `render_jobs.error` column.
    async fn process(&self, req: &RenderJobMessage) -> ScriptorResult<UploadedAsset> {
        let scratch = Path::new(&self.state.config.render.scratch_dir);
        tokio::fs::create_dir_all(scratch)
            .await
            .map_err(ScriptorError::Io)?;

        let canonical = scratch.join(format!("{}-canonical.pdf", req.job_id));
        let final_path = scratch.join(format!("{}-final.pdf", req.job_id));
        let source_path = scratch.join(format!("{}-source.mdoc", req.job_id));

        // 1. Materialise inputs.
        materialise_inputs(req, &self.state.config.render, &source_path).await?;
        let style_path = resolve_style_path(req, &self.state.config.render)?;

        // 2. Canonical render.
        let driver = RenderDriver::new(&self.state.config.render, &self.state.config.stamp);
        let request = RenderRequest {
            input: &source_path,
            style: &style_path,
            output: &canonical,
            assets_root: None,
        };
        driver.render(&request).await?;

        // 3. Optional personalisation.
        let upload_path: &Path = if let Some(recipient) = &req.recipient {
            driver
                .stamp(&crate::render::StampRequest {
                    input: &canonical,
                    output: &final_path,
                    recipient,
                    doc_id: &req.document_id,
                    doc_version: &req.document_version,
                })
                .await?;
            &final_path
        } else {
            &canonical
        };

        // 4. Upload to Arca and let the caller record + publish.
        let filename = format!("{}.pdf", req.job_id);
        let asset = self.state.arca.upload_pdf(upload_path, &filename).await?;
        info!(job_id = %req.job_id, uri = %asset.uri(), "render uploaded to Arca");
        Ok(asset)
    }
}

fn asset_path_for_job(req: &RenderJobMessage) -> std::path::PathBuf {
    // Final PDF on disk — used to compute the post-stamp byte size for
    // the success event without re-fetching from Arca. Names mirror the
    // ones used in `process()`.
    let suffix = if req.recipient.is_some() {
        "-final.pdf"
    } else {
        "-canonical.pdf"
    };
    std::path::Path::new("").join(format!("{}{suffix}", req.job_id))
}

/// Fetch the document's Markdoc source from Adeptus and write it
/// into the per-job scratch path.
///
/// Calls
/// `GET {adeptus_base_url}/api/documents/{document_id}/source[?revision=N]`
/// with the configured service `X-Subject-Id`. The `document_version`
/// field on the request is parsed into the `revision` query param —
/// when it doesn't parse as an integer, we fall back to the
/// document's current revision (Adeptus's default behaviour for an
/// absent `?revision`).
///
/// Embedded `arca://…` media URIs in the source are NOT resolved
/// here — that's markdoc-pdf's job at render time via its
/// AssetResolver chain. Once the markdoc-pdf CLI grows
/// `--arca-url`/`--arca-subject` flags this will plumb them through.
async fn materialise_inputs(
    req: &RenderJobMessage,
    cfg: &crate::config::RenderConfig,
    source_path: &Path,
) -> ScriptorResult<()> {
    if cfg.adeptus_base_url.is_empty() {
        return Err(ScriptorError::Internal(
            "render.adeptus_base_url is not configured — Scriptor needs an Adeptus to fetch source from".into(),
        ));
    }
    let mut url = format!(
        "{}/api/documents/{}/source",
        cfg.adeptus_base_url.trim_end_matches('/'),
        req.document_id,
    );
    if let Ok(rev) = req.document_version.parse::<i32>() {
        url.push_str(&format!("?revision={rev}"));
    }

    let response = reqwest::Client::new()
        .get(&url)
        .header("X-Subject-Id", &cfg.adeptus_subject_id)
        .send()
        .await
        .map_err(ScriptorError::Http)?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(ScriptorError::NotFound(format!(
            "Adeptus returned HTTP {status} for {url}: {body}"
        )));
    }
    let bytes = response.bytes().await.map_err(ScriptorError::Http)?;
    tokio::fs::write(source_path, &bytes)
        .await
        .map_err(ScriptorError::Io)?;
    info!(
        document = %req.document_id,
        version = %req.document_version,
        bytes = bytes.len(),
        "fetched source from Adeptus"
    );
    Ok(())
}

/// Resolve the request's `style` (e.g. `"technical-manual"`) against
/// the configured `style_dir`, returning the path to the `.style.toml`
/// file. Errors when the file is missing — better to fail loudly than
/// silently fall back to the renderer's built-in default style and
/// surprise the caller.
fn resolve_style_path(
    req: &RenderJobMessage,
    cfg: &crate::config::RenderConfig,
) -> ScriptorResult<std::path::PathBuf> {
    let candidate = Path::new(&cfg.style_dir).join(format!("{}.style.toml", req.style));
    if !candidate.exists() {
        return Err(ScriptorError::NotFound(format!(
            "style {:?} not found at {}",
            req.style,
            candidate.display()
        )));
    }
    Ok(candidate)
}
