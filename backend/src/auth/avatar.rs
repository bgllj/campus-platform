use super::{ApiError, Auth, Result};
use crate::error::ErrorResponse;
use axum::{
    extract::{Path, State},
    http::header,
    response::{IntoResponse, Response},
};
use image::{ImageFormat, ImageReader, Limits, codecs::jpeg::JpegEncoder};
use std::{
    io::Cursor,
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use uuid::Uuid;

const HOST: &str = "q1.qlogo.cn";
const BYTE_LIMIT: usize = 256 * 1024;

fn public_v4(addr: SocketAddr) -> bool {
    let IpAddr::V4(ip) = addr.ip() else {
        return false;
    };
    let [a, b, c, _] = ip.octets();
    !(ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_documentation()
        || ip.is_broadcast()
        || ip.is_multicast()
        || a == 0
        || a >= 240
        || a == 100 && (64..=127).contains(&b)
        || a == 198 && matches!(b, 18 | 19)
        || a == 192 && (b == 0 && c == 0 || b == 88 && c == 99))
}

fn sanitize(input: Vec<u8>) -> Option<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(input))
        .with_guessed_format()
        .ok()?;
    if !matches!(reader.format(), Some(ImageFormat::Jpeg | ImageFormat::Png)) {
        return None;
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    limits.max_alloc = Some(8 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(128, 128).to_rgb8();
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 85)
        .encode_image(&image)
        .ok()?;
    (bytes.len() <= 65536).then_some(bytes)
}

async fn fetch(email: String) -> Option<Vec<u8>> {
    let number = email.strip_suffix("@qq.com")?;
    if !number.bytes().all(|v| v.is_ascii_digit()) {
        return None;
    }
    let address = tokio::net::lookup_host((HOST, 443))
        .await
        .ok()?
        .find(|a| public_v4(*a))?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .resolve(HOST, address)
        .timeout(Duration::from_secs(3))
        .build()
        .ok()?;
    let mut response = client
        .get(format!("https://{HOST}/g?b=qq&nk={number}&s=100"))
        .send()
        .await
        .ok()?;
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|n| n > BYTE_LIMIT as u64)
    {
        return None;
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if data.len() + chunk.len() > BYTE_LIMIT {
            return None;
        }
        data.extend_from_slice(&chunk);
    }
    tokio::task::spawn_blocking(move || sanitize(data))
        .await
        .ok()?
}

pub(super) async fn refresh(s: &Auth, id: i64) {
    refresh_with(s, id, fetch).await
}

async fn refresh_with<F>(s: &Auth, id: i64, download: impl FnOnce(String) -> F)
where
    F: std::future::Future<Output = Option<Vec<u8>>>,
{
    if !s.settings.avatars {
        return;
    }
    let Ok(_permit) = s.fetching.clone().try_acquire_owned() else {
        return;
    };
    let Ok(Some((email, permission))) = sqlx::query_as::<_, (String, Uuid)>(
        "UPDATE users u SET avatar_retry_at=now()+interval '15 minutes'
         WHERE id=$1 AND status='active' AND avatar_permission IS NOT NULL
           AND (avatar_retry_at IS NULL OR avatar_retry_at<=now())
           AND NOT EXISTS (SELECT 1 FROM avatar_cache WHERE user_id=u.id AND expires_at>now())
         RETURNING email_key,avatar_permission",
    )
    .bind(id)
    .fetch_optional(&s.pool)
    .await
    else {
        return;
    };
    let Ok(Some(jpeg)) = tokio::time::timeout(Duration::from_secs(4), download(email)).await else {
        return;
    };
    // Shared lock orders this insert against revocation. A previous consent cannot repopulate the cache.
    let result=sqlx::query("INSERT INTO avatar_cache(user_id,permission,opaque_key,jpeg)
        SELECT id,avatar_permission,$3,$4 FROM users WHERE id=$1 AND avatar_permission=$2 AND status='active' FOR SHARE
        ON CONFLICT(user_id) DO UPDATE SET permission=$2,opaque_key=$3,jpeg=$4,created_at=now(),expires_at=now()+interval '24 hours'")
        .bind(id).bind(permission).bind(Uuid::new_v4()).bind(jpeg).execute(&s.pool).await;
    if result.is_err() {
        tracing::warn!("avatar cache write failed");
    }
}

/// 站内净化头像。撤回、过期、未授权或不存在时均不可读取。
#[utoipa::path(get,path="/api/v1/avatars/{key}",params(("key"=Uuid,Path)),responses(
    (status=200,description="重编码头像",body=String,content_type="image/jpeg"),
    (status=404,description="不可用",body=ErrorResponse)))]
