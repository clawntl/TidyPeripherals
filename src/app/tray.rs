//! The icon next to the clock and its menu: every connected device with the options that are changed often.
//!
//! The menu is on a thread of its own (`tidy-tray`). What it shows goes there as [`Shown`], and what is asked for
//! comes back as [`Ask`]; the window's thread does it, also while the window is away.

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Layout, ThemePreference, Ui};
use tidy_tray::Panel;
use tidy_ui::{Glyph, More, Pressed, Row, Status, Tile};

use super::{App, DeviceEntry, View};
use crate::device::DeviceKind;
use crate::qmk::menus::{show_if, ControlKind};
use crate::settings::Look;

pub const WIDTH: f32 = 340.0;
/// What was just chosen is shown this long, until the device has answered.
const OWN: Duration = Duration::from_millis(1500);
/// Keyboards and mice get all their settings at once, so not for every step of a slider.
const SETTLE: Duration = Duration::from_millis(400);

/// An option of a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Id {
    Monitor(&'static str),
    /// Of a QMK keyboard: channel and number.
    Value(u8, u8),
    Effect,
    Brightness,
    Dpi,
    Polling,
    MotionSync,
    Competitive,
}

/// Shown as a tile. With two options of which one is off, it is a switch.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: Id,
    pub label: String,
    /// Below the tile.
    pub shown: String,
    pub glyph: Glyph,
    pub now: i64,
    pub options: Vec<(i64, String)>,
    pub off: Option<i64>,
    /// Another setting is in the way.
    pub locked: bool,
}

impl Item {
    fn switch(id: Id, label: &str, glyph: Glyph, on: bool) -> Item {
        let options = vec![(0, "Off".into()), (1, "On".into())];
        Item { id, label: label.into(), shown: label.into(), glyph, now: on.into(), options, off: Some(0), locked: false }
    }
}

/// Shown as a slider.
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub id: Id,
    pub name: String,
    pub glyph: Glyph,
    pub now: i64,
    pub range: (i64, i64),
    pub step: i64,
    /// What its picture switches: the option, whether it is on, and its values for off and on.
    pub mute: Option<(Id, bool, i64, i64)>,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub index: usize,
    pub name: String,
    pub glyph: Glyph,
    pub state: (Status, String),
    /// Why there is nothing to change, if so.
    pub empty: &'static str,
    pub items: Vec<Item>,
    pub levels: Vec<Level>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub look: Look,
    pub devices: Vec<Device>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// The menu was opened.
    Opened,
    /// Show the window, with this device.
    Window(Option<usize>),
    Settings,
    Quit,
    Set(usize, Id, i64),
}

/// What is in the menu, and what it remembers.
#[derive(Default)]
pub struct Content {
    /// Its number and name: the numbers can change when devices come and go.
    device: Option<(usize, String)>,
    choosing: Option<Id>,
    /// The list was only just opened.
    fresh: bool,
    own: BTreeMap<(usize, Id), (i64, Instant)>,
    /// What an option was on before it was switched off.
    before: BTreeMap<(String, Id), i64>,
}

