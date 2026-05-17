//! Database access — connection pool, migrations, repositories.

pub mod models;
pub mod repositories;

use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::ScriptorResult;
use crate::config::DatabaseConfig;

#[derive(Clone)]
pub struct DatabaseManager {
    pool: PgPool,
}

impl DatabaseManager {
    pub async fn connect(cfg: &DatabaseConfig) -> ScriptorResult<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(cfg.max_connections)
            .connect(&cfg.url)
            .await?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn migrate(&self) -> ScriptorResult<()> {
        sqlx::migrate!("./migrations")
            .run(&self.pool)
            .await
            .map_err(|e| crate::error::ScriptorError::Internal(format!("migration: {e}")))?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct RepositoryManager {
    pub render_jobs: repositories::render_job::RenderJobRepo,
    pub audit: repositories::audit::AuditRepo,
}

impl RepositoryManager {
    pub fn new(pool: PgPool) -> Self {
        Self {
            render_jobs: repositories::render_job::RenderJobRepo::new(pool.clone()),
            audit: repositories::audit::AuditRepo::new(pool),
        }
    }
}
