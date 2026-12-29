//! One active membership period is the authority for all chat operations.
mod http;
mod hub;
mod socket;
mod store;
use crate::{
    auth::{Auth, authenticate, writer},
    error::ApiError::{self, *},
    teams::check,
    telemetry::RequestId,
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post, put},
};
pub(crate) use hub::Hub;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};
use store::*;
use time::OffsetDateTime;
use utoipa::{OpenApi, ToSchema};
use uuid::Uuid;
type Tx = Transaction<'static, Postgres>;
type Result<T> = std::result::Result<T, ApiError>;
#[derive(Serialize, ToSchema)]
pub(super) struct Data<T> {
    data: T,
}
fn data<T>(data: T) -> Json<Data<T>> {
    Json(Data { data })
}

pub(crate) fn routes() -> Router<Auth> {
    Router::new()
        .route("/api/v1/ws", get(socket::upgrade))
        .route("/api/v1/rooms", get(http::rooms))
        .route("/api/v1/rooms/{id}/messages", get(http::messages))
        .route("/api/v1/rooms/{id}/announcement", put(http::announcement))
        .route(
            "/api/v1/teams/{id}/members/{member_id}/mute",
            put(http::mute),
        )
        .route(
            "/api/v1/rooms/{id}/messages/{seq}/reports",
            post(http::report),
        )
        .route("/api/v1/me/chat-reports", get(http::cases))
}

#[derive(OpenApi)]
#[openapi(
    paths(
        socket::upgrade,
        http::rooms,
        http::messages,
        http::announcement,
        http::mute,
        http::report,
        http::cases
    ),
    components(schemas(
        Room,
        Index,
        History,
        Entry,
        Author,
        Quote,
        http::Announcement,
        http::Mute,
        http::Report,
        http::Case
    ))
)]
pub(crate) struct ChatDoc;
