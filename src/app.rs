//! The window's state, and what comes back from the devices. The pages are in the files next to this one.

mod device;
mod display;
mod home;
mod keys;
mod lighting;
mod macros;
mod mouse;
#[path = "app/qmk.rs"]
mod pages;
mod shell;
#[cfg(windows)]
mod tray;

pub use shell::Restart;

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Ui};
use tidy_store::Store;
use tidy_update_ui::Updates;

use crate::backdrop::Backdrop;
use crate::device::{Driver, KeySettings, LightingState, MouseState, MouseStatus, Presence};
use crate::settings::{self, Look, Settings};
use crate::{ddc, drivers, hid, monitor, qmk, store};

/// How often plugged-in devices are looked for.
const DETECT_EVERY: Duration = Duration::from_millis(1500);
/// The same while the window is away and only the icon next to the clock is there.
const DETECT_AWAY: Duration = Duration::from_secs(6);

/// What the window shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Home,
    Device,
    Settings,
}

/// A device's pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Keys,
    Lighting,
    Mouse,
    Macros,
    Picture,
    Colour,
    Motion,
    Overlays,
    /// Called "Panel care".
    Care,
    /// Several inputs at once.
    Windows,
    Setup,
    /// Called "Device".
    Settings,
}

enum Msg {
    /// Device index, plugged in, needs permission (Linux).
    Detected(usize, Presence, bool),
    /// QMK keyboards found on the system.
    Discovered(Vec<hid::Collection>),
    Qmk(usize, qmk::Event),
    Firmware(usize, pages::FwMsg),
    /// Monitors that are connected.
    Monitors(Vec<ddc::Found>),
    Monitor(usize, monitor::Event),
    /// Permission was asked for (Linux); `true` for a monitor.
    Access(Result<(), String>, bool),
    Lighting(usize, Result<LightingState, String>),
    /// A mouse profile read; `true` when it replaces unsent edits (the person picked another profile).
    MouseRead(usize, Result<(MouseState, MouseStatus), String>, bool),
    Progress(String),
    Applied(usize, Result<(bool, bool, bool), String>),
}

struct DeviceEntry {
    driver: Arc<dyn Driver>,
    connected: Option<bool>,
    keys: KeySettings,
    lighting: LightingState,
    keys_dirty: bool,
    lighting_dirty: bool,
    mouse: Option<MouseState>,
    mouse_status: MouseStatus,
    mouse_dirty: bool,
    read_once: bool,
    /// Plugged in, but this user may not open it yet (Linux, no udev rule).
    needs_access: bool,
    /// A wireless device whose receiver is plugged in but which doesn't answer (off or asleep).
    receiver_only: bool,
    /// Detection passes in a row that didn't see a connected keyboard; one miss is ignored
    /// (Windows sometimes leaves a device out of one listing).
    missed: u8,
    qmk: Option<pages::QmkState>,
    monitor: Option<display::MonitorState>,
}

impl DeviceEntry {
    fn new(driver: Arc<dyn Driver>) -> DeviceEntry {
        let caps = driver.capabilities();
        // a monitor keeps its settings itself
        let saved = if caps.monitor { store::Saved::default() } else { store::load(&driver.info().id) };
        let lighting = saved.lighting.clone().unwrap_or_else(|| driver.default_lighting());
        let mouse = saved.mouse.clone().or_else(|| driver.default_mouse());
        let qmk = caps.qmk.then(pages::QmkState::default);
        let monitor = caps.monitor.then(display::MonitorState::default);
        DeviceEntry {
            driver,
            connected: None,
            keys: saved.keys,
            lighting,
            keys_dirty: false,
            lighting_dirty: false,
            mouse,
            mouse_status: MouseStatus::default(),
            mouse_dirty: false,
            read_once: false,
            needs_access: false,
            receiver_only: false,
            missed: 0,
            qmk,
            monitor,
        }
    }

    fn dirty(&self) -> bool {
        self.keys_dirty || self.lighting_dirty || self.mouse_dirty
    }
}

