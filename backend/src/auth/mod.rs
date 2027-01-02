mod avatar;
mod codes;
mod credentials;
mod mail;
mod sessions;
pub(crate) use sessions::authenticate;
mod throttle;

use crate::{config::Config, error::ApiError};
use axum::{
    Router,
    extract::{ConnectInfo, Request, State},
    http::{Method, header},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
};
use ring::hmac;
use sqlx::PgPool;
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};
use tokio::sync::Semaphore;
use utoipa::OpenApi;

type Result<T> = std::result::Result<T, ApiError>;

pub struct Settings {
    origin: String,
    secret: hmac::Key,
    evidence: [u8; 32],
    mail: mail::Mailer,
    secure: bool,
    avatars: bool,
    proxy: Option<IpAddr>,
}
impl Settings {
    pub fn load() -> std::result::Result<Self, &'static str> {
        let vars = Config::values()?;
        let bytes = vars
            .get("AUTH_SECRET")
            .and_then(|v| hex::decode(v).ok())
            .and_then(|v| <[u8; 32]>::try_from(v).ok())
            .ok_or("AUTH_SECRET 需要 32 字节随机十六进制密钥")?;
        let evidence = match vars.get("CHAT_EVIDENCE_KEY") {
            Some(raw) => hex::decode(raw)
                .ok()
                .and_then(|v| <[u8; 32]>::try_from(v).ok())
                .filter(|v| v != &bytes)
                .ok_or("CHAT_EVIDENCE_KEY 需要独立的 32 字节密钥")?,
            None if cfg!(debug_assertions) => dev_key(&bytes),
            None => return Err("缺少 CHAT_EVIDENCE_KEY"),
        };
        let avatars = match vars.get("QQ_AVATAR_ENABLED").map(String::as_str) {
            None | Some("false") => false,
            Some("true") => true,
            _ => return Err("QQ_AVATAR_ENABLED 无效"),
        };
        let dev = cfg!(debug_assertions);
        let origin = vars
            .get("PUBLIC_ORIGIN")
            .map(String::as_str)
            .or(dev.then_some("http://127.0.0.1:5173"))
            .ok_or("缺少 PUBLIC_ORIGIN")?;
        validate_origin(origin, dev)?;
        if !dev
            && [bytes, evidence]
                .iter()
                .any(|k| k.iter().all(|b| *b == k[0]))
        {
            return Err("生产密钥不能使用重复字节");
        }
        let proxy = vars
            .get("TRUSTED_PROXY")
            .map(|ip| ip.parse::<IpAddr>())
            .transpose()
            .map_err(|_| "TRUSTED_PROXY 必须为单个地址")?;
        if proxy.is_some_and(|ip| ip.is_unspecified() || ip.is_multicast()) {
            return Err("TRUSTED_PROXY 地址无效");
        }
        let mail = if dev {
            mail::Mailer::local()?
        } else {
            mail::Mailer::smtp(&vars)?
        };
        Ok(Self {
            origin: origin.to_owned(),
            evidence,
            secret: hmac::Key::new(hmac::HMAC_SHA256, &bytes),
            mail,
            secure: origin.starts_with("https://"),
            avatars,
            proxy,
        })
    }
    /// Local isolated test configuration. The server entry point only uses load().
    pub fn local_test(secret: [u8; 32]) -> std::result::Result<Self, &'static str> {
        Ok(Self {
            origin: "http://127.0.0.1:5173".into(),
            secret: hmac::Key::new(hmac::HMAC_SHA256, &secret),
            mail: mail::Mailer::local()?,
            secure: false,
            evidence: dev_key(&secret),
            avatars: false,
            proxy: None,
        })
    }
    fn cookie_name(&self) -> &'static str {
        if self.secure {
            "__Host-ca_session"
        } else {
            "ca_session_dev"
        }
    }
}
fn validate_origin(origin: &str, dev: bool) -> std::result::Result<(), &'static str> {
    let url = reqwest::Url::parse(origin).map_err(|_| "PUBLIC_ORIGIN 无效")?;
    let local = dev
        && url.scheme() == "http"
        && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if (url.scheme() != "https" && !local) || url.origin().ascii_serialization() != origin {
        return Err("PUBLIC_ORIGIN 需要精确的 HTTPS 源，开发环境允许本机 HTTP");
    }
    Ok(())
}

fn dev_key(secret: &[u8; 32]) -> [u8; 32] {
    let mut key = [0; 32];
    key.copy_from_slice(
        hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, secret),
            b"local-chat-evidence:v1",
        )
        .as_ref(),
    );
    key
}
impl Service {
    pub(crate) fn evidence_key(&self) -> [u8; 32] {
        self.settings.evidence
    }
    pub(crate) fn origin(&self) -> &str {
        &self.settings.origin
    }
    pub(crate) fn chat_rate(&self, key: String, n: usize, seconds: u64) -> Result<()> {
        self.limits.check(format!("chat:{key}"), n, seconds)
    }
}
pub(crate) struct Service {
    pub(crate) hub: crate::chat::Hub,
    pub(crate) pool: PgPool,
    settings: Settings,
    limits: throttle::Limits,
    hashing: Arc<Semaphore>,
    sending: Arc<Semaphore>,
    fetching: Arc<Semaphore>,
}
pub(crate) type Auth = Arc<Service>;

#[derive(Clone, Copy)]
struct Client(IpAddr);

