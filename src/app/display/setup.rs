//! Setup: inputs, sound, power and the monitor's own menu.

use eframe::egui::Ui;

use super::{MonitorState, Tab};
use crate::look;
use crate::monitor::feature::Feature;

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    look::scroll(ui, "setup", |ui| m.cards(ui, Tab::Setup));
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
