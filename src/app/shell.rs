//! What is around the pages: the list of devices, the status bar and the app's own settings. The same in
//! all apps that use tidy-ui.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::{self, Ui};
use tidy_ui::{Button, Glyph, Icon, Row, Status, Theme};
use tidy_update_ui::{update, Asked, Options, Updates};

use super::{App, View};
use crate::device::DeviceKind;
use crate::look::{self, Tone};
use crate::settings::{Look, Settings};
use crate::{art, store};

/// Hands the updates out of the window, to start the new version once it is closed.
pub type Restart = Rc<RefCell<Option<Updates>>>;

#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    General,
    Devices,
    Updates,
}

const PAGE: &str = "https://github.com/clawntl/TidyPeripherals";

/// `releases` is the address of a pretend GitHub, for checks.
pub fn updates(releases: Option<String>) -> Updates {
    let mut app = update::App::new("clawntl/TidyPeripherals", "tidyperipherals", env!("CARGO_PKG_VERSION"));
    if let Some(address) = releases {
        app.api = address;
    }
    Updates::new("TidyPeripherals", app)
}

pub(super) fn options(s: &Settings) -> Options {
    Options { preview: s.previews, automatic: s.update_check }
}

impl App {
    /// Looks for updates, also while the window is away.
    pub(super) fn poll_updates(&mut self, ctx: &egui::Context) {
        let mut options = options(&self.settings.value);
        options.automatic &= self.look_for_updates;
        self.updates.poll(ctx, &options);
        // An installer waits for the app to end, and without a window no page says so.
        if self.away() && *self.updates.updater().progress() == update::Progress::Quit {
            self.leave(ctx, Some(Asked::Close));
        }
    }

    /// Asks about an update, on every page. Not on top of another question.
    pub(super) fn update_dialog(&mut self, ui: &mut Ui) {
        if !self.flashing() {
            let asked = self.updates.prompt(ui, &options(&self.settings.value));
            self.leave(ui.ctx(), asked);
        }
    }

    /// Whether a keyboard is getting new firmware. The app must not end then.
    fn flashing(&self) -> bool {
        self.devices.iter().any(|d| d.qmk.as_ref().is_some_and(|q| q.flashing()))
    }

    /// Ends the app if an update needs that.
    fn leave(&mut self, ctx: &egui::Context, asked: Option<Asked>) {
        // it is asked again in the next frame
        let Some(asked) = asked.filter(|_| !self.flashing()) else { return };
        self.save_settings();
        if asked == Asked::Restart {
            let updates = std::mem::replace(&mut self.updates, updates(None));
            *self.restart.borrow_mut() = Some(updates);
        }
        #[cfg(windows)]
        {
            self.tray.leaving = true;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ctx.request_repaint();
    }

    pub(super) fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.apply_look(&ctx);
        self.backdrop.paint(ui);
        self.status_bar(ui);
        tidy_ui::sidebar(ui, |ui| self.sidebar(ui));
        tidy_ui::page(ui, |ui| {
            let key = (self.view as u8, self.selected);
            tidy_ui::appear(ui, "page", key, |ui| match self.view {
                View::Home => self.home_page(ui),
                View::Device => self.device_page(ui),
                View::Settings => self.settings_page(ui),
            });
        });
        // not for every step of a drag
        if !ctx.input(|i| i.pointer.any_down()) {
            self.save_settings();
        }
    }

    pub(super) fn save_settings(&mut self) {
        if self.live {
            self.settings.save_changes();
        }
    }

    fn apply_look(&mut self, ctx: &egui::Context) {
        let set = self.settings.value.look;
        let shown = self.look_once.filter(|(_, was)| *was == set).map_or(set, |(look, _)| look);
        let look = match shown {
            Look::System => egui::ThemePreference::System,
            Look::Light => egui::ThemePreference::Light,
            Look::Dark => egui::ThemePreference::Dark,
        };
        if ctx.options(|o| o.theme_preference) != look {
            ctx.set_theme(look);
        }
        if let Err(e) = self.backdrop.update(ctx, &self.settings.value.background, || store::picture("background")) {
            self.set_status(e, false);
        }
    }

