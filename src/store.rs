//! Remembers each device's settings between runs (the keyboard can't report its key table back,
//! so the app keeps its own copy). Stored as JSON under %APPDATA%\TidyPeripherals on Windows and
//! ~/.config/TidyPeripherals on Linux, along with imported VIA keyboard definitions.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::device::{KeySettings, LightingState, MouseState};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pub keys: KeySettings,
    #[serde(default)]
    pub lighting: Option<LightingState>,
    #[serde(default)]
    pub mouse: Option<MouseState>,
}

/// The app's folder.
pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    let dir = base.join("TidyPeripherals");
    // The app had other names before; carry its saved settings over once.
    for old in ["OpenPeriph", "Peripherals"].map(|name| base.join(name)) {
        if !dir.exists() && old.is_dir() && std::fs::rename(&old, &dir).is_err() && !dir.exists() {
            // something in it is in use: another time
            return Some(old);
        }
    }
    Some(dir)
}

pub fn load(device_id: &str) -> Saved {
    dir().map(|d| d.join(format!("{device_id}.json"))).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(device_id: &str, saved: &Saved) -> Result<(), String> {
    let d = dir().ok_or("No folder to save settings in.")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(saved).map_err(|e| e.to_string())?;
    std::fs::write(d.join(format!("{device_id}.json")), text).map_err(|e| e.to_string())
}

fn definitions_dir() -> Option<PathBuf> {
    dir().map(|d| d.join("definitions"))
}

/// Every imported VIA definition, as JSON text.
pub fn imported_definitions() -> Vec<String> {
    let Some(d) = definitions_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(d) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    files.into_iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect()
}

/// Keeps a copy of a VIA definition so the keyboard is recognised next time.
pub fn import_definition(text: &str, vendor_id: u16, product_id: u16) -> Result<(), String> {
    let d = definitions_dir().ok_or("No folder to save settings in.")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join(format!("{vendor_id:04x}_{product_id:04x}.json")), text).map_err(|e| e.to_string())
}

/// App-wide choices of versions up to 0.6; they are in `settings.json` now.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Prefs {
    /// "plain" (or empty), "picture", or "smoke", which is no longer there.
    #[serde(default)]
    pub background: String,
}

pub fn prefs() -> Prefs {
    dir().map(|d| d.join("prefs.json")).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

const PICTURE_TYPES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

fn pictures_dir() -> Option<PathBuf> {
    dir().map(|d| d.join("pictures"))
}

/// A kept picture ("background", or "device-<id>"), if there is one.
pub fn picture(name: &str) -> Option<PathBuf> {
    let d = pictures_dir()?;
    PICTURE_TYPES.iter().map(|e| d.join(format!("{name}.{e}"))).find(|p| p.is_file())
}

/// Keeps a copy of a picture under `name`, replacing the one there was.
pub fn keep_picture(name: &str, from: &std::path::Path) -> Result<PathBuf, String> {
    let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).filter(|e| PICTURE_TYPES.contains(&e.as_str())).ok_or("Pick a PNG, JPEG or WebP picture.")?;
    let d = pictures_dir().ok_or("No folder to save settings in.")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    remove_picture(name);
    let to = d.join(format!("{name}.{ext}"));
    std::fs::copy(from, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

pub fn remove_picture(name: &str) {
    while let Some(p) = picture(name) {
        if std::fs::remove_file(&p).is_err() {
            break;
        }
    }
}

/// What is remembered about monitors. Their settings are not, as a monitor keeps those itself, except for the colour
/// space: it has to be sent along with the picture mode.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Monitors {
    /// The capabilities string by model, serial number and firmware: it is the slowest thing to read, and the
    /// one that fails most.
    #[serde(default)]
    pub capabilities: BTreeMap<String, String>,
    /// By model: the settings that were tried here and kept.
    #[serde(default)]
    pub tried: BTreeMap<String, BTreeSet<String>>,
    /// By device: the last clarity level of ELMB.
    #[serde(default)]
    pub clarity: BTreeMap<String, u16>,
    /// By device: the colour space last seen in each picture mode.
    #[serde(default)]
    pub spaces: BTreeMap<String, BTreeMap<u16, u16>>,
}

/// Several monitors have a thread each.
static MONITORS: Mutex<()> = Mutex::new(());

fn read_monitors() -> Monitors {
    dir().map(|d| d.join("monitors.json")).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn monitors() -> Monitors {
    let _guard = MONITORS.lock();
    read_monitors()
}

/// Changes what is remembered. Not being able to is no reason to stop: it is read again next time.
pub fn remember_monitor(change: impl FnOnce(&mut Monitors)) {
    let _guard = MONITORS.lock();
    let old = read_monitors();
    let mut new = old.clone();
    change(&mut new);
    if new == old {
        return;
    }
    if let (Some(d), Ok(text)) = (dir(), serde_json::to_string_pretty(&new)) {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join("monitors.json"), text);
    }
}
