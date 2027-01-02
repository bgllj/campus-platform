use super::*;
use unicode_normalization::UnicodeNormalization;
#[derive(Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(super) struct Search {
    pub q: Option<String>,
    pub category: Option<String>,
    /// Only available for category=carpool.
    pub origin: Option<String>,
    pub destination: Option<String>,
    /// Beijing calendar day (YYYY-MM-DD).
    pub day: Option<String>,
    /// taxi or car.
    pub mode: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}
#[derive(Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(super) struct Thread {
    pub root_id: Option<Uuid>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}
#[derive(Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(super) struct Inbox {
    pub before: Option<Uuid>,
}
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Recruitment {
    #[serde(default)]
    pub title: String,
    pub category: String,
    #[serde(default)]
    pub skills: String,
    pub tasks: String,
    #[serde(default)]
    pub schedule: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ride: Option<carpool::Ride>,
    pub capacity: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub deadline: OffsetDateTime,
    pub version: Option<i64>,
}
pub fn category(s: &str) -> bool {
    matches!(s, "competition" | "project" | "study" | "carpool")
        || (s.len() == 36 && Uuid::parse_str(s).is_ok())
}
impl Recruitment {
    pub fn validate(&self) -> Result<()> {
        if !(2..=100).contains(&self.capacity) || !category(&self.category) {
            return Err(ValidationFailed);
        }
        check(&self.title, 60)?;
        check(&self.skills, 200)?;
        check(&self.tasks, 2000)?;
        check(&self.schedule, 200)?;
        if self.deadline <= OffsetDateTime::now_utc() {
            return Err(DeadlinePassed);
        }
        Ok(())
    }
}
pub fn check(s: &str, max: usize) -> Result<()> {
    if s.trim().is_empty() || s.chars().count() > max || s.contains('\0') {
        return Err(ValidationFailed);
    }
    let raw = s.nfkc().collect::<String>().to_lowercase();
    let flat: String = raw.chars().filter(|c| c.is_alphanumeric()).collect();
    // A time range such as 19:30-21:30 is common in recruitment schedules.
    // Punctuation between other numbers must not reset the counter.
    let number = raw.split(char::is_alphabetic).any(|word| {
        let mut digits = 0;
        word.split(|c: char| !c.is_numeric() && c != ':')
            .any(|part| {
                if let Some((hour, minute)) = part.split_once(':')
                    && (1..=2).contains(&hour.len())
                    && minute.len() == 2
                    && hour.parse::<u8>().is_ok_and(|v| v < 24)
                    && minute.parse::<u8>().is_ok_and(|v| v < 60)
                {
                    digits = 0;
                } else {
                    digits += part.chars().filter(|c| c.is_numeric()).count();
                }
                digits >= 5
            })
    });
    let domain = raw.split(['.', '。', '．']).skip(1).any(|part| {
        let suffix: String = part
            .trim_start()
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect();
        matches!(
            suffix.as_str(),
            "io" | "net"
                | "cn"
                | "com"
                | "org"
                | "top"
                | "xyz"
                | "cc"
                | "me"
                | "co"
                | "gg"
                | "app"
                | "dev"
                | "link"
                | "site"
                | "ly"
                | "edu"
                | "info"
                | "vip"
                | "club"
                | "ru"
                | "uk"
                | "tech"
                | "ai"
        )
    });
    // Allow course topics such as “HTTP 协议”. Do not whitelist schemes,
    // domains, or unrelated contact information in the same sentence.
    let scheme = flat.contains("http")
        && raw
            .replace("https 协议", "协议")
            .replace("http 协议", "协议")
            .replace("https协议", "协议")
            .replace("http协议", "协议")
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .contains("http");
    if number
        || scheme
        || domain
        || raw.contains(['@', '\u{200b}', '\u{200d}', '\u{202e}'])
        || [
            "www",
            "微信",
            "微号",
            "加微",
            "加v",
            "加群",
            "群号",
            "qq",
            "企鹅号",
            "wechat",
            "wx号",
            "vx",
            "二维码",
            "扫码",
            "转账",
            "押金",
            "保证金",
            "先付款",
            "先支付",
            "先付费",
            "预付款",
            "私加",
            "站外联系",
            "站外交易",
            "telegram",
            "tme链接",
            "联系电话",
            "手机号",
        ]
        .iter()
        .any(|k| flat.contains(k))
    {
        return Err(UnsafeContent);
    }
    Ok(())
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct Team {
    pub id: Uuid,
    pub version: i64,
    pub revision: i32,
    #[sqlx(json(nullable))]
    pub ride: Option<carpool::Ride>,
    pub module_name: String,
    pub module_enabled: bool,
    pub title: String,
    pub category: String,
    pub skills: String,
    pub tasks: String,
    pub schedule: String,
    pub capacity: i32,
    pub member_count: i32,
    pub vacancies: i32,
    pub review: String,
    pub own_revision: bool,
    pub state: String,
    pub closed: bool,
    pub removed: bool,
    pub expired: bool,
    pub removal_reason: Option<String>,
    pub captain: String,
    pub captain_public: Uuid,
    pub creator: String,
    pub avatar_path: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub published_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub deadline: OffsetDateTime,
    pub member: bool,
    pub pending: bool,
    #[serde(skip)]
    pub captain_id: i64,
    #[serde(skip)]
    pub audit_id: i64,
    #[serde(skip)]
    pub creator_id: i64,
    #[serde(skip)]
    pub editor_id: i64,
}
impl Team {
    pub fn captain(&self, uid: i64) -> Result<()> {
        if self.captain_id != uid {
            return Err(Forbidden);
        }
        Ok(())
    }
    pub fn version(&self, v: i64) -> Result<()> {
        if v != self.version {
            return Err(StaleVersion);
        }
        Ok(())
    }
    pub fn public(&self) -> Result<()> {
        if matches!(self.state.as_str(), "removed" | "paused" | "dissolved") {
            return Err(NotFound);
        }
        Ok(())
    }
    pub fn open(&self) -> Result<()> {
        self.public()?;
        match self.state.as_str() {
            "open" => Ok(()),
            "full" => Err(TeamFull),
            "expired" => Err(DeadlinePassed),
            _ => Err(Conflict),
        }
    }
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct TeamMember {
    pub id: Uuid,
    pub nickname: String,
    pub user_public: Uuid,
    pub captain: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub joined_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub muted_until: Option<OffsetDateTime>,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct Application {
    pub carpool: bool,
    pub id: Uuid,
    pub team_id: Uuid,
    pub title: String,
    pub version: i64,
    pub nickname: String,
    pub state: String,
    pub intro: String,
    pub skills: String,
    pub reason: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct Comment {
    pub id: Uuid,
    pub root_id: Option<Uuid>,
    pub reply_to_id: Option<Uuid>,
    pub nickname: Option<String>,
    pub body: Option<String>,
    pub mine: bool,
    pub pinned: bool,
    pub likes: i64,
    pub liked: bool,
    pub replies: i64,
    pub replying_to: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct Notification {
    pub id: Uuid,
    pub kind: String,
    pub team_id: Uuid,
    pub title: String,
    pub seen: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct TeamReport {
    pub id: Uuid,
    pub team_id: Uuid,
    pub revision: i32,
    pub comment_id: Option<Uuid>,
    pub explanation: String,
    pub outcome: Option<String>,
    pub excerpt: Option<String>,
}
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Apply {
    /// Required for ride applications. Must match the reviewed itinerary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ride_revision: Option<i32>,
    pub intro: String,
    pub skills: String,
    pub reason: String,
}
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct PublishComment {
    pub body: String,
    pub reply_to: Option<Uuid>,
}
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ReportInput {
    pub team_id: Uuid,
    pub revision: i32,
    pub comment_id: Option<Uuid>,
    pub explanation: String,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct TeamVersion {
    pub version: i64,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Transfer {
    pub version: i64,
    pub member_id: Uuid,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
    pub version: i64,
    pub decision: String,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Pin {
    pub pinned: bool,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    pub revision: i32,
    pub version: i64,
    pub action: String,
    pub reason: String,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn risk_rules() {
        for s in [
            "HTTP 协议讨论 https://example.org",
            "Ｑ Ｑ",
            "https : //abc",
            "微 信",
            "先交押金",
            "转 账",
            "分享 example.com",
            "加 v",
            "１３ ８-３４-５",
            "hi@domain",
            "二维码",
        ] {
            assert!(matches!(check(s, 200), Err(UnsafeContent)), "{s}");
        }
        for s in [
            "HTTP 协议学习小组",
            "复习 HTTPS协议与网络分层",
            "C++、Qt 6.8",
            "周一 19:30 至 21:30",
            "周六 14:00-16:00",
            "Vue.js、Rust",
            "每周三晚线上协作",
        ] {
            assert!(check(s, 200).is_ok());
        }
    }
}
