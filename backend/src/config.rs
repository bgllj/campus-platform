use sqlx::{ConnectOptions, postgres::PgConnectOptions};
use std::{collections::HashMap, env, net::SocketAddr, path::Path};

// Intentionally not Debug: the connection options contain the password.
pub struct Config {
    pub bind: SocketAddr,
    pub database: PgConnectOptions,
    pub max_connections: u32,
}

impl Config {
    pub fn load() -> Result<Self, &'static str> {
        Self::parse(&Self::values()?, cfg!(debug_assertions))
    }

    pub(crate) fn values() -> Result<HashMap<String, String>, &'static str> {
        let mut values = HashMap::new();
        // A release binary must never pick up a developer's checkout or a parent .env.
        if cfg!(debug_assertions) {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.env");
            if file.exists() {
                let pairs = dotenvy::from_path_iter(file).map_err(|_| "无法读取开发配置")?;
                for item in pairs {
                    let (key, value) = item.map_err(|_| "开发配置格式错误")?;
                    values.insert(key, value);
                }
            }
        }
        for key in [
            "AUTH_SECRET",
            "CHAT_EVIDENCE_KEY",
            "PUBLIC_ORIGIN",
            "QQ_AVATAR_ENABLED",
            "SMTP_HOST",
            "SMTP_USER",
            "SMTP_PASSWORD",
            "SMTP_FROM",
            "TRUSTED_PROXY",
            "API_BIND",
            "DB_POOL_MAX",
            "DATABASE_URL",
            "POSTGRES_PASSWORD",
            "DB_PORT",
        ] {
            match env::var(key) {
                Ok(value) => {
                    values.insert(key.to_owned(), value);
                }
                Err(env::VarError::NotUnicode(_)) => return Err("配置必须使用 UTF-8"),
                Err(env::VarError::NotPresent) => {}
            }
        }
        Ok(values)
    }

    fn parse(values: &HashMap<String, String>, development: bool) -> Result<Self, &'static str> {
        let get = |name: &str| values.get(name).map(String::as_str);
        let bind: SocketAddr = get("API_BIND")
            .unwrap_or("127.0.0.1:3100")
            .parse()
            .map_err(|_| "API_BIND 格式错误")?;
        if bind.port() == 0 {
            return Err("API_BIND 端口不能为零");
        }
        let max_connections = get("DB_POOL_MAX")
            .unwrap_or("5")
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=32).contains(n))
            .ok_or("DB_POOL_MAX 应为 1 到 32")?;
        let database = match get("DATABASE_URL") {
            Some(url) if url.starts_with("postgres://") || url.starts_with("postgresql://") => url
                .parse::<PgConnectOptions>()
                .map_err(|_| "DATABASE_URL 格式错误")?,
            Some(_) => return Err("DATABASE_URL 必须是 PostgreSQL 地址"),
            None if development => {
                let port = get("DB_PORT")
                    .unwrap_or("5433")
                    .parse::<u16>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("DB_PORT 无效")?;
                let password = get("POSTGRES_PASSWORD")
                    .filter(|s| !s.is_empty())
                    .ok_or("请先在项目根目录运行 node scripts/init-env.mjs")?;
                PgConnectOptions::new()
                    .host("127.0.0.1")
                    .port(port)
                    .username("campus")
                    .database("campus_dev")
                    .password(password)
            }
            None => return Err("Release 环境须设置 DATABASE_URL"),
        };
        if database.get_database().is_none_or(str::is_empty) {
            return Err("DATABASE_URL 必须明确指定数据库");
        }
        if !development {
            let url = reqwest::Url::parse(get("DATABASE_URL").unwrap_or_default())
                .map_err(|_| "DATABASE_URL 无效")?;
            if matches!(database.get_username(), "" | "postgres")
                || url
                    .password()
                    .is_none_or(|p| p.len() < 24 || p.bytes().all(|b| b == p.as_bytes()[0]))
                || (database.get_username() == "campus"
                    && !database.get_database().is_some_and(|name| {
                        name.starts_with("ca_bench_")
                            && matches!(database.get_host(), "127.0.0.1" | "localhost")
                    }))
                || url.query().is_some()
                || url.fragment().is_some()
                || matches!(database.get_database(), Some("postgres" | "campus_dev"))
            {
                return Err("DATABASE_URL 须用独立账号、强口令与专用库，禁止附加参数");
            }
        }
        Ok(Self {
            bind,
            max_connections,
            database: database
                .application_name("campus-api")
                .disable_statement_logging(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_bounds_and_never_echoes_bad_values() {
        for (key, value) in [
            ("DB_POOL_MAX", "0"),
            ("DB_POOL_MAX", "33"),
            ("DB_POOL_MAX", "-1"),
            ("DATABASE_URL", "postgres://localhost/"),
            ("DB_PORT", "0"),
            ("DB_PORT", "65536"),
            ("API_BIND", "bad:ip"),
            ("API_BIND", "127.0.0.1:65536"),
            ("API_BIND", "127.0.0.1"),
            ("API_BIND", "127.0.0.1:0"),
            ("DATABASE_URL", "postgres://db:bad-value/campus_dev"),
        ] {
            let values = HashMap::from([
                ("POSTGRES_PASSWORD".into(), "ephemeral".into()),
                (key.into(), value.into()),
            ]);
            let Err(error) = Config::parse(&values, true) else {
                panic!("accepted invalid {key}")
            };
            assert!(error.starts_with(key));
            assert!(!error.contains("bad-value"));
        }
    }

    #[test]
    fn release_requires_explicit_url() -> Result<(), &'static str> {
        let values = HashMap::from([("POSTGRES_PASSWORD".into(), "ephemeral".into())]);
        assert!(Config::parse(&values, false).is_err());
        let config = Config::parse(&values, true)?;
        assert_eq!(config.max_connections, 5);
        assert_eq!(config.database.get_port(), 5433);
        assert!(config.bind.ip().is_loopback());
        Ok(())
    }
}
