//! Motion: how frames are shown, and how fast the pixels change.

use eframe::egui::{vec2, Rect, Role, Sense, Ui, WidgetInfo};
use tidy_ui::{Button, Theme};

use super::{controls, MonitorState, Tab};
use crate::art::monitor as art;
use crate::look::{self, Tone};
use crate::monitor::{Frames, Job};

const WAYS: [(Frames, &str, &str); 4] =
    [(Frames::Off, "Off", "Steady"), (Frames::Vrr, "Variable rate", "No tearing"), (Frames::Elmb, "ELMB", "Least blur"), (Frames::Sync, "ELMB Sync", "Both")];

fn says(way: Frames) -> &'static str {
    match way {
        Frames::Off => "Frames are shown at a steady pace. One that comes late can tear.",
        Frames::Vrr => "Each frame is shown as soon as it is ready, so nothing tears. Also called Adaptive-Sync.",
        Frames::Elmb => "The light flashes once for each frame, so moving things are sharp. It is darker, and some people see it flicker.",
        Frames::Sync => "Both at once: no tearing and little blur. Only the monitor's own menu can switch it.",
    }
}

pub fn page(ui: &mut Ui, m: &mut MonitorState) {
    let frames = m.on(Tab::Motion).find(|c| c.title == "Frames");
    let more = m.on(Tab::Motion).find(|c| c.title == "More frames");
    look::scroll(ui, "motion", |ui| {
        if m.has("vrr") && m.has("elmb") {
            tidy_ui::card(ui, Some("How frames are shown"), |ui| m.frames_card(ui));
        } else if let Some(c) = frames {
            tidy_ui::card(ui, Some(c.title), |ui| m.settings(ui, c.ids));
        }
        if m.has("overdrive") {
            tidy_ui::card(ui, Some("Pixel speed"), |ui| m.speed_card(ui));
        }
        if let Some(c) = more {
            tidy_ui::card(ui, Some(c.title), |ui| m.settings(ui, c.ids));
        }
        m.menu_only(ui, Tab::Motion);
    });
}

impl MonitorState {
    /// The way that is on, or was just asked for.
    fn way(&self) -> Option<Frames> {
        self.frames.or_else(|| self.snap.as_ref()?.frames())
    }

    fn go_to(&mut self, way: Frames) {
        self.errors.remove("frames");
        self.wanted = None;
        self.frames = Some(way);
        self.send(Job::Frames(way));
    }

    fn frames_card(&mut self, ui: &mut Ui) {
        let Some(now) = self.way() else {
            look::text(ui, "Reading", Tone::Dim);
            return;
        };
        ui.add_space(8.0);
        let mut clicked = None;
        let start = ui.cursor().min;
        ui.horizontal(|ui| {
            let gap = 10.0;
            ui.spacing_mut().item_spacing.x = gap;
            // others may have ELMB Sync too, but how to tell is not known
            let sync = self.snap.as_ref().is_some_and(|s| s.model.knows_sync());
            let ways = if sync { &WAYS[..] } else { &WAYS[..3] };
            let wide = (ui.available_width() - (ways.len() - 1) as f32 * gap) / ways.len() as f32;
            for &(way, name, short) in ways {
                let t = Theme::of(ui.ctx());
                let draw = |ui: &Ui, area: Rect| art::frames(ui.painter(), area, way, &t, false);
                if controls::picture_card(ui, name, short, way == now, vec2(wide, 92.0), draw).clicked() {
                    clicked = Some(way);
                }
            }
        });
        self.point_at(ui, Rect::from_min_max(start, ui.min_rect().max), &["vrr", "elmb"]);
        ui.add_space(12.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
        art::frames(ui.painter(), rect, now, &Theme::of(ui.ctx()), true);
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("Light and frames over time: {}", says(now))));
        ui.add_space(8.0);
        look::text(ui, says(now), Tone::Plain);

