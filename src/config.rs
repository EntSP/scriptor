//! Layered config (default.toml → local.toml → SCRIPTOR__* env vars).

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub nats: NatsConfig,
    pub keto: KetoConfig,
    pub pactum: PactumConfig,
    pub arca: ArcaConfig,
    pub render: RenderConfig,
    pub stamp: StampConfig,
    pub observability: ObservabilityConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseConfig {
    pub url: String,
    #[serde(default = "default_pool_size")]
    pub max_connections: u32,
}

fn default_pool_size() -> u32 {
    8
}

#[derive(Debug, Clone, Deserialize)]
pub struct NatsConfig {
    pub url: String,
    /// Stream of platform events Scriptor publishes (render started /
    /// completed / failed). Mirrors the `<SERVICE>_EVENTS` convention.
    #[serde(default = "default_events_stream")]
    pub events_stream: String,
    /// Stream Scriptor consumes render jobs from.
    #[serde(default = "default_jobs_stream")]
    pub jobs_stream: String,
    #[serde(default = "default_jobs_consumer")]
    pub jobs_consumer: String,
}

fn default_events_stream() -> String {
    "SCRIPTOR_EVENTS".to_string()
}
fn default_jobs_stream() -> String {
    "SCRIPTOR_JOBS".to_string()
}
fn default_jobs_consumer() -> String {
    "scriptor-render".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct KetoConfig {
    pub read_url: String,
    pub write_url: String,
    pub namespace: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PactumConfig {
    pub base_url: String,
}

/// Where Scriptor uploads finished PDFs. Each render produces one
/// asset; the resulting `arca://<id>` URI is recorded on the
/// `render_jobs` row and emitted in the `RenderSucceeded` event so
/// downstream consumers (Adeptus, the requesting service) can fetch
/// the bytes.
#[derive(Debug, Clone, Deserialize)]
pub struct ArcaConfig {
    pub base_url: String,
    /// Identity Scriptor presents to Arca via the `X-Subject-Id`
    /// header. Treated as an internal service identity — separate
    /// from the recipient identity that ends up baked into the
    /// stamped PDF. Per-recipient access control is enforced by
    /// Adeptus's delivery layer, not by Arca's per-asset visibility.
    pub subject_id: String,
    /// Visibility tier assigned to uploaded PDFs. Defaults to
    /// `authenticated` so Arca won't serve them anonymously; the
    /// real ACL lives in Adeptus.
    #[serde(default = "default_arca_visibility")]
    pub visibility: String,
    /// Optional Pactum license slug to gate the upload behind a
    /// consent check. Empty string disables gating.
    #[serde(default)]
    pub license_slug: String,
}

fn default_arca_visibility() -> String {
    "authenticated".to_string()
}

/// Render-pipeline knobs. `markdoc_pdf_bin` and `pdf_stamp_bin` point
/// at the worker binaries Scriptor invokes per request — usually
/// configured to the deployment paths in the container image.
#[derive(Debug, Clone, Deserialize)]
pub struct RenderConfig {
    pub markdoc_pdf_bin: String,
    /// Working directory used for per-job temp scratch (input doc,
    /// resolved style file, output PDF). Scriptor writes here before
    /// publishing the result; cleaned up on success.
    pub scratch_dir: String,
    /// Base URL of the Adeptus document store. Render jobs reference
    /// documents by id; Scriptor calls
    /// `GET {base}/api/documents/{id}/source[?revision=N]` to fetch
    /// the canonical Markdoc bytes for each job.
    pub adeptus_base_url: String,
    /// Identity Scriptor presents to Adeptus via `X-Subject-Id`.
    /// Service identity, separate from the render-requester's identity
    /// (which is on `RenderJob.requested_by` for audit trails).
    pub adeptus_subject_id: String,
    /// Local directory containing style files. Style names in render
    /// requests resolve to `{style_dir}/{style}.style.toml`. The
    /// markdoc-pdf container image bakes its theme catalogue here so
    /// the bundled themes (technical-manual, letter, …) are available
    /// out of the box.
    pub style_dir: String,
    /// Asset resolver chain configuration — passed to markdoc-pdf via
    /// `--assets-root` (file path) for v0. Future: composite chain
    /// with HTTP/Arca configured per request.
    #[serde(default)]
    pub default_assets_root: String,
    /// Hard ceiling on render wall time. Jobs that exceed this are
    /// aborted and reported as failures.
    #[serde(default = "default_render_timeout_seconds")]
    pub timeout_seconds: u64,
    /// Hard ceiling on output size. PDFs above this are rejected.
    #[serde(default = "default_max_output_bytes")]
    pub max_output_bytes: usize,
}

fn default_render_timeout_seconds() -> u64 {
    120
}
fn default_max_output_bytes() -> usize {
    50 * 1024 * 1024 // 50 MB
}

#[derive(Debug, Clone, Deserialize)]
pub struct StampConfig {
    pub pdf_stamp_bin: String,
    /// URL template for the freshness check stamped onto personalised
    /// PDFs. Empty disables the feature for this deployment.
    #[serde(default)]
    pub freshness_url_template: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ObservabilityConfig {
    #[serde(default)]
    pub otlp_endpoint: Option<String>,
    #[serde(default = "default_log_level")]
    pub log_level: String,
}

fn default_log_level() -> String {
    "info".to_string()
}