pub struct App {
    ctx: egui::Context,
    /// Not for a picture: real devices are only looked at then, and nothing is saved.
    live: bool,
    settings: Store<Settings>,
    /// `--look` for this run, and what was set then: a new choice ends it.
    look_once: Option<(Look, Look)>,
    backdrop: Backdrop,
    pictures: home::Pictures,
    updates: Updates,
    look_for_updates: bool,
    restart: Restart,
    #[cfg(windows)]
    tray: tray::State,
    /// Whether the app starts with Windows, and when that was looked up.
    starts: Option<(Instant, bool)>,
    view: View,
    section: shell::Section,
    devices: Vec<DeviceEntry>,
    selected: usize,
    tab: Tab,
    fn_layer: bool,
    selected_key: Option<u8>,
    /// What the key editor offers, and the modifiers of a shortcut.
    kind: keys::Kind,
    mods: u8,
    /// What is looked for among the keys to pick from.
    find: String,
    /// DPI stage being edited on the mouse page.
    edit_stage: usize,
    busy: bool,
    status: String,
    status_ok: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    last_detect: Option<Instant>,
    detecting: bool,
    discovering: bool,
    /// The page that was open, with the window in front, when a monitor was last read again.
    last_open: Option<(usize, Tab)>,
    /// When the Motion page last read its codes.
    last_look: f64,
    /// Checks only: a device shown as plugged in.
    force_connected: Option<usize>,
    /// Ask about new firmware for this device (once per run).
    fw_popup: Option<usize>,
    /// Something that cannot be undone, waiting for a yes.
    confirm: Option<device::Danger>,
    /// Hidden option for checks (`--page`).
    page: String,
}