        if self.frames.is_some() {
            look::small(ui, "Changing it. The screen can go dark for some seconds.", Tone::Dim);
        } else {
            self.locked_now(ui, now);
        }
        if let Some(e) = self.errors.get("frames") {
            look::small(ui, e, Tone::Error);
        }
        ui.add_space(6.0);
        let levels = self.snap.as_ref().zip(self.feature("elmb")).is_some_and(|(s, f)| s.top(f) > 1);
        if now == Frames::Elmb && levels && self.frames.is_none() {
            tidy_ui::rule(ui);
            if let Some(f) = self.feature("elmb") {
                self.setting(ui, f);
            }
        }
        if let Some(way) = clicked.filter(|w| *w != now && self.frames.is_none()) {
            let blocked = self.snap.as_ref().is_some_and(|s| s.in_the_way(way).is_some());
            if blocked || way == Frames::Sync || now == Frames::Sync {
                self.errors.remove("frames");
                self.wanted = Some(way);
            } else {
                self.go_to(way);
            }
        }
        self.wanted_line(ui, now);
    }

    fn locked_now(&self, ui: &mut Ui, now: Frames) {
        let Some(snap) = &self.snap else { return };
        let by = if now == Frames::Sync { "ELMB Sync" } else { "ELMB" };
        let names: Vec<&str> = snap.model.features.iter().filter(|f| f.id != "vrr" && snap.lock(f).is_some_and(|l| l.by == by)).map(|f| f.name).collect();
        if matches!(now, Frames::Elmb | Frames::Sync) && !names.is_empty() {
            look::small(ui, &format!("Cannot be changed meanwhile: {}", names.join(", ")), Tone::Dim);
        } else {
            look::small(ui, "Nothing is locked by this", Tone::Dim);
        }
    }

    /// What is still to do for the way that was clicked.
    fn wanted_line(&mut self, ui: &mut Ui, now: Frames) {
        let Some(way) = self.wanted else { return };
        if way == now {
            self.wanted = None;
            return;
        }
        let lock = self.snap.as_ref().and_then(|s| s.in_the_way(way));
        let (hint, button) = match lock {
            Some(l) if l.show == "hdr" => ("Turn off HDR in the display settings of your system first.".to_string(), ""),
            Some(l) => (format!("It cannot be on together with {}.", l.by), "Turn that off"),
            None if way != Frames::Sync && now == Frames::Sync => {
                ("First turn ELMB Sync off there: Gaming \u{2192} ELMB Setup \u{2192} ELMB Sync".into(), "Open the menu")
            }
            None if way == Frames::Sync && now != Frames::Vrr => ("The variable refresh rate has to be on first.".into(), "Turn it on"),
            None if way == Frames::Sync => ("Turn it on there: Gaming \u{2192} ELMB Setup \u{2192} ELMB Sync".into(), "Open the menu"),
            // what was in the way is off now
            None => {
                self.go_to(way);
                return;
            }
        };
        tidy_ui::rule(ui);
        let name = WAYS.iter().find(|w| w.0 == way).map_or("", |w| w.1);
        let pressed = tidy_ui::row(ui, name, &hint, |ui| {
            let cancel = tidy_ui::button(ui, "Cancel", Button::Normal).clicked();
            let go = !button.is_empty() && tidy_ui::button(ui, button, Button::Primary).clicked();
            if cancel {
                self.wanted = None;
            }
            go
        });
        if pressed {
            match lock {
                Some(l) => self.set(l.show, 0),
                None if button == "Open the menu" => self.open_menu(),
                None => {
                    self.go_to(Frames::Vrr);
                    self.wanted = Some(way);
                }
            }
        }
    }

    fn speed_card(&mut self, ui: &mut Ui) {
        let Some(f) = self.feature("overdrive") else { return };
        let top = self.snap.as_ref().map_or(0, |s| s.top(f));
        let part = self.value(f.id).map_or(0.5, |v| f32::from(v) / f32::from(top.max(1)));
        ui.add_space(8.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
        art::moving_edge(ui.painter(), rect, part);
        let look = if part < 0.4 {
            "a dark trail"
        } else if part > 0.6 {
            "a bright edge behind it"
        } else {
            "clean"
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("A dark bar moving to the right: {look}")));
        look::small(ui, "Left: too slow leaves a trail. Right: too fast leaves a bright edge. The picture shows the idea, it is not measured.", Tone::Dim);
        if self.snap.as_ref().is_some_and(|s| s.model.name == "XG27ACSR") {
            look::small(ui, "The monitor comes with 10.", Tone::Dim);
        }
        self.setting(ui, f);
    }
}
