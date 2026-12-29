use super::{ApiError, Result};
use ring::digest;
use std::{
    collections::{HashMap, VecDeque},
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Limits(Mutex<HashMap<[u8; 32], VecDeque<Instant>>>);

impl Limits {
    pub(super) fn check(&self, key: String, n: usize, seconds: u64) -> Result<()> {
        let digest = digest::digest(&digest::SHA256, key.as_bytes());
        let mut id = [0; 32];
        id.copy_from_slice(digest.as_ref());
        let mut slots = self.0.lock().map_err(|_| ApiError::Internal)?;
        let now = Instant::now();
        if slots.len() >= 8192 && !slots.contains_key(&id) {
            slots.retain(|_, v| v.back().is_some_and(|t| now < *t));
            if slots.len() >= 8192 {
                return Err(ApiError::RateLimited);
            }
        }
        let times = slots.entry(id).or_default();
        while times.front().is_some_and(|t| now >= *t) {
            times.pop_front();
        }
        if times.len() >= n {
            return Err(ApiError::RateLimited);
        }
        times.push_back(now + Duration::from_secs(seconds));
        Ok(())
    }
    pub fn mail(&self, ip: IpAddr, email: &str) -> Result<()> {
        self.check("mail".into(), 60, 60)?;
        self.check(format!("mail:{ip}"), 30, 60)?;
        self.check(format!("cooldown:{email}"), 1, 60)?;
        self.check(format!("hour:{email}"), 5, 3600)
    }
    pub fn attempt(&self, ip: IpAddr, email: &str, op: &str) -> Result<()> {
        self.check(format!("{op}:all"), 120, 60)?;
        self.check(format!("{op}:ip:{ip}"), 60, 60)?;
        self.check(format!("{op}:email:{email}"), 20, 600)?;
        self.check(format!("{op}:{email}:{ip}"), 5, 600)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cooldown_spans_both_purposes_and_login_has_separate_budget() {
        let limits = Limits::default();
        let ip = IpAddr::from([127, 0, 0, 1]);
        assert!(limits.mail(ip, "a").is_ok());
        assert_eq!(limits.mail(ip, "a"), Err(ApiError::RateLimited));
        for _ in 0..5 {
            assert!(limits.attempt(ip, "a", "login").is_ok());
        }
        assert_eq!(limits.attempt(ip, "a", "login"), Err(ApiError::RateLimited));
        assert!(limits.attempt(ip, "b", "login").is_ok());
    }
}
