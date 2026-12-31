//! QMK keyboards with VIA: their connection, firmware updates, definitions and backups. Every change is sent
//! to the keyboard straight away by the device's worker thread (`crate::qmk`), the way VIA works. The pages
//! are in `keys.rs`, `lighting.rs`, `macros.rs` and `device.rs`.

use std::sync::mpsc::Sender;
use std::sync::Arc;

use eframe::egui::{self, Ui};
use tidy_ui::Button;

use super::keys::{middle, Picker};
use super::{App, DeviceEntry, Msg, Tab};
use crate::device::Driver;
use crate::drivers::qmk::QmkDriver;
use crate::hid;
use crate::look::{self, Tone};
use crate::qmk::definition::{self, Definition};
use crate::qmk::firmware::{self, Release};
use crate::qmk::{self, Event, Job, Snapshot};

/// What the window keeps for one QMK keyboard.
#[derive(Default)]
pub struct QmkState {
    pub(super) jobs: Option<Sender<Job>>,
    pub snap: Option<Snapshot>,
    pub(super) loading: bool,
    pub(super) error: Option<String>,
    pub(super) layer: usize,
    pub(super) key: Option<(u8, u8)>,
    pub(super) picker: Picker,
    /// Which lights the Lighting tab shows.
    pub(super) section: usize,
    pub(super) builder_layer: u8,
    pub(super) builder_mods: u8,
    pub(super) builder_key: u16,
    pub(super) macro_sel: usize,
    pub(super) macro_edit: Vec<String>,
    pub(super) macro_dirty: bool,
    pub(super) macro_error: Option<String>,
    pub(super) macro_insert: u16,
    // firmware updates
    pub(super) fw_release: Option<Result<Release, String>>,
    pub(super) fw_checking: bool,
    pub(super) fw_checked: bool,
    /// Stage and progress of an update in progress.
    pub(super) fw_busy: Option<(String, f32)>,
    /// Don't put the keymap, macros and lighting back after updating.
    pub(super) fw_discard: bool,
    /// Settings to put back once the updated keyboard is read, and the old firmware's default
    /// keymap (to tell the person's changes from the firmware's).
    pub(super) pending_restore: Option<(qmk::Backup, Option<Vec<Vec<Vec<u16>>>>)>,
    /// What the update in progress installs.
    pub(super) fw_installing: Option<String>,
    /// After an update that needs the keyboard unplugged and plugged back in to start.
    pub fw_replug: Option<Replug>,
}

/// Waiting for the keyboard to come back after an update.
pub struct Replug {
    /// What was installed ("v0.2.2" or a file name).
    pub what: String,
    /// The keyboard is still in its update mode (not unplugged yet).
    pub update_mode: bool,
    /// The popup was put away; the Firmware card still shows the steps.
    pub hidden: bool,
}

/// Messages from firmware update threads.
pub enum FwMsg {
    Latest(Result<Release, String>),
    Progress(String, f32),
    /// The old firmware's default keymap, read before updating.
    Defaults(Vec<Vec<Vec<u16>>>),
    Done(Result<String, String>),
    /// Whether a keyboard is in its update mode, while waiting for a replug.
    UpdateMode(bool),
}

impl QmkState {
    pub fn fw_progress(&self) -> Option<(String, f32)> {
        self.fw_busy.clone()
    }

    pub fn flashing(&self) -> bool {
        self.fw_busy.is_some()
    }

    /// Waiting for the keyboard to be unplugged and plugged back in after an update.
    pub fn awaiting_replug(&self) -> bool {
        self.fw_replug.is_some()
    }

    /// The newer release's tag, when the keyboard's firmware is older.
    pub fn update_available(&self) -> Option<String> {
        let installed = self.snap.as_ref()?.firmware.unwrap_or(0);
        match &self.fw_release {
            Some(Ok(r)) if r.version > installed && self.fw_busy.is_none() && self.fw_replug.is_none() => Some(r.tag.clone()),
            _ => None,
        }
    }

