use async_graphql::{Context, ID, Object, Result};
use uuid::Uuid;

use crate::AppState;

pub struct QueryRoot;

#[derive(async_graphql::SimpleObject)]
pub struct RenderJobView {
    pub id: ID,
    pub document_id: String,
    pub document_version: String,
    pub style: String,
    pub status: String,
    pub error: Option<String>,
    pub output_asset_id: Option<String>,
}

impl From<crate::models::RenderJob> for RenderJobView {
    fn from(j: crate::models::RenderJob) -> Self {
        Self {
            id: ID::from(j.id.to_string()),
            document_id: j.document_id,
            document_version: j.document_version,
            style: j.style,
            status: format!("{:?}", j.status),
            error: j.error,
            output_asset_id: j.output_asset_id,
        }
    }
}

#[Object]
impl QueryRoot {
    async fn render_job(&self, ctx: &Context<'_>, id: ID) -> Result<Option<RenderJobView>> {
        let state = ctx.data::<AppState>()?;
        let uuid: Uuid = id
            .parse()
            .map_err(|e: uuid::Error| async_graphql::Error::new(e.to_string()))?;
        let job = state.repos.render_jobs.get(uuid).await?;
        Ok(job.map(Into::into))
    }
}