impl Content {
    pub fn show(&mut self, ui: &mut Ui, panel: &mut Panel, shown: &Shown, ask: &mut dyn FnMut(Ask)) {
        if panel.opened() {
            self.choosing = None;
            self.own.clear();
            ask(Ask::Opened);
        }
        ui.ctx().set_theme(match shown.look {
            Look::System => ThemePreference::System,
            Look::Light => ThemePreference::Light,
            Look::Dark => ThemePreference::Dark,
        });
        self.own.retain(|_, (_, since)| since.elapsed() < OWN);
        let find = |same: &dyn Fn(&Device, usize, &str) -> bool| self.device.as_ref().and_then(|(i, name)| shown.devices.iter().position(|d| same(d, *i, name)));
        let chosen = find(&|d, i, name| d.index == i && d.name == name).or_else(|| find(&|d, _, name| d.name == name)).unwrap_or(0);
        let device = shown.devices.get(chosen).cloned().map(|mut d| {
            self.newest(&mut d);
            d
        });
        let choice = device.as_ref().and_then(|d| d.items.iter().find(|i| Some(i.id) == self.choosing));
        match (&device, choice) {
            (Some(d), Some(item)) => self.choices(ui, d, item, ask),
            (Some(d), None) => {
                self.choosing = None;
                self.devices(ui, shown, chosen);
                ui.add_space(8.0);
                self.options(ui, d, ask);
            }
            _ => {
                ui.add_space(4.0);
                tidy_ui::note(ui, "No device is connected.");
                ui.add_space(4.0);
            }
        }
        tidy_tray::footer(ui, |ui| {
            if let Some(d) = &device {
                tidy_ui::status(ui, d.state.0, &d.state.1);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let buttons = [
                    ("Quit OpenPeriph", Glyph::Power, Ask::Quit),
                    ("Settings", Glyph::Gear, Ask::Settings),
                    ("Open OpenPeriph", Glyph::Window, Ask::Window(device.as_ref().map(|d| d.index))),
                ];
                for (name, glyph, what) in buttons {
                    if tidy_ui::tool(ui, glyph, name).clicked() {
                        ask(what);
                        panel.close();
                    }
                }
            });
        });
        // devices come and go, and answer, while it is open
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    /// Puts in what was just chosen.
    fn newest(&self, d: &mut Device) {
        let own = |id: Id| self.own.get(&(d.index, id)).map(|(v, _)| *v);
        for i in &mut d.items {
            i.now = own(i.id).unwrap_or(i.now);
        }
        for l in &mut d.levels {
            l.now = own(l.id).unwrap_or(l.now);
            if let Some((id, on, _, value)) = &mut l.mute {
                *on = own(*id).map_or(*on, |v| v == *value);
            }
        }
    }

    fn set(&mut self, d: &Device, id: Id, value: i64, ask: &mut dyn FnMut(Ask)) {
        self.own.insert((d.index, id), (value, Instant::now()));
        ask(Ask::Set(d.index, id, value));
    }

    /// All of them on one line. With only one, it says which.
    fn devices(&mut self, ui: &mut Ui, shown: &Shown, mut chosen: usize) {
        let all: Vec<(tidy_ui::Icon, &str)> = shown.devices.iter().map(|d| (d.glyph.into(), d.name.as_str())).collect();
        if tidy_ui::strip(ui, "devices", &mut chosen, &all) {
            let d = &shown.devices[chosen];
            self.device = Some((d.index, d.name.clone()));
        }
    }

    fn options(&mut self, ui: &mut Ui, d: &Device, ask: &mut dyn FnMut(Ask)) {
        if d.items.is_empty() && d.levels.is_empty() {
            tidy_ui::note(ui, d.empty);
            return;
        }
        let tile = |i: &'_ Item| -> More {
            match (i.off, i.options.len()) {
                (Some(_), 2) => More::None,
                (Some(_), _) => More::Beside,
                _ => More::Whole,
            }
        };
        let tiles: Vec<Tile> = d
            .items
            .iter()
            .map(|i| Tile { name: &i.shown, label: &i.label, icon: Some(i.glyph.into()), on: i.off.is_some_and(|off| i.now != off), more: tile(i), disabled: i.locked })
            .collect();
        // each device has its own pages of tiles
        match tidy_ui::tiles(ui, &format!("options {}", d.index), &tiles) {
            Some(Pressed::Tile(at)) => self.flip(d, &d.items[at], ask),
            Some(Pressed::More(at)) => (self.choosing, self.fresh) = (Some(d.items[at].id), true),
            None => {}
        }
        for l in &d.levels {
            self.level(ui, d, l, ask);
        }
    }

    /// Off, or back to what it was on.
    fn flip(&mut self, d: &Device, i: &Item, ask: &mut dyn FnMut(Ask)) {
        let Some(off) = i.off else { return };
        let key = (d.name.clone(), i.id);
        if i.now != off {
            self.before.insert(key, i.now);
            self.set(d, i.id, off, ask);
        } else {
            let there = |v: &i64| i.options.iter().any(|(o, _)| o == v);
            let first = i.options.iter().map(|(v, _)| *v).find(|v| *v != off);
            if let Some(v) = self.before.get(&key).copied().filter(there).or(first) {
                self.set(d, i.id, v, ask);
            }
        }
    }

    fn level(&mut self, ui: &mut Ui, d: &Device, l: &Level, ask: &mut dyn FnMut(Ask)) {
        let glyph = if l.mute.is_some_and(|m| m.1) { Glyph::Muted } else { l.glyph };
        let button = l.mute.map(|m| if m.1 { "Sound on" } else { "Mute" });
        let mut value = l.now as f32;
        let (ends, changed) = ui
            .add_enabled_ui(!l.locked, |ui| {
                tidy_ui::slider_line(ui, glyph, button, None, |ui| tidy_ui::amount(ui, &l.name, &mut value, l.range.0 as f32..=l.range.1 as f32, l.step as f32).changed())
            })
            .inner;
        if changed {
            self.set(d, l.id, value.round() as i64, ask);
        }
        if let Some((id, on, off_value, on_value)) = l.mute.filter(|_| ends.icon) {
            self.set(d, id, if on { off_value } else { on_value }, ask);
        }
    }

    fn choices(&mut self, ui: &mut Ui, d: &Device, i: &Item, ask: &mut dyn FnMut(Ask)) {
        if tidy_ui::back(ui, &i.label) {
            self.choosing = None;
        }
        ui.add_space(4.0);
        tidy_ui::groove(ui, |ui| {
            egui::ScrollArea::vertical().max_height(8.0 * tidy_ui::size::ROW).show(ui, |ui| {
                for (value, name) in &i.options {
                    let row = Row { name, selected: *value == i.now, ..Row::default() };
                    let response = tidy_ui::list_row(ui, row);
                    if self.fresh && *value == i.now {
                        response.scroll_to_me(Some(Align::Center));
                    }
                    if response.clicked() && *value != i.now {
                        self.set(d, i.id, *value, ask);
                    }
                }
                self.fresh = false;
            });
        });
    }
}

