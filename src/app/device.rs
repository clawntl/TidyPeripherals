//! The Device tab: what the device is, its firmware, backups, and what cannot be undone. Also the questions
//! that come over the window.

use eframe::egui::{self, vec2, Ui};
use tidy_ui::{Button, Theme};

use super::home::{battery_text, firmware_progress};
use super::pages::Replug;
use super::{App, Tab, View};
use crate::look::{self, Tone};
use crate::qmk::definition::Definition;
use crate::qmk::{firmware, Job};

/// What asks first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Danger {
    Keymap,
    Macros,
    Bootloader,
    /// An action of a monitor.
    Monitor(&'static str),
    /// A value of a setting that takes the picture away from this PC, or something else with it.
    Choose(&'static str, u16),
    /// A setting that is known from one source only, and the value to try.
    Try(&'static str, u16),
}

impl Danger {
    fn texts(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Danger::Keymap => {
                ("Reset the keymap?", "Every layer goes back to what the firmware comes with. Your own keys are gone, unless you have a backup.", "Reset the keymap")
            }
            Danger::Macros => ("Clear all macros?", "What they type is gone, unless you have a backup.", "Clear the macros"),
            Danger::Bootloader => (
                "Restart into the bootloader?",
                "The keyboard stops typing until it gets new firmware or is plugged in again. That is for flashing it with another program.",
                "Restart it",
            ),
            Danger::Monitor("power") => ("Turn the monitor off?", "Its own power button turns it on again.", "Turn it off"),
            Danger::Monitor("reset-colours") => ("Reset the colours?", "They go back to how the monitor came.", "Reset the colours"),
            Danger::Monitor("reset-mode") => {
                ("Reset this picture mode?", "Its own settings go back to how the monitor came. The other modes stay as they are.", "Reset it")
            }
            Danger::Monitor("clean") => {
                ("Clean the pixels?", "The screen stays dark for about 6 minutes. Leave the monitor switched on until the picture is back.", "Clean them")
            }
            Danger::Monitor(_) => ("Reset the monitor?", "Every setting goes back to how the monitor came, also those that are only in its own menu.", "Reset it"),
            Danger::Try(..) => {
                ("Try this setting?", "It is known from one source only. It is changed once and read back, and then you say whether the monitor did it.", "Try it")
            }
            Danger::Choose("kvm", _) => ("Switch the KVM?", "What is plugged into the monitor goes to another computer. The picture can go with it.", "Switch"),
            Danger::Choose("boost", _) => (
                "Change the frame rate boost?",
                "The screen goes dark for some seconds and comes back with another resolution. Windows that are open can end up elsewhere.",
                "Change it",
            ),
            Danger::Choose("windows", _) => (
                "Show two inputs at once?",
                "The picture of this PC gets smaller, or goes away if another input is the main one. The monitor's own buttons bring it back.",
                "Show both",
            ),
            Danger::Choose(..) => ("Switch to another input?", "The picture of this PC goes away. The monitor's own buttons bring it back.", "Switch"),
        }
    }
}

impl App {
    /// The picture of the device, with what is known about it next to it.
    pub(super) fn about(&mut self, ui: &mut Ui, facts: &[(&str, String)]) {
        let i = self.selected;
        let info = self.device().driver.info().clone();
        let what = format!("{}, {}", info.maker, self.kind_text(i));
        tidy_ui::card(ui, None, |ui| {
            ui.add_space(8.0);
            let area = ui.available_rect_before_wrap();
            let picture = area.with_max_x(area.left() + (area.width() * 0.4).min(330.0)).with_max_y(area.top() + 150.0);
            self.device_art(ui, i, picture.shrink(4.0), true);
            let mut text = ui.new_child(egui::UiBuilder::new().max_rect(area.with_min_x(picture.right() + 20.0)));
            tidy_ui::title(&mut text, &info.name);
            tidy_ui::note(&mut text, &what);
            text.add_space(6.0);
            let tiles: Vec<look::Tile> = facts
                .iter()
                .map(|(name, text_)| look::Tile { name: name.to_string(), text: text_.clone(), alarm: false, trend: None, ink: Theme::of(ui.ctx()).text })
                .collect();
            for line in tiles.chunks(3) {
                look::tiles(&mut text, line);
            }
            let bottom = text.min_rect().bottom().max(picture.bottom());
            ui.advance_cursor_after_rect(area.with_max_y(bottom));
            ui.add_space(8.0);
        });
    }

    /// The Device tab of devices without QMK.
    pub(super) fn facts_page(&mut self, ui: &mut Ui) {
        let d = self.device();
        let info = d.driver.info();
        let connected = d.connected == Some(true);
        let mouse = d.driver.capabilities().mouse;
        let mut facts = vec![("USB id", format!("{:04X}:{:04X}", info.vendor_id, info.product_id))];
        let wired = d.mouse_status.wired;
        facts.push((
            "Connection",
            match (connected, mouse) {
                (false, _) if d.receiver_only => "Receiver only",
                (false, _) => "Not plugged in",
                (true, true) if !wired => "Receiver",
                (true, true) => "Cable",
                (true, false) => "USB",
            }
            .into(),
        ));
        if let Some((battery, _)) = battery_text(&d.mouse_status).filter(|_| mouse) {
            facts.push(("Battery", battery.trim_start_matches("Battery ").into()));
        }
        if let Some(f) = &d.mouse_status.firmware {
            facts.push(("Firmware", f.clone()));
        }
        look::scroll(ui, "facts", |ui| self.about(ui, &facts));
    }

    pub(super) fn qmk_settings_page(&mut self, ui: &mut Ui, def: Option<&Definition>) {
        look::scroll(ui, "device", |ui| {
            let i = self.selected;
            let info = self.device().driver.info().clone();
            let mut facts = vec![("USB id", format!("{:04X}:{:04X}", info.vendor_id, info.product_id))];
            let known = self.firmware_source(i).is_some();
            if let Some(s) = self.device().qmk.as_ref().and_then(|q| q.snap.as_ref()) {
                let version = s.firmware.filter(|f| *f != 0).map(firmware::version_text);
                if known || version.is_some() {
                    facts.push(("Firmware", version.unwrap_or_else(|| "1.0.0 or older".into())));
                }
                facts.push(("VIA protocol", s.protocol.to_string()));
                facts.push(("Layers", s.layers.to_string()));
                facts.push(("Macros", s.macro_count.to_string()));
                facts.push(("Space for macros", format!("{} bytes", s.macro_size)));
            }
            self.about(ui, &facts);
            if known {
                self.firmware_card(ui);
            }
            self.files_card(ui, def);
            self.layout_card(ui, def);
            self.reset_card(ui);
        });
    }

    fn files_card(&mut self, ui: &mut Ui, def: Option<&Definition>) {
        let d = self.device();
        // not while its firmware is written
        let ready = d.connected == Some(true) && def.is_some() && d.qmk.as_ref().is_some_and(|q| q.snap.is_some() && !q.flashing());
        let (mut save, mut load, mut import) = (false, false, false);
        tidy_ui::card(ui, Some("Files"), |ui| {
            tidy_ui::row(ui, "Backup", "Keymap, macros and lighting; VIA can read it too", |ui| {
                load = tidy_ui::button_enabled(ui, ready, "Load\u{2026}", Button::Normal).clicked();
                save = tidy_ui::button_enabled(ui, ready, "Save\u{2026}", Button::Normal).clicked();
            });
            tidy_ui::rule(ui);
            let hint = def.map_or("None yet: the keymap needs one".to_string(), |d| d.name.clone());
            tidy_ui::row(ui, "VIA definition", &hint, |ui| {
                import = tidy_ui::button(ui, if def.is_some() { "Replace\u{2026}" } else { "Import\u{2026}" }, Button::Normal).clicked();
            });
        });
        if save {
            self.save_backup();
        }
        if load {
            self.load_backup();
        }
        if import {
            self.import_definition();
        }
    }

    /// Which keys the keyboard has, where its board allows more than one.
    fn layout_card(&mut self, ui: &mut Ui, def: Option<&Definition>) {
        let i = self.selected;
        let Some(q) = self.devices[i].qmk.as_mut() else { return };
        let (Some(def), Some(snap)) = (def, q.snap.as_mut()) else { return };
        if def.options.is_empty() {
            return;
        }
        let mut choices = def.unpack_options(snap.layout_options);
        let before = choices.clone();
        tidy_ui::card(ui, Some("Keys your keyboard has"), |ui| {
            for (n, o) in def.options.iter().enumerate() {
                if n > 0 {
                    tidy_ui::rule(ui);
                }
                tidy_ui::row(ui, &o.label, "", |ui| {
                    if o.choices.is_empty() {
                        let mut on = choices[n] == 1;
                        tidy_ui::switch(ui, &o.label, &mut on);
                        choices[n] = on as usize;
                    } else {
                        let all: Vec<tidy_ui::Choice<usize>> = o.choices.iter().enumerate().map(|(c, name)| tidy_ui::Choice::new(c, name)).collect();
                        look::long_choice(ui, &o.label, &mut choices[n], &all, 200.0);
                    }
                });
            }
        });
        if choices != before {
            let v = def.pack_options(&choices);
            snap.layout_options = v;
            q.send(Job::LayoutOptions(v));
        }
    }

    fn reset_card(&mut self, ui: &mut Ui) {
        let d = self.device();
        let connected = d.connected == Some(true) && !d.qmk.as_ref().is_some_and(|q| q.flashing());
        let macros = d.qmk.as_ref().and_then(|q| q.snap.as_ref()).is_some_and(|s| s.macro_count > 0);
        let mut ask = None;
        tidy_ui::card(ui, Some("Reset"), |ui| {
            tidy_ui::row(ui, "Keymap", "Back to what the firmware comes with", |ui| {
                if tidy_ui::button_enabled(ui, connected, "Reset\u{2026}", Button::Normal).clicked() {
                    ask = Some(Danger::Keymap);
                }
            });
            if macros {
                tidy_ui::rule(ui);
                tidy_ui::row(ui, "Macros", "", |ui| {
                    if tidy_ui::button_enabled(ui, connected, "Clear\u{2026}", Button::Normal).clicked() {
                        ask = Some(Danger::Macros);
                    }
                });
            }
            tidy_ui::rule(ui);
            tidy_ui::row(ui, "Bootloader", "To flash it with another program", |ui| {
                if tidy_ui::button_enabled(ui, connected, "Restart into it\u{2026}", Button::Normal).clicked() {
                    ask = Some(Danger::Bootloader);
                }
            });
        });
        self.confirm = ask.or(self.confirm);
    }

    // -----------------------------------------------------------------------------------------
    // Firmware

    fn firmware_card(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let Some(source) = self.firmware_source(i) else {
            return;
        };
        let connected = self.device().connected == Some(true);
        let demo = self.device().driver.as_qmk().is_some_and(|d| d.demo);
        let (mut install, mut file, mut recheck, mut page) = (false, false, false, None);
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        tidy_ui::card(ui, Some("Firmware"), |ui| {
            if let Some(r) = &mut q.fw_replug {
                ui.add_space(6.0);
                look::strong(ui, "Unplug the keyboard and plug it back in");
                tidy_ui::note(ui, &replug_reason(r));
                ui.add_space(6.0);
                replug_steps(ui, r.update_mode, connected);
                if r.hidden && tidy_ui::button(ui, "Show the steps again", Button::Normal).clicked() {
                    r.hidden = false;
                }
                ui.add_space(6.0);
                return;
            }
            if let Some((stage, done)) = &q.fw_busy {
                firmware_progress(ui, stage, *done);
                return;
            }
            // what the keyboard runs, once it has been read
            let read = q.snap.as_ref().map(|s| s.firmware.unwrap_or(0));
            let installed = read.unwrap_or(0);
            let have = if installed > 0 { firmware::version_text(installed) } else { "v1.0.0 or older".into() };
            let release = q.fw_release.as_ref().and_then(|r| r.as_ref().ok()).cloned();
            // nothing to compare until the keyboard has been read
            let newer = read.is_some() && release.as_ref().is_some_and(|r| r.version > installed);
            let (name, hint) = match (&q.fw_release, &release) {
                _ if read.is_none() && !connected => ("Plug in the keyboard to see its version".to_string(), String::new()),
                _ if read.is_none() => ("Reading the keyboard".into(), String::new()),
                _ if q.fw_checking => ("Looking for a new version".into(), format!("The keyboard has {have}")),
                (_, Some(r)) if newer => (format!("{} is available", r.tag), format!("The keyboard has {have}")),
                (_, Some(_)) => ("Up to date".into(), format!("The keyboard has {have}")),
                (Some(Err(e)), _) => ("Could not look for a new version".into(), e.clone()),
                (None, _) => (format!("The keyboard has {have}"), String::new()),
                _ => (String::new(), String::new()),
            };
            tidy_ui::row(ui, &name, &hint, |ui| {
                if newer {
                    let update = tidy_ui::button_enabled(ui, connected && !demo, "Update", Button::Primary);
                    install = update.on_disabled_hover_text(if demo { "Not with the simulated keyboard" } else { "Plug in the keyboard to update it" }).clicked();
                    if let Some(r) = &release {
                        if tidy_ui::button(ui, "What is new", Button::Normal).clicked() {
                            page = Some(r.page_url.clone());
                        }
                    }
                } else if tidy_ui::button_enabled(ui, !q.fw_checking, "Check", Button::Normal).clicked() {
                    recheck = true;
                }
            });
            tidy_ui::rule(ui);
            let hint = "The keymap, macros and lighting go back on it after an update";
            let mut keep = !q.fw_discard;
            tidy_ui::row(ui, "Keep my settings", hint, |ui| tidy_ui::switch(ui, "Keep my settings", &mut keep));
            q.fw_discard = !keep;
            tidy_ui::rule(ui);
            tidy_ui::row(ui, "Install another one", &format!("From a .{} file, or the latest release again", source.file_types[0]), |ui| {
                file = tidy_ui::button_enabled(ui, connected && !demo, "File\u{2026}", Button::Normal).clicked();
                if release.is_some() && !newer && tidy_ui::button_enabled(ui, connected && !demo, "Latest", Button::Normal).clicked() {
                    install = true;
                }
            });
            ui.add_space(2.0);
            let more = if source.needs_replug() { " At the end, you unplug it and plug it back in." } else { "" };
            look::small(ui, &format!("It takes about 20 seconds.{more} Releases come from github.com/{}.", source.repo), Tone::Dim);
            ui.add_space(6.0);
        });
        if recheck {
            self.firmware_check(i, true);
        }
        if install {
            self.start_update(i, None);
        }
        if let Some(page) = page {
            self.browse(&page);
        }
        if file {
            if let Some(p) = rfd::FileDialog::new().add_filter("Firmware", source.file_types).set_title("Flash firmware").pick_file() {
                self.start_update(i, Some(p));
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Questions

    pub(super) fn dialogs(&mut self, ui: &mut Ui) {
        if self.replug_dialog(ui) || self.firmware_dialog(ui) {
            return;
        }
        let Some(danger) = self.confirm else {
            self.update_dialog(ui);
            return;
        };
        let (title, text, button) = danger.texts();
        let change = match danger {
            Danger::Try(id, to) => self.device().monitor.as_ref().and_then(|m| m.names_change(id, to)),
            _ => None,
        };
        let mut open = true;
        let answer = tidy_ui::dialog(ui, title, 380.0, &mut open, |ui| {
            tidy_ui::note(ui, text);
            if let Some(change) = &change {
                look::text(ui, change, Tone::Plain);
            }
            answers(ui, |ui| look::danger(ui, true, button).clicked(), "Cancel")
        });
        if !open || answer.flatten().is_some() {
            self.confirm = None;
        }
        if answer.flatten() == Some(true) {
            self.reset(danger);
        }
    }

    fn reset(&mut self, danger: Danger) {
        let i = self.selected;
        let info = self.device().driver.info().clone();
        let def = self.device().driver.as_qmk().and_then(|d| d.definition());
        if let Some(m) = self.devices[i].monitor.as_mut() {
            match danger {
                Danger::Monitor(id) => m.act(id),
                Danger::Choose(id, value) => m.set(id, value),
                Danger::Try(id, value) => m.try_out(id, value),
                _ => {}
            }
            return;
        }
        let Some(q) = self.devices[i].qmk.as_mut() else { return };
        match danger {
            Danger::Keymap => q.send(Job::ResetKeymap(def)),
            Danger::Macros => {
                q.send(Job::ResetMacros);
                q.macro_edit.iter_mut().for_each(String::clear);
                if let Some(s) = q.snap.as_mut() {
                    s.macros.iter_mut().for_each(String::clear);
                }
            }
            Danger::Bootloader => q.send(Job::Bootloader(super::pages::bootloader_fallback(info.vendor_id, info.product_id))),
            Danger::Monitor(_) | Danger::Choose(..) | Danger::Try(..) => {}
        }
    }

    /// The steps after an update that needs the keyboard plugged in again. True while they are shown.
    fn replug_dialog(&mut self, ui: &mut Ui) -> bool {
        let shown = |d: &super::DeviceEntry| d.qmk.as_ref().is_some_and(|q| q.fw_replug.as_ref().is_some_and(|r| !r.hidden));
        let Some(d) = self.devices.iter_mut().find(|d| shown(d)) else { return false };
        let title = format!("Unplug your {} and plug it back in", d.driver.info().name);
        let connected = d.connected == Some(true);
        let Some(r) = d.qmk.as_mut().and_then(|q| q.fw_replug.as_mut()) else { return false };
        let mut open = true;
        let hide = tidy_ui::dialog(ui, &title, 420.0, &mut open, |ui| {
            tidy_ui::note(ui, &replug_reason(r));
            ui.add_space(8.0);
            replug_steps(ui, r.update_mode, connected);
            ui.add_space(6.0);
            look::small(ui, "This closes by itself once the keyboard is back.", Tone::Dim);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| tidy_ui::button(ui, "Hide", Button::Normal).clicked()).inner
        });
        r.hidden = !open || hide == Some(true);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        true
    }

    /// Offers new firmware. True while it is shown.
    fn firmware_dialog(&mut self, ui: &mut Ui) -> bool {
        let Some(i) = self.fw_popup else { return false };
        let name = self.devices[i].driver.info().name.clone();
        let Some((tag, installed, notes)) = self.devices[i].qmk.as_ref().and_then(|q| q.release_summary()) else {
            self.fw_popup = None;
            return false;
        };
        let mut open = true;
        let answer = tidy_ui::dialog(ui, &format!("New firmware for your {name}"), 440.0, &mut open, |ui| {
            tidy_ui::note(ui, &format!("{tag} is available; the keyboard has {installed}."));
            release_notes(ui, &notes);
            look::small(ui, "It takes about 20 seconds. Your keymap, macros and lighting are saved first and put back afterwards.", Tone::Dim);
            answers(ui, |ui| tidy_ui::button(ui, &format!("Update to {tag}"), Button::Primary).clicked(), "Later")
        });
        if !open || answer.flatten().is_some() {
            self.fw_popup = None;
        }
        if answer.flatten() == Some(true) {
            self.selected = i;
            self.view = View::Device;
            self.tab = Tab::Settings;
            self.firmware_update_now(i);
        }
        true
    }
}

/// The buttons of a question, at the right. True for the first one, false for `no`.
fn answers(ui: &mut Ui, yes: impl FnOnce(&mut Ui) -> bool, no: &str) -> Option<bool> {
    ui.add_space(10.0);
    let row = vec2(ui.available_width(), tidy_ui::size::CONTROL);
    ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let yes = yes(ui);
        let no = tidy_ui::button(ui, no, Button::Normal).clicked();
        (yes || no).then_some(yes)
    })
    .inner
}

fn replug_reason(r: &Replug) -> String {
    format!("{} is written and checked. The keyboard does not restart by itself, so it has to be plugged in again to start the new firmware.", r.what)
}

/// Three steps with the current one marked: unplug, plug back in, starting.
fn replug_steps(ui: &mut Ui, update_mode: bool, connected: bool) {
    let t = Theme::of(ui.ctx());
    let step = match (update_mode, connected) {
        (true, _) => 0,
        (_, false) => 1,
        _ => 2,
    };
    for (n, text) in ["Unplug the keyboard", "Plug it back in", "It starts the new firmware, and its settings are read"].into_iter().enumerate() {
        ui.horizontal(|ui| {
            ui.set_min_height(24.0);
            ui.add_space(4.0);
            look::small_dot(ui, (n <= step).then_some(if n < step { t.good } else { t.warning }));
            if n == step {
                look::strong(ui, text);
                ui.add(egui::Spinner::new().size(13.0).color(t.dim));
            } else {
                look::text(ui, text, Tone::Dim);
            }
        });
    }
}

/// The first lines of a release's notes, as plain text.
fn release_notes(ui: &mut Ui, notes: &str) {
    let lines: Vec<(bool, String)> = notes
        .lines()
        .map(|l| l.replace("**", "").replace('`', "").trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('|') && !l.starts_with("---"))
        .map(|l| match l.strip_prefix('#') {
            Some(h) => (true, h.trim_start_matches('#').trim().to_string()),
            None => (false, l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")).unwrap_or(&l).to_string()),
        })
        .take(10)
        .collect();
    if lines.is_empty() {
        return;
    }
    let t = Theme::of(ui.ctx());
    ui.add_space(6.0);
    egui::Frame::NONE.fill(t.groove).corner_radius(tidy_ui::size::GROOVE_RADIUS).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
            for (heading, line) in lines {
                if heading {
                    look::strong(ui, &line);
                } else {
                    look::text(ui, &line, Tone::Plain);
                }
            }
        });
    });
    ui.add_space(6.0);
}
