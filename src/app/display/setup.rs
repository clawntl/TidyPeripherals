//! Setup: inputs, sound, power and the monitor's own menu.

use eframe::egui::{pos2, vec2, Rect, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo};
use tidy_ui::{Choice, Theme};

use super::{controls, MonitorState, Tab};
use crate::art::monitor as art;
use crate::look::{self, Tone};
use crate::monitor::feature::Feature;

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    look::scroll(ui, "setup", |ui| {
        if m.has_back() {
            tidy_ui::card(ui, Some("Connections and buttons"), |ui| m.back(ui));
        }
        m.cards(ui, Tab::Setup);
        m.menu_only(ui, Tab::Setup);
    });
}

/// Beside the drawing, for the shortcuts.
const BESIDE: f32 = 236.0;

impl MonitorState {
    /// Whether the drawing of the back stands in for the input and the shortcuts.
    pub(super) fn has_back(&self) -> bool {
        let inputs = self.snap.as_ref().zip(self.feature("input")).map_or(0, |(s, f)| s.options(f).len());
        self.snap.as_ref().is_some_and(|s| s.model.asus.is_some()) && (1..=6).contains(&inputs)
    }

    /// The back of the monitor. Its connections and buttons are the controls.
    fn back(&mut self, ui: &mut Ui) {
        let Some((snap, input)) = self.snap.as_ref().zip(self.feature("input")) else { return };
        let options = snap.options(input);
        let now = self.value("input");
        let used = options.iter().position(|(v, _)| Some(*v) == now);
        let names: Vec<&str> = options.iter().map(|(_, n)| n.as_str()).collect();
        let keys: Vec<_> = ["key-1", "key-2"].into_iter().filter_map(|id| self.feature(id)).map(|f| (f, snap.options(f))).collect();
        let t = Theme::of(ui.ctx());
        ui.add_space(8.0);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 170.0), Sense::hover());
        let body = if keys.is_empty() { area } else { area.with_max_x(area.right() - BESIDE) };
        let buttons = match (keys.is_empty(), snap.model.knows_buttons()) {
            (true, _) => art::Buttons::None,
            (_, true) => art::Buttons::Five,
            _ => art::Buttons::Shortcuts,
        };
        let back = art::back(ui.painter(), body, &names, used, buttons, &t);
        for (place, name) in &back.others {
            let button = ui.interact(*place, ui.scope_id().with(name), Sense::hover());
            button.widget_info(|| WidgetInfo::labeled(Role::Image, true, *name));
            button.on_hover_text(*name);
        }
        let mut new = None;
        for (i, place) in back.ports.iter().enumerate() {
            let port = ui.interact(*place, ui.scope_id().with(("port", i)), Sense::click());
            if port.hovered() {
                ui.set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
                ui.painter().rect_stroke(*place, 8.0, Stroke::new(1.0, t.handle), StrokeKind::Inside);
            }
            if port.has_focus() {
                ui.painter().rect_stroke(place.expand(2.0), 10.0, Stroke::new(2.0, t.accent), StrokeKind::Outside);
            }
            port.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, used == Some(i), names[i]));
            if port.clicked() && used != Some(i) {
                new = Some((input, options[i].0));
            }
        }
        for (f, options) in &keys {
            let second = f.id == "key-2";
            let at = back.keys[usize::from(second)];
            let left = area.right() - BESIDE + 26.0;
            let y = if second { area.bottom() - 30.0 } else { area.top() + 40.0 };
            ui.painter().line(vec![at, pos2(area.right() - BESIDE + 6.0, at.y), pos2(left - 4.0, y)], Stroke::new(1.0, t.dim));
            let place = Rect::from_min_max(pos2(left, y - 34.0), pos2(area.right(), y + 16.0));
            // placed by hand: what follows goes under the whole drawing
            let ui = &mut ui.new_child(UiBuilder::new().id_salt(f.id).max_rect(place));
            look::small(ui, f.name, Tone::Dim);
            let was = self.value(f.id).unwrap_or(0);
            let mut value = was;
            let called = f.called(was);
            let mut all: Vec<Choice<u16>> = options.iter().map(|(v, n)| Choice::new(*v, n)).collect();
            if !options.iter().any(|(v, _)| *v == was) {
                all.insert(0, Choice::new(was, &called));
            }
            look::long_choice(ui, f.name, &mut value, &all, 200.0);
            if value != was {
                new = Some((*f, value));
            }
        }
        ui.add_space(12.0);
        let note = match buttons {
            art::Buttons::Five => "The buttons are in the order you see from the front. Which connections there are, not exactly where. Click the one to show.",
            art::Buttons::Shortcuts => "Which connections and shortcut buttons there are, not exactly where. Click the connection to show.",
            art::Buttons::None => "Which connections there are, not exactly where. Click the one to show.",
        };
        look::small(ui, note, Tone::Dim);
        ui.add_space(4.0);
        self.point_at(ui, area, &["input"]);
        for id in ["input", "key-1", "key-2"] {
            self.failed(ui, id);
        }
        if let Some((f, value)) = new {
            self.choose(f, value);
        }
    }

    /// The buttons of the monitor's own menu.
    pub(super) fn menu_keys(&mut self, ui: &mut Ui) {
        let mut pressed = None;
        tidy_ui::row(ui, "On the screen", "The monitor's own menu, for what is not here", |ui| {
            for (value, name) in [(0, "Close"), (1, "Open")] {
                if tidy_ui::button(ui, name, tidy_ui::Button::Normal).clicked() {
                    pressed = Some(value);
                }
            }
        });
        tidy_ui::row(ui, "Its buttons", "Back, the arrows and enter", |ui| {
            let keys = [(6, "OK", "Enter"), (4, "\u{2192}", "Right"), (3, "\u{2193}", "Down"), (2, "\u{2191}", "Up"), (5, "\u{2190}", "Left"), (7, "Back", "Back")];
            for (value, text, name) in keys {
                if controls::small_key(ui, text, name).clicked() {
                    pressed = Some(value);
                }
            }
        });
        self.failed(ui, "menu");
        if let Some(v) = pressed {
            self.set_action("menu", v);
        }
    }
}

/// Whether the picture of this PC would go away with this input. That is so unless it goes to the kind of
/// input this PC is connected to, from another kind.
pub fn leaves(connector: &str, f: &Feature, now: Option<u16>, to: u16) -> bool {
    let kind = match connector.to_ascii_uppercase() {
        c if c.starts_with("DP") || c.starts_with("DISPLAYPORT") => "DisplayPort",
        c if c.starts_with("HDMI") => "HDMI",
        c if c.starts_with("DVI") => "DVI",
        c if c.starts_with("VGA") => "VGA",
        _ => return true,
    };
    let ours = |v: u16| f.called(v).starts_with(kind);
    !(ours(to) && now.is_some_and(|n| !ours(n)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::standard;

    #[test]
    fn coming_back_to_this_pc_is_not_asked_about() {
        let input = standard::FEATURES.iter().find(|f| f.id == "input").unwrap();
        assert!(leaves("DisplayPort", input, Some(0x0F), 0x11));
        assert!(!leaves("DP-2", input, Some(0x11), 0x0F));
        // two of a kind, not known, or not read
        assert!(leaves("HDMI-A-1", input, Some(0x11), 0x12) && leaves("", input, Some(0x11), 0x0F) && leaves("HDMI", input, None, 0x11));
    }
}