/// The icon. It goes when this is dropped.
pub struct Tray {
    icon: tidy_tray::Tray,
    shared: Arc<Mutex<Shown>>,
    asked: Receiver<Ask>,
    tip: String,
}

impl Tray {
    fn start(ctx: &egui::Context) -> std::io::Result<Tray> {
        let shared = Arc::new(Mutex::new(Shown::default()));
        let (tx, asked) = channel();
        let (theirs, ctx) = (shared.clone(), ctx.clone());
        let mut content = Content::default();
        let icon = tidy_tray::Tray::start("OpenPeriph", WIDTH, move |ui, panel| {
            let shown = theirs.lock().unwrap_or_else(PoisonError::into_inner).clone();
            content.show(ui, panel, &shown, &mut |ask| {
                let _ = tx.send(ask);
                ctx.request_repaint();
            });
        })?;
        Ok(Tray { icon, shared, asked, tip: String::new() })
    }

    fn update(&mut self, shown: Shown) {
        let mut tip = "OpenPeriph".to_string();
        for d in &shown.devices {
            tip += &format!("\n{}", d.name);
        }
        if tip != self.tip {
            self.icon.tip(&tip);
            self.tip = tip;
        }
        *self.shared.lock().unwrap_or_else(PoisonError::into_inner) = shown;
    }
}

/// What the app keeps for the icon.
#[derive(Default)]
pub struct State {
    icon: Option<Tray>,
    /// It could not be shown: not tried again before the setting is changed.
    failed: bool,
    /// The window was put away.
    pub away: bool,
    /// The app is to end, not to go on next to the clock.
    pub leaving: bool,
    /// Keyboards and mice with a change to send, and since when.
    due: BTreeMap<usize, Instant>,
}

impl State {
    pub fn new(away: bool) -> State {
        State { away, ..State::default() }
    }
}

