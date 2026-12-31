//! Macros of a QMK keyboard: all of them at the left, the chosen one at the right.

use eframe::egui::{self, Ui};
use tidy_ui::{Button, Glyph, Row};

use super::{keys, App};
use crate::look::{self, Tone};
use crate::qmk::definition::Definition;
use crate::qmk::keycodes::{self, CustomKeycode};
use crate::qmk::{macros, Job};

impl App {
    pub(super) fn qmk_macros_page(&mut self, ui: &mut Ui, def: Option<&Definition>) {
        let custom: Vec<CustomKeycode> = def.map(|d| d.custom_keycodes.clone()).unwrap_or_default();
        let i = self.selected;
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        let Some(snap) = q.snap.as_ref() else { return };
        let count = snap.macro_count;
        let room = snap.macro_size;
        if q.macro_edit.len() < count {
            q.macro_edit.resize(count, String::new());
        }
        let used = macros::encode(&q.macro_edit, &custom).map(|b| b.len());
        let (mut left, mut right) = look::halves(ui, 270.0, 18.0);
        look::well_list(&mut left, "macros", |ui| {
            for n in 0..count {
                let text = q.macro_edit[n].replace('\n', " ");
                let row = Row { name: &format!("M{n}"), note: if text.is_empty() { "Empty" } else { &text }, selected: q.macro_sel == n, ..Row::default() };
                if tidy_ui::list_row(ui, row).clicked() {
                    q.macro_sel = n;
                }
            }
        });
        let n = q.macro_sel.min(count.saturating_sub(1));
        look::scroll(&mut right, "macro", |ui| {
            let before = q.macro_edit[n].clone();
            tidy_ui::card(ui, Some(&format!("Macro M{n}")), |ui| {
                ui.add_space(6.0);
                let (area, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 130.0), egui::Sense::hover());
                let mut field = ui.new_child(egui::UiBuilder::new().max_rect(area));
                egui::ScrollArea::vertical().id_salt(("macro", n)).auto_shrink(false).show(&mut field, |ui| look::notes(ui, &mut q.macro_edit[n], "What it types"));
                ui.add_space(4.0);
                tidy_ui::row(ui, "Add a key press", "At the end", |ui| {
                    if tidy_ui::icon_button(ui, Glyph::Plus, "Add", Button::Normal).clicked() {
                        q.macro_edit[n].push_str(&format!("{{{}}}", keycodes::name(q.macro_insert)));
                    }
                    keys::basic_choice(ui, "Key to add", &mut q.macro_insert);
                });
                tidy_ui::rule(ui);
                tidy_ui::row(ui, "Add a pause", "", |ui| {
                    if tidy_ui::icon_button(ui, Glyph::Plus, "100 ms", Button::Normal).clicked() {
                        q.macro_edit[n].push_str("{100}");
                    }
                });
            });
            if q.macro_edit[n] != before {
                q.macro_dirty = true;
                q.macro_error = None;
            }
            tidy_ui::card(ui, Some("On the keyboard"), |ui| {
                let (hint, over) = match &used {
                    Ok(u) => (format!("{u} of {room} bytes used"), *u > room),
                    Err(_) => (String::new(), true),
                };
                tidy_ui::row(ui, "All macros", &hint, |ui| {
                    if tidy_ui::button_enabled(ui, q.macro_dirty && !over, "Save", Button::Primary).clicked() {
                        match macros::encode(&q.macro_edit, &custom) {
                            Ok(buf) => {
                                q.send(Job::Macros(buf));
                                q.macro_dirty = false;
                                if let Some(s) = q.snap.as_mut() {
                                    s.macros = q.macro_edit.clone();
                                }
                            }
                            Err(e) => q.macro_error = Some(e),
                        }
                    }
                    if q.macro_dirty && tidy_ui::button(ui, "Undo changes", Button::Normal).clicked() {
                        if let Some(s) = q.snap.as_ref() {
                            q.macro_edit = s.macros.clone();
                        }
                        q.macro_dirty = false;
                        q.macro_error = None;
                    }
                });
                let problem = match &used {
                    Err(e) => Some(e.clone()),
                    Ok(u) if *u > room => Some(format!("The macros need {u} bytes; the keyboard has {room}.")),
                    _ => q.macro_error.clone(),
                };
                if let Some(e) = problem {
                    look::banner(ui, &e, Tone::Error);
                    ui.add_space(6.0);
                }
            });
            tidy_ui::card(ui, Some("How to write them"), |ui| {
                ui.add_space(6.0);
                for (code, what) in [
                    ("Hello", "Text is typed as it is"),
                    ("{KC_ENT}", "Taps a key"),
                    ("{KC_LCTL,KC_C}", "Presses keys together"),
                    ("{+KC_LSFT}  {-KC_LSFT}", "Holds a key, and lets it go"),
                    ("{200}", "Waits 200 ms"),
                ] {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(180.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(180.0);
                            look::mono(ui, code, Tone::Plain);
                        });
                        look::text(ui, what, Tone::Dim);
                    });
                }
                ui.add_space(4.0);
                look::small(ui, "Give a key M0, M1 and so on in the Keymap tab to play them.", Tone::Dim);
                ui.add_space(6.0);
            });
        });
    }
}
