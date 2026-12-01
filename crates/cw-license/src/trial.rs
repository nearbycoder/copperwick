//! The 14-day trial clock and what the app may do.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::key::License;

pub const TRIAL_DAYS: i64 = 14;

/// When the trial started and the latest time the app has seen, so turning the system clock
/// back doesn't extend the trial.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialClock {
    pub started: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entitlement {
    /// Paid: everything, forever (within the license's major version).
    Licensed(License),
    /// Everything, until `ends`.
    Trial { days_left: u32, ends: DateTime<Utc> },
    /// Read-only: viewing, reports and export work; importing and editing are locked.
    Expired { ended: DateTime<Utc> },
}

impl Entitlement {
    /// Importing, editing, budgeting and rules.
    pub fn can_edit(&self) -> bool {
        !matches!(self, Entitlement::Expired { .. })
    }
    pub fn is_licensed(&self) -> bool {
        matches!(self, Entitlement::Licensed(_))
    }
    pub fn license(&self) -> Option<&License> {
        match self {
            Entitlement::Licensed(l) => Some(l),
            _ => None,
        }
    }
    /// Short status for the sidebar and title bar.
    pub fn badge(&self) -> String {
        match self {
            Entitlement::Licensed(_) => "Licensed".into(),
            Entitlement::Trial { days_left: 1, .. } => "Trial · last day".into(),
            Entitlement::Trial { days_left, .. } => format!("Trial · {days_left} days left"),
            Entitlement::Expired { .. } => "Trial ended · read-only".into(),
        }
    }
}

impl TrialClock {
    pub fn start(now: DateTime<Utc>) -> Self {
        TrialClock { started: now, last_seen: now }
    }

    pub fn ends(&self) -> DateTime<Utc> {
        self.started + Duration::days(TRIAL_DAYS)
    }

    /// Record that the app ran at `now`; never moves backwards.
    pub fn observe(&mut self, now: DateTime<Utc>) -> bool {
        if now > self.last_seen {
            self.last_seen = now;
            true
        } else {
            false
        }
    }

    /// Combine with another record of the same trial (the copy kept inside the ledger): the
    /// earlier start and the later last-seen time win. Returns whether `self` changed.
    pub fn merge(&mut self, other: &TrialClock) -> bool {
        let before = self.clone();
        self.started = self.started.min(other.started);
        self.last_seen = self.last_seen.max(other.last_seen);
        *self != before
    }

    /// `now`, but never earlier than the latest time already seen.
    pub fn effective_now(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        now.max(self.last_seen)
    }

    pub fn entitlement(&self, now: DateTime<Utc>, license: Option<License>) -> Entitlement {
        if let Some(l) = license {
            return Entitlement::Licensed(l);
        }
        let now = self.effective_now(now);
        let ends = self.ends();
        if now >= ends {
            return Entitlement::Expired { ended: ends };
        }
        let left = ends - now;
        // Whole days remaining, rounded up: 13 days and 2 hours shows "14 days left".
        let secs = left.num_seconds().max(0);
        let days_left = ((secs + 86_399) / 86_400).clamp(1, TRIAL_DAYS) as u32;
        Entitlement::Trial { days_left, ends }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(day: u32, hour: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap()
    }

    #[test]
    fn counts_down_fourteen_days_then_expires() {
        let clock = TrialClock::start(t(1, 9));
        assert_eq!(clock.entitlement(t(1, 9), None), Entitlement::Trial { days_left: 14, ends: t(15, 9) });
        assert_eq!(clock.entitlement(t(2, 10), None), Entitlement::Trial { days_left: 13, ends: t(15, 9) });
        assert_eq!(clock.entitlement(t(15, 8), None), Entitlement::Trial { days_left: 1, ends: t(15, 9) });
        assert_eq!(clock.entitlement(t(15, 9), None), Entitlement::Expired { ended: t(15, 9) });
        assert!(!clock.entitlement(t(20, 0), None).can_edit());
        assert!(clock.entitlement(t(3, 0), None).can_edit());
    }

    #[test]
    fn turning_the_clock_back_does_not_extend_the_trial() {
        let mut clock = TrialClock::start(t(1, 9));
        clock.observe(t(16, 0));
        // The user sets the date back to the 2nd.
        assert!(matches!(clock.entitlement(t(2, 0), None), Entitlement::Expired { .. }));
        assert!(!clock.observe(t(2, 0)));
        assert_eq!(clock.last_seen, t(16, 0));
    }

    #[test]
    fn merging_keeps_the_earliest_start_and_latest_sighting() {
        // license.json was deleted: a fresh clock meets the ledger's copy of the real one.
        let mut fresh = TrialClock::start(t(20, 9));
        let kept = TrialClock { started: t(1, 9), last_seen: t(10, 0) };
        assert!(fresh.merge(&kept));
        assert_eq!(fresh, TrialClock { started: t(1, 9), last_seen: t(20, 9) });
        assert!(matches!(fresh.entitlement(t(20, 9), None), Entitlement::Expired { .. }));
        assert!(!fresh.clone().merge(&fresh));
    }

    #[test]
    fn badges_read_naturally() {
        let clock = TrialClock::start(t(1, 9));
        assert_eq!(clock.entitlement(t(1, 9), None).badge(), "Trial · 14 days left");
        assert_eq!(clock.entitlement(t(15, 0), None).badge(), "Trial · last day");
        assert_eq!(clock.entitlement(t(30, 0), None).badge(), "Trial ended · read-only");
    }
}