impl App {
    /// Called for every frame, and several times a second while the window is away.
    pub(super) fn tray(&mut self, ctx: &egui::Context) {
        if !self.live {
            return;
        }
        let wanted = self.settings.value.tray;
        if !wanted {
            (self.tray.icon, self.tray.failed) = (None, false);
        } else if self.tray.icon.is_none() && !self.tray.failed {
            match Tray::start(ctx) {
                Ok(t) => self.tray.icon = Some(t),
                Err(e) => {
                    self.tray.failed = true;
                    self.set_status(format!("There is no icon next to the clock: {e}"), false);
                }
            }
        }
        // without an icon nobody could get the window back; and it can be opened by starting the app again
        if self.tray.away && (self.tray.icon.is_none() || !tidy_app::is_hidden(ctx)) {
            self.show_window(ctx);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.tray.leaving && self.tray.icon.is_some() && self.settings.value.close_to_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            tidy_app::hide(ctx);
            self.tray.away = true;
            self.save_settings();
        }
        let asked: Vec<Ask> = self.tray.icon.iter().flat_map(|t| t.asked.try_iter()).collect();
        for ask in asked {
            self.answer(ctx, ask);
        }
        self.send_due(ctx);
        let shown = self.tray.icon.is_some().then(|| self.shown());
        if let Some((t, shown)) = self.tray.icon.as_mut().zip(shown) {
            t.update(shown);
        }
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        self.tray.away = false;
        tidy_app::show(ctx);
    }

    fn answer(&mut self, ctx: &egui::Context, ask: Ask) {
        match ask {
            Ask::Opened => {
                self.last_detect = None;
                for m in self.devices.iter().filter_map(|d| d.monitor.as_ref()) {
                    m.quick_refresh();
                }
            }
            Ask::Window(device) => {
                if let Some(i) = device.filter(|i| *i < self.devices.len()) {
                    self.open_device(i);
                }
                self.show_window(ctx);
            }
            Ask::Settings => {
                self.view = View::Settings;
                self.show_window(ctx);
            }
            Ask::Quit => {
                self.tray.leaving = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx.request_repaint();
            }
            Ask::Set(i, id, value) => {
                if self.devices.get_mut(i).is_some_and(|d| d.quick_set(id, value)) {
                    self.tray.due.insert(i, Instant::now());
                }
            }
        }
    }

    /// Sends the changes to keyboards and mice that are not followed by another one.
    fn send_due(&mut self, ctx: &egui::Context) {
        if self.busy {
            return;
        }
        let ready = self.tray.due.iter().find(|(_, since)| since.elapsed() >= SETTLE).map(|(i, _)| *i);
        if let Some(i) = ready {
            self.tray.due.remove(&i);
            self.save_device(i);
            // changes of keys that were not sent yet stay in the window
            let caps = self.devices[i].driver.capabilities();
            self.send_settings(i, false, caps.lighting, caps.mouse, ctx);
        }
        if !self.tray.due.is_empty() {
            ctx.request_repaint_after(SETTLE);
        }
    }

    fn shown(&self) -> Shown {
        let device = |i: usize| {
            let d = &self.devices[i];
            let info = d.driver.info();
            let (status, words) = self.device_state(i);
            let battery = d.mouse_status.battery.map(|b| format!(", battery {b} %")).unwrap_or_default();
            let glyph = match info.kind {
                DeviceKind::Mouse => Glyph::Mouse,
                DeviceKind::Monitor => Glyph::Monitor,
                _ => Glyph::Keyboard,
            };
            // nothing is sent while it gets new firmware or cannot be reached
            let usable = d.connected == Some(true) && !d.needs_access && !d.qmk.as_ref().is_some_and(|q| q.flashing() || q.awaiting_replug());
            let (items, levels) = if usable { d.quick() } else { (Vec::new(), Vec::new()) };
            let loading = d.monitor.as_ref().is_some_and(|m| m.snap_is_missing()) || d.qmk.as_ref().is_some_and(|q| q.snap.is_none());
            let empty = if usable && loading && status == Status::Good { "Reading its settings" } else { "Its settings are in the window" };
            // the maker only if there is room for it
            let short = info.name.strip_prefix(info.maker.as_str()).map(str::trim).filter(|n| !n.is_empty() && info.name.len() > 14);
            let name = short.unwrap_or(&info.name).to_string();
            Device { index: i, name, glyph, state: (status, format!("{words}{battery}")), empty, items, levels }
        };
        Shown { look: self.settings.value.look, devices: self.visible_devices().into_iter().map(device).collect() }
    }
}

fn hertz(hz: u32) -> String {
    if hz >= 1000 {
        format!("{} kHz", hz / 1000)
    } else {
        format!("{hz} Hz")
    }
}