pub(super) async fn image(State(s): State<Auth>, Path(key): Path<String>) -> Result<Response> {
    let key = Uuid::parse_str(&key).map_err(|_| ApiError::NotFound)?;
    let bytes=sqlx::query_scalar::<_,Vec<u8>>("SELECT a.jpeg FROM avatar_cache a JOIN users u ON u.id=a.user_id
        WHERE a.opaque_key=$1 AND a.expires_at>now() AND u.avatar_permission=a.permission AND u.status='active'")
        .bind(key).fetch_optional(&s.pool).await?.ok_or(ApiError::NotFound)?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_non_public_targets_and_invalid_files()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        for addr in [
            "127.0.0.1:443",
            "169.254.1.2:443",
            "10.0.1.2:443",
            "[::1]:443",
            "100.64.0.1:443",
            "192.168.1.1:443",
        ] {
            assert!(!public_v4(addr.parse()?));
        }
        assert!(sanitize(b"<svg/>".to_vec()).is_none());
        Ok(())
    }
    #[test]
    fn sanitizes_and_enforces_dimensions() -> std::result::Result<(), Box<dyn std::error::Error>> {
        for width in [256, 513] {
            let mut cursor = Cursor::new(Vec::new());
            image::RgbImage::new(width, 128).write_to(&mut cursor, ImageFormat::Png)?;
            let mut data = cursor.into_inner();
            data.extend_from_slice(b"sensitive");
            let cleaned = sanitize(data);
            if width == 513 {
                assert!(cleaned.is_none());
                continue;
            }
            let bytes = cleaned.ok_or("missing jpeg")?;
            assert_eq!(image::load_from_memory(&bytes)?.width(), 128);
            assert!(!bytes.windows(9).any(|s| s == b"sensitive"));
        }
        Ok(())
    }
}

#[cfg(all(test, feature = "db-tests"))]
#[sqlx::test]
async fn consent_controls_fetch_cache_and_stale_results(
    pool: sqlx::PgPool,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    use super::{Settings, service};
    let mut settings = Settings::local_test([23; 32])?;
    settings.avatars = true;
    let state = service(pool.clone(), settings);
    let user=sqlx::query_scalar::<_,i64>("INSERT INTO users(public_id,email_key,nickname,password_hash) VALUES ($1,'1111111111111111@qq.com','本地测试','$argon2id$test') RETURNING id").bind(Uuid::new_v4()).fetch_one(&pool).await?;
    async fn forbidden(_: String) -> Option<Vec<u8>> {
        panic!("unexpected avatar request")
    }
    refresh_with(&state, user, forbidden).await;
    sqlx::query("UPDATE users SET avatar_permission=$1, avatar_consent_at=now()")
        .bind(Uuid::new_v4())
        .execute(&pool)
        .await?;
    let mut buf = Cursor::new(Vec::new());
    image::RgbImage::new(32, 32).write_to(&mut buf, ImageFormat::Png)?;
    let jpeg = sanitize(buf.into_inner()).ok_or("missing jpeg")?;
    refresh_with(&state, user, |_| async { Some(jpeg.clone()) }).await;
    let stored = sqlx::query_scalar::<_, Vec<u8>>("SELECT jpeg FROM avatar_cache")
        .fetch_one(&pool)
        .await?;
    assert_eq!(stored, jpeg);
    sqlx::query("UPDATE users SET avatar_retry_at=NULL")
        .execute(&pool)
        .await?;
    refresh_with(&state, user, forbidden).await;
    sqlx::query("UPDATE avatar_cache SET expires_at=now()-interval '1 second'")
        .execute(&pool)
        .await?;
    refresh_with(&state, user, |_| async {
        sqlx::query("DELETE FROM avatar_cache")
            .execute(&pool)
            .await
            .ok()?;
        sqlx::query("UPDATE users SET avatar_permission=NULL,avatar_consent_at=NULL")
            .execute(&pool)
            .await
            .ok()?;
        Some(jpeg)
    })
    .await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM avatar_cache")
            .fetch_one(&pool)
            .await?,
        0
    );
    assert!(
        !sqlx::query_scalar::<_, bool>("SELECT avatar_permission IS NOT NULL FROM users")
            .fetch_one(&pool)
            .await?
    );
    Ok(())
}