impl App {
    /// `args` can name a page for a picture: see `HELP` in `main.rs`.
    /// `hidden`: it starts without its window, next to the clock.
    pub fn new(ctx: &egui::Context, args: &[String], live: bool, hidden: bool, restart: Restart) -> Self {
        #[cfg(not(windows))]
        let _ = hidden;
        let flag = |name: &str| args.iter().any(|a| a == name);
        let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(|v| v.to_ascii_lowercase());
        let mut settings = settings::open();
        if !live {
            // a picture for checks or the documents looks the same for everyone
            settings.value.background = "plain".into();
        }
        let look = match value("--look").as_deref() {
            Some("light") => Some(Look::Light),
            Some("dark") => Some(Look::Dark),
            _ => None,
        };
        let look_once = look.map(|l| (l, settings.value.look));
        let (tx, rx) = channel();
        let mut devices: Vec<DeviceEntry> = drivers::all().into_iter().map(DeviceEntry::new).collect();
        let demo = flag("--demo");
        if demo {
            devices.push(DeviceEntry::new(pages::demo_driver()));
            devices.extend(
                display::demo_drivers(value("--page").as_deref().unwrap_or_default(), value("--monitor").as_deref().unwrap_or_default())
                    .into_iter()
                    .map(DeviceEntry::new),
            );
        }
        let page = value("--page").unwrap_or_default();
        // With --demo, pages open on the simulated QMK keyboard.
        let first = devices.iter().position(|d| d.driver.as_qmk().is_some_and(|q| q.demo)).unwrap_or(0);
        let monitor = || devices.iter().position(|d| d.driver.as_monitor().is_some()).unwrap_or(0);
        let mouse = || devices.iter().position(|d| d.driver.capabilities().mouse).unwrap_or(0);
        let keyboard = || devices.iter().position(|d| d.driver.capabilities().key_remap && !d.driver.capabilities().qmk).unwrap_or(0);
        let (selected, tab) = match page.as_str() {
            "mouse" => (mouse(), Tab::Mouse),
            "mouse-device" => (mouse(), Tab::Settings),
            "x78" => (keyboard(), Tab::Keys),
            "x78-lighting" | "x78-any" => (keyboard(), Tab::Lighting),
            "lighting" | "colour" => (first, Tab::Lighting),
            "macros" => (first, Tab::Macros),
            "monitor" | "monitor-silent" | "monitor-hdr" => (monitor(), Tab::Picture),
            "monitor-colour" => (monitor(), Tab::Colour),
            "monitor-motion" | "monitor-elmb" | "monitor-sync" => (monitor(), Tab::Motion),
            "monitor-overlays" => (monitor(), Tab::Overlays),
            "monitor-care" => (monitor(), Tab::Care),
            "monitor-windows" => (monitor(), Tab::Windows),
            "monitor-setup" => (monitor(), Tab::Setup),
            "monitor-device" => (monitor(), Tab::Settings),
            "settings" | "update" | "flashing" | "fw-replug" => (first, Tab::Settings),
            _ => (first, Tab::Keys),
        };
        let view = match page.as_str() {
            "about" | "app-update" => View::Settings,
            "home" | "" => View::Home,
            _ => View::Device,
        };
        let force_connected = matches!(page.as_str(), "mouse" | "mouse-device" | "x78" | "x78-lighting" | "x78-any").then_some(selected);
        if page == "x78-any" {
            let d = &mut devices[selected];
            if let Some(i) = d.driver.effects().iter().position(|e| e.any_colour) {
                d.lighting.effect = i;
            }
        }
        let releases = value("--releases").filter(|_| cfg!(debug_assertions));
        App {
            ctx: ctx.clone(),
            live,
            settings,
            look_once,
            backdrop: Backdrop::default(),
            pictures: home::Pictures::default(),
            look_for_updates: (live || releases.is_some()) && !flag("--no-update-check"),
            updates: shell::updates(releases),
            restart,
            #[cfg(windows)]
            tray: tray::State::new(hidden),
            starts: None,
            view,
            section: if page == "app-update" { shell::Section::Updates } else { shell::Section::General },
            devices,
            selected,
            tab,
            fn_layer: false,
            selected_key: Some(51),
            kind: keys::Kind::Key,
            mods: crate::keycodes::MOD_CTRL,
            find: value("--find").unwrap_or_default(),
            edit_stage: 1,
            busy: false,
            status: "Ready".into(),
            status_ok: true,
            tx,
            rx,
            last_detect: None,
            detecting: false,
            discovering: false,
            last_open: None,
            last_look: 0.0,
            force_connected,
            fw_popup: None,
            confirm: None,
            page,
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Detected(i, presence, access) => {
                    self.detecting = false;
                    let d = &mut self.devices[i];
                    let was = d.connected;
                    let mut c = presence == Presence::Connected || (!self.live && self.force_connected == Some(i));
                    // a QMK/SMK keyboard that was connected has to be missed twice running before
                    // it counts as unplugged: dropping it means dropping its connection and
                    // reading it all again ("can't read" for a moment)
                    let updating = d.qmk.as_ref().is_some_and(|q| q.flashing() || q.awaiting_replug());
                    // a monitor goes away for a moment too when its mode changes
                    let patience = match &d.monitor {
                        Some(m) => m.patience(),
                        None => u8::from(d.qmk.is_some() && !updating),
                    };
                    if c {
                        d.missed = 0;
                    } else if was == Some(true) && d.missed < patience {
                        d.missed += 1;
                        c = true;
                    }
                    let was_receiver_only = d.receiver_only;
                    d.receiver_only = presence == Presence::ReceiverOnly && !c;
                    d.connected = Some(c);
                    d.needs_access = access;
                    if d.qmk.is_some() {
                        self.qmk_connection_changed(i, ctx);
                        let d = &self.devices[i];
                        if was == Some(true) && !c {
                            let name = d.driver.info().name.clone();
                            self.set_status(format!("{name} was unplugged."), false);
                        }
                        continue;
                    }
                    if d.monitor.is_some() {
                        self.monitor_connection_changed(i, ctx);
                        if was == Some(true) && !c {
                            let name = self.devices[i].driver.info().name.clone();
                            self.set_status(format!("{name} was disconnected."), false);
                        }
                        continue;
                    }
                    if c && !d.read_once && self.live && !self.busy && !access {
                        d.read_once = true;
                        let driver = d.driver.clone();
                        let caps = driver.capabilities();
                        let tx = self.tx.clone();
                        let ctx = ctx.clone();
                        std::thread::spawn(move || {
                            if caps.lighting {
                                let _ = tx.send(Msg::Lighting(i, driver.read_lighting()));
                            }
                            if caps.mouse {
                                let _ = tx.send(Msg::MouseRead(i, driver.read_mouse(None), false));
                            }
                            ctx.request_repaint();
                        });
                    }
                    if !c {
                        d.read_once = false;
                    }
                    let name = d.driver.info().name.clone();
                    if was == Some(true) && !c {
                        if d.receiver_only {
                            self.set_status(format!("{name} is switched off or asleep (its receiver is still plugged in)."), false);
                        } else {
                            self.set_status(format!("{name} was unplugged."), false);
                        }
                    } else if was_receiver_only && c {
                        self.set_status(format!("{name} is back."), true);
                    }
                }
                Msg::Lighting(i, r) => match r {
                    Ok(mut l) => {
                        let d = &mut self.devices[i];
                        // The keyboard can't report an app-made colour: keep ours, and show
                        // "Any colour" again if that's what the keyboard is still set to.
                        l.any = d.lighting.any;
                        let effects = d.driver.effects();
                        if let Some(any) = effects.iter().position(|e| e.any_colour) {
                            let shows_group = effects.get(l.effect).is_some_and(|e| e.groups > 0);
                            if d.lighting.effect == any && shows_group && l.group == 4 {
                                l.effect = any;
                            }
                        }
                        if !d.lighting_dirty {
                            d.lighting = l;
                        }
                        let name = d.driver.info().name.clone();
                        self.set_status(format!("Read the current lighting from {name}."), true);
                    }
                    Err(e) => self.set_status(e, false),
                },
                Msg::MouseRead(i, r, replace) => match r {
                    Ok((m, s)) => {
                        let d = &mut self.devices[i];
                        d.mouse_status = s;
                        if replace || !d.mouse_dirty {
                            self.edit_stage = m.active_stage;
                            d.mouse = Some(m);
                        }
                        let name = d.driver.info().name.clone();
                        self.set_status(format!("Read the current settings from {name}."), true);
                    }
                    Err(e) => self.set_status(e, false),
                },
                Msg::Progress(p) => self.status = p,
                Msg::Discovered(found) => {
                    self.discovering = false;
                    self.add_discovered(found);
                }
                Msg::Monitors(found) => self.add_monitors(found),
                Msg::Monitor(i, e) => self.monitor_event(i, e),
                Msg::Qmk(i, e) => self.qmk_event(i, e),
                Msg::Firmware(i, m) => self.firmware_msg(i, m),
                Msg::Access(r, monitor) => match r {
                    Ok(()) if monitor => {
                        self.set_status("Access granted.".into(), true);
                        self.last_detect = None;
                    }
                    Ok(()) => self.set_status("Access granted. Unplug the device and plug it back in.".into(), true),
                    Err(e) => self.set_status(e, false),
                },
                Msg::Applied(i, r) => {
                    self.busy = false;
                    match r {
                        Ok((k, l, m)) => {
                            let d = &mut self.devices[i];
                            if k {
                                d.keys_dirty = false;
                            }
                            if l {
                                d.lighting_dirty = false;
                            }
                            if m {
                                d.mouse_dirty = false;
                            }
                            self.set_status("Settings saved to the device.".into(), true);
                        }
                        Err(e) => self.set_status(e, false),
                    }
                }
            }
        }