impl DeviceEntry {
    /// The options for the menu.
    fn quick(&self) -> (Vec<Item>, Vec<Level>) {
        if let Some(m) = &self.monitor {
            return (m.quick_items(), m.quick_levels());
        }
        if let Some(q) = &self.qmk {
            return q.quick();
        }
        let (mut items, mut levels) = (Vec::new(), Vec::new());
        let effects = self.driver.effects();
        if let Some(e) = effects.get(self.lighting.effect) {
            let options = effects.iter().enumerate().map(|(i, e)| (i as i64, e.name.to_string())).collect();
            let off = effects.iter().position(|e| e.off).map(|i| i as i64);
            items.push(Item {
                id: Id::Effect,
                label: "Lighting".into(),
                shown: e.name.into(),
                glyph: Glyph::Lamp,
                now: self.lighting.effect as i64,
                options,
                off,
                locked: false,
            });
            if let Some(b) = self.brightness() {
                let range = (1, self.driver.max_brightness().into());
                levels.push(Level { id: Id::Brightness, name: "Brightness".into(), glyph: Glyph::Sun, now: b.into(), range, step: 1, mute: None, locked: !e.brightness });
            }
        }
        if let Some((m, spec)) = self.mouse.as_ref().zip(self.driver.mouse_spec(self.mouse_status.wired)) {
            let stages: Vec<(i64, String)> = m.dpi_stages.iter().enumerate().map(|(i, d)| (i as i64, format!("{d} DPI"))).collect();
            let at = m.active_stage;
            if let Some((_, shown)) = stages.get(at).cloned() {
                items.push(Item { id: Id::Dpi, label: "DPI stage".into(), shown, glyph: Glyph::Crosshair, now: at as i64, options: stages, off: None, locked: false });
            }
            let rates = spec.poll_rates.iter().map(|hz| (i64::from(*hz), hertz(*hz))).collect();
            items.push(Item {
                id: Id::Polling,
                label: "Polling rate".into(),
                shown: hertz(m.poll_hz),
                glyph: Glyph::Meter,
                now: m.poll_hz.into(),
                options: rates,
                off: None,
                locked: false,
            });
            items.push(Item::switch(Id::MotionSync, "Motion sync", Glyph::Swap, m.motion_sync));
            if spec.competitive && self.mouse_status.competitive_supported != Some(false) {
                items.push(Item::switch(Id::Competitive, "Competitive", Glyph::Fast, m.competitive));
            }
        }
        (items, levels)
    }

    fn brightness(&self) -> Option<u8> {
        let at = self.lighting.effect;
        match self.driver.effects().get(at)?.any_colour {
            true => Some(self.lighting.any.brightness),
            false => self.lighting.per_effect.get(at).map(|s| s.brightness),
        }
    }

    /// Changes an option. True if it still has to be sent: monitors and QMK keyboards get it at once.
    fn quick_set(&mut self, id: Id, value: i64) -> bool {
        // the menu may be a moment behind
        let (items, levels) = self.quick();
        let there = items.iter().any(|i| i.id == id && !i.locked && i.options.iter().any(|(v, _)| *v == value))
            || levels
                .iter()
                .any(|l| !l.locked && ((l.id == id && (l.range.0..=l.range.1).contains(&value)) || l.mute.is_some_and(|m| m.0 == id && (value == m.2 || value == m.3))));
        if !there || self.connected != Some(true) || self.needs_access {
            return false;
        }
        if let (Id::Monitor(id), Some(m)) = (id, &mut self.monitor) {
            m.quick_set(id, value);
            return false;
        }
        if let (Id::Value(channel, number), Some(q)) = (id, &mut self.qmk) {
            q.quick_set(channel, number, value);
            return false;
        }
        let at = self.lighting.effect;
        let any = self.driver.effects().get(at).is_some_and(|e| e.any_colour);
        match (id, self.mouse.as_mut()) {
            (Id::Effect, _) => self.lighting.effect = value as usize,
            (Id::Brightness, _) if any => self.lighting.any.brightness = value as u8,
            (Id::Brightness, _) => match self.lighting.per_effect.get_mut(at) {
                Some(s) => s.brightness = value as u8,
                None => return false,
            },
            (Id::Dpi, Some(m)) => m.active_stage = value as usize,
            (Id::Polling, Some(m)) => m.poll_hz = value as u32,
            (Id::MotionSync, Some(m)) => m.motion_sync = value == 1,
            (Id::Competitive, Some(m)) => m.competitive = value == 1,
            _ => return false,
        }
        match id {
            Id::Effect | Id::Brightness => self.lighting_dirty = true,
            _ => self.mouse_dirty = true,
        }
        true
    }
}

