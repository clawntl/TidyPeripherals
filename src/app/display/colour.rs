//! Colour: which colours there are, the white point, the tones and how strong the colours are.

use eframe::egui::{vec2, Rect, Role, Sense, Ui, WidgetInfo};
use tidy_ui::Theme;

use super::{MonitorState, Tab};
use crate::art::monitor as art;
use crate::look;
use crate::monitor::asus::{SIX, SIX_HUES};

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    look::scroll(ui, "colour", |ui| {
        m.cards(ui, Tab::Colour);
        m.menu_only(ui, Tab::Colour);
    });
}

/// "6500 K" and "5000K, warm" as a number.
fn kelvin(name: &str) -> Option<f32> {
    let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|k| *k >= 1000.0)
}

impl MonitorState {
    fn drawing(&self, ui: &mut Ui, height: f32, said: String, draw: impl FnOnce(&Ui, Rect, &Theme)) {
        ui.add_space(8.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        draw(ui, rect, &Theme::of(ui.ctx()));
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &said));
        ui.add_space(6.0);
    }

    /// What goes above the settings of a card on this page.
    pub(super) fn colour_picture(&self, ui: &mut Ui, title: &str) {
        match title {
            "Range" => {
                let name = self.words("space");
                self.drawing(ui, 176.0, format!("The colours of {name} on the map of all that can be seen"), |ui, r, t| art::gamut(ui.painter(), r, &name, t));
            }
            "White" if self.has("temperature") => {
                let name = self.words("temperature");
                self.drawing(ui, 18.0, format!("White from warm to cool, now {name}"), |ui, r, t| {
                    art::white_strip(ui.painter(), r.shrink2(vec2(4.0, 0.0)), kelvin(&name), t)
                });
            }
            "Tone" => {
                let gamma = self.words("gamma");
                self.drawing(ui, 150.0, format!("The tone curve of gamma {gamma}"), |ui, r, t| art::tone_curve(ui.painter(), r, gamma.parse().ok(), t));
            }
            _ => {}
        }
    }

    /// The strength of single colours, which few people need.
    pub(super) fn six_colours(&mut self, ui: &mut Ui) {
        if !SIX.iter().any(|id| self.has(id)) {
            return;
        }
        if look::fold(ui, "Single colours", self.open.contains("six")).clicked() {
            self.flip("six");
        }
        if !self.open.contains("six") {
            return;
        }
        let part = |id: &str| {
            let top = self.snap.as_ref().zip(self.feature(id)).map_or(100, |(s, f)| s.top(f));
            f32::from(self.value(id).unwrap_or(0)) / f32::from(top.max(1))
        };
        let values = SIX.map(part);
        let said = "Six colours around a point, each as long as it is strong".to_string();
        self.drawing(ui, 150.0, said, |ui, r, t| art::colour_wheel(ui.painter(), r, values, t));
        self.settings(ui, &SIX);
        self.settings(ui, &SIX_HUES);
    }
}

#[cfg(test)]
mod tests {
    use super::kelvin;

    #[test]
    fn temperatures_in_names() {
        assert_eq!((kelvin("6500 K"), kelvin("User"), kelvin("Preset 3")), (Some(6500.0), None, None));
    }
}