    /// Latest tag, installed version and release notes, when an update is available.
    pub fn release_summary(&self) -> Option<(String, String, String)> {
        let installed = self.snap.as_ref()?.firmware.unwrap_or(0);
        match &self.fw_release {
            Some(Ok(r)) if r.version > installed => {
                let have = if installed > 0 { firmware::version_text(installed) } else { "v1.0.0 or older".into() };
                Some((r.tag.clone(), have, r.notes.clone()))
            }
            _ => None,
        }
    }

    pub(super) fn send(&self, job: Job) {
        if let Some(tx) = &self.jobs {
            let _ = tx.send(job);
        }
    }
}

/// The simulated keyboard for `--demo`.
pub fn demo_driver() -> Arc<dyn Driver> {
    let def = Definition::parse(definition::BUNDLED[0]).ok();
    let mut d = QmkDriver::new(0xFEED, 0x0620, "demo".into(), "SK620".into(), "Cooler Master".into(), def);
    d.demo = true;
    Arc::new(d)
}

fn qmk_driver(d: &DeviceEntry) -> Option<&QmkDriver> {
    d.driver.as_qmk()
}

impl App {
    // -----------------------------------------------------------------------------------------
    // Connection

    /// Called after each detection pass for a QMK keyboard: starts or stops its worker.
    pub(super) fn qmk_connection_changed(&mut self, i: usize, ctx: &egui::Context) {
        let connected = self.devices[i].connected == Some(true);
        let access = self.devices[i].needs_access;
        let screenshot = !self.live;
        let driver = self.devices[i].driver.clone();
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        if q.fw_busy.is_some() {
            return;
        }
        if !connected || access {
            q.jobs = None;
            q.loading = false;
            return;
        }
        if q.jobs.is_some() {
            return;
        }
        let Some(qd) = driver.as_qmk() else { return };
        let connect: qmk::Connect = if qd.demo {
            let kb = std::sync::Arc::new(std::sync::Mutex::new(qmk::demo::fake_sk620()));
            Box::new(move || Ok(Box::new(SharedFake(kb.clone())) as Box<dyn qmk::via::Transport>))
        } else {
            // looked up by the worker, not here: on Windows listing HID devices can take a while
            let d = driver.clone();
            qmk::connect_driver(move || d.as_qmk().and_then(|q| q.find()))
        };
        if screenshot && !qd.demo {
            return;
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let jobs = qmk::spawn_worker(connect, move |e| {
            let _ = tx.send(Msg::Qmk(i, e));
            ctx.request_repaint();
        });
        let _ = jobs.send(Job::Load(qd.definition()));
        q.jobs = Some(jobs);
        q.loading = true;
        q.error = None;
    }

    pub(super) fn qmk_event(&mut self, i: usize, e: Event) {
        let name = self.devices[i].driver.info().name.clone();
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        match e {
            Event::Loaded(Ok(s)) => {
                q.loading = false;
                q.error = None;
                let restarted = q.fw_replug.take().map(|r| (r.what, s.firmware.filter(|f| *f != 0)));
                q.macro_edit = s.macros.clone();
                q.macro_dirty = false;
                q.layer = q.layer.min(s.layers.saturating_sub(1));
                q.snap = Some(s);
                if !self.live && q.key.is_none() && self.page != "keys-none" {
                    q.key = Some((2, 1));
                }
                if self.page == "colour" {
                    // checks: an effect that uses the colour (RGB Matrix "Solid colour")
                    if let Some(s) = q.snap.as_mut() {
                        s.values.insert((3, 2), vec![1]);
                        s.values.insert((3, 4), vec![150, 200]);
                    }
                }
                if let Some((what, running)) = restarted {
                    // the update has started: say so, and look at the releases again
                    let running = running.map(firmware::version_text).unwrap_or(what);
                    self.set_status(format!("{name} restarted with firmware {running}."), true);
                    self.firmware_check(i, true);
                }
                let Some(q) = self.devices[i].qmk.as_mut() else {
                    return;
                };
                if let Some((b, old_defaults)) = q.pending_restore.take() {
                    let def = qmk_driver(&self.devices[i]).and_then(|d| d.definition());
                    let q = self.devices[i].qmk.as_mut().unwrap();
                    if let (Some(def), Some(snap)) = (def, q.snap.as_ref()) {
                        let b = match &old_defaults {
                            Some(old) => qmk::changes_only(&b, old, &snap.keymap, &def),
                            None => b,
                        };
                        match qmk::restore_job(&def, snap, &b) {
                            Ok(job) => {
                                q.send(job);
                                q.send(Job::Load(Some(def)));
                                self.set_status("Putting your keymap, macros and lighting back".into(), true);
                            }
                            Err(e) => self.set_status(format!("Couldn't put your settings back: {e}"), false),
                        }
                    }
                    return;
                }
                if !self.status.contains("restarted with firmware") {
                    self.set_status(format!("Read the keymap and settings from {name}."), true);
                }
                self.firmware_check(i, false);
            }
            Event::Loaded(Err(e)) => {
                q.loading = false;
                q.fw_replug = None; // it's back, even if it can't be read
                q.error = Some(e.clone());
                q.jobs = None;
                self.set_status(e, false);
                // firmware without VIA can still be updated to one with it
                self.firmware_check(i, false);
            }
            Event::Done(Ok(m)) => self.set_status(m, true),
            Event::Done(Err(e)) => {
                self.set_status(e, false);
                // read everything again so the window shows what the keyboard really has
                let def = qmk_driver(&self.devices[i]).and_then(|d| d.definition());
                if let Some(q) = self.devices[i].qmk.as_mut() {
                    q.send(Job::Load(def));
                }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Firmware updates

    pub(super) fn firmware_source(&self, i: usize) -> Option<&'static firmware::Source> {
        let info = self.devices[i].driver.info();
        firmware::source_for(info.vendor_id, info.product_id)
    }

    /// Looks up the newest release once per run (or again when `force`).
    pub(super) fn firmware_check(&mut self, i: usize, force: bool) {
        let Some(src) = self.firmware_source(i) else {
            return;
        };
        let demo = qmk_driver(&self.devices[i]).is_some_and(|d| d.demo);
        let screenshot = !self.live;
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        if (q.fw_checked && !force) || q.fw_checking {
            return;
        }
        q.fw_checked = true;
        if screenshot || demo {
            // no network in checks: pretend a newer release exists
            q.fw_release = Some(Ok(Release {
                tag: "v1.0.1".into(),
                version: 0x010001,
                download_url: String::new(),
                sha256: None,
                page_url: format!("https://github.com/{}/releases", src.repo),
                notes: "## Changes in 1.0.1\n- Fn+. is volume down and Fn+? volume up (Fn+, stays mute).\n- Caps Lock lights the Caps Lock key.\n- TidyPeripherals can see the firmware version.".into(),
            }));
            match self.page.as_str() {
                "fw-update" => self.fw_popup = Some(i),
                "flashing" => {
                    if let Some(q) = self.devices[i].qmk.as_mut() {
                        q.fw_busy = Some(("Writing the firmware".into(), 0.42));
                    }
                }
                "fw-replug" => {
                    if let Some(q) = self.devices[i].qmk.as_mut() {
                        q.fw_replug = Some(Replug { what: "v1.0.1".into(), update_mode: false, hidden: false });
                    }
                }
                _ => {}
            }
            return;
        }
        q.fw_checking = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Firmware(i, FwMsg::Latest(firmware::latest(src))));
        });
    }

