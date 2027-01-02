//! A ride has one seat per member. Its deadline is the departure instant.
use super::*;
use time::format_description::well_known::Rfc3339;
use unicode_normalization::UnicodeNormalization;

#[derive(Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum RideMode {
    Taxi,
    Car,
}
impl RideMode {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Taxi => "taxi",
            Self::Car => "car",
        }
    }
}

#[derive(Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Ride {
    pub origin: String,
    pub destination: String,
    pub mode: RideMode,
    /// Estimated CNY per person. Zero means free, null means share the actual cost.
    pub cost: Option<i32>,
}

impl Recruitment {
    // Populate the shared headline, index and moderation summary on the server.
    pub fn prepare(&mut self) -> Result<()> {
        if (self.category == "carpool") != self.ride.is_some() {
            return Err(ValidationFailed);
        }
        if let Some(r) = &mut self.ride {
            for place in [&mut r.origin, &mut r.destination] {
                *place = place.split_whitespace().collect::<Vec<_>>().join(" ");
                check(place, 24)?;
            }
            let key = |s: &str| {
                s.nfkc()
                    .filter(|c| !c.is_whitespace())
                    .collect::<String>()
                    .to_lowercase()
            };
            if key(&r.origin) == key(&r.destination)
                || !(2..=7).contains(&self.capacity)
                || r.cost.is_some_and(|cost| !(0..=999).contains(&cost))
            {
                return Err(ValidationFailed);
            }
            check(&self.tasks, 300)?;
            self.title = format!("{} → {}", r.origin, r.destination);
            self.skills = match r.mode {
                RideMode::Taxi => "一起打车",
                RideMode::Car => "有车同行",
            }
            .into();
            self.schedule = match r.cost {
                None => "按实际费用平摊".into(),
                Some(0) => "免费同行".into(),
                Some(n) => format!("预计每人 {n} 元"),
            };
        }
        self.validate()
    }
}

pub(super) async fn check_change(tx: &mut Tx, team: &Team, next: &Recruitment) -> Result<()> {
    if team.ride.is_some() != next.ride.is_some() {
        return Err(ValidationFailed);
    }
    if team.ride.is_some() {
        if team.expired {
            return Err(DeadlinePassed);
        }
        if (team.ride != next.ride || team.deadline != next.deadline)
            && (team.member_count > 1
                || sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT FROM applications WHERE team_id=$1 AND state='pending')",
                )
                .bind(team.id)
                .fetch_one(&mut **tx)
                .await?)
        {
            return Err(RideLocked);
        }
    }
    Ok(())
}

/// Query only current revisions in departure order. A local calendar day is
/// [00:00 +08, next 00:00 +08), independent of the server's timezone.
pub(super) async fn search(
    pool: &PgPool,
    uid: i64,
    q: &Search,
    offset: i64,
    limit: i64,
) -> Result<Vec<Team>> {
    let origin = q.origin.as_deref().unwrap_or("").trim();
    let destination = q.destination.as_deref().unwrap_or("").trim();
    if [origin, destination]
        .iter()
        .any(|s| s.chars().count() > 24 || s.contains('\0'))
        || q.mode
            .as_deref()
            .is_some_and(|m| !matches!(m, "taxi" | "car"))
    {
        return Err(ValidationFailed);
    }
    let day = q
        .day
        .as_deref()
        .map(|d| {
            if d.len() != 10 {
                return Err(ValidationFailed);
            }
            OffsetDateTime::parse(&format!("{d}T00:00:00+08:00"), &Rfc3339)
                .map_err(|_| ValidationFailed)
        })
        .transpose()?;
    Ok(sqlx::query_as(select_sql!(@from "FROM recruitment_revisions s
      JOIN recruitments r ON (s.team_id,s.revision)=(r.team_id,r.current_revision)
      JOIN team_modules tm ON tm.code=s.category AND tm.enabled
 CROSS JOIN LATERAL (SELECT * FROM team_catalogue t WHERE t.id=r.team_id LIMIT 1) c
      WHERE s.category='carpool' AND s.deadline>statement_timestamp() AND c.state='open'
      AND ($2='' OR strpos(lower(s.ride_origin),lower($2))>0)
      AND ($3='' OR strpos(lower(s.ride_destination),lower($3))>0)
      AND ($4::text IS NULL OR s.ride_mode=$4)
      AND ($5::timestamptz IS NULL OR (s.deadline>=$5 AND s.deadline<$5+interval '24 hours'))
      AND ($6='' OR strpos(lower(s.title),lower($6))>0 OR strpos(lower(s.tasks),lower($6))>0 OR strpos(lower(s.skills),lower($6))>0)
      ORDER BY s.deadline, s.team_id OFFSET $7 LIMIT $8"))
        .bind(uid).bind(origin).bind(destination).bind(&q.mode).bind(day)
        .bind(q.q.as_deref().unwrap_or("").trim()).bind(offset).bind(limit).fetch_all(pool).await?)
}
