//! Three-tier governor rate limit (global / per-subject / per-IP).
//! v0 is permissive — actual limiter wiring lifted from Arca should
//! land here once load characteristics for the render endpoint settle.

use axum::{extract::Request, middleware::Next, response::Response};

pub async fn rate_limit(req: Request, next: Next) -> Response {
    next.run(req).await
}
