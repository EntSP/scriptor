//! Subject-context extraction. Ory Oathkeeper sits in front of the
//! service and injects the verified `X-Subject-Id`. Requests without
//! one are rejected unconditionally — there is no anonymous render.

use axum::{
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::types::SubjectContext;

const HEADER: &str = "x-subject-id";

pub async fn extract_subject_context(mut req: Request, next: Next) -> Response {
    let subject_id = req
        .headers()
        .get(HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let Some(subject_id) = subject_id else {
        return (StatusCode::UNAUTHORIZED, "missing X-Subject-Id").into_response();
    };

    let ctx = SubjectContext { subject_id };
    req.extensions_mut().insert(ctx);
    next.run(req).await
}
