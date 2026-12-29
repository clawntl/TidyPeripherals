//! Panel care: what keeps an OLED panel from wearing unevenly. And Windows: two inputs at once.

use eframe::egui::{vec2, Rect, Role, Sense, Ui, WidgetInfo};

use super::{controls, Danger, MonitorState, Tab};
use crate::art::monitor as art;
use crate::look::{self, Tone};

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    look::scroll(ui, "care", |ui| m.cards(ui, Tab::Care));
}

pub fn windows_page(ui: &mut Ui, m: &mut MonitorState) {
    look::scroll(ui, "windows", |ui| {
        tidy_ui::card(ui, Some("Layout"), |ui| m.layouts(ui));
        m.cards(ui, Tab::Windows);
    });
}

impl MonitorState {
    /// The picture that goes with a setting of these pages, under its line.
    pub(super) fn care_picture(&self, ui: &mut Ui, id: &str) {
        let Some(value) = self.value(id) else { return };
        let words = self.words(id).to_lowercase();
        let (high, says) = match id {
            "near" if value == 0 => (92.0, "Someone in front of the monitor, which does not look for them".into()),
            "near" => (92.0, format!("Someone in front of the monitor, which notices them up to {words} away")),
            "care-move" if value == 0 => (92.0, "A screen whose picture stays where it is".into()),
            "care-move" => (92.0, format!("A screen whose picture moves a little: {words}")),
            "aura" => (110.0, format!("The back of the monitor with its light: {words} {}", self.words("aura-colour").to_lowercase())),
            _ => return,
        };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        let t = tidy_ui::Theme::of(ui.ctx());
        match id {
            "near" => art::distance(ui.painter(), rect, [0, 120, 90, 60].get(usize::from(value)).copied(), &t),
            "care-move" => art::screen_move(ui.painter(), rect, value, &t),
            _ => art::aura(ui.painter(), rect, value, &self.words("aura-colour"), &t),
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, says.clone()));
        ui.add_space(8.0);
    }

    /// The ways to show one input or more, as small screens.
    fn layouts(&mut self, ui: &mut Ui) {
        let Some((snap, f)) = self.snap.as_ref().zip(self.feature("windows")) else { return };
        let (options, now, lock) = (snap.options(f), self.value("windows"), snap.lock(f));
        if options.is_empty() {
            self.setting(ui, f);
            return;
        }
        let mut new = None;
        ui.add_space(8.0);
        let start = ui.cursor().min;
        ui.add_enabled_ui(lock.is_none(), |ui| {
            const GAP: f32 = 10.0;
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            let columns = options.len().clamp(1, if ui.available_width() < 760.0 { 4 } else { 6 });
            let wide = ((ui.available_width() - (columns - 1) as f32 * GAP) / columns as f32).floor().min(190.0);
            for line in options.chunks(columns) {
                ui.horizontal(|ui| {
                    for (value, name) in line {
                        let t = tidy_ui::Theme::of(ui.ctx());
                        let draw = |ui: &Ui, area: Rect| art::layout(ui.painter(), area, *value, &t);
                        if controls::picture_card(ui, name, "", now == Some(*value), vec2(wide, 104.0), draw).clicked() {
                            new = Some(*value);
                        }
                    }
                });
            }
        });
        self.point_at(ui, Rect::from_min_max(start, ui.min_rect().max), &["windows"]);
        ui.add_space(8.0);
        match lock {
            Some(l) if !l.by.is_empty() => _ = look::small(ui, &format!("Locked by {}", l.by), Tone::Dim),
            Some(_) => _ = look::small(ui, "The monitor does not let this be changed now", Tone::Dim),
            None => _ = look::small(ui, "Blue is the main input, grey the second one. Each needs a signal.", Tone::Dim),
        }
        ui.add_space(4.0);
        self.failed(ui, "windows");
        if let Some(v) = new.filter(|v| now != Some(*v)) {
            // which input the main one is cannot be read before
            if now == Some(0) {
                self.ask = Some(Danger::Choose("windows", v));
            } else {
                self.set("windows", v);
            }
        }
    }
}
