//! Scriptor server entry point. Single-process server: HTTP/GraphQL
//! frontend + an in-process NATS JetStream consumer that picks up
//! render jobs and shells out to `markdoc-pdf` / `pdf-stamp`.

use anyhow::Result;
use axum::{
    Router,
    http::StatusCode,
    middleware as axum_middleware,
    routing::{get, post},
};
use config::{Config, Environment, File};
use std::{net::SocketAddr, time::Duration};
use tokio::signal;
use tower_http::{
    cors::CorsLayer,
    timeout::TimeoutLayer,
    trace::{DefaultMakeSpan, TraceLayer},
};
use tracing::{error, info};

use scriptor::AppState;
use scriptor::arca_client::ArcaClient;
use scriptor::config::AppConfig;
use scriptor::db::{DatabaseManager, RepositoryManager};
use scriptor::events::EventPublisher;
use scriptor::graphql::schema::{build_schema, graphql_handler, graphql_playground};
use scriptor::handlers::{health, render as render_handlers};
use scriptor::jobs::JobConsumer;
use scriptor::keto::KetoClient;
use scriptor::middleware::{auth, rate_limit};
use scriptor::observability;
use scriptor::pactum_client::PactumClient;

fn load_config() -> Result<AppConfig> {
    let config = Config::builder()
        .add_source(File::with_name("config/default").required(false))
        .add_source(File::with_name("config/local").required(false))
        .add_source(
            Environment::with_prefix("SCRIPTOR")
                .separator("__")
                .try_parsing(true),
        )
        .build()?;
    let cfg: AppConfig = config.try_deserialize()?;
    Ok(cfg)
}

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    let cfg = load_config()?;

    observability::init(&cfg.observability)?;
    info!(
        port = cfg.server.port,
        env_prefix = "SCRIPTOR",
        "Scriptor starting"
    );

    let db = DatabaseManager::connect(&cfg.database).await?;
    db.migrate().await?;
    let repos = RepositoryManager::new(db.pool().clone());
    let events = EventPublisher::connect(&cfg.nats).await?;
    let keto = KetoClient::new(&cfg.keto);
    let pactum = PactumClient::new(&cfg.pactum);
    let arca = ArcaClient::new(&cfg.arca)?;

    let state = AppState {
        db,
        repos,
        config: cfg.clone(),
        events: events.clone(),
        keto,
        pactum,
        arca,
    };

    // Background NATS JetStream consumer — pulls render jobs and
    // shells out to markdoc-pdf. Runs in the same process for v0.
    let consumer = JobConsumer::new(state.clone(), events.client().clone()).await?;
    let consumer_task = tokio::spawn(async move {
        if let Err(e) = consumer.run().await {
            error!(error = %e, "JobConsumer terminated");
        }
    });

    // HTTP/GraphQL surface.
    let schema = build_schema(state.clone());
    let app = Router::new()
        .route("/", get(graphql_playground))
        .route("/graphql", post(graphql_handler))
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route("/metrics", get(observability::metrics_handler))
        .route("/render", post(render_handlers::render_now))
        .layer(axum_middleware::from_fn(rate_limit::rate_limit))
        .layer(axum_middleware::from_fn(auth::extract_subject_context))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().include_headers(false)),
        )
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(60),
        ))
        .layer(CorsLayer::permissive())
        .with_state(state.clone())
        .layer(axum::Extension(schema));

    let addr: SocketAddr = format!("{}:{}", cfg.server.host, cfg.server.port).parse()?;
    info!(%addr, "Scriptor HTTP listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    consumer_task.abort();
    Ok(())
}

async fn shutdown_signal() {
    let _ = signal::ctrl_c().await;
    info!("Shutdown signal received");
}
