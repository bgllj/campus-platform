use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use campus_api::{ApiDoc, router};
use serde_json::{Value, json};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::{
    error::Error,
    io::Write,
    sync::{Arc, Mutex},
};
use tower::ServiceExt;
use utoipa::OpenApi;
use uuid::Uuid;

type TestResult = Result<(), Box<dyn Error>>;

async fn offline_app() -> axum::Router {
    let pool = PgPoolOptions::new().connect_lazy_with(PgConnectOptions::new());
    pool.close().await;
    router(pool)
}

async fn body(response: Response) -> Result<Value, Box<dyn Error>> {
    let bytes = to_bytes(response.into_body(), 64 * 1024).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[tokio::test]
async fn liveness_is_independent_and_readiness_fails_closed() -> TestResult {
    let app = offline_app().await;
    let live = app
        .clone()
        .oneshot(Request::get("/api/v1/health/live").body(Body::empty())?)
        .await?;
    assert_eq!(live.status(), StatusCode::OK);
    let first = Uuid::parse_str(live.headers()["x-request-id"].to_str()?)?;
    assert_eq!(body(live).await?, json!({"data":{"status":"ok"}}));

    let ready = app
        .oneshot(
            Request::get("/api/v1/health/ready")
                .header("x-request-id", first.to_string())
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(ready.status(), StatusCode::SERVICE_UNAVAILABLE);
    let second = Uuid::parse_str(ready.headers()["x-request-id"].to_str()?)?;
    assert_ne!(first, second);
    assert_eq!(second.get_version_num(), 4);
    assert_eq!(ready.headers()["cache-control"], "no-store");
    assert_eq!(
        body(ready).await?,
        json!({
            "request_id":second,"error":{"code":"UNAVAILABLE","message":"服务暂未就绪，请稍后重试"}
        })
    );
    Ok(())
}

#[tokio::test]
async fn rejections_use_the_public_error_contract() -> TestResult {
    let app = offline_app().await;
    for (method, uri, status, code) in [
        ("POST", "/api/v1/version", 405, "METHOD_NOT_ALLOWED"),
        ("GET", "/unpublished?q=private", 404, "NOT_FOUND"),
    ] {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())?;
        let response = app.clone().oneshot(request).await?;
        assert_eq!(response.status().as_u16(), status);
        if status == 405 {
            assert!(response.headers()["allow"].to_str()?.contains("GET"));
        }
        let id = response.headers()["x-request-id"].to_str()?.to_owned();
        let json = body(response).await?;
        assert_eq!(json["request_id"], id);
        assert_eq!(json["error"]["code"], code);
        assert!(!json.to_string().contains("private"));
    }
    Ok(())
}

#[tokio::test]
async fn spec_matches_checked_in_schema_and_runtime_routes() -> TestResult {
    let app = offline_app().await;
    let response = app
        .clone()
        .oneshot(Request::get("/api/v1/openapi.json").body(Body::empty())?)
        .await?;
    let spec = body(response).await?;
    let snapshot: Value = serde_json::from_str(include_str!("../../docs/openapi.json"))?;
    assert_eq!(
        spec, snapshot,
        "regenerate docs/openapi.json with cargo run --locked -- openapi"
    );
    assert_eq!(spec, serde_json::to_value(ApiDoc::openapi())?);
    for (path, operations) in spec["paths"].as_object().ok_or("missing paths")? {
        let response = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty())?)
            .await?;
        let code = response.status().as_u16().to_string();
        assert_ne!(code, "404");
        assert!(operations["get"]["responses"][&code]["headers"]["X-Request-ID"].is_object());
    }
    Ok(())
}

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
    let _guard = tracing::subscriber::set_default(logger);
    let app = offline_app().await;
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