    pub(super) fn firmware_msg(&mut self, i: usize, m: FwMsg) {
        let info = self.devices[i].driver.info().clone();
        let name = info.name.clone();
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        match m {
            FwMsg::Latest(r) => {
                q.fw_checking = false;
                let installed = q.snap.as_ref().and_then(|s| s.firmware).unwrap_or(0);
                if let Ok(rel) = &r {
                    if rel.version > installed {
                        let text = format!("Firmware {} is available for your {}.", rel.tag, name);
                        q.fw_release = Some(r);
                        self.set_status(text, true);
                        if self.fw_popup.is_none() {
                            self.fw_popup = Some(i);
                        }
                        return;
                    }
                }
                q.fw_release = Some(r);
            }
            FwMsg::Defaults(d) => {
                if let Some((_, slot)) = q.pending_restore.as_mut() {
                    *slot = Some(d);
                }
            }
            FwMsg::Progress(stage, f) => {
                q.fw_busy = Some((stage.clone(), f));
                self.status = format!("Updating firmware: {stage} {}%", (f * 100.0) as u32);
            }
            FwMsg::Done(r) => {
                q.fw_busy = None;
                q.jobs = None;
                q.snap = None;
                q.loading = true;
                if r.is_err() {
                    q.pending_restore = None;
                }
                let replug = r.is_ok() && firmware::source_for(info.vendor_id, info.product_id).is_some_and(|s| s.needs_replug());
                if replug {
                    let what = q.fw_installing.take().unwrap_or_default();
                    q.fw_replug = Some(Replug { what, update_mode: true, hidden: false });
                }
                self.last_detect = None; // look for the restarted keyboard now
                match r {
                    Ok(m) => self.set_status(m, true),
                    Err(e) => self.set_status(format!("Firmware update failed: {e}"), false),
                }
            }
            FwMsg::UpdateMode(on) => {
                if let Some(r) = q.fw_replug.as_mut() {
                    r.update_mode = on;
                }
            }
        }
    }

