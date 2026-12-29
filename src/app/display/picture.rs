//! Picture: light, detail and what else decides how everything looks.

use eframe::egui::Ui;

use super::{MonitorState, Tab};
use crate::look;

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    look::scroll(ui, "picture", |ui| m.cards(ui, Tab::Picture));
}
