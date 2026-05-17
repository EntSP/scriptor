//! Synchronous render endpoint (`POST /render`). Useful for ad-hoc
//! testing and one-off renders that don't need persistence in
//! `render_jobs`. Production traffic should go through GraphQL's
//! `enqueueRender` mutation + the NATS consumer.

use axum::{Json, extract::State, response::IntoResponse};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::AppState;
use crate::error::{ScriptorError, ScriptorResult};
use crate::render::{RenderDriver, RenderRequest};

#[derive(Debug, Deserialize)]
pub struct RenderNowRequest {
    pub input_path: PathBuf,
    pub style_path: PathBuf,
    #[serde(default)]
    pub assets_root: Option<PathBuf>,
    pub output_path: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct RenderNowResponse {
    pub byte_size: u64,
    pub output_path: PathBuf,
}

pub async fn render_now(
    State(state): State<AppState>,
    Json(req): Json<RenderNowRequest>,
) -> ScriptorResult<impl IntoResponse> {
    if !req.input_path.exists() {
        return Err(ScriptorError::NotFound(format!(
            "input not found: {}",
            req.input_path.display()
        )));
    }
    if !req.style_path.exists() {
        return Err(ScriptorError::NotFound(format!(
            "style not found: {}",
            req.style_path.display()
        )));
    }
    let driver = RenderDriver::new(&state.config.render, &state.config.stamp);
    let byte_size = driver
        .render(&RenderRequest {
            input: &req.input_path,
            style: &req.style_path,
            output: &req.output_path,
            assets_root: req.assets_root.as_deref(),
        })
        .await?;
    Ok(Json(RenderNowResponse {
        byte_size,
        output_path: req.output_path,
    }))
}
