use campus_api::{ApiDoc, config::Config, db, router};
use std::{env, process::ExitCode, time::Duration};
use tokio::net::TcpListener;
use tracing_subscriber::{filter::Targets, prelude::*};
use utoipa::OpenApi;

#[tokio::main]
async fn main() -> ExitCode {
    // Exclude third-party event bodies: driver messages can contain SQL or personal data.
    tracing_subscriber::registry()
        .with(
            Targets::new()
                .with_target("campus_api", tracing::Level::INFO)
                // Only SQLx's numeric connection timing events. Never include SQL or parameters.
                .with_target("sqlx::pool::acquire", tracing::Level::INFO),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .json()
                .with_writer(std::io::stderr),
        )
        .init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            tracing::error!(reason, "command failed");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), &'static str> {
    let mut args = env::args().skip(1);
    let command = args.next();
    if args.next().is_some() {
        return Err("仅支持 serve、health、migrate、rotate-evidence 或 openapi");
    }
    match command.as_deref() {
        Some("health") => {
            let address = Config::load()?.bind;
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let probe = async {
                let mut socket =
                    tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, address.port()))
                        .await?;
                socket.write_all(b"GET /api/v1/health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await?;
                let mut status = [0; 13];
                socket.read_exact(&mut status).await?;
                Ok::<_, std::io::Error>(&status == b"HTTP/1.1 200 ")
            };
            if !matches!(
                tokio::time::timeout(Duration::from_secs(4), probe).await,
                Ok(Ok(true))
            ) {
                return Err("API 未就绪");
            }
            return Ok(());
        }
        Some("openapi") => {
            println!(
                "{}",
                ApiDoc::openapi()
                    .to_pretty_json()
                    .map_err(|_| "生成 OpenAPI 失败")?
            );
            return Ok(());
        }
        Some("rotate-evidence") => {
            let pool = db::pool(&Config::load()?);
            let total = campus_api::rotate_evidence(&pool).await?;
            tracing::info!(total, "evidence rotation complete");
            return Ok(());
        }
        Some("migrate") => {
            db::migrate(&Config::load()?).await?;
            tracing::info!("database migrations verified");
            return Ok(());
        }
        Some("serve") | None => {}
        _ => return Err("仅支持 serve、health、migrate、rotate-evidence 或 openapi"),
    }
    let config = Config::load()?;
    let settings = campus_api::auth::Settings::load()?;
    let listener = TcpListener::bind(config.bind)
        .await
        .map_err(|_| "监听地址不可用")?;
    let pool = db::pool(&config);
    tracing::info!(address=%config.bind,max_connections=config.max_connections,"API listening");
    let cleanup = tokio::spawn(db::maintain(pool.clone()));
    let app = router(pool.clone(), settings)
        .into_make_service_with_connect_info::<std::net::SocketAddr>();
    let result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await;
    cleanup.abort();
    if tokio::time::timeout(Duration::from_secs(5), pool.close())
        .await
        .is_err()
    {
        tracing::warn!("pool close timed out");
    }
    result.map_err(|_| "服务异常停止")
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv()=>{},
                _ = tokio::signal::ctrl_c()=>{},
            }
            return;
        }
    }
    if tokio::signal::ctrl_c().await.is_err() {
        tracing::error!("shutdown signal unavailable");
    }
}
