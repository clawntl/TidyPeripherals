//! Picture: the mode, light, detail and what else decides how everything looks.

use eframe::egui::{vec2, Rect, Role, Sense, Ui, WidgetInfo};

use super::{controls, MonitorState, Tab};
use crate::art::monitor as art;
use crate::look::{self, Tone};

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    let modes = m.on(Tab::Picture).find(|c| c.title == "Picture mode");
    look::scroll(ui, "picture", |ui| {
        if let Some(c) = modes {
            let title = if m.feature("mode").is_some_and(|f| f.name == "Preset") { "Preset" } else { c.title };
            tidy_ui::card(ui, Some(title), |ui| m.modes(ui, c.ids));
        }
        m.cards(ui, Tab::Picture);
        m.menu_only(ui, Tab::Picture);
    });
}

impl MonitorState {
    /// The picture modes as small pictures, and what else is in their card.
    fn modes(&mut self, ui: &mut Ui, ids: &[&'static str]) {
        let options = self.snap.as_ref().zip(self.feature("mode")).map(|(s, f)| (s.options(f), s.lock(f)));
        let now = self.value("mode");
        let presets = self.feature("mode").is_some_and(|f| f.name == "Preset");
        if let Some((options, None)) = options.filter(|(o, _)| !o.is_empty()) {
            ui.add_space(8.0);
            let gap = 8.0;
            let columns = ((ui.available_width() + gap) / 130.0).floor().clamp(3.0, 9.0);
            // no line with a single one left over
            let columns = if options.len() as f32 > columns { columns.min((options.len() as f32 / 2.0).ceil()) } else { options.len() as f32 };
            let wide = ((ui.available_width() + gap) / columns - gap).min(200.0);
            let start = ui.cursor().min;
            for line in options.chunks(columns as usize) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (value, name) in line {
                        let draw = |ui: &Ui, area: Rect| match presets {
                            true => art::preset(ui.painter(), area, name, &tidy_ui::Theme::of(ui.ctx())),
                            false => art::mode_scene(&ui.painter().with_clip_rect(area), area, name),
                        };
                        if controls::picture_card(ui, name, "", now == Some(*value), vec2(wide, 78.0), draw).clicked() && now != Some(*value) {
                            self.set("mode", *value);
                        }
                    }
                });
                ui.add_space(2.0);
            }
            self.point_at(ui, Rect::from_min_max(start, ui.min_rect().max), &["mode"]);
            look::small(ui, "Each mode keeps its own settings. The pictures only show the idea.", Tone::Dim);
            self.failed(ui, "mode");
            ui.add_space(4.0);
            if ids[1..].iter().any(|id| self.has(id)) {
                tidy_ui::rule(ui);
                self.settings(ui, &ids[1..]);
            }
        } else {
            self.settings(ui, ids);
        }
    }

    /// Someone in the dark, as this setting shows them.
    pub(super) fn shadow_picture(&self, ui: &mut Ui) {
        let Some((snap, f)) = self.snap.as_ref().zip(self.feature("shadows")) else { return };
        let level = self.value("shadows").unwrap_or(0);
        // "Dynamic" is no more than 3, it only follows the picture
        let lift = f32::from(level.min(3)) / 3.0;
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 74.0), Sense::hover());
        art::dark_scene(ui.painter(), rect, if snap.lock(f).is_some() { 0.0 } else { lift });
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("Someone in a dark passage, with Shadow Boost {}", f.called(level))));
        ui.add_space(8.0);
    }
}
