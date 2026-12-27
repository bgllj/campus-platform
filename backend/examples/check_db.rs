//! Run explicitly against the local development database. Never prints credentials.
use sqlx::{Connection, PgConnection, postgres::PgConnectOptions};
use std::{env, error::Error};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let options = PgConnectOptions::new()
        .host("127.0.0.1")
        .port(
            env::var("DB_PORT")
                .unwrap_or_else(|_| "5433".into())
                .parse()?,
        )
        .username("campus")
        .database("campus_dev")
        .password(&env::var("POSTGRES_PASSWORD")?);
    let mut db = PgConnection::connect_with(&options).await?;
    let (name, result): (String, i32) = sqlx::query_as("SELECT current_database(), $1::int + 1")
        .bind(41_i32)
        .fetch_one(&mut db)
        .await?;
    if name != "campus_dev" || result != 42 {
        return Err("Unexpected database probe result".into());
    }
    db.close().await?;
    println!("SQLx connectivity and parameter binding OK");
    Ok(())
}
