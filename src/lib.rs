//! Scriptor — PDF rendering service.
//!
//! Subscribes to render requests on the NATS bus, fetches the
//! requested document + style + assets, invokes `markdoc-pdf` as a
//! worker subprocess, optionally pipes through `pdf-stamp` for
//! per-recipient personalisation, and publishes the result back.
//!
//! Scriptor itself stays small: orchestration, persistence of render
//! jobs, and the bus contract. The heavy lifting (parsing, layout,
//! drawing, stamping) lives in the sibling crates.

pub mod arca_client;
pub mod config;
pub mod db;
pub mod error;
pub mod events;
pub mod graphql;
pub mod handlers;
pub mod jobs;
pub mod keto;
pub mod middleware;
pub mod models;
pub mod observability;
pub mod pactum_client;
pub mod platform_events;
pub mod render;
pub mod types;

pub use error::{ScriptorError, ScriptorResult};
pub use models::*;
pub use platform_events::*;
pub use types::*;

use crate::arca_client::ArcaClient;
use crate::db::{DatabaseManager, RepositoryManager};
use crate::events::EventPublisher;
use crate::keto::KetoClient;
use crate::pactum_client::PactumClient;

#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseManager,
    pub repos: RepositoryManager,
    pub config: config::AppConfig,
    pub events: EventPublisher,
    pub keto: KetoClient,
    pub pactum: PactumClient,
    pub arca: ArcaClient,
}