fn client_ip(
    peer: IpAddr,
    proxy: Option<IpAddr>,
    headers: &axum::http::HeaderMap,
) -> Result<IpAddr> {
    if Some(peer) != proxy {
        return Ok(peer);
    }
    let mut values = headers.get_all("x-real-ip").iter();
    let ip = values
        .next()
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok());
    ip.filter(|_| values.next().is_none())
        .ok_or(ApiError::Forbidden)
}

#[test]
fn only_pin_accepts_one_address() {
    let peer = IpAddr::from([10, 0, 0, 2]);
    let client = IpAddr::from([192, 0, 2, 1]);
    let mut h = axum::http::HeaderMap::new();
    assert!(client_ip(peer, Some(peer), &h).is_err());
    h.insert(
        "x-real-ip",
        axum::http::HeaderValue::from_static("192.0.2.1"),
    );
    assert_eq!(client_ip(peer, None, &h).ok(), Some(peer));
    assert_eq!(client_ip(peer, Some(peer), &h).ok(), Some(client));
    h.append("x-real-ip", axum::http::HeaderValue::from_static("::1"));
    assert!(client_ip(peer, Some(peer), &h).is_err());
}

async fn boundary(State(auth): State<Auth>, mut req: Request, next: Next) -> Result<Response> {
    if matches!(
        *req.method(),
        Method::POST | Method::PATCH | Method::PUT | Method::DELETE
    ) {
        let mut origins = req.headers().get_all(header::ORIGIN).iter();
        if origins.next().map(|v| v.as_bytes()) != Some(auth.settings.origin.as_bytes())
            || origins.next().is_some()
        {
            return Err(ApiError::Forbidden);
        }
        // Never accept client-supplied forwarding headers as a trusted peer.
        let ip = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|a| a.0.ip())
            .ok_or(ApiError::Forbidden)?;
        let ip = client_ip(ip, auth.settings.proxy, req.headers())?;
        req.extensions_mut().insert(Client(ip));
    }
    Ok(next.run(req).await)
}

fn service(pool: PgPool, settings: Settings) -> Auth {
    Arc::new(Service {
        pool,
        settings,
        limits: throttle::Limits::default(),
        hub: Default::default(),
        hashing: Arc::new(Semaphore::new(1)),
        sending: Arc::new(Semaphore::new(4)),
        fetching: Arc::new(Semaphore::new(2)),
    })
}

pub(crate) fn routes(pool: PgPool, settings: Settings) -> Router {
    let state = service(pool, settings);
    Router::new()
        .route("/api/v1/auth/codes", post(codes::send))
        .route("/api/v1/auth/register", post(credentials::register))
        .route("/api/v1/auth/password-resets", post(credentials::reset))
        .route("/api/v1/auth/login", post(sessions::login))
        .route("/api/v1/auth/logout", post(sessions::logout))
        .route("/api/v1/me", get(sessions::me).patch(sessions::edit))
        .route("/api/v1/avatars/{key}", get(avatar::image))
        .merge(crate::roles::routes())
        .merge(crate::club::routes())
        .merge(crate::teams::routes())
        .merge(crate::chat::routes())
        .merge(crate::tools::routes())
        .merge(crate::governance::routes())
        .route_layer(middleware::from_fn_with_state(state.clone(), boundary))
        .with_state(state)
}

impl From<sqlx::Error> for ApiError {
    fn from(_: sqlx::Error) -> Self {
        tracing::warn!("database operation failed");
        Self::Unavailable
    }
}

#[derive(OpenApi)]
#[openapi(
    paths(
        codes::send,
        credentials::register,
        credentials::reset,
        sessions::login,
        sessions::logout,
        sessions::me,
        sessions::edit,
        avatar::image
    ),
    components(schemas(
        codes::CodeRequest,
        codes::Purpose,
        credentials::Registration,
        credentials::Reset,
        sessions::Login,
        sessions::Update,
        sessions::Account,
        sessions::Profile
    ))
)]
pub(crate) struct AuthDoc;

// Recheck and lock account and session in the same order as profile edits.
pub(crate) async fn writer(
    s: &Auth,
    h: &axum::http::HeaderMap,
) -> Result<(
    sqlx::Transaction<'static, sqlx::Postgres>,
    crate::access::Actor,
    String,
)> {
    let who = authenticate(s, h, true).await?;
    let mut tx = s.pool.begin().await?;
    let id = who.actor.user_id();
    let (role, name) = sqlx::query_as::<_, (String, String)>(
        "SELECT role,nickname FROM users WHERE id=$1 AND status='active' FOR SHARE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::Unauthenticated)?;
    sqlx::query("SELECT 1 FROM sessions WHERE id=$1 AND user_id=$2 AND revoked_at IS NULL AND expires_at>clock_timestamp()
   AND last_seen_at>clock_timestamp()-interval '30 minutes' FOR SHARE")
   .bind(who.session).bind(id).fetch_optional(&mut *tx).await?.ok_or(ApiError::Unauthenticated)?;
    if role != who.actor.role_code() {
        return Err(ApiError::Forbidden);
    }
    Ok((tx, who.actor, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn origin_is_exact_and_https_in_release() {
        assert!(validate_origin("https://club.example", false).is_ok());
        assert!(validate_origin("http://127.0.0.1:5173", true).is_ok());
        for origin in [
            "null",
            "http://localhost",
            "http://club.example",
            "https://club.example/",
            "https://x:pwd@club.example",
            "https://club.example/path",
        ] {
            assert!(validate_origin(origin, false).is_err());
        }
    }
}
