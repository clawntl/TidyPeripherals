//! Device: what is known about the monitor, its reset, and help with settings this app does not know yet.

use eframe::egui::Ui;
use tidy_ui::Button;

use super::{App, MonitorState, Tab, Watch};
use crate::look::{self, Tone};
use crate::monitor::Job;

impl App {
    pub(super) fn monitor_device_page(&mut self, ui: &mut Ui, m: &mut MonitorState) {
        let mut facts = vec![("Connection", if m.connector.is_empty() { "Not known".to_string() } else { m.connector.clone() })];
        if let Some(snap) = &m.snap {
            if let Some(version) = &snap.model.firmware {
                facts.push(("Firmware", version.clone()));
            }
            if let Some(hours) = snap.value("hours") {
                facts.push(("Used", format!("{hours} h")));
            }
            facts.push(("Settings", snap.model.features.len().to_string()));
        }
        look::scroll(ui, "device", |ui| {
            self.about(ui, &facts);
            if m.snap.is_none() {
                return;
            }
            for c in m.on(Tab::Settings).filter(|c| c.title != "Facts").collect::<Vec<_>>() {
                tidy_ui::card(ui, Some(c.title), |ui| m.settings(ui, c.ids));
            }
            m.report_card(ui);
        });
    }
}

impl MonitorState {
    fn report_card(&mut self, ui: &mut Ui) {
        let busy = self.loading || self.reporting || matches!(self.watch, Watch::Reading | Watch::Comparing);
        let mut job = None;
        let asked = self.snap.as_ref().is_some_and(|s| s.model.wants_report());
        tidy_ui::card(ui, Some("Is a setting missing?"), |ui| {
            if asked {
                look::text(ui, "Only the standard settings of this monitor are known yet. A report from you would help to add the others.", Tone::Plain);
                ui.add_space(6.0);
            }
            tidy_ui::row(ui, "Copy report", "What the monitor can do and how it is set, without its serial number", |ui| {
                if tidy_ui::button_enabled(ui, !busy, if self.reporting { "Reading" } else { "Copy" }, Button::Normal).clicked() {
                    self.reporting = true;
                    job = Some(Job::Report);
                }
            });
            tidy_ui::rule(ui);
            let (hint, button) = match &self.watch {
                Watch::Reading => ("Reading every setting", "Reading"),
                Watch::Waiting => ("Now change one setting with the monitor's own buttons, then compare", "Compare"),
                Watch::Comparing => ("Reading every setting again", "Reading"),
                Watch::Off | Watch::Done(_) => ("Shows which code a setting in the monitor's menu uses. It only reads", "Start"),
            };
            tidy_ui::row(ui, "Watch for changes", hint, |ui| {
                let waiting = matches!(self.watch, Watch::Waiting);
                if tidy_ui::button_enabled(ui, !busy, button, if waiting { Button::Primary } else { Button::Normal }).clicked() {
                    self.watch = if waiting { Watch::Comparing } else { Watch::Reading };
                    job = Some(if waiting { Job::WatchEnd } else { Job::WatchStart });
                } else if waiting && tidy_ui::button(ui, "Cancel", Button::Normal).clicked() {
                    self.watch = Watch::Off;
                }
            });
            self.changes(ui);
        });
        if let Some(job) = job {
            self.send(job);
        }
    }

    fn changes(&self, ui: &mut Ui) {
        let Watch::Done(result) = &self.watch else { return };
        match result {
            Err(e) => _ = look::text(ui, e, Tone::Error),
            Ok(changes) if changes.is_empty() => _ = look::text(ui, "Nothing changed. Some settings cannot be seen from the PC.", Tone::Dim),
            Ok(changes) => {
                for c in changes {
                    ui.horizontal(|ui| {
                        look::mono(ui, &format!("{:02X}  {:04X}/{:04X} \u{2192} {:04X}/{:04X}", c.code, c.was.current, c.was.max, c.is.current, c.is.max), Tone::Plain);
                        let what = if c.what.is_empty() { "Not known to this app".into() } else { c.what.join(", ") };
                        look::text(ui, &what, Tone::Dim);
                    });
                }
            }
        }
        ui.add_space(6.0);
    }
}
