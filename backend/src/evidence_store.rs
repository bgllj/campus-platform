//! Only case handlers may request plaintext. Offline rotation never returns it.
use crate::{
    config::Config,
    error::ApiError::{self, *},
};
use sqlx::PgPool;
use uuid::Uuid;
type Result<T> = std::result::Result<T, ApiError>;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
pub(crate) fn seal(secret: &[u8; 32], id: Uuid, mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    let key = aead::UnboundKey::new(&aead::AES_256_GCM, secret).map_err(|_| Internal)?;
    let mut nonce = [0u8; 12];
    SystemRandom::new().fill(&mut nonce).map_err(|_| Internal)?;
    aead::LessSafeKey::new(key)
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(id.as_bytes()),
            &mut bytes,
        )
        .map_err(|_| Internal)?;
    let mut sealed = nonce.to_vec();
    sealed.extend(bytes);
    Ok(sealed)
}
pub(crate) fn open(secret: &[u8; 32], id: Uuid, mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    let (prefix, encrypted) = bytes.split_at_mut_checked(12).ok_or(Unavailable)?;
    let key = aead::UnboundKey::new(&aead::AES_256_GCM, secret).map_err(|_| Internal)?;
    let plain = aead::LessSafeKey::new(key)
        .open_in_place(
            aead::Nonce::try_assume_unique_for_key(prefix).map_err(|_| Unavailable)?,
            aead::Aad::from(id.as_bytes()),
            encrypted,
        )
        .map_err(|_| Unavailable)?;
    Ok(plain.to_vec())
}

/// Offline operator command. Require explicit connection and key material, even in debug builds.
pub async fn rotate_evidence(pool: &PgPool) -> std::result::Result<usize, &'static str> {
    if std::env::var("DATABASE_URL").map_or(true, |v| v.trim().is_empty()) {
        return Err("轮换必须显式指定 DATABASE_URL");
    }
    let config = Config::values()?;
    let key = |name: &str| -> std::result::Result<[u8; 32], &'static str> {
        std::env::var(name)
            .ok()
            .and_then(|s| hex::decode(s).ok())
            .and_then(|v| v.try_into().ok())
            .ok_or("须显式提供 32 字节的旧证据密钥和新证据密钥")
    };
    let old = key("CHAT_EVIDENCE_KEY")?;
    let next = key("NEXT_CHAT_EVIDENCE_KEY")?;
    let auth = config
        .get("AUTH_SECRET")
        .and_then(|s| hex::decode(s).ok())
        .filter(|k| k.len() == 32)
        .ok_or("缺少有效 AUTH_SECRET")?;
    if old == next || auth == old || auth == next {
        return Err("禁止复用密钥");
    }
    rotate(pool, &old, &next)
        .await
        .map_err(|_| "证据轮换未确认完成，请保持停服并检查事务、密钥和备份")
}
async fn rotate(pool: &PgPool, old: &[u8; 32], next: &[u8; 32]) -> Result<usize> {
    let mut tx = pool.begin().await?;
    sqlx::query("LOCK TABLE chat_reports IN ACCESS EXCLUSIVE MODE NOWAIT")
        .execute(&mut *tx)
        .await?;
    let mut cursor = 0i64;
    let mut count = 0;
    loop {
        let batch: Vec<(i64, Uuid, Vec<u8>)> = sqlx::query_as(
            "SELECT audit_id,id,evidence FROM chat_reports
 WHERE evidence IS NOT NULL AND audit_id>$1 ORDER BY audit_id LIMIT 64",
        )
        .bind(cursor)
        .fetch_all(&mut *tx)
        .await?;
        if batch.is_empty() {
            break;
        }
        for (n, id, blob) in batch {
            let bytes = open(old, id, blob)?;
            let sealed = seal(next, id, bytes.clone())?;
            if open(next, id, sealed.clone())? != bytes {
                return Err(Internal);
            }
            sqlx::query("UPDATE chat_reports SET evidence=$2 WHERE id=$1")
                .bind(id)
                .bind(sealed)
                .execute(&mut *tx)
                .await?;
            cursor = n;
            count += 1;
        }
    }
    tx.commit().await?;
    Ok(count)
}

#[cfg(all(test, feature = "db-tests"))]
#[sqlx::test]
async fn offline_rotation_all_or_nothing(
    pool: PgPool,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    // An isolated test schema supplies only the columns used by the operator command.
    sqlx::query("ALTER TABLE chat_reports RENAME TO original_reports")
        .execute(&pool)
        .await?;
    sqlx::query(
        "CREATE TABLE chat_reports(audit_id bigserial PRIMARY KEY,id uuid UNIQUE,evidence bytea)",
    )
    .execute(&pool)
    .await?;
    let old = [1; 32];
    let new = [2; 32];
    let mut last = Uuid::nil();
    for i in 0..65 {
        let id = Uuid::new_v4();
        let bytes = seal(&old, id, b"sample".to_vec()).map_err(|_| "seal")?;
        sqlx::query("INSERT INTO chat_reports(id,evidence) VALUES($1,$2)")
            .bind(id)
            .bind(bytes)
            .execute(&pool)
            .await?;
        if i == 64 {
            last = id;
        }
    }
    sqlx::query(
        "INSERT INTO chat_reports(id,evidence) VALUES(gen_random_uuid(),decode('00','hex'))",
    )
    .execute(&pool)
    .await?;
    assert!(rotate(&pool, &old, &new).await.is_err());
    sqlx::query("DELETE FROM chat_reports WHERE audit_id=66")
        .execute(&pool)
        .await?;
    assert_eq!(rotate(&pool, &old, &new).await.map_err(|_| "rotate")?, 65);
    let bytes: Vec<u8> = sqlx::query_scalar("SELECT evidence FROM chat_reports WHERE id=$1")
        .bind(last)
        .fetch_one(&pool)
        .await?;
    assert!(open(&old, last, bytes.clone()).is_err());
    assert!(open(&new, Uuid::new_v4(), bytes.clone()).is_err());
    assert_eq!(open(&new, last, bytes).map_err(|_| "verify")?, b"sample");
    Ok(())
}
