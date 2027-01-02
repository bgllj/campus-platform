use super::*;
use std::collections::HashSet;

/// Keep the checked destination intact. Only comparison strips known tracking
/// fields, simple anchors and a trailing slash. Hash-router paths stay distinct.
pub(super) fn address(raw: &str) -> Result<(String, String)> {
    let bad = InvalidToolUrl;
    if raw.len() > 1200
        || !raw.starts_with("https://")
        || raw
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        || raw[8..].starts_with('/')
        || raw[8..]
            .split(['/', '?', '#'])
            .next()
            .is_none_or(|s| s.contains('@'))
    {
        return Err(bad);
    }
    let mut url = reqwest::Url::parse(raw).map_err(|_| bad)?;
    let domain = url.domain().ok_or(bad)?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || !domain.contains('.')
        || domain.len() > 253
        || domain.split('.').any(|p| {
            p.is_empty()
                || p.len() > 63
                || p.starts_with('-')
                || p.ends_with('-')
                || !p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
        || [
            "local",
            "internal",
            "localhost",
            "lan",
            "home",
            "intranet",
            "onion",
            "arpa",
            "localdomain",
            "invalid",
        ]
        .contains(&domain.rsplit('.').next().unwrap_or(""))
        || url.as_str().len() > 1200
    {
        return Err(bad);
    }
    let original = url.to_string();
    let mut kept = Vec::new();
    for (name, value) in url.query_pairs() {
        let key = name.to_lowercase();
        if matches!(
            key.as_str(),
            "token"
                | "access_token"
                | "auth"
                | "password"
                | "passwd"
                | "session"
                | "sessionid"
                | "signature"
                | "api_key"
                | "apikey"
                | "secret"
                | "email"
                | "qq"
        ) {
            return Err(bad);
        }
        if !key.starts_with("utm_") && !matches!(key.as_str(), "gclid" | "fbclid") {
            kept.push((name.into_owned(), value.into_owned()));
        }
    }
    url.set_query(None);
    if !kept.is_empty() {
        kept.sort();
        url.query_pairs_mut().extend_pairs(kept);
    }
    if !url
        .fragment()
        .is_some_and(|s| s.starts_with('/') || s.starts_with("!/"))
    {
        url.set_fragment(None);
    }
    if url.path().len() > 1 && url.path().ends_with('/') {
        let path = url.path().trim_end_matches('/').to_owned();
        url.set_path(&path);
    }
    Ok((original, url.into()))
}
pub(super) fn category(s: &str) -> bool {
    (1..=36).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn text(s: &str, max: usize) -> Result<()> {
    // HTTP and HTTPS are common protocol names in a developer catalogue.
    if s.contains("://") || s.contains("：／／") {
        return Err(UnsafeContent);
    }
    check(&s.replace("HTTP", "协议名称"), max)
}
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ToolProposal {
    pub name: String,
    pub url: String,
    pub experience: String,
    pub version: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication: Option<ToolPublication>,
}
impl ToolProposal {
    pub fn validate(&self) -> Result<(String, String)> {
        text(&self.name, 60)?;
        text(&self.experience, 500)?;
        address(self.url.trim())
    }
}
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ToolPublication {
    pub name: String,
    pub category: String,
    pub url: String,
    pub summary: String,
    pub tags: Vec<String>,
    pub scenario: String,
    pub steps: String,
    pub fee: String,
    pub requires_login: bool,
    pub featured_rank: Option<i32>,
    pub verified: bool,
}
impl ToolPublication {
    pub fn validate(&self) -> Result<(String, String)> {
        if !self.verified
            || !category(&self.category)
            || !(1..=6).contains(&self.tags.len())
            || self.featured_rank.is_some_and(|n| !(1..=3).contains(&n))
        {
            return Err(ValidationFailed);
        }
        let mut names = HashSet::new();
        for tag in &self.tags {
            text(tag, 20)?;
            if tag.trim() != tag || !names.insert(tag.to_lowercase()) {
                return Err(ValidationFailed);
            }
        }
        for (s, n) in [
            (&self.name, 60),
            (&self.summary, 100),
            (&self.scenario, 300),
            (&self.steps, 600),
            (&self.fee, 40),
        ] {
            text(s, n)?;
        }
        address(self.url.trim())
    }
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ToolDecision {
    pub version: i64,
    pub action: String,
    pub reason: String,
    pub publication: Option<ToolPublication>,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct ToolSubmission {
    id: Uuid,
    name: String,
    url: String,
    experience: String,
    state: String,
    version: i64,
    reason: Option<String>,
    tool_id: Option<Uuid>,
    duplicate: bool,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct ToolCard {
    exempt: bool,
    id: Uuid,
    name: String,
    category: String,
    module_name: String,
    summary: String,
    tags: Vec<String>,
    fee: String,
    requires_login: bool,
    featured_rank: Option<i32>,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct ToolDetail {
    exempt: bool,
    id: Uuid,
    name: String,
    url: String,
    category: String,
    module_name: String,
    summary: String,
    tags: Vec<String>,
    fee: String,
    scenario: String,
    steps: String,
    requires_login: bool,
    featured_rank: Option<i32>,
    listed: bool,
    module_enabled: bool,
    version: i64,
    #[serde(with = "time::serde::rfc3339")]
    checked_at: OffsetDateTime,
}
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ToolProblem {
    pub version: i64,
    pub problem: String,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct ToolReceipt {
    id: Uuid,
    name: String,
    outcome: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct ToolIssue {
    id: Uuid,
    tool_id: Uuid,
    name: String,
    url: String,
    version: i64,
    problem: String,
    current_version: i64,
    current_url: String,
    listed: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ToolResolution {
    pub version: i64,
    pub action: String,
    pub outcome: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comparison_does_not_change_destination() -> Result<()> {
        let (a, key) = address("https://Docs.Example.org:443/json/?utm_source=club&b=2&a=1#intro")?;
        assert_eq!(
            a,
            "https://docs.example.org/json/?utm_source=club&b=2&a=1#intro"
        );
        assert_eq!(key, address("https://docs.example.org/json?a=1&b=2")?.1);
        assert_ne!(key, address("https://docs.example.org/json?a=2&b=2")?.1);
        assert_ne!(
            address("https://example.org/#/one")?.1,
            address("https://example.org/#/two")?.1
        );
        Ok(())
    }
    #[test]
    fn rejects_private_or_credential_links() {
        for s in [
            "http://example.org",
            "https://127.1",
            "https://[::1]",
            "https://localhost",
            "https://service.local",
            "https://a.internal",
            "https://user@example.com",
            "https://@example.org",
            "https://host.site:9000",
            "https://test.site/?access_token=secret",
            "https://a.com\\x",
            "javascript:alert(1)",
            "https://intranet/",
        ] {
            assert!(address(s).is_err(), "{s}");
        }
    }
}
