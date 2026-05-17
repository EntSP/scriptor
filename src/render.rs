//! Render driver — orchestrates `markdoc-pdf` (canonical render) and
//! optionally `pdf-stamp` (per-recipient personalisation). Stays
//! intentionally thin: input materialisation and output handoff live
//! in the caller (the NATS consumer or the synchronous `/render`
//! handler), so this module is purely "given paths, produce bytes".

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::time;
use tracing::{info, warn};

use crate::ScriptorResult;
use crate::config::{RenderConfig, StampConfig};
use crate::error::ScriptorError;
use crate::models::RecipientRef;

pub struct RenderDriver<'a> {
    pub render_cfg: &'a RenderConfig,
    pub stamp_cfg: &'a StampConfig,
}

#[derive(Debug)]
pub struct RenderRequest<'a> {
    /// `.mdoc` source on disk.
    pub input: &'a Path,
    /// `.style.toml` to drive layout.
    pub style: &'a Path,
    /// Where the canonical PDF should land.
    pub output: &'a Path,
    /// Asset root for relative `<img>`/`{% media %}` URIs.
    pub assets_root: Option<&'a Path>,
}

#[derive(Debug)]
pub struct StampRequest<'a> {
    pub input: &'a Path,
    pub output: &'a Path,
    pub recipient: &'a RecipientRef,
    /// Document id + version for the freshness-check stamp.
    pub doc_id: &'a str,
    pub doc_version: &'a str,
}

impl<'a> RenderDriver<'a> {
    pub fn new(render_cfg: &'a RenderConfig, stamp_cfg: &'a StampConfig) -> Self {
        Self {
            render_cfg,
            stamp_cfg,
        }
    }

    /// Invoke `markdoc-pdf` as a subprocess. Returns the produced
    /// PDF's byte size on success.
    pub async fn render(&self, req: &RenderRequest<'_>) -> ScriptorResult<u64> {
        let mut cmd = Command::new(&self.render_cfg.markdoc_pdf_bin);
        cmd.arg("--input")
            .arg(req.input)
            .arg("--output")
            .arg(req.output)
            .arg("--style")
            .arg(req.style);
        if let Some(root) = req.assets_root {
            cmd.arg("--assets-root").arg(root);
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        info!(?cmd, "spawning markdoc-pdf");
        let child = cmd.spawn().map_err(ScriptorError::Io)?;
        let timeout = Duration::from_secs(self.render_cfg.timeout_seconds);
        let output = time::timeout(timeout, child.wait_with_output())
            .await
            .map_err(|_| ScriptorError::Render(format!("timed out after {timeout:?}")))?
            .map_err(ScriptorError::Io)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            return Err(ScriptorError::Render(format!(
                "markdoc-pdf exited {}: {}",
                output.status, stderr
            )));
        }
        let metadata = tokio::fs::metadata(req.output)
            .await
            .map_err(ScriptorError::Io)?;
        let byte_size = metadata.len();
        if (byte_size as usize) > self.render_cfg.max_output_bytes {
            warn!(
                byte_size,
                max = self.render_cfg.max_output_bytes,
                "render exceeded max output size"
            );
            return Err(ScriptorError::Render(format!(
                "rendered PDF is {byte_size} bytes, exceeds limit"
            )));
        }
        Ok(byte_size)
    }

    /// Invoke `pdf-stamp` to personalise the canonical PDF for one
    /// recipient. Returns the stamped PDF's byte size on success.
    pub async fn stamp(&self, req: &StampRequest<'_>) -> ScriptorResult<u64> {
        let mut cmd = Command::new(&self.stamp_cfg.pdf_stamp_bin);
        cmd.arg("--input")
            .arg(req.input)
            .arg("--output")
            .arg(req.output)
            .arg("--name")
            .arg(&req.recipient.name)
            .arg("--identifier")
            .arg(&req.recipient.identifier);
        if let Some(email) = &req.recipient.email {
            cmd.arg("--email").arg(email);
        }
        if !self.stamp_cfg.freshness_url_template.is_empty() {
            cmd.arg("--freshness-url")
                .arg(&self.stamp_cfg.freshness_url_template)
                .arg("--doc-id")
                .arg(req.doc_id)
                .arg("--doc-version")
                .arg(req.doc_version);
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        info!(?cmd, "spawning pdf-stamp");
        let mut child = cmd.spawn().map_err(ScriptorError::Io)?;
        let mut stderr_buf = String::new();
        if let Some(mut s) = child.stderr.take() {
            let _ = s.read_to_string(&mut stderr_buf).await;
        }
        let status = child.wait().await.map_err(ScriptorError::Io)?;
        if !status.success() {
            return Err(ScriptorError::Stamp(format!(
                "pdf-stamp exited {status}: {stderr_buf}"
            )));
        }
        let metadata = tokio::fs::metadata(req.output)
            .await
            .map_err(ScriptorError::Io)?;
        Ok(metadata.len())
    }
}
