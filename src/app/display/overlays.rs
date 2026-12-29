//! Overlays: what the monitor draws over the picture by itself.

use eframe::egui::{vec2, Rect, Role, Sense, Ui, WidgetInfo};
use tidy_ui::Button;

use super::{controls, MonitorState, Tab};
use crate::art::monitor as art;
use crate::look::{self, Tone};

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    if ui.available_width() < 700.0 {
        look::scroll(ui, "overlays", |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
            m.screen(ui, rect);
            ui.add_space(8.0);
            m.overlay_settings(ui);
        });
        return;
    }
    // both parts change the monitor: the drawing only reads it
    let shown = m.overlay_state();
    tidy_ui::beside(ui, 390.0, |ui, area| draw(ui, area, &shown), |ui| m.overlay_settings(ui));
}

#[derive(Default)]
struct Shown {
    crosshair: String,
    counter: u16,
    minutes: String,
    alignment: bool,
    sniper: bool,
    /// Where they are, if the monitor says so.
    cross_at: Option<(f32, f32)>,
    counter_at: Option<(f32, f32)>,
}

fn draw(ui: &mut Ui, area: Rect, s: &Shown) {
    let on = art::Overlays {
        crosshair: if s.crosshair == "Off" { "" } else { &s.crosshair },
        counter: s.counter,
        minutes: if s.minutes == "Off" { "" } else { &s.minutes },
        alignment: s.alignment,
        sniper: s.sniper,
        cross_at: s.cross_at,
        counter_at: s.counter_at,
    };
    let picture = art::overlays(ui.painter(), area.shrink(8.0).with_max_y(area.bottom() - 34.0), &on);
    let line = Rect::from_min_size(picture.left_bottom() + vec2(0.0, 8.0), vec2(picture.width(), 20.0));
    let mut said = Vec::new();
    if !on.crosshair.is_empty() {
        said.push(format!("crosshair {}", on.crosshair.to_lowercase()));
    }
    for (there, name) in [(on.counter > 0, "frame rate"), (!on.minutes.is_empty(), "timer"), (on.alignment, "alignment lines"), (on.sniper, "sniper")] {
        if there {
            said.push(name.to_string());
        }
    }
    let said = if said.is_empty() { "nothing".into() } else { said.join(", ") };
    let response = ui.interact(picture, ui.scope_id().with("screen"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("The screen with {said} over it")));
    if s.cross_at.is_some() {
        return;
    }
    ui.scope_builder(eframe::egui::UiBuilder::new().max_rect(line), |ui| {
        ui.vertical_centered(|ui| look::small(ui, "Where they are on the monitor cannot be read", Tone::Dim));
    });
}

impl MonitorState {
    fn overlay_state(&self) -> Shown {
        let on = |id: &str| self.value(id) == Some(1);
        let part = |id: &str| {
            let (f, snap) = (self.feature(id)?, self.snap.as_ref()?);
            Some(f32::from(self.value(id)?) / f32::from(snap.top(f).max(1)))
        };
        Shown {
            crosshair: self.words("crosshair"),
            counter: self.value("fps").unwrap_or(0),
            minutes: self.words("timer"),
            alignment: on("alignment"),
            sniper: on("sniper"),
            cross_at: part("crosshair-x").zip(part("crosshair-y")),
            counter_at: part("counter-x").zip(part("counter-y")),
        }
    }

    fn screen(&self, ui: &mut Ui, area: Rect) {
        draw(ui, area, &self.overlay_state());
    }

    fn overlay_settings(&mut self, ui: &mut Ui) {
        for (n, c) in self.on(Tab::Overlays).collect::<Vec<_>>().into_iter().enumerate() {
            if n > 0 {
                ui.add_space(10.0);
            }
            tidy_ui::title(ui, c.title);
            match c.title {
                "Crosshair" => {
                    self.crosshairs(ui);
                    self.settings(ui, &c.ids[1..]);
                }
                _ => self.settings(ui, c.ids),
            }
        }
        let there = self.menu_only_of(Tab::Overlays);
        if !there.is_empty() {
            ui.add_space(10.0);
            tidy_ui::title(ui, "In the monitor's menu");
            self.menu_only_rows(ui, &there);
        }
    }

    fn crosshairs(&mut self, ui: &mut Ui) {
        let Some((snap, f)) = self.snap.as_ref().zip(self.feature("crosshair")) else { return };
        let options = snap.options(f);
        if options.is_empty() {
            self.setting(ui, f);
            return;
        }
        let now = self.value("crosshair");
        let lock = snap.lock(f);
        let mut new = None;
        ui.add_enabled_ui(lock.is_none(), |ui| {
            let gap = 6.0;
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            let columns = if options.len() > 10 { 6 } else { 5 };
            let side = ((ui.available_width() - (columns - 1) as f32 * gap) / columns as f32).floor();
            for line in options.chunks(columns) {
                ui.horizontal(|ui| {
                    for (value, name) in line {
                        let draw = |ui: &Ui, area: Rect| art::crosshair_tile(ui.painter(), area, name);
                        let card = controls::picture_card(ui, name, "", now == Some(*value), vec2(side, 46.0), draw).on_hover_text(name);
                        if card.clicked() {
                            new = Some(*value);
                        }
                    }
                });
            }
        });
        self.point_at(ui, ui.min_rect(), &["crosshair"]);
        self.failed(ui, "crosshair");
        if let Some(v) = new.filter(|v| now != Some(*v)) {
            self.set("crosshair", v);
        }
    }

    /// Four arrows. Each press moves what is shown by one step.
    pub(super) fn arrows(&mut self, ui: &mut Ui) {
        let mut pressed = None;
        tidy_ui::row(ui, "Move them", "One step for each press", |ui| {
            for (value, arrow, name) in [(3, "\u{2192}", "Right"), (4, "\u{2190}", "Left"), (2, "\u{2193}", "Down"), (1, "\u{2191}", "Up")] {
                if controls::small_key(ui, arrow, name).clicked() {
                    pressed = Some(value);
                }
            }
        });
        if let Some(v) = pressed {
            self.set_action("move", v);
        }
    }

    pub(super) fn menu_only_rows(&mut self, ui: &mut Ui, there: &[(&'static str, &'static str)]) {
        for (n, (name, path)) in there.iter().enumerate() {
            if n > 0 {
                tidy_ui::rule(ui);
            }
            tidy_ui::row(ui, name, path, |ui| {
                if tidy_ui::button(ui, "Open the menu", Button::Normal).clicked() {
                    self.open_menu();
                }
            });
        }
    }
}
