use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox,
    transport::smtp::authentication::Credentials,
};
use std::{collections::HashMap, time::Duration};

pub(super) struct Mailer {
    smtp: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}
impl Mailer {
    pub fn local() -> Result<Self, &'static str> {
        let smtp = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("127.0.0.1")
            .port(1025)
            .build();
        Ok(Self {
            smtp,
            from: "dev@localhost.test".parse().map_err(|_| "开发发件人无效")?,
        })
    }
    pub fn smtp(vars: &HashMap<String, String>) -> Result<Self, &'static str> {
        let get = |k: &str| {
            vars.get(k)
                .filter(|s| !s.is_empty())
                .ok_or("缺少 SMTP 配置")
        };
        let smtp = AsyncSmtpTransport::<Tokio1Executor>::relay(get("SMTP_HOST")?)
            .map_err(|_| "SMTP_HOST 无效")?
            .credentials(Credentials::new(
                get("SMTP_USER")?.clone(),
                get("SMTP_PASSWORD")?.clone(),
            ))
            .build();
        Ok(Self {
            smtp,
            from: get("SMTP_FROM")?.parse().map_err(|_| "SMTP_FROM 无效")?,
        })
    }
    pub async fn deliver(&self, email: &str, label: &str, code: &str) -> Option<()> {
        let mut from = self.from.clone();
        from.name = Some("计算机协会".into());
        let message=Message::builder().from(from).to(email.parse().ok()?)
            .subject(format!("计算机协会 · {label}验证码"))
            .header(lettre::message::header::ContentType::TEXT_PLAIN)
            .body(format!("你的{label}验证码是 {code}，5 分钟内有效。请勿转发给他人。若非本人操作，请忽略这封邮件。")).ok()?;
        tokio::time::timeout(Duration::from_secs(10), self.smtp.send(message))
            .await
            .ok()?
            .ok()?;
        Some(())
    }
}
