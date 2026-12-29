//! Monitors: their connection, and what their pages share. Every change is sent straight away by the
//! monitor's worker thread (`crate::monitor`), as with QMK keyboards. One file per page is in `display/`; the
//! modules are not called `monitor` because `crate::monitor` is.

mod care;
mod colour;
mod controls;
mod device;
mod motion;
mod overlays;
mod picture;
#[cfg(windows)]
mod quick;
mod setup;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use eframe::egui::{self, Ui};
use tidy_ui::Button;

use super::device::Danger;
use super::{App, DeviceEntry, Msg, Tab, View};
use crate::ddc::{self, Found};
use crate::device::Driver;
use crate::drivers::monitor::MonitorDriver;
use crate::look::{self, Tone};
use crate::monitor::feature::{Feature, Shape, State};
use crate::monitor::{self, demo, Change, Event, Frames, Job, Snapshot};

/// Settings that belong together. One the monitor does not have is left out, and so is an empty card.
pub struct Card {
    tab: Tab,
    right: bool,
    title: &'static str,
    ids: &'static [&'static str],
}

const fn card(tab: Tab, right: bool, title: &'static str, ids: &'static [&'static str]) -> Card {
    Card { tab, right, title, ids }
}

/// Where each setting is, by what someone wants to change. None is in two places.
pub const CARDS: &[Card] = &[
    card(Tab::Picture, false, "Picture mode", &["mode", "preset-lock", "reset-mode"]),
    card(Tab::Picture, false, "Light", &["brightness", "contrast", "black-light", "dimming", "uniformity", "shadows", "ascr"]),
    card(Tab::Picture, true, "Detail", &["sharpness", "smart-pixel"]),
    card(Tab::Picture, true, "Comfort", &["blue-light"]),
    card(Tab::Picture, true, "HDR", &["hdr"]),
    card(Tab::Picture, true, "More about HDR", &["hdr-preview", "dolby"]),
    card(Tab::Picture, true, "Sensors", &["room-light", "room-white", "panel-light", "panel-white"]),
    card(Tab::Picture, true, "Assistants", &["ai-mode", "ai-map"]),
    card(Tab::Colour, false, "Range", &["space"]),
    card(Tab::Colour, false, "White", &["temperature", "red", "green", "blue"]),
    card(Tab::Colour, true, "Tone", &["gamma"]),
    card(
        Tab::Colour,
        true,
        "Strength",
        &[
            "saturation",
            "hue",
            "red-strength",
            "yellow-strength",
            "green-strength",
            "cyan-strength",
            "blue-strength",
            "magenta-strength",
            "red-hue",
            "yellow-hue",
            "green-hue",
            "cyan-hue",
            "blue-hue",
            "magenta-hue",
        ],
    ),
    card(Tab::Colour, true, "Dark tones", &["black-signal", "red-offset", "green-offset", "blue-offset"]),
    card(Tab::Colour, true, "Signal", &["input-range"]),
    card(Tab::Colour, true, "Reset", &["reset-colours"]),
    card(Tab::Motion, false, "Frames", &["vrr", "elmb"]),
    card(Tab::Motion, false, "Pixel speed", &["overdrive"]),
    card(Tab::Overlays, false, "Crosshair", &["crosshair", "crosshair-x", "crosshair-y"]),
    card(Tab::Overlays, false, "Counters", &["fps", "timer", "move", "counter-x", "counter-y"]),
    card(Tab::Overlays, false, "Aim", &["sniper", "alignment"]),
    card(Tab::Motion, false, "More frames", &["boost", "rapid"]),
    card(
        Tab::Care,
        false,
        "Less light where nothing moves",
        &["care-level", "dim-still", "dim-logo", "dim-taskbar", "dim-edges", "dim-outer", "dim-all", "clear-pixel", "screen-guard"],
    ),
    card(Tab::Care, false, "Light", &["uniform", "anti-flicker"]),
    card(Tab::Care, true, "Pixel cleaning", &["clean", "clean-reminder"]),
    card(Tab::Care, true, "Movement", &["care-move"]),
    card(Tab::Care, true, "Presence", &["near", "near-minutes", "near-sense"]),
    card(Tab::Windows, false, "Layout", &["windows"]),
    card(Tab::Windows, false, "Inputs", &["window-main", "window-second", "window-third", "window-fourth", "window-size"]),
    card(Tab::Setup, false, "Input", &["input", "auto-input"]),
    card(Tab::Setup, false, "Sound", &["volume", "mute"]),
    card(Tab::Setup, false, "Power", &["saving", "power-light", "power"]),
    card(Tab::Setup, false, "USB", &["kvm"]),
    card(Tab::Setup, true, "Light on the back", &["aura", "aura-colour"]),
    card(Tab::Setup, true, "Buttons", &["key-1", "key-2", "power-lock", "key-lock"]),
    card(Tab::Setup, true, "Menu", &["language", "menu-time", "menu-clear", "menu"]),
    card(Tab::Settings, false, "Facts", &["hours", "table"]),
    card(Tab::Settings, false, "Reset", &["reset"]),
];

/// What the PC cannot reach: the page it belongs to, its name and where it is, as far as that is known.
const MENU_ONLY: &[(Tab, &str, &str)] = &[
    (Tab::Motion, "ELMB Sync", "Gaming \u{2192} ELMB Setup \u{2192} ELMB Sync"),
    (Tab::Motion, "Clarity position", "Gaming \u{2192} ELMB Setup"),
    (Tab::Motion, "Overclocking", "Gaming \u{2192} Overclocking, for 220 Hz"),
    (Tab::Picture, "Aspect control", "Full screen or pixel by pixel. The monitor does not offer it to the PC"),
    (Tab::Overlays, "Sniper zoom", "How much it enlarges"),
    (Tab::Setup, "DisplayPort version, DSC, Power Sync", "The monitor does not offer them to the PC"),
];

const TABS: [(Tab, &str); 8] = [
    (Tab::Picture, "Picture"),
    (Tab::Colour, "Colour"),
    (Tab::Motion, "Motion"),
    (Tab::Overlays, "Overlays"),
    (Tab::Care, "Panel care"),
    (Tab::Windows, "Windows"),
    (Tab::Setup, "Setup"),
    (Tab::Settings, "Device"),
];

/// How far looking for a change made in the monitor's own menu is.
#[derive(Default)]
pub enum Watch {
    #[default]
    Off,
    Reading,
    /// It is the person's turn.
    Waiting,
    Comparing,
    Done(Result<Vec<Change>, String>),
}

/// How often the Motion page reads its few codes again, in seconds.
const LOOK_EVERY: f64 = 3.0;

/// What the window keeps for one monitor.
#[derive(Default)]
pub struct MonitorState {
    jobs: Option<Sender<Job>>,
    snap: Option<Snapshot>,
    loading: bool,
    error: Option<String>,
    /// Changes that were sent and not confirmed yet. They are shown instead of what was last read.
    pending: BTreeMap<&'static str, u16>,
    /// Why a change did not happen, by setting.
    errors: BTreeMap<&'static str, String>,
    /// The way to show frames that was asked for and is not confirmed yet.
    frames: Option<Frames>,
    /// One that was clicked and needs something else first.
    wanted: Option<Frames>,
    /// A setting that is being changed to see whether it works, and one that was: with the value it had.
    trying: Option<&'static str>,
    trial: Option<(&'static str, u16)>,
    /// The folds that are open.
    open: BTreeSet<&'static str>,
    /// The setting a **Show** button went to. It is marked until the next click.
    shown: Option<&'static str>,
    pointed: bool,
    reporting: bool,
    watch: Watch,
    /// What this PC is connected with: "DisplayPort", "HDMI-A-1".
    connector: String,
    /// For the window: something to ask first, and a setting to show.
    ask: Option<Danger>,
    go: Option<&'static str>,
}

impl MonitorState {
    fn send(&self, job: Job) {
        if let Some(tx) = &self.jobs {
            let _ = tx.send(job);
        }
    }

    pub fn trouble(&self) -> bool {
        self.error.is_some()
    }

    /// How many times running it may be missing before it counts as gone. A change of its mode takes seconds.
    pub(super) fn patience(&self) -> u8 {
        if self.pending.is_empty() && self.frames.is_none() && self.trying.is_none() {
            1
        } else {
            8
        }
    }

    /// It has not been read yet.
    #[cfg(windows)]
    pub(super) fn snap_is_missing(&self) -> bool {
        self.snap.is_none()
    }

    fn feature(&self, id: &str) -> Option<&'static Feature> {
        self.snap.as_ref()?.model.feature(id)
    }

    fn has(&self, id: &str) -> bool {
        self.feature(id).is_some()
    }

    /// The value to show: the one that was just chosen, or the one last read.
    fn value(&self, id: &str) -> Option<u16> {
        let read = || self.snap.as_ref()?.last(self.feature(id)?);
        self.pending.get(id).copied().or_else(read)
    }

    pub(super) fn set(&mut self, id: &'static str, value: u16) {
        self.errors.remove(id);
        self.pending.insert(id, value);
        self.send(Job::Set { id, value });
    }

    /// Sends one of the values of an action.
    fn set_action(&mut self, id: &'static str, value: u16) {
        self.errors.remove(id);
        self.send(Job::Set { id, value });
    }

    fn open_menu(&mut self) {
        self.set_action("menu", 1);
    }

    fn flip(&mut self, fold: &'static str) {
        if !self.open.remove(fold) {
            self.open.insert(fold);
        }
    }

    /// What a setting is on, in words. Empty if it is not known.
    fn words(&self, id: &str) -> String {
        self.feature(id).zip(self.value(id)).map(|(f, v)| f.called(v)).unwrap_or_default()
    }

    /// Changes a setting once, to see whether it does what it should. It was asked for already.
    pub(super) fn try_out(&mut self, id: &'static str, value: u16) {
        self.errors.remove(id);
        self.trying = Some(id);
        self.send(Job::Try { id, value });
    }

    /// What a question about this value of a setting should name: "Overdrive: from 0 to 1".
    pub(super) fn names_change(&self, id: &str, to: u16) -> Option<String> {
        let (f, snap) = (self.feature(id)?, self.snap.as_ref()?);
        Some(format!("{}: from {} to {}", f.name, snap.called(f, self.value(id)?), snap.called(f, to)))
    }

    /// Changes a setting, or asks first where that is needed.
    fn choose(&mut self, f: &'static Feature, value: u16) {
        let away = match f.id {
            "input" => setup::leaves(&self.connector, f, self.value("input"), value),
            "window-main" => setup::leaves(&self.connector, f, self.value("window-main"), value),
            "kvm" | "boost" => true,
            _ => false,
        };
        if away {
            self.ask = Some(Danger::Choose(f.id, value));
        } else {
            self.set(f.id, value);
        }
    }

    /// Does what an action does. It was asked for already.
    pub(super) fn act(&mut self, id: &'static str) {
        let Some((snap, f)) = self.snap.as_ref().zip(self.feature(id)) else { return };
        let Shape::Action(values) = f.shape else { return };
        if let Some(value) = values.iter().copied().find(|v| f.allows(&snap.model.caps, None, *v)) {
            self.errors.remove(id);
            self.send(Job::Set { id, value });
        }
    }

    fn on(&self, tab: Tab) -> impl Iterator<Item = &'static Card> + '_ {
        CARDS.iter().filter(move |c| c.tab == tab && c.ids.iter().any(|id| self.has(id)))
    }

    /// Reads what a page shows again: it can be changed in the monitor's own menu too.
    pub(super) fn refresh(&self, tab: Tab) {
        let mut codes = Vec::new();
        for f in self.on(tab).flat_map(|c| c.ids).filter_map(|id| self.feature(id)) {
            if !matches!(f.shape, Shape::Action(_)) && !codes.contains(&f.code) {
                codes.push(f.code);
            }
        }
        if !codes.is_empty() && !self.loading {
            self.send(Job::Refresh(codes));
        }
    }

    fn event(&mut self, e: Event) {
        match e {
            Event::Ready(model, tried) => {
                let mut snap = Snapshot::new(model);
                snap.tried = tried;
                self.snap = Some(snap);
            }
            Event::Read(code, reading) => {
                if let Some(s) = self.snap.as_mut() {
                    s.put(code, reading);
                }
            }
            Event::Loaded(r) => {
                self.loading = false;
                self.error = r.err();
            }
            Event::Set { id, value, result } => {
                if self.pending.get(id) == Some(&value) {
                    self.pending.remove(id);
                }
                if let Err(e) = result {
                    self.errors.insert(id, e);
                }
            }
            Event::Tried { id, result } => {
                self.trying = None;
                match result {
                    Ok(was) => self.trial = Some((id, was)),
                    Err(e) => _ = self.errors.insert(id, e),
                }
            }
            Event::Verdict { id, good, result } => {
                self.trying = None;
                match result {
                    Ok(()) if good => {
                        if let Some(s) = self.snap.as_mut() {
                            s.tried.insert(id.into());
                        }
                    }
                    Ok(()) => {}
                    Err(e) => _ = self.errors.insert(id, e),
                }
            }
            Event::Frames(result) => {
                self.frames = None;
                if let Err(e) = result {
                    self.errors.insert("frames", e);
                }
            }
            Event::Report(_) => self.reporting = false,
            Event::Watching => self.watch = Watch::Waiting,
            Event::Watched(r) => self.watch = Watch::Done(r),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Drawing

    /// The cards of a page in two columns, or below each other where there is less room.
    fn cards(&mut self, ui: &mut Ui, tab: Tab) {
        let own = |c: &Card| match c.title {
            // these have a page of their own making
            "Picture mode" | "Layout" => false,
            // it is only there while the monitor shows HDR
            "HDR" => self.snap.as_ref().is_some_and(|s| s.hdr_on()),
            // on the drawing of the back
            "Input" if self.has_back() => self.has("auto-input"),
            "Buttons" if self.has_back() => self.has("power-lock") || self.has("key-lock"),
            _ => true,
        };
        let cards: Vec<&'static Card> = self.on(tab).filter(|c| own(c)).collect();
        controls::two_columns(ui, |ui, right| {
            for c in cards.iter().filter(|c| c.right == right) {
                tidy_ui::card(ui, Some(c.title), |ui| self.card(ui, c));
            }
        });
    }

    fn card(&mut self, ui: &mut Ui, c: &'static Card) {
        self.colour_picture(ui, c.title);
        let drawn =
            |id: &str| (self.has_back() && matches!(id, "input" | "key-1" | "key-2")) || monitor::asus::SIX.contains(&id) || monitor::asus::SIX_HUES.contains(&id);
        let ids: Vec<&'static str> = c.ids.iter().copied().filter(|id| !drawn(id)).collect();
        self.settings(ui, &ids);
        if c.title == "Strength" {
            self.six_colours(ui);
        }
    }

    /// What of this page only the monitor's own menu can change.
    fn menu_only_of(&self, tab: Tab) -> Vec<(&'static str, &'static str)> {
        let known = self.snap.as_ref().is_some_and(|s| s.model.name == "XG27ACSR") && self.has("menu");
        MENU_ONLY.iter().filter(|m| known && m.0 == tab).map(|m| (m.1, m.2)).collect()
    }

    fn menu_only(&mut self, ui: &mut Ui, tab: Tab) {
        let there = self.menu_only_of(tab);
        if !there.is_empty() {
            tidy_ui::card(ui, Some("In the monitor's menu"), |ui| self.menu_only_rows(ui, &there));
        }
    }

    /// Marks what a **Show** button led to.
    fn point_at(&mut self, ui: &Ui, area: egui::Rect, ids: &[&str]) {
        if self.shown.is_some_and(|id| ids.contains(&id)) {
            let t = tidy_ui::Theme::of(ui.ctx());
            ui.painter().rect_stroke(area.expand(4.0), tidy_ui::size::RADIUS, egui::Stroke::new(2.0, t.accent), egui::StrokeKind::Outside);
            if !self.pointed {
                self.pointed = true;
                ui.scroll_to_rect(area, Some(egui::Align::Center));
            }
        }
    }

    /// Why the last change of a setting did not happen.
    fn failed(&self, ui: &mut Ui, id: &str) {
        if let Some(e) = self.errors.get(id) {
            look::small(ui, e, Tone::Error);
            ui.add_space(6.0);
        }
    }

    /// Lines for these settings, as far as the monitor has them.
    fn settings(&mut self, ui: &mut Ui, ids: &[&'static str]) {
        let there: Vec<&'static Feature> = ids.iter().filter_map(|id| self.feature(id)).collect();
        for (n, f) in there.into_iter().enumerate() {
            if n > 0 {
                tidy_ui::rule(ui);
            }
            match f.id {
                "menu" => self.menu_keys(ui),
                "move" => self.arrows(ui),
                _ => self.setting(ui, f),
            }
            if f.id == "shadows" {
                self.shadow_picture(ui);
            }
            self.care_picture(ui, f.id);
        }
    }

    /// One setting: its name, why it is locked if it is, and its control.
    fn setting(&mut self, ui: &mut Ui, f: &'static Feature) {
        let Some(snap) = self.snap.as_ref() else { return };
        if snap.untried(f) {
            self.trial_row(ui, f);
            return;
        }
        let start = ui.cursor().min;
        let lock = snap.lock(f);
        let silent = snap.state(f) == State::NoAnswer;
        let hint = match lock {
            Some(l) if !l.by.is_empty() => format!("Locked by {}", l.by),
            Some(_) => "The monitor does not let this be changed now".into(),
            None => f.hint.to_string(),
        };
        let value = self.value(f.id);
        let sent = self.pending.contains_key(f.id);
        let (mut new, mut ask, mut go) = (None, None, None);
        tidy_ui::row(ui, f.name, &hint, |ui| {
            if let Some(show) = lock.map(|l| l.show).filter(|s| !s.is_empty()) {
                if tidy_ui::button(ui, "Show", Button::Normal).clicked() {
                    go = Some(show);
                }
            }
            ui.add_enabled_ui(lock.is_none(), |ui| match (f.shape, value) {
                (Shape::Action(_), _) => {
                    let words = match f.id {
                        "power" => "Turn off\u{2026}",
                        "clean" => "Clean\u{2026}",
                        _ => "Reset\u{2026}",
                    };
                    if tidy_ui::button(ui, words, Button::Normal).clicked() {
                        ask = Some(Danger::Monitor(f.id));
                    }
                }
                // locked since before it was first read
                (_, None) if lock.is_some() => {}
                (_, None) => _ = look::text(ui, if silent { "No answer" } else { "Reading" }, Tone::Dim),
                (_, Some(value)) => new = controls::control(ui, f, snap, value),
            });
            look::small_dot(ui, sent.then_some(tidy_ui::Theme::of(ui.ctx()).dim));
        });
        let row = egui::Rect::from_min_max(start, egui::pos2(ui.max_rect().right(), ui.min_rect().bottom()));
        self.point_at(ui, row, &[f.id]);
        self.failed(ui, f.id);
        self.ask = ask.or(self.ask);
        self.go = go.or(self.go);
        if let Some(value) = new {
            self.choose(f, value);
        }
    }
}

impl MonitorState {
    /// A setting that is known from one source only: it can be seen, and tried once.
    fn trial_row(&mut self, ui: &mut Ui, f: &'static Feature) {
        let Some(snap) = self.snap.as_ref() else { return };
        let (now, other, lock) = (snap.last(f), snap.trial(f), snap.lock(f));
        let was = self.trial.filter(|t| t.0 == f.id).map(|t| t.1);
        let busy = self.trying.is_some() || self.trial.is_some();
        let (mut verdict, mut ask) = (None, None);
        let hint = match (was, now) {
            (Some(_), Some(v)) => format!("It is {} now. Did the monitor do that?", snap.called(f, v)),
            _ => "Not tried on this model yet".into(),
        };
        tidy_ui::row(ui, f.name, &hint, |ui| {
            if was.is_some() {
                if tidy_ui::button(ui, "Put it back", Button::Normal).clicked() {
                    verdict = Some(false);
                }
                if tidy_ui::button(ui, "Yes, keep", Button::Primary).clicked() {
                    verdict = Some(true);
                }
                return;
            }
            let can = lock.is_none() && !busy && other.is_some();
            if tidy_ui::button_enabled(ui, can, if self.trying == Some(f.id) { "Trying" } else { "Try it\u{2026}" }, Button::Normal).clicked() {
                ask = other.map(|v| Danger::Try(f.id, v));
            }
            let words = now.map_or("No answer".into(), |v| snap.called(f, v));
            look::text(ui, &words, Tone::Dim);
        });
        self.failed(ui, f.id);
        self.ask = ask.or(self.ask);
        if let Some(good) = verdict {
            self.trial = None;
            self.trying = Some(f.id);
            self.send(Job::Verdict { id: f.id, good });
        }
    }
}

/// The simulated monitors for `--demo`. Some pages show one in another state, and `--monitor` another one.
pub fn demo_drivers(page: &str, name: &str) -> Vec<Arc<dyn Driver>> {
    let other = monitor::samples::SAMPLES.iter().find(|s| !name.is_empty() && s.name.to_ascii_lowercase().contains(name));
    let mut first = match name {
        "va27" => demo::Fake::office(),
        _ => other.map_or_else(demo::Fake::xg27acsr, demo::Fake::sample),
    };
    match page {
        "monitor-silent" => first.silent = true,
        "monitor-elmb" => {
            first.put(monitor::asus::TOGGLES, 0, 7);
            first.put(monitor::asus::CLARITY, 3, 5);
        }
        "monitor-sync" => first.put(monitor::asus::BLUE_LIGHT, 0, 0),
        "monitor-hdr" => first.put(monitor::asus::HDR, 0x0102, 0x0103),
        "monitor-windows" => first.put(0xF4, 1, 5),
        "monitor-overlays" => {
            for (code, value, max) in [(0xE3, 10, 15), (0xEA, 2, 2), (0xE4, 1, 5)] {
                first.put(code, value, max);
            }
        }
        _ => {}
    }
    vec![Arc::new(MonitorDriver::simulated(first)), Arc::new(MonitorDriver::simulated(demo::Fake::plain()))]
}

impl App {
    /// Monitors that were found: new ones are added, and known ones may be on another connection now.
    pub(super) fn add_monitors(&mut self, found: Vec<Found>) {
        for (id, f) in ddc::ids(&found).into_iter().zip(found) {
            if self.devices.iter().any(|d| d.driver.as_monitor().is_some_and(|m| m.matches(&id, &f))) {
                continue;
            }
            self.devices.push(DeviceEntry::new(Arc::new(MonitorDriver::new(id, f))));
            self.last_detect = None; // check it straight away
        }
    }

    /// Called after each detection pass for a monitor: starts or stops its worker.
    pub(super) fn monitor_connection_changed(&mut self, i: usize, ctx: &egui::Context) {
        let d = &mut self.devices[i];
        let there = d.connected == Some(true) && !d.needs_access;
        let driver = d.driver.clone();
        let (Some(m), Some(driver)) = (d.monitor.as_mut(), driver.as_monitor()) else { return };
        if !there {
            *m = MonitorState::default();
            return;
        }
        m.connector = driver.found().connector;
        // a picture must not touch a real monitor
        if m.jobs.is_some() || (!self.live && driver.demo.is_none()) {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let jobs = monitor::spawn_worker(driver.start(self.live), move |e| {
            let _ = tx.send(Msg::Monitor(i, e));
            ctx.request_repaint();
        });
        let _ = jobs.send(Job::Load);
        m.jobs = Some(jobs);
        m.loading = true;
        m.error = None;
    }

    pub(super) fn monitor_event(&mut self, i: usize, e: Event) {
        let name = self.devices[i].driver.info().name.clone();
        match &e {
            Event::Loaded(Ok(())) => self.set_status(format!("Read the settings of {name}."), true),
            Event::Report(text) => {
                self.ctx.copy_text(text.clone());
                self.set_status("The report is on the clipboard. The serial number is not in it.".into(), true);
            }
            _ => {}
        }
        if let Some(m) = self.devices[i].monitor.as_mut() {
            m.event(e);
        }
    }

    pub(super) fn monitor_tabs(&self) -> Vec<(Tab, &'static str)> {
        let m = self.device().monitor.as_ref();
        let has = |tab: Tab| match m {
            Some(m) if m.snap.is_some() => m.on(tab).next().is_some(),
            _ => tab == Tab::Picture,
        };
        TABS.into_iter().filter(|(t, _)| *t == Tab::Settings || has(*t)).collect()
    }

    pub(super) fn monitor_fix_tab(&mut self) {
        let read = self.device().monitor.as_ref().is_some_and(|m| m.snap.is_some());
        // until it is known what the monitor has, any page of a monitor will do
        let fine = if read { self.monitor_tabs().iter().any(|t| t.0 == self.tab) } else { TABS.iter().any(|t| t.0 == self.tab) };
        if !fine {
            self.tab = self.monitor_tabs()[0].0;
        }
    }

    /// Reads the open page again when it is opened and when the window is gone back to.
    pub(super) fn monitor_look_again(&mut self, ctx: &egui::Context) {
        let open = (self.view == View::Device && ctx.input(|i| i.focused)).then_some((self.selected, self.tab));
        if open != self.last_open {
            self.last_open = open;
            if let Some(m) = self.device().monitor.as_ref().filter(|_| open.is_some()) {
                m.refresh(self.tab);
            }
        }
        // ELMB Sync and what it does can only be changed in the monitor's menu, so that page keeps looking
        if open.is_some_and(|o| o.1 == Tab::Motion) && self.device().monitor.is_some() {
            let now = ctx.input(|i| i.time);
            if now - self.last_look >= LOOK_EVERY {
                self.last_look = now;
                if let Some(m) = self.device().monitor.as_ref().filter(|m| m.frames.is_none() && m.pending.is_empty()) {
                    m.refresh(Tab::Motion);
                    m.send(Job::Refresh(monitor::asus::MOTION.to_vec()));
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(LOOK_EVERY));
        }
    }

    pub(super) fn monitor_page(&mut self, ui: &mut Ui, tab: Tab) {
        let i = self.selected;
        let Some(mut m) = self.devices[i].monitor.take() else { return };
        let mut again = false;
        if let Some(e) = &m.error {
            // it would fill the page otherwise
            let line = egui::vec2(ui.available_width(), tidy_ui::size::CONTROL + 10.0);
            again = ui.allocate_ui(line, |ui| look::banner_with(ui, e, Tone::Error, "Try again")).inner;
        }
        match tab {
            Tab::Settings => self.monitor_device_page(ui, &mut m),
            _ if m.snap.is_none() => {
                if m.error.is_none() {
                    super::keys::middle(ui, ui.available_rect_before_wrap(), "Reading the monitor");
                }
            }
            Tab::Colour => colour::page(ui, &mut m),
            Tab::Motion => motion::page(ui, &mut m),
            Tab::Overlays => overlays::page(ui, &mut m),
            Tab::Care => care::page(ui, &mut m),
            Tab::Windows => care::windows_page(ui, &mut m),
            Tab::Setup => setup::page(ui, &mut m),
            _ => picture::page(ui, &mut m),
        }
        self.confirm = m.ask.take().or(self.confirm);
        if m.shown.is_some() && m.pointed && ui.input(|i| i.pointer.any_pressed()) {
            m.shown = None;
        }
        if let Some((id, card)) = m.go.take().and_then(|id| Some((id, CARDS.iter().find(|c| c.ids.contains(&id))?))) {
            self.tab = card.tab;
            (m.shown, m.pointed) = (Some(id), false);
        }
        if again {
            m = MonitorState::default();
        }
        self.devices[i].monitor = Some(m);
        if again {
            let ctx = ui.ctx().clone();
            self.monitor_connection_changed(i, &ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::standard;

    #[test]
    fn every_setting_has_one_place() {
        let placed: Vec<&str> = CARDS.iter().flat_map(|c| c.ids).copied().collect();
        let known: BTreeSet<&str> = standard::FEATURES.iter().chain(monitor::asus::all()).map(|f| f.id).collect();
        for id in &known {
            assert_eq!(placed.iter().filter(|p| *p == id).count(), 1, "{id}");
        }
        for id in placed {
            assert!(known.contains(id), "{id} is not a setting");
        }
    }

    #[test]
    fn a_lock_shows_a_setting_that_has_a_place() {
        for id in ["hdr", "elmb", "vrr", "blue-light", "ascr", "mode", "temperature"] {
            assert!(CARDS.iter().any(|c| c.ids.contains(&id)), "{id}");
        }
    }

    #[test]
    fn a_newer_choice_stays_until_it_is_confirmed() {
        let mut m = MonitorState::default();
        m.set("brightness", 40);
        m.set("brightness", 60);
        m.event(Event::Set { id: "brightness", value: 40, result: Ok(()) });
        assert_eq!((m.value("brightness"), m.patience()), (Some(60), 8));
        m.event(Event::Set { id: "brightness", value: 60, result: Err("The monitor kept 75.".into()) });
        assert_eq!((m.value("brightness"), m.errors["brightness"].as_str()), (None, "The monitor kept 75."));
        m.set("brightness", 61);
        assert!(m.errors.is_empty());
    }
}
