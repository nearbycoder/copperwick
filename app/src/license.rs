//! The license and trial, as the app keeps them: `license.json` in the data folder holds the
//! trial clock and the activated key (keys verify offline every launch; nothing is sent anywhere).

use chrono::{DateTime, Utc};
use cw_license::{Entitlement, License, LicenseError, TrialClock};
use serde::{Deserialize, Serialize};

use crate::paths::Paths;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LicenseFile {
    pub trial: Option<TrialClock>,
    pub key: Option<String>,
}

impl LicenseFile {
    pub fn load(paths: &Paths) -> LicenseFile {
        std::fs::read_to_string(paths.license()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LicenseState {
    pub file: LicenseFile,
    pub license: Option<License>,
    /// Why a stored key didn't verify (shown in Settings).
    pub stored_key_error: Option<String>,
}

impl LicenseState {
    pub fn from_file(mut file: LicenseFile, now: DateTime<Utc>) -> LicenseState {
        let clock = file.trial.get_or_insert_with(|| TrialClock::start(now));
        clock.observe(now);
        let (license, stored_key_error) = match file.key.as_deref() {
            Some(k) => match cw_license::verify_license(k, cw_license::APP_MAJOR) {
                Ok(l) => (Some(l), None),
                Err(e) => (None, Some(e.to_string())),
            },
            None => (None, None),
        };
        LicenseState { file, license, stored_key_error }
    }

    pub fn entitlement(&self, now: DateTime<Utc>) -> Entitlement {
        let clock = self.file.trial.clone().unwrap_or_else(|| TrialClock::start(now));
        clock.entitlement(now, self.license.clone())
    }

    /// Check and store a key (typed, pasted or from a `copperwick://activate` link).
    pub fn activate(&mut self, key: &str) -> Result<License, LicenseError> {
        let lic = cw_license::verify_license(key, cw_license::APP_MAJOR)?;
        self.file.key = Some(lic.key.clone());
        self.license = Some(lic.clone());
        self.stored_key_error = None;
        Ok(lic)
    }

    /// Remove the license from this computer (to move it to another one). The trial doesn't
    /// restart.
    pub fn deactivate(&mut self) {
        self.file.key = None;
        self.license = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn test_key() -> String {
        let raw = include_str!("../../crates/cw-license/testdata/vectors.json");
        let v: serde_json::Value = serde_json::from_str(raw).unwrap();
        v["licenses"][0]["key"].as_str().unwrap().to_string()
    }

    #[test]
    fn trial_then_expiry_then_activation() {
        let start = Utc.with_ymd_and_hms(2026, 12, 1, 9, 0, 0).unwrap();
        let mut st = LicenseState::from_file(LicenseFile::default(), start);
        assert!(matches!(st.entitlement(start), Entitlement::Trial { days_left: 14, .. }));
        let later = start + chrono::Duration::days(20);
        assert!(!st.entitlement(later).can_edit());
        assert!(st.activate("garbage").is_err());
        st.activate(&test_key()).unwrap();
        assert!(st.entitlement(later).is_licensed());
        // Survives a reload.
        let reloaded = LicenseState::from_file(st.file.clone(), later);
        assert!(reloaded.entitlement(later).is_licensed());
        assert_eq!(reloaded.license.unwrap().email(), "ada@example.com");
        st.deactivate();
        assert!(!st.entitlement(later).can_edit());
    }
}
