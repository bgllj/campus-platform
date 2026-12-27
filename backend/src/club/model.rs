use super::*;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use unicode_normalization::UnicodeNormalization;
use utoipa::ToSchema;

#[derive(Serialize, Deserialize, ToSchema, sqlx::FromRow)]
#[serde(deny_unknown_fields)]
pub(super) struct Club {
    pub intro: String,
    pub directions: String,
    pub recruiting: bool,
    pub steps: String,
    pub channel: String,
    pub channel_url: String,
    pub version: i64,
}
#[derive(Serialize, Deserialize, ToSchema, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Question {
    pub label: String,
    pub kind: String,
    pub required: bool,
    pub options: Vec<String>,
}
#[derive(Serialize, Deserialize, ToSchema, sqlx::FromRow)]
#[serde(deny_unknown_fields)]
pub(super) struct Activity {
    pub version: i64,
    pub title: String,
    pub description: String,
    pub place: String,
    pub eligibility: String,
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub ends_at: OffsetDateTime,
    pub mode: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub signup_start: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub signup_end: Option<OffsetDateTime>,
    pub signup_url: String,
    #[sqlx(json)]
    pub questions: Vec<Question>,
    pub team_keyword: String,
    pub recap: String,
    pub published: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct Stored {
    pub id: i64,
    pub public_id: Uuid,
    pub locked: bool,
    #[sqlx(flatten)]
    pub activity: Activity,
}
#[derive(Serialize, ToSchema)]
pub(super) struct PublicActivity {
    pub id: Uuid,
    pub activity: Activity,
    pub state: String,
    #[serde(with = "time::serde::rfc3339")]
    pub server_time: OffsetDateTime,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct Managed {
    #[sqlx(rename = "public_id")]
    pub id: Uuid,
    pub locked: bool,
    pub registrations: i64,
    #[sqlx(flatten)]
    pub activity: Activity,
}
#[derive(Serialize, ToSchema)]
pub(super) struct Feed {
    pub items: Vec<PublicActivity>,
    pub retrospective: bool,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Submission {
    pub version: i64,
    pub answers: Vec<Vec<String>>,
    pub consent: bool,
}
#[derive(Serialize, ToSchema)]
pub(super) struct Receipt {
    #[serde(with = "time::serde::rfc3339::option")]
    pub submitted_at: Option<OffsetDateTime>,
}

macro_rules! envelope {
    ($name:ident,$ty:ty) => {
        #[derive(Serialize, ToSchema)]
        pub(super) struct $name {
            pub data: $ty,
        }
    };
}
envelope!(ClubResponse, Club);
envelope!(FeedResponse, Feed);
envelope!(ActivityResponse, PublicActivity);
envelope!(ManagedResponse, Managed);
envelope!(ListResponse, Vec<Managed>);
envelope!(ReceiptResponse, Receipt);

fn text(value: &str, limit: usize) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= limit
        && !value
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\r')
}
fn https(value: &str) -> bool {
    if !value.starts_with("https://")
        || value.len() > 1200
        || value.chars().any(|c| c.is_whitespace() || c == '\\')
    {
        return false;
    }
    reqwest::Url::parse(value).is_ok_and(|u| {
        u.username().is_empty()
            && u.password().is_none()
            && u.domain().is_some_and(|d| {
                d.contains('.')
                    && !d.trim_end_matches('.').ends_with(".localhost")
                    && !d.ends_with(".local")
            })
    })
}
fn private(value: &str) -> bool {
    let normalized: String = value
        .nfkc()
        .filter(|c| c.is_alphanumeric() || *c == '@')
        .collect::<String>()
        .to_lowercase();
    [
        "身份证",
        "证件号",
        "学号",
        "手机号",
        "手机号码",
        "电话",
        "联系方式",
        "微信",
        "邮箱",
        "qq",
        "@",
        "密码",
        "银行卡",
    ]
    .iter()
    .any(|s| normalized.contains(s))
        || normalized
            .split(|c: char| !c.is_ascii_digit())
            .any(|s| s.len() >= 5)
}
fn validate(valid: bool) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(ApiError::ValidationFailed)
    }
}
impl Club {
    pub fn check(&self) -> Result<()> {
        validate(
            text(&self.intro, 120)
                && text(&self.directions, 100)
                && text(&self.steps, 1000)
                && text(&self.channel, 100)
                && (self.channel_url.is_empty() || https(&self.channel_url)),
        )
    }
}
impl Question {
    fn valid(&self) -> bool {
        text(&self.label, 80)
            && !private(&self.label)
            && match self.kind.as_str() {
                "text" => self.options.is_empty(),
                "single" | "multiple" => {
                    (2..=8).contains(&self.options.len())
                        && self.options.iter().enumerate().all(|(i, opt)| {
                            text(opt, 40)
                                && !private(opt)
                                && opt.trim() == opt
                                && !self.options[..i].contains(opt)
                        })
                }
                _ => false,
            }
    }
    fn accepts(&self, answers: &[String]) -> bool {
        if answers.is_empty() {
            return !self.required;
        }
        match self.kind.as_str() {
            "text" => answers.len() == 1 && text(&answers[0], 300) && !private(&answers[0]),
            "single" | "multiple" => {
                (self.kind == "multiple" || answers.len() == 1)
                    && answers.len() <= self.options.len()
                    && answers
                        .iter()
                        .enumerate()
                        .all(|(i, a)| self.options.contains(a) && !answers[..i].contains(a))
            }
            _ => false,
        }
    }
}
impl Activity {
    pub fn check(&self) -> Result<()> {
        validate(
            text(&self.title, 80)
                && text(&self.place, 120)
                && text(&self.eligibility, 160)
                && text(&self.description, 2000)
                && self.starts_at < self.ends_at
                && self.team_keyword.chars().count() <= 40
                && self.recap.chars().count() <= 1500
                && self.starts_at.unix_timestamp() >= 0
                && self.ends_at.unix_timestamp() < 4102444800,
        )?;
        validate(match self.mode.as_str() {
            "none" => self.signup_start.is_none() && self.signup_end.is_none(),
            "external" | "form" => {
                matches!((self.signup_start,self.signup_end),(Some(a),Some(b)) if a.unix_timestamp()>=0 && a<b && b<=self.ends_at)
            }
            _ => false,
        })?;
        validate(if self.mode == "external" {
            https(&self.signup_url)
        } else {
            self.signup_url.is_empty()
        })?;
        validate(if self.mode == "form" {
            (1..=12).contains(&self.questions.len())
                && self.questions.iter().enumerate().all(|(i, q)| {
                    q.valid()
                        && !self.questions[..i]
                            .iter()
                            .any(|prev| prev.label.trim() == q.label.trim())
                })
        } else {
            self.questions.is_empty()
        })
    }
    pub fn accepts(&self, input: &Submission) -> Result<()> {
        validate(
            input.consent
                && self.mode == "form"
                && input.answers.len() == self.questions.len()
                && self
                    .questions
                    .iter()
                    .zip(&input.answers)
                    .all(|(q, a)| q.accepts(a)),
        )
    }
    pub fn state(&self, now: OffsetDateTime) -> &'static str {
        match (self.signup_start, self.signup_end) {
            (Some(a), Some(_)) if now < a => "upcoming",
            (Some(_), Some(b)) if now >= b => "closed",
            (Some(_), Some(_)) => "open",
            _ => "none",
        }
    }
}
impl Stored {
    pub fn publish(mut self, now: OffsetDateTime) -> PublicActivity {
        let state = self.activity.state(now).to_owned();
        if state != "open" {
            self.activity.signup_url.clear()
        }
        if now < self.activity.ends_at {
            self.activity.recap.clear()
        }
        PublicActivity {
            id: self.public_id,
            activity: self.activity,
            state,
            server_time: now,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signup_window_is_half_open() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let event: Activity = serde_json::from_value(serde_json::json!({
            "version":1,"title":"T","description":"desc","place":"hall","eligibility":"all",
            "starts_at":"2028-01-05T08:00:00Z","ends_at":"2028-01-05T09:00:00Z","mode":"external",
            "signup_start":"2028-01-01T00:00:00Z","signup_end":"2028-01-02T00:00:00Z",
            "signup_url":"https://example.org","questions":[],"team_keyword":"","recap":"","published":true
        }))?;
        let a = event.signup_start.ok_or("missing start")?;
        let b = event.signup_end.ok_or("missing end")?;
        let tick = time::Duration::microseconds(1);
        assert_eq!(event.state(a - tick), "upcoming");
        assert_eq!(event.state(a), "open");
        assert_eq!(event.state(b - tick), "open");
        assert_eq!(event.state(b), "closed");
        Ok(())
    }
    #[test]
    fn links_and_personal_data() {
        for url in [
            "https://127.0.0.1/signup",
            "https://admin@example.org",
            "javascript:alert(1)",
            "http://example.org",
            "https://localhost",
        ] {
            assert!(!https(url))
        }
        assert!(https("https://docs.qq.com/form/page/item?x=a"));
        for value in ["学 号", "ＱＱ号码", "手机号", "123 4567", "电子邮箱"] {
            assert!(private(value))
        }
    }
    #[test]
    fn choice_validation() {
        let mut q = Question {
            label: "方向".into(),
            required: true,
            kind: "multiple".into(),
            options: vec!["开发".into(), "算法".into()],
        };
        assert!(q.valid() && q.accepts(&q.options));
        assert!(
            !q.accepts(&[])
                && !q.accepts(&["开发".into(), "开发".into()])
                && !q.accepts(&["未列出".into()])
        );
        q.kind = "single".into();
        assert!(!q.accepts(&q.options));
        q.required = false;
        assert!(q.accepts(&[]));
    }
}