    /// "Update now" from the popup.
    pub(super) fn firmware_update_now(&mut self, i: usize) {
        let demo = qmk_driver(&self.devices[i]).is_some_and(|d| d.demo);
        if demo || !self.live {
            self.set_status("The simulated keyboard can't be updated.".into(), false);
            return;
        }
        self.start_update(i, None);
    }

    /// Starts an update from a release (`None` path) or a .bin file.
    pub(super) fn start_update(&mut self, i: usize, file: Option<std::path::PathBuf>) {
        let Some(src) = self.firmware_source(i) else {
            return;
        };
        let def = qmk_driver(&self.devices[i]).and_then(|d| d.definition());
        let driver = self.devices[i].driver.clone();
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        let release = q.fw_release.as_ref().and_then(|r| r.as_ref().ok()).cloned();
        if file.is_none() && release.is_none() {
            return;
        }
        q.fw_installing = Some(match (&file, &release) {
            (Some(p), _) => p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            (None, Some(r)) => r.tag.clone(),
            _ => String::new(),
        });
        q.pending_restore = match (&def, &q.snap, q.fw_discard) {
            (Some(d), Some(s), false) => Some((qmk::backup(d, s), None)),
            _ => None,
        };
        let shape = match (&def, &q.snap, q.fw_discard) {
            (Some(d), Some(s), false) => Some((s.layers, d.rows, d.cols)),
            _ => None,
        };
        q.fw_busy = Some(("Starting".into(), 0.0));
        q.jobs = None; // the worker lets go of the keyboard
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let report = |stage: &str, f: f32| {
                let _ = tx.send(Msg::Firmware(i, FwMsg::Progress(stage.to_string(), f)));
            };
            let result = (|| {
                // the file first: nothing on the keyboard changes until it has checked out
                let (image, what) = match &file {
                    Some(p) => (std::fs::read(p).map_err(|e| e.to_string())?, p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
                    None => {
                        let r = release.as_ref().unwrap();
                        report("Downloading", 0.0);
                        (firmware::download(r)?, r.tag.clone())
                    }
                };
                firmware::check_file(src, &image)?;
                if let (Some((l, r, c)), Some(raw)) = (shape, driver.as_qmk().and_then(|q| q.find())) {
                    report("Saving your settings", 0.0);
                    if let Ok(d) = qmk::read_default_keymap(&raw, l, r, c) {
                        let _ = tx.send(Msg::Firmware(i, FwMsg::Defaults(d)));
                    }
                }
                firmware::update(src, &image, &what, &report)
            })();
            let _ = tx.send(Msg::Firmware(i, FwMsg::Done(result)));
        });
    }

    /// Adds QMK keyboards that aren't listed yet.
    pub(super) fn add_discovered(&mut self, found: Vec<hid::Collection>) {
        let defs = definition::all_definitions();
        for c in found {
            let known = self.devices.iter().any(|d| d.driver.as_qmk().is_some_and(|q| !q.demo && q.matches(&c)));
            if known {
                continue;
            }
            let def = defs.iter().find(|d| (d.vendor_id, d.product_id) == (c.vendor_id, c.product_id)).cloned();
            let fw = firmware::firmware_name(c.vendor_id, c.product_id);
            let name = if c.product.is_empty() { format!("{fw} keyboard {:04X}:{:04X}", c.vendor_id, c.product_id) } else { c.product.clone() };
            let maker = if c.manufacturer.is_empty() { fw.to_string() } else { c.manufacturer.clone() };
            let driver = QmkDriver::new(c.vendor_id, c.product_id, c.serial.clone(), name, maker, def);
            let mut entry = DeviceEntry::new(Arc::new(driver));
            entry.connected = None;
            self.devices.push(entry);
            self.last_detect = None; // check it straight away
        }
    }

    pub(super) fn qmk_tabs_available(&self) -> Vec<(Tab, &'static str)> {
        let d = &self.devices[self.selected];
        let q = d.qmk.as_ref();
        let snap = q.and_then(|q| q.snap.as_ref());
        let mut v = vec![(Tab::Keys, "Keymap")];
        if snap.is_some_and(|s| !s.menus.is_empty()) {
            v.push((Tab::Lighting, "Lighting"));
        }
        if snap.is_some_and(|s| s.macro_count > 0) {
            v.push((Tab::Macros, "Macros"));
        }
        v.push((Tab::Settings, "Device"));
        v
    }

    pub(super) fn qmk_fix_tab(&mut self) {
        let tabs = self.qmk_tabs_available();
        if !tabs.iter().any(|(t, _)| *t == self.tab) {
            // in a screenshot, wait for the simulated keyboard to be read before falling back
            if !self.live && self.devices[self.selected].qmk.as_ref().is_some_and(|q| q.snap.is_none()) {
                return;
            }
            self.tab = Tab::Keys;
        }
    }

    pub(super) fn qmk_page(&mut self, ui: &mut Ui, tab: Tab) {
        let i = self.selected;
        let connected = self.devices[i].connected == Some(true);
        let def = qmk_driver(&self.devices[i]).and_then(|d| d.definition());
        if tab == Tab::Settings {
            self.qmk_settings_page(ui, def.as_deref());
            return;
        }
        let Some(q) = self.devices[i].qmk.as_ref() else { return };
        let have = q.snap.is_some();
        if !connected && !have {
            tidy_ui::note(ui, "Plug in the keyboard. Its keymap, macros and lighting are read from it.");
            return;
        }
        if let Some(e) = q.error.clone() {
            look::banner(ui, &format!("The keyboard cannot be read: {e}"), Tone::Error);
            ui.add_space(6.0);
            if self.firmware_source(i).is_some() {
                tidy_ui::note(ui, "Its firmware can be updated in the Device tab.");
            }
            if tidy_ui::button(ui, "Try again", Button::Normal).clicked() {
                if let Some(q) = self.devices[i].qmk.as_mut() {
                    q.error = None;
                }
                let ctx = ui.ctx().clone();
                self.qmk_connection_changed(i, &ctx);
            }
            return;
        }
        if q.loading && !have {
            middle(ui, ui.available_rect_before_wrap(), "Reading the keyboard");
            return;
        }
        match tab {
            Tab::Keys => self.qmk_keymap_page(ui, def),
            Tab::Lighting => self.qmk_lighting_page(ui),
            Tab::Macros => self.qmk_macros_page(ui, def.as_deref()),
            _ => {}
        }
    }

    pub(super) fn import_definition(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("VIA definition", &["json"]).set_title("Import a VIA definition").pick_file() else {
            return;
        };
        let result = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| Definition::parse(&t).map(|d| (t, d)));
        let i = self.selected;
        match result {
            Ok((text, def)) => {
                let info = self.devices[i].driver.info().clone();
                if (def.vendor_id, def.product_id) != (info.vendor_id, info.product_id) {
                    self.set_status(
                        format!(
                            "That definition is for {:04X}:{:04X}, not this keyboard ({:04X}:{:04X}).",
                            def.vendor_id, def.product_id, info.vendor_id, info.product_id
                        ),
                        false,
                    );
                    return;
                }
                if let Err(e) = crate::store::import_definition(&text, def.vendor_id, def.product_id) {
                    self.set_status(format!("Couldn't keep a copy of the definition: {e}"), false);
                }
                let name = def.name.clone();
                if let Some(qd) = self.devices[i].driver.as_qmk() {
                    qd.set_definition(def);
                }
                let def = qmk_driver(&self.devices[i]).and_then(|d| d.definition());
                if let Some(q) = self.devices[i].qmk.as_mut() {
                    q.send(Job::Load(def));
                    q.loading = true;
                }
                self.set_status(format!("Imported the definition for {name}."), true);
            }
            Err(e) => self.set_status(e, false),
        }
    }

    pub(super) fn save_backup(&mut self) {
        let i = self.selected;
        let Some(def) = qmk_driver(&self.devices[i]).and_then(|d| d.definition()) else {
            return;
        };
        let Some(snap) = self.devices[i].qmk.as_ref().and_then(|q| q.snap.clone()) else {
            return;
        };
        let name = format!("{}.layout.json", def.name.replace(['/', '\\', ':'], "-"));
        let Some(path) = rfd::FileDialog::new().add_filter("Keyboard layout", &["json"]).set_file_name(&name).save_file() else {
            return;
        };
        let text = serde_json::to_string_pretty(&qmk::backup(&def, &snap)).unwrap_or_default();
        match std::fs::write(&path, text) {
            Ok(()) => self.set_status(format!("Saved to {}.", path.display()), true),
            Err(e) => self.set_status(format!("Couldn't save: {e}"), false),
        }
    }

    pub(super) fn load_backup(&mut self) {
        let i = self.selected;
        let Some(def) = qmk_driver(&self.devices[i]).and_then(|d| d.definition()) else {
            return;
        };
        let Some(snap) = self.devices[i].qmk.as_ref().and_then(|q| q.snap.clone()) else {
            return;
        };
        let Some(path) = rfd::FileDialog::new().add_filter("Keyboard layout", &["json"]).pick_file() else {
            return;
        };
        let job = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<qmk::Backup>(&t).map_err(|e| format!("Not a layout file: {e}")))
            .and_then(|b| qmk::restore_job(&def, &snap, &b));
        match job {
            Ok(job) => {
                if let Some(q) = self.devices[i].qmk.as_mut() {
                    q.send(job);
                    q.send(Job::Load(Some(def)));
                    q.loading = true;
                }
                self.set_status("Putting the backup back".into(), true);
            }
            Err(e) => self.set_status(e, false),
        }
    }
}

/// Keyboards whose firmware restarts into the bootloader on a raw HID message of its own (VIA
/// protocol 12 firmware no longer has a bootloader command).
pub(super) fn bootloader_fallback(vid: u16, pid: u16) -> Option<Vec<u8>> {
    match (vid, pid) {
        // Cooler Master SK620 (github.com/clawntl/qmk-sk620): the message its flasher sends
        (0xFEED, 0x0620) => Some(b"\x5bSK620-BOOTLOADER".to_vec()),
        _ => None,
    }
}

/// The demo keyboard, shared between connections.
struct SharedFake(std::sync::Arc<std::sync::Mutex<qmk::via::FakeKeyboard>>);

impl qmk::via::Transport for SharedFake {
    fn exchange(&mut self, m: &[u8; qmk::via::MSG_LEN]) -> Result<[u8; qmk::via::MSG_LEN], String> {
        self.0.lock().map_err(|_| "demo keyboard broke".to_string())?.exchange(m)
    }
}
