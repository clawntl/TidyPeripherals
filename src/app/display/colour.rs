//! Colour: the white point and how strong the colours are.

use eframe::egui::Ui;

use super::{MonitorState, Tab};
use crate::look;

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    look::scroll(ui, "colour", |ui| m.cards(ui, Tab::Colour));
}
