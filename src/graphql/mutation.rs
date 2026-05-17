use async_graphql::{Context, ID, InputObject, Object, Result};

use crate::AppState;
use crate::db::repositories::render_job::NewRenderJob;
use crate::models::RecipientRef;
use crate::types::SubjectContext;

pub struct MutationRoot;

#[derive(InputObject)]
pub struct RecipientInput {
    pub identifier: String,
    pub name: String,
    pub email: Option<String>,
}

impl From<RecipientInput> for RecipientRef {
    fn from(r: RecipientInput) -> Self {
        Self {
            identifier: r.identifier,
            name: r.name,
            email: r.email,
        }
    }
}

#[derive(InputObject)]
pub struct EnqueueRenderInput {
    pub document_id: String,
    pub document_version: String,
    pub style: String,
    pub recipient: Option<RecipientInput>,
}

#[Object]
impl MutationRoot {
    /// Enqueue a render request. The job is persisted with status
    /// `Pending`; the NATS consumer (or `/render` for synchronous
    /// invocation) picks it up. Returns the job id.
    async fn enqueue_render(&self, ctx: &Context<'_>, input: EnqueueRenderInput) -> Result<ID> {
        let state = ctx.data::<AppState>()?;
        let subject = ctx
            .data_opt::<SubjectContext>()
            .ok_or_else(|| async_graphql::Error::new("missing subject context"))?;
        let job = state
            .repos
            .render_jobs
            .create(NewRenderJob {
                document_id: input.document_id,
                document_version: input.document_version,
                style: input.style,
                requested_by: subject.subject_id.clone(),
                recipient: input.recipient.map(Into::into),
            })
            .await?;
        // TODO: publish to SCRIPTOR_JOBS so the consumer picks it up.
        Ok(ID::from(job.id.to_string()))
    }
}
