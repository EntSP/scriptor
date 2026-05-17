//! Thin Arca client used by Scriptor to publish finished PDFs.
//!
//! Wraps Arca's `POST /upload` multipart endpoint. One render →
//! one upload — no batching, no retries beyond what reqwest does on
//! transport errors. The caller (the JobConsumer) records the
//! returned asset id on the `render_jobs` row and emits a
//! `RenderSucceeded` event with the same id so downstream consumers
//! can fetch the bytes.
//!
//! Scriptor uses a single service identity for all uploads
//! (`[arca].subject_id` in the config). Per-recipient access control
//! is Adeptus's job — Arca just stores bytes.

use std::path::Path;

use reqwest::multipart;
use serde::Deserialize;

use crate::ScriptorResult;
use crate::config::ArcaConfig;
use crate::error::ScriptorError;

#[derive(Clone)]
pub struct ArcaClient {
    base_url: String,
    subject_id: String,
    visibility: String,
    license_slug: Option<String>,
    http: reqwest::Client,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UploadedAsset {
    pub asset_id: String,
    pub status: String,
    pub blake3_hash: String,
    pub deduplicated: bool,
}

impl UploadedAsset {
    /// `arca://<asset-id>` URI suitable for embedding in another
    /// document's source or for handing back to a consumer that
    /// resolves Arca URIs through its own asset chain.
    pub fn uri(&self) -> String {
        format!("arca://{}", self.asset_id)
    }
}

impl ArcaClient {
    pub fn new(cfg: &ArcaConfig) -> ScriptorResult<Self> {
        let http = reqwest::Client::builder()
            .build()
            .map_err(ScriptorError::Http)?;
        let license_slug = if cfg.license_slug.is_empty() {
            None
        } else {
            Some(cfg.license_slug.clone())
        };
        Ok(Self {
            base_url: cfg.base_url.trim_end_matches('/').to_string(),
            subject_id: cfg.subject_id.clone(),
            visibility: cfg.visibility.clone(),
            license_slug,
            http,
        })
    }

    /// Upload a PDF that's already on disk (typically the rendered
    /// canonical PDF or its stamped derivative). Filename is sent
    /// as-is to Arca for `original_filename`.
    pub async fn upload_pdf(&self, path: &Path, filename: &str) -> ScriptorResult<UploadedAsset> {
        let bytes = tokio::fs::read(path).await.map_err(ScriptorError::Io)?;
        self.upload_bytes(bytes, filename, "application/pdf").await
    }

    pub async fn upload_bytes(
        &self,
        bytes: Vec<u8>,
        filename: &str,
        mime: &str,
    ) -> ScriptorResult<UploadedAsset> {
        let part = multipart::Part::bytes(bytes)
            .file_name(filename.to_string())
            .mime_str(mime)
            .map_err(ScriptorError::Http)?;
        let mut form = multipart::Form::new()
            .part("file", part)
            .text("visibility", self.visibility.clone());
        if let Some(slug) = &self.license_slug {
            form = form.text("license_slug", slug.clone());
        }

        let endpoint = format!("{}/upload", self.base_url);
        let response = self
            .http
            .post(&endpoint)
            .header("X-Subject-Id", &self.subject_id)
            .multipart(form)
            .send()
            .await
            .map_err(ScriptorError::Http)?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(ScriptorError::Internal(format!(
                "Arca upload returned HTTP {status}: {body}"
            )));
        }
        let parsed: UploadedAsset = response.json().await.map_err(ScriptorError::Http)?;
        Ok(parsed)
    }
}