    /// The icon of a kind of device, in the colour of its line.
    pub(super) fn kind_icon(ui: &Ui, kind: DeviceKind, chosen: bool) -> Icon {
        let t = Theme::of(ui.ctx());
        match kind {
            DeviceKind::Mouse => art::mouse_icon(ui.ctx(), if chosen { t.accent } else { t.text }),
            DeviceKind::Monitor => art::monitor::icon(ui.ctx(), if chosen { t.accent } else { t.text }),
            _ => Glyph::Keyboard.into(),
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let mut go = None;
        tidy_ui::groove(ui, |ui| {
            let row = Row { name: "Devices", icon: Some(Glyph::Grid.into()), selected: self.view == View::Home, ..Row::default() };
            if tidy_ui::list_row(ui, row).clicked() {
                go = Some(View::Home);
            }
        });
        let there = self.visible_devices();
        if !there.is_empty() {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                tidy_ui::caption(ui, "Plugged in");
            });
            tidy_ui::groove(ui, |ui| {
                for i in there {
                    let d = &self.devices[i];
                    let info = d.driver.info();
                    let selected = self.view == View::Device && self.selected == i;
                    let battery = d.mouse_status.battery.map(|b| format!("{b} %")).unwrap_or_default();
                    let news = d.needs_access || d.dirty() || d.qmk.as_ref().is_some_and(|q| q.update_available().is_some() || q.awaiting_replug());
                    let row = Row { name: &info.name, icon: Some(Self::kind_icon(ui, info.kind, selected)), note: &battery, selected, changed: news, ..Row::default() };
                    if tidy_ui::list_row(ui, row).on_hover_text(self.device_state(i).1).clicked() {
                        self.open_device(i);
                    }
                }
            });
        }
        let options = options(&self.settings.value);
        let news = self.updates.available(&options);
        let flashing = self.flashing();
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            if self.updates.reminds(&options) {
                ui.add_enabled_ui(!flashing, |ui| self.updates.reminder(ui, &options));
                ui.add_space(4.0);
            }
            tidy_ui::groove(ui, |ui| {
                let row = Row { name: "Settings", icon: Some(Glyph::Gear.into()), selected: self.view == View::Settings, changed: news, ..Row::default() };
                if tidy_ui::list_row(ui, row).clicked() {
                    go = Some(View::Settings);
                }
            });
        });
        if let Some(view) = go {
            self.view = view;
        }
    }

    fn status_bar(&self, ui: &mut Ui) {
        tidy_ui::status_bar(
            ui,
            |ui| {
                tidy_ui::status(ui, if self.status_ok { Status::Good } else { Status::Error }, &self.status);
            },
            |ui| {
                if let Some(e) = self.settings.error() {
                    tidy_ui::status(ui, Status::Error, e);
                    return;
                }
                let text = match self.visible_devices().len() {
                    0 => "No devices".to_string(),
                    1 => "1 device".to_string(),
                    n => format!("{n} devices"),
                };
                tidy_ui::status(ui, Status::Plain, &text);
            },
        );
    }

    fn settings_page(&mut self, ui: &mut Ui) {
        tidy_ui::heading(ui, "Settings", "");
        let tabs = [(Section::General, Glyph::Gear, "General"), (Section::Devices, Glyph::Grid, "Supported devices"), (Section::Updates, Glyph::Download, "Updates")];
        tidy_ui::icon_tabs(ui, &mut self.section, &tabs);
        look::scroll(ui, self.section as u8, |ui| match self.section {
            Section::General => self.general(ui),
            Section::Devices => self.supported(ui),
            Section::Updates => self.updates_page(ui),
        });
    }

    fn general(&mut self, ui: &mut Ui) {
        tidy_ui::card(ui, Some("Appearance"), |ui| {
            let hint = "System follows the light or dark mode of your desktop";
            tidy_ui::row(ui, "Theme", hint, |ui| {
                let looks = [(Look::System, "System"), (Look::Light, "Light"), (Look::Dark, "Dark")];
                if tidy_ui::segments(ui, &mut self.settings.value.look, &looks) {
                    self.look_once = None;
                }
            });
            tidy_ui::rule(ui);
            let hint = "A picture of your own can show through the panels";
            tidy_ui::row(ui, "Background", hint, |ui| {
                let mut now = self.settings.value.background.clone();
                let ways = [("plain".to_string(), "Plain"), ("picture".to_string(), "Picture")];
                let changed = tidy_ui::segments(ui, &mut now, &ways);
                let another = self.settings.value.background == "picture" && !changed && tidy_ui::button(ui, "Another\u{2026}", Button::Normal).clicked();
                if changed || another {
                    self.set_background(now);
                }
            });
        });
        if cfg!(windows) {
            tidy_ui::card(ui, Some("Windows"), |ui| self.with_windows(ui));
        }
        tidy_ui::card(ui, Some("About"), |ui| {
            tidy_ui::row(ui, "TidyPeripherals", concat!("Version ", env!("CARGO_PKG_VERSION"), ", AGPL-3.0"), |ui| {
                if tidy_ui::button(ui, "View on GitHub", Button::Normal).clicked() {
                    self.browse(PAGE);
                }
            });
        });
    }

    fn with_windows(&mut self, ui: &mut Ui) {
        let name = "Icon next to the clock";
        tidy_ui::row(ui, name, "Its menu has every connected device with its main options", |ui| tidy_ui::switch(ui, name, &mut self.settings.value.tray));
        tidy_ui::rule(ui);
        let name = "Keep running when the window is closed";
        let tray = self.settings.value.tray;
        tidy_ui::row(ui, name, if tray { "Quit is in the icon's menu" } else { "Needs the icon next to the clock" }, |ui| {
            // off is what it does without the icon
            let mut on = tray && self.settings.value.close_to_tray;
            if ui.add_enabled_ui(tray, |ui| tidy_ui::switch(ui, name, &mut on)).inner.changed() {
                self.settings.value.close_to_tray = on;
            }
        });
        tidy_ui::rule(ui);
        let name = "Start with Windows";
        tidy_ui::row(ui, name, if tray { "Without its window, only the icon" } else { "Opens the window when you sign in" }, |ui| {
            // it can be changed in Windows' own settings too
            let known = self.starts.filter(|(at, _)| at.elapsed().as_secs() < 2).map(|(_, on)| on);
            let mut on = known.unwrap_or_else(|| tidy_app::startup::is_on("TidyPeripherals"));
            if tidy_ui::switch(ui, name, &mut on).changed() && self.live {
                if let Err(e) = tidy_app::startup::set("TidyPeripherals", crate::TRAY, on) {
                    self.set_status(format!("The start with Windows is not changed: {e}"), false);
                    on = tidy_app::startup::is_on("TidyPeripherals");
                }
                self.starts = None;
            }
            if self.starts.is_none() || known.is_none() {
                self.starts = Some((std::time::Instant::now(), on));
            }
        });
    }

    fn set_background(&mut self, choice: String) {
        if choice == "picture" {
            let dialog = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp"]).set_title("Background picture");
            let Some(path) = dialog.pick_file() else { return };
            if let Err(e) = store::keep_picture("background", &path) {
                self.set_status(e, false);
                return;
            }
        }
        self.settings.value.background = choice;
        self.backdrop = Default::default();
    }

    /// Everything the app knows, plugged in or not.
    fn supported(&mut self, ui: &mut Ui) {
        tidy_ui::card(ui, None, |ui| {
            for i in 0..self.devices.len() {
                let info = self.devices[i].driver.info().clone();
                let driver = &self.devices[i].driver;
                let demo = driver.as_qmk().is_some_and(|q| q.demo) || driver.as_monitor().is_some_and(|m| m.demo.is_some());
                let usb = if info.kind == DeviceKind::Monitor { String::new() } else { format!(", USB {:04X}:{:04X}", info.vendor_id, info.product_id) };
                let hint = format!("{}, {}{usb}{}", info.maker, self.kind_text(i), if demo { ", simulated" } else { "" });
                let (tone, state) = self.device_state(i);
                self.supported_row(ui, None, Some(i), &info.name, &hint, |ui| look::chip(ui, state, if tone == Status::Good { Tone::Good } else { Tone::Dim }));
                tidy_ui::rule(ui);
            }
            self.supported_row(ui, Some(DeviceKind::Keyboard), None, "Any other QMK keyboard with VIA", "Found when it is plugged in", |_| ());
            tidy_ui::rule(ui);
            self.supported_row(ui, Some(DeviceKind::Monitor), None, "Any monitor with DDC/CI", "Found when it is connected. ASUS monitors have more settings", |_| ());
        });
        tidy_ui::note(ui, "Other QMK keyboards need their VIA definition for the keymap: import it on the keyboard's Device tab. Lighting and macros work without it.");
    }

    fn supported_row<R>(&mut self, ui: &mut Ui, any: Option<DeviceKind>, i: Option<usize>, name: &str, hint: &str, add: impl FnOnce(&mut Ui) -> R) {
        ui.horizontal(|ui| {
            let (place, _) = ui.allocate_exact_size(egui::vec2(84.0, 50.0), egui::Sense::hover());
            match i {
                Some(i) => self.device_art(ui, i, place.shrink(3.0), false),
                None if any == Some(DeviceKind::Monitor) => art::monitor::front(ui.painter(), place.shrink(3.0)),
                None => art::keyboard_art(ui.painter(), place.shrink(3.0), &art::generic_keys(), None, false),
            }
            ui.add_space(6.0);
            tidy_ui::row(ui, name, hint, add);
        });
    }

    pub(super) fn browse(&mut self, page: &str) {
        if let Err(e) = update::open_page(page) {
            self.set_status(format!("It does not open: {e}"), false);
        }
    }

    fn updates_page(&mut self, ui: &mut Ui) {
        // Installing ends the app, and that must not happen while a keyboard gets its firmware.
        if self.flashing() {
            look::banner(ui, "A keyboard is getting new firmware. Updates can be installed after that.", Tone::Warning);
            ui.disable();
        }
        let mut options = options(&self.settings.value);
        let asked = self.updates.page(ui, &mut options);
        self.settings.value.previews = options.preview;
        self.settings.value.update_check = options.automatic;
        self.leave(ui.ctx(), asked);
    }
}
