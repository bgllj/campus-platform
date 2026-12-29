use super::*;
pub(super) type R<T> = Result<T, Box<dyn std::error::Error>>;
pub(super) struct User {
    pub(super) app: Router,
    pub(super) cookie: String,
    pub(super) csrf: String,
}
pub(super) async fn setup(pool: &PgPool) -> R<[User; 4]> {
    let app = app(pool)?;
    let mut people = vec![];
    for i in 1..=4 {
        let raw = hex::encode([i as u8; 32]);
        let digest = ring::digest::digest(&ring::digest::SHA256, raw.as_bytes());
        sqlx::query("WITH u AS (INSERT INTO users(public_id,email_key,password_hash,nickname,role) VALUES(gen_random_uuid(),$1,'$argon2id$test',$2,$3) RETURNING id)
 INSERT INTO sessions(user_id,token_digest) SELECT id,$4 FROM u")
 .bind(format!("123456789{i}@qq.com")).bind(format!("同学{i}")).bind(if i==4{"admin"}else{"member"}).bind(digest.as_ref()).execute(pool).await?;
        let cookie = format!("ca_session_dev={raw}");
        let me = call(&app, "/me", Value::Null, &cookie, "").await?.json()?;
        people.push(User {
            app: app.clone(),
            cookie,
            csrf: me["data"]["csrf_token"].as_str().ok_or("csrf")?.to_owned(),
        });
    }
    people.try_into().map_err(|_| "users".into())
}
impl User {
    pub(super) async fn keyed(&self, path: &str, v: Value, key: Uuid) -> R<(u16, Value)> {
        let req = Request::builder()
            .method("POST")
            .uri(format!("/api/v1{path}"))
            .header("Origin", ORIGIN)
            .header("Content-Type", "application/json")
            .header("Cookie", &self.cookie)
            .header("X-CSRF-Token", &self.csrf)
            .header("Idempotency-Key", key.to_string())
            .extension(ConnectInfo(std::net::SocketAddr::from((
                [127, 0, 0, 1],
                12345,
            ))))
            .body(Body::from(v.to_string()))?;
        let res = self.app.clone().oneshot(req).await?;
        let status = res.status().as_u16();
        Ok((
            status,
            serde_json::from_slice(&to_bytes(res.into_body(), 65536).await?)?,
        ))
    }
    pub(super) async fn create(&self, path: &str, v: Value) -> R<String> {
        let (status, d) = self.keyed(path, v, Uuid::new_v4()).await?;
        assert_eq!(status, 200, "{path}: {d}");
        Ok(d["data"].as_str().ok_or("no id")?.into())
    }
    pub(super) async fn send(&self, method: &str, path: &str, v: Value) -> R<Reply> {
        request_as(&self.app, method, path, v, &self.cookie, &self.csrf).await
    }
    pub(super) async fn get(&self, path: &str) -> R<Value> {
        let reply = self.send("GET", path, Value::Null).await?;
        assert_eq!(reply.status, 200, "{path}");
        let json = reply.json()?;
        assert!(!json.to_string().contains("@qq.com"));
        Ok(json["data"].clone())
    }
    pub(super) async fn ok(&self, method: &str, path: &str, v: Value) -> TestResult {
        let r = self.send(method, path, v).await?;
        assert_eq!(r.status, 200, "{path}: {:?}", r.json()?);
        Ok(())
    }
}
