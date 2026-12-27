use std::{env, error::Error, net::SocketAddr};
use tokio::net::TcpListener;

fn parse_address(value: &str) -> Result<SocketAddr, std::net::AddrParseError> {
    value.parse()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt().json().init();
    let bind = match env::var("API_BIND") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => "127.0.0.1:3100".to_owned(),
        Err(error) => return Err(error.into()),
    };
    let listener = TcpListener::bind(parse_address(&bind)?).await?;
    tracing::info!(address = %listener.local_addr()?, "API listening");
    axum::serve(listener, campus_api::router())
        .with_graceful_shutdown(async {
            if let Err(error) = tokio::signal::ctrl_c().await {
                tracing::error!(%error, "shutdown signal failed");
            }
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_bind_address() {
        assert!(parse_address("127.0.0.1:65536").is_err());
        assert!(parse_address("127.0.0.1").is_err());
    }
}
