//! What the user chose about the app itself, in `settings.json`. What belongs to a device is in `store.rs`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tidy_store::Store;

use crate::store;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: Look,
    /// Look for updates when the app starts, and every six hours.
    pub update_check: bool,
    /// Offer pre-releases as well.
    pub previews: bool,
    /// Behind the panels: "plain" or "picture".
    pub background: String,
    /// An icon next to the clock, with a menu. On Windows only.
    pub tray: bool,
    /// With the icon: closing the window leaves the app running.
    pub close_to_tray: bool,
    /// The tiles in its menu, by the device's id: only for those that were arranged.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub tiles: BTreeMap<String, Vec<String>>,
    /// Not a choice: the version that the icon has told about last.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub told_update: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            look: Look::System,
            update_check: true,
            previews: false,
            background: "plain".into(),
            tray: false,
            close_to_tray: true,
            tiles: BTreeMap::new(),
            told_update: None,
        }
    }
}

/// The settings. The first time, those of versions up to 0.6 are taken over.
pub fn open() -> Store<Settings> {
    let path = store::dir().map(|d| d.join("settings.json"));
    let new = path.as_ref().is_some_and(|p| !p.exists());
    let mut settings = Store::open(path);
    if new {
        settings.value = before(store::prefs());
    }
    settings.value.background = background(&settings.value.background);
    settings
}

fn before(prefs: store::Prefs) -> Settings {
    Settings { background: background(&prefs.background), ..Settings::default() }
}

/// Earlier versions also had "smoke". Whoever had chosen it gets the plain one.
fn background(chosen: &str) -> String {
    if chosen == "picture" { "picture" } else { "plain" }.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_picture_is_kept_and_smoke_becomes_plain() {
        let old = |background: &str| before(store::Prefs { background: background.into() }).background;
        assert_eq!((old(""), old("plain"), old("smoke"), old("picture")), ("plain".into(), "plain".into(), "plain".into(), "picture".into()));
    }

    #[test]
    fn unknown_and_missing_keys_do_no_harm() {
        let s: Settings = serde_json::from_str(r#"{ "look": "dark", "later": 1 }"#).unwrap();
        assert_eq!(s, Settings { look: Look::Dark, ..Settings::default() });
    }
}