        // every 1.5 s: a keyboard that's plugged in shows up quickly (looking is cheap now that
        // device names are remembered)
        let every = if self.away() { DETECT_AWAY } else { DETECT_EVERY };
        let due = self.last_detect.is_none_or(|t| t.elapsed() > every);
        if due && !self.detecting && !self.busy {
            self.detecting = true;
            self.last_detect = Some(Instant::now());
            for (i, d) in self.devices.iter().enumerate() {
                let driver = d.driver.clone();
                let tx = self.tx.clone();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let presence = driver.presence();
                    let access = presence != Presence::Absent && driver.needs_access();
                    let _ = tx.send(Msg::Detected(i, presence, access));
                    ctx.request_repaint();
                });
            }
            // after an update that needs a replug: is the keyboard still in its update mode?
            for (i, d) in self.devices.iter().enumerate() {
                if d.qmk.as_ref().is_some_and(|q| q.awaiting_replug()) {
                    let tx = self.tx.clone();
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(Msg::Firmware(i, pages::FwMsg::UpdateMode(crate::qmk::sinowealth::in_update_mode())));
                        ctx.request_repaint();
                    });
                }
            }
            if !self.discovering && self.live {
                self.discovering = true;
                let tx = self.tx.clone();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Msg::Monitors(ddc::find()));
                    let _ = tx.send(Msg::Discovered(qmk::scan()));
                    ctx.request_repaint();
                });
            }
        }
        ctx.request_repaint_after(DETECT_EVERY);
    }

    /// Whether the window was put away, and only the icon next to the clock is there.
    fn away(&self) -> bool {
        #[cfg(windows)]
        return self.tray.away;
        #[cfg(not(windows))]
        false
    }

    fn set_status(&mut self, s: String, ok: bool) {
        self.status = s;
        self.status_ok = ok;
    }

    fn save(&self) {
        self.save_device(self.selected);
    }

    fn save_device(&self, i: usize) {
        let d = &self.devices[i];
        let saved = store::Saved { keys: d.keys.clone(), lighting: Some(d.lighting.clone()), mouse: d.mouse.clone() };
        if self.live {
            let _ = store::save(&d.driver.info().id, &saved);
        }
    }

    /// Sends what was changed on the device's pages.
    fn apply(&mut self, ctx: &egui::Context) {
        self.send_settings(self.selected, true, true, true, ctx);
    }

    /// Sends the changed ones of these to a device.
    fn send_settings(&mut self, i: usize, keys: bool, lighting: bool, mouse: bool, ctx: &egui::Context) {
        // never in a picture: the devices are real ones
        if !self.live {
            return;
        }
        let d = &self.devices[i];
        let keys = (keys && d.keys_dirty).then(|| d.keys.clone());
        let lighting = (lighting && d.lighting_dirty).then(|| d.lighting.clone());
        let mouse = if mouse && d.mouse_dirty { d.mouse.clone() } else { None };
        if keys.is_none() && lighting.is_none() && mouse.is_none() {
            return;
        }
        let driver = d.driver.clone();
        self.busy = true;
        self.set_status("Sending\u{2026}".into(), true);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let report = |s: &str| {
                let _ = tx.send(Msg::Progress(s.to_string()));
                ctx.request_repaint();
            };
            let mut r = Ok(());
            if keys.is_some() || lighting.is_some() {
                r = driver.apply(keys.as_ref(), lighting.as_ref(), &report);
            }
            if let (Ok(()), Some(m)) = (&r, mouse.as_ref()) {
                r = driver.apply_mouse(m, &report);
            }
            let r = r.map(|_| (keys.is_some(), lighting.is_some(), mouse.is_some()));
            let _ = tx.send(Msg::Applied(i, r));
            ctx.request_repaint();
        });
    }

    /// Devices to show: the ones plugged in, plus a wireless one that went to sleep while its
    /// page is open (so the page doesn't vanish under you).
    fn visible_devices(&self) -> Vec<usize> {
        (0..self.devices.len())
            .filter(|&i| {
                let d = &self.devices[i];
                // a keyboard being updated drops off USB into its update mode: keep it listed
                let updating = d.qmk.as_ref().is_some_and(|q| q.flashing() || q.awaiting_replug());
                d.connected == Some(true) || updating || (d.receiver_only && self.view == View::Device && self.selected == i)
            })
            .collect()
    }

    /// Keeps the open page one the selected device has.
    fn fix_tab(&mut self) {
        let caps = self.devices[self.selected].driver.capabilities();
        if caps.qmk {
            self.qmk_fix_tab();
            return;
        }
        if caps.monitor {
            self.monitor_fix_tab();
            return;
        }
        let ok = match self.tab {
            Tab::Keys => caps.key_remap,
            Tab::Lighting => caps.lighting,
            Tab::Mouse => caps.mouse,
            Tab::Settings => true,
            _ => false,
        };
        if !ok {
            self.tab = if caps.key_remap {
                Tab::Keys
            } else if caps.lighting {
                Tab::Lighting
            } else {
                Tab::Mouse
            };
        }
    }

    /// Does something that takes a while on a thread, and brings its result back.
    fn off_thread(&self, work: impl FnOnce() -> Msg + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }

    /// The device on the page.
    fn device(&self) -> &DeviceEntry {
        &self.devices[self.selected]
    }
}

impl eframe::App for App {
    /// Also while the window is away.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        self.poll_updates(ctx);
        #[cfg(windows)]
        self.tray(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // A device that was unplugged: back to the list of them.
        // (not one in the middle of a firmware update: it drops off USB into its update mode)
        let d = self.device();
        let updating = d.qmk.as_ref().is_some_and(|q| q.flashing() || q.awaiting_replug());
        if self.view == View::Device && d.connected == Some(false) && !d.receiver_only && !updating {
            self.view = View::Home;
        }
        self.monitor_look_again(&ctx);
        self.frame(ui);
        self.dialogs(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_settings();
    }
}