impl super::pages::QmkState {
    /// The effects, switches and brightness of its lights, from the menus of its definition.
    fn quick(&self) -> (Vec<Item>, Vec<Level>) {
        let (mut items, mut levels) = (Vec::new(), Vec::new());
        let Some(snap) = &self.snap else { return (items, levels) };
        let named = snap.named();
        let sections = snap.menus.iter().flat_map(|m| m.sections.iter());
        let several = snap.menus.iter().map(|m| m.sections.len()).sum::<usize>() > 1;
        for s in sections {
            for c in s.controls.iter().filter(|c| c.show_if.as_ref().is_none_or(|e| show_if(e, &named))) {
                let Some(bytes) = snap.values.get(&(c.channel, c.id)) else { continue };
                let now = c.number(bytes);
                let id = Id::Value(c.channel, c.id);
                let label = if several && s.label != c.label { format!("{}: {}", s.label, c.label) } else { c.label.clone() };
                match &c.kind {
                    ControlKind::Dropdown(o) => {
                        let options: Vec<(i64, String)> = o.iter().map(|(n, v)| (*v, n.clone())).collect();
                        let shown = options.iter().find(|(v, _)| *v == now).map_or_else(|| label.clone(), |(_, n)| n.clone());
                        let off = options.iter().find(|(_, n)| n.to_lowercase().contains("off")).map(|(v, _)| *v);
                        items.push(Item { id, label, shown, glyph: Glyph::Lamp, now, options, off, locked: false });
                    }
                    ControlKind::Toggle { off, on } => {
                        let options = vec![(*off, "Off".into()), (*on, "On".into())];
                        items.push(Item { id, shown: label.clone(), label, glyph: Glyph::Keyboard, now, options, off: Some(*off), locked: false });
                    }
                    ControlKind::Range { min, max } if c.label.to_lowercase().contains("brightness") => {
                        levels.push(Level { id, name: label, glyph: Glyph::Sun, now, range: (*min, *max), step: 1, mute: None, locked: false });
                    }
                    _ => {}
                }
            }
        }
        (items, levels)
    }

