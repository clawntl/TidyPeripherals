//! Monitors: their connection, and what their pages share. Every change is sent straight away by the
//! monitor's worker thread (`crate::monitor`), as with QMK keyboards. One file per page is in `display/`; the
//! modules are not called `monitor` because `crate::monitor` is.

mod colour;
mod controls;
mod device;
mod picture;
mod setup;

use std::collections::BTreeMap;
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
    card(Tab::Picture, false, "Light", &["brightness", "contrast"]),
    card(Tab::Picture, true, "Detail", &["sharpness"]),
    card(Tab::Colour, false, "White", &["temperature", "red", "green", "blue"]),
    card(Tab::Colour, true, "Strength", &["saturation"]),
    card(Tab::Colour, true, "Reset", &["reset-colours"]),
    card(Tab::Setup, false, "Input", &["input"]),
    card(Tab::Setup, false, "Sound", &["volume", "mute"]),
    card(Tab::Setup, true, "Power", &["power"]),
    card(Tab::Setup, true, "Menu", &["language"]),
    card(Tab::Settings, false, "Facts", &["hours"]),
    card(Tab::Settings, false, "Reset", &["reset"]),
];

const TABS: [(Tab, &str); 4] = [(Tab::Picture, "Picture"), (Tab::Colour, "Colour"), (Tab::Setup, "Setup"), (Tab::Settings, "Device")];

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
        if self.pending.is_empty() && self.frames.is_none() {
            1
        } else {
            8
        }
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
            Event::Ready(model) => self.snap = Some(Snapshot::new(model)),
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
        let cards: Vec<&'static Card> = self.on(tab).collect();
        controls::two_columns(ui, |ui, right| {
            for c in cards.iter().filter(|c| c.right == right) {
                tidy_ui::card(ui, Some(c.title), |ui| self.settings(ui, c.ids));
            }
        });
    }

    /// Lines for these settings, as far as the monitor has them.
    fn settings(&mut self, ui: &mut Ui, ids: &[&'static str]) {
        let there: Vec<&'static Feature> = ids.iter().filter_map(|id| self.feature(id)).collect();
        for (n, f) in there.into_iter().enumerate() {
            if n > 0 {
                tidy_ui::rule(ui);
            }
            self.setting(ui, f);
        }
    }

    /// One setting: its name, why it is locked if it is, and its control.
    fn setting(&mut self, ui: &mut Ui, f: &'static Feature) {
        let Some(snap) = self.snap.as_ref() else { return };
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
                    let words = if f.id == "power" { "Turn off\u{2026}" } else { "Reset\u{2026}" };
                    if tidy_ui::button(ui, words, Button::Normal).clicked() {
                        ask = Some(Danger::Monitor(f.id));
                    }
                }
                (_, None) => _ = look::text(ui, if silent { "No answer" } else { "Reading" }, Tone::Dim),
                (_, Some(value)) => new = controls::control(ui, f, snap, value),
            });
            look::small_dot(ui, sent.then_some(tidy_ui::Theme::of(ui.ctx()).dim));
        });
        if let Some(e) = self.errors.get(f.id) {
            look::small(ui, e, Tone::Error);
            ui.add_space(6.0);
        }
        self.ask = ask.or(self.ask);
        self.go = go.or(self.go);
        if let Some(value) = new {
            if f.id == "input" && setup::leaves(&self.connector, f, self.value("input"), value) {
                self.ask = Some(Danger::Input(value));
            } else {
                self.set(f.id, value);
            }
        }
    }
}

/// The simulated monitors for `--demo`.
pub fn demo_drivers(silent: bool) -> Vec<Arc<dyn Driver>> {
    let mut first = demo::Fake::xg27acsr();
    first.silent = silent;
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
            Tab::Setup => setup::page(ui, &mut m),
            _ => picture::page(ui, &mut m),
        }
        self.confirm = m.ask.take().or(self.confirm);
        if let Some(card) = m.go.take().and_then(|id| CARDS.iter().find(|c| c.ids.contains(&id))) {
            self.tab = card.tab;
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
        for f in standard::FEATURES {
            assert_eq!(placed.iter().filter(|id| **id == f.id).count(), 1, "{}", f.id);
        }
        for id in placed {
            assert!(standard::FEATURES.iter().any(|f| f.id == id), "{id} is not a setting");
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
