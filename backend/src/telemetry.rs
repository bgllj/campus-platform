use axum::{
    extract::{MatchedPath, Request},
    http::{HeaderValue, header},
    middleware::Next,
    response::Response,
};
use std::time::Instant;
use tracing::Instrument;
use uuid::Uuid;

#[derive(Clone, Copy)]
pub struct RequestId(pub Uuid);

pub async fn observe(mut request: Request, next: Next) -> Response {
    let start = Instant::now();
    // Always mint the correlation ID server-side, including when the client supplies one.
    let id = Uuid::new_v4();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_owned())
        .unwrap_or_else(|| "<unmatched>".into());
    let method = match request.method().as_str() {
        verb @ ("GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS") => {
            verb.to_owned()
        }
        _ => "OTHER".to_owned(),
    };
    let value = HeaderValue::from_str(&id.to_string())
        .unwrap_or_else(|_| HeaderValue::from_static("unknown"));
    request.headers_mut().insert("x-request-id", value.clone());
    request.extensions_mut().insert(RequestId(id));
    let span = tracing::info_span!("http", request_id=%id);
    let mut response = next.run(request).instrument(span).await;
    let error = crate::error::normalise(&mut response, id);
    response.headers_mut().insert("x-request-id", value);
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'; base-uri 'none'"),
    );
    tracing::info!(request_id=%id, method=%method, route, status=response.status().as_u16(),
        elapsed_us=start.elapsed().as_micros() as u64, error=?error,"request completed");
    response
}