    fn quick_set(&mut self, channel: u8, id: u8, value: i64) {
        let Some(snap) = &mut self.snap else { return };
        let mut controls = snap.menus.iter().flat_map(|m| m.sections.iter()).flat_map(|s| s.controls.iter());
        let Some(data) = controls.find(|c| (c.channel, c.id) == (channel, id)).map(|c| c.bytes(value)) else { return };
        snap.values.insert((channel, id), data.clone());
        self.send(crate::qmk::Job::SetValue { channel, id, data });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Driver;
    use crate::drivers;

    /// As if it was plugged in, with its own first settings.
    fn entry(driver: Arc<dyn Driver>) -> DeviceEntry {
        let mut d = DeviceEntry::new(driver);
        d.connected = Some(true);
        d.lighting = d.driver.default_lighting();
        d.mouse = d.driver.default_mouse();
        d
    }

    #[test]
    fn a_mouse_takes_only_what_it_offers() {
        let driver = drivers::all().into_iter().find(|d| d.capabilities().mouse).unwrap();
        let mut d = entry(driver);
        let (items, levels) = d.quick();
        assert!(items.len() >= 3 && levels.is_empty());
        let polling = items.iter().find(|i| i.id == Id::Polling).unwrap();
        assert!(polling.options.iter().any(|(v, _)| *v == polling.now));
        let other = polling.options.iter().map(|o| o.0).find(|v| *v != polling.now).unwrap();
        assert!(d.quick_set(Id::Polling, other) && d.mouse_dirty);
        assert_eq!(i64::from(d.mouse.as_ref().unwrap().poll_hz), other);
        let was = d.mouse.clone();
        assert!(!d.quick_set(Id::Polling, 3) && !d.quick_set(Id::Dpi, 99) && !d.quick_set(Id::Brightness, 1));
        d.connected = Some(false);
        assert!(!d.quick_set(Id::MotionSync, 1));
        assert_eq!(d.mouse, was);
    }

    #[test]
    fn a_keyboards_light_goes_off_and_comes_back() {
        let driver = drivers::all().into_iter().find(|d| d.capabilities().lighting).unwrap();
        let mut d = entry(driver);
        let mut content = Content::default();
        let device = |d: &DeviceEntry| {
            let (items, levels) = d.quick();
            Device { index: 0, name: "K".into(), glyph: Glyph::Keyboard, state: (Status::Good, String::new()), empty: "", items, levels }
        };
        let was = d.lighting.effect;
        let mut flip = |d: &mut DeviceEntry| {
            let shown = device(d);
            let mut asked = None;
            content.flip(&shown, &shown.items[0], &mut |a| asked = Some(a));
            let Some(Ask::Set(0, id, value)) = asked else { panic!() };
            assert!(d.quick_set(id, value) && d.lighting_dirty);
        };
        flip(&mut d);
        assert!(d.driver.effects()[d.lighting.effect].off);
        assert!(d.quick().1.iter().all(|l| l.locked));
        flip(&mut d);
        assert_eq!(d.lighting.effect, was);
        let (_, levels) = d.quick();
        assert!(d.quick_set(Id::Brightness, levels[0].range.0));
        assert!(!d.quick_set(Id::Brightness, levels[0].range.1 + 1));
    }

    /// `OPENPERIPH_PICTURES=<folder> cargo test menu_pictures -- --ignored` draws the menu with simulated devices.
    #[test]
    #[ignore]
    fn menu_pictures() {
        let folder = std::path::PathBuf::from(std::env::var_os("OPENPERIPH_PICTURES").expect("a folder"));
        let ctx = egui::Context::default();
        let args = ["--demo", "--page", "monitor"].map(String::from);
        let mut app = App::new(&ctx, &args, false, false, Default::default());
        // the simulated ones, and the pages of a mouse and a keyboard that are not there
        app.devices.retain(|d| d.driver.as_qmk().is_none_or(|q| q.demo) && d.driver.as_monitor().is_none_or(|m| m.demo.is_some()));
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end {
            app.poll(&ctx);
            std::thread::sleep(Duration::from_millis(50));
        }
        for d in &mut app.devices {
            if d.monitor.is_none() && d.qmk.is_none() {
                *d = entry(d.driver.clone());
                d.mouse_status.battery = d.mouse.as_ref().map(|_| 80);
            }
        }
        app.devices.retain(|d| d.driver.as_qmk().is_none_or(|q| q.demo) && d.driver.as_monitor().is_none_or(|m| m.demo.is_some()));
        let shown = app.shown();
        let draw = |dark: bool, look: &str| {
            for (i, d) in shown.devices.iter().enumerate() {
                let mut content = Content { device: Some((d.index, d.name.clone())), ..Content::default() };
                picture(&folder.join(format!("menu-{i}-{look}.png")), dark, &shown, &mut content);
                if let Some(item) = d.items.iter().find(|i| i.options.len() > 2) {
                    let id = item.id;
                    let image = tidy_tray::picture(WIDTH, 2.0, dark, |ui, panel| {
                        content.show(ui, panel, &shown, &mut |_| ());
                        (content.choosing, content.fresh) = (Some(id), content.choosing.is_none());
                    });
                    save(&folder.join(format!("menu-{i}-choice-{look}.png")), &image);
                }
            }
            picture(&folder.join(format!("menu-none-{look}.png")), dark, &Shown::default(), &mut Content::default());
        };
        std::thread::scope(|s| {
            s.spawn(|| draw(true, "dark"));
            draw(false, "light");
        });
    }

    fn picture(file: &std::path::Path, dark: bool, shown: &Shown, content: &mut Content) {
        save(file, &tidy_tray::picture(WIDTH, 2.0, dark, |ui, panel| content.show(ui, panel, shown, &mut |_| ())));
    }

    fn save(file: &std::path::Path, image: &egui::ColorImage) {
        let [w, h] = image.resolution().map(|s| s as u32);
        let bytes = image.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
        image::RgbaImage::from_raw(w, h, bytes).unwrap().save(file).unwrap();
    }
}
