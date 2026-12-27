//! This test runs in its own integration-test binary. A process-wide subscriber
//! must be installed before any request can cache the interest of a tracing callsite.
use axum::{body::Body, http::Request};
use campus_api::router;
use serde_json::Value;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::{
    error::Error,
    io::Write,
    sync::{Arc, Mutex},
};
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .map_err(|_| std::io::Error::other("capture failed"))?
            .write(data)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test(flavor = "current_thread")]
async fn logs_contain_route_template_and_server_id_without_credentials() -> TestResult {
    let output = Capture::default();
    let sink = output.clone();
    let logger = tracing_subscriber::fmt()
        .json()
        .with_writer(move || sink.clone())
        .finish();
    tracing::subscriber::set_global_default(logger)?;
    let pool = PgPoolOptions::new().connect_lazy_with(PgConnectOptions::new());
    pool.close().await;
    let app = router(pool, campus_api::auth::Settings::local_test([1; 32])?);
    let mut ids = Vec::new();
    for path in ["/api/v1/version?secret=do-not-log", "/do-not-log"] {
        let request = Request::get(path)
            .header("cookie", "sid=do-not-log")
            .header("authorization", "Bearer do-not-log")
            .header("x-request-id", "do-not-log")
            .body(Body::from("do-not-log"))?;
        let response = app.clone().oneshot(request).await?;
        ids.push(response.headers()["x-request-id"].to_str()?.to_owned());
    }
    let logs = String::from_utf8(output.0.lock().map_err(|_| "lock failed")?.clone())?;
    assert!(!logs.contains("do-not-log"));
    let entries = logs
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<Result<Vec<_>, _>>()?;
    for (id, template) in ids.iter().zip(["/api/v1/version", "<unmatched>"]) {
        assert!(
            entries.iter().any(|entry| {
                let fields = &entry["fields"];
                fields["route"] == template
                    && fields["request_id"] == *id
                    && fields["method"] == "GET"
                    && fields["elapsed_us"].is_number()
                    && fields["status"].is_number()
                    && entry["timestamp"].is_string()
            }),
            "missing log record: {logs}"
        );
    }
    Ok(())
}
