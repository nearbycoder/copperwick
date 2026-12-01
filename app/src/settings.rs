//! App preferences that live outside the encrypted ledger (they're needed before it's unlocked).

use serde::{Deserialize, Serialize};

use crate::paths::Paths;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    /// Check the website's signed update manifest for a new version at launch (one request; no data sent).
    pub check_updates: bool,
    /// The on-device model to use (`cw_llm::MODELS` id); None = the recommended one.
    pub model: Option<String>,
    pub use_gpu: bool,
    /// Bill reminders and import notifications.
    pub notifications: bool,
    /// Keep a menu-bar / tray icon with this month's numbers.
    pub tray: bool,
    /// Take a backup at launch once a day.
    pub daily_backup: bool,
    /// Where the last import came from, for the file dialog.
    pub last_import_dir: Option<String>,
    /// The checkout page the Buy button opens.
    pub buy_url: String,
}

pub const DEFAULT_BUY_URL: &str = "https://nearbycoder.github.io/copperwick-site/buy/";

impl Default for Settings {
    fn default() -> Self {
        Settings {
            appearance: Appearance::System,
            check_updates: true,
            model: None,
            use_gpu: true,
            notifications: true,
            tray: true,
            daily_backup: true,
            last_import_dir: None,
            buy_url: DEFAULT_BUY_URL.into(),
        }
    }
}

impl Settings {
    pub fn load(paths: &Paths) -> Settings {
        std::fs::read_to_string(paths.settings()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}
