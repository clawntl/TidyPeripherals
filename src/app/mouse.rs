//! Performance of a mouse: its DPI stages on a scale to drag them along, its sensor, buttons and power.

use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Role, Sense, Stroke, Ui, WidgetInfo};
use tidy_ui::theme::{regular, semibold};
use tidy_ui::{size, Button, Choice, Glyph, Theme};

use super::{App, Msg};
use crate::art;
use crate::device::{MouseSpec, MouseState};
use crate::look;

/// Space for the picture of the mouse.
const PICTURE: f32 = 190.0;
/// How wide the choice of a profile under it is.
const PROFILE: f32 = 140.0;

impl App {
    /// Which of the profiles on the mouse the page shows.
    pub(super) fn profile_choice(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let Some(spec) = self.device().driver.mouse_spec(false) else { return };
        let Some(m) = &self.device().mouse else { return };
        let mut profile = m.profile;
        let names: Vec<String> = (1..=spec.profiles).map(|p| format!("Profile {p}")).collect();
        let choices: Vec<Choice<u8>> = names.iter().enumerate().map(|(p, n)| Choice::new(p as u8 + 1, n)).collect();
        if !look::long_choice(ui, "Profile on the mouse", &mut profile, &choices, PROFILE) {
            return;
        }
        let d = &mut self.devices[i];
        if let Some(m) = &mut d.mouse {
            m.profile = profile;
            d.mouse_dirty = true;
        }
        self.save();
        if self.devices[i].connected == Some(true) && self.live {
            let driver = self.devices[i].driver.clone();
            self.off_thread(move || Msg::MouseRead(i, driver.read_mouse(Some(profile)), true));
        }
    }

    pub(super) fn mouse_page(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let d = &self.devices[i];
        let on_cable = d.connected == Some(true) && d.mouse_status.wired;
        // Unplugged, show every rate the receiver allows; the cable only goes to 1 kHz.
        let Some(spec) = d.driver.mouse_spec(on_cable) else {
            return;
        };
        let Some(mut m) = d.mouse.clone() else {
            return;
        };
        let competitive = spec.competitive && d.mouse_status.competitive_supported != Some(false);
        let where_ = match (d.connected == Some(true), on_cable) {
            (false, _) => "Not connected: changes are kept until it is",
            (_, true) => "On the cable",
            _ => "On its receiver",
        };
        let firmware = d.mouse_status.firmware.clone();
        let before = m.clone();
        look::scroll(ui, "mouse", |ui| {
            let wide = ui.available_width() > 760.0;
            let top = ui.available_rect_before_wrap();
            if wide {
                let picture = Rect::from_min_size(top.min, vec2(PICTURE, 186.0));
                let under = Rect::from_center_size(pos2(picture.center().x, picture.bottom() + 20.0), vec2(PROFILE, size::CONTROL));
                self.profile_choice(&mut ui.new_child(egui::UiBuilder::new().id_salt("profile").max_rect(under)));
                self.device_art(ui, i, picture.shrink2(vec2(20.0, 14.0)).with_max_y(picture.bottom() - 34.0), false);
                let t = Theme::of(ui.ctx());
                ui.painter().text(pos2(picture.center().x, picture.bottom() - 24.0), Align2::CENTER_CENTER, where_, regular(size::SMALL + 0.5), t.dim);
                if let Some(f) = &firmware {
                    ui.painter().text(pos2(picture.center().x, picture.bottom() - 8.0), Align2::CENTER_CENTER, format!("Firmware {f}"), regular(size::SMALL), t.dim);
                }
            }
            if !wide {
                self.profile_choice(ui);
                ui.add_space(8.0);
            }
            let top = ui.available_rect_before_wrap();
            let mut stages = ui.new_child(egui::UiBuilder::new().id_salt("stages").max_rect(top.with_min_x(top.left() + if wide { PICTURE + 14.0 } else { 0.0 })));
            self.stages(&mut stages, &mut m, &spec);
            ui.advance_cursor_after_rect(Rect::from_min_max(top.min, pos2(top.right(), stages.min_rect().bottom().max(if wide { top.top() + 226.0 } else { 0.0 }))));

            let area = ui.available_rect_before_wrap();
            let half = (area.width() - 14.0) / 2.0;
            let mut left = ui.new_child(egui::UiBuilder::new().id_salt("sensor").max_rect(area.with_max_x(area.left() + half)));
            let mut right = ui.new_child(egui::UiBuilder::new().id_salt("buttons").max_rect(area.with_min_x(area.right() - half)));
            sensor(&mut left, &mut m, &spec, on_cable, competitive);
            buttons(&mut right, &mut m, &spec);
            let end = left.min_rect().bottom().max(right.min_rect().bottom());
            ui.advance_cursor_after_rect(area.with_max_y(end));
        });
        if m != before {
            let d = &mut self.devices[i];
            d.mouse = Some(m);
            d.mouse_dirty = true;
            self.save();
        }
    }

    fn stages(&mut self, ui: &mut Ui, m: &mut MouseState, spec: &MouseSpec) {
        self.edit_stage = self.edit_stage.min(m.dpi_stages.len().saturating_sub(1));
        let colour = |s: usize| art::rgb(spec.stage_colours.get(s).copied().unwrap_or([255, 255, 255]));
        tidy_ui::card(ui, Some("DPI stages"), |ui| {
            ui.add_space(6.0);
            let t = Theme::of(ui.ctx());
            egui::Frame::NONE.fill(t.groove).corner_radius(size::GROOVE_RADIUS).inner_margin(size::GROOVE_MARGIN).show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let more = m.dpi_stages.len() < spec.max_stages;
                let n = m.dpi_stages.len() + usize::from(more);
                let width = (ui.available_width() - 3.0 * (n - 1) as f32) / n as f32;
                ui.horizontal(|ui| {
                    for (s, dpi) in m.dpi_stages.iter().enumerate() {
                        if stage(ui, width, s, *dpi, colour(s), s == m.active_stage, s == self.edit_stage) {
                            self.edit_stage = s;
                        }
                    }
                    if more {
                        ui.allocate_ui_with_layout(vec2(width, 52.0), egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                            if tidy_ui::icon_button(ui, Glyph::Plus, "Add", Button::Quiet).clicked() {
                                let last = *m.dpi_stages.last().unwrap_or(&800);
                                let next = (last * 2).min(spec.dpi_max) / spec.dpi_step * spec.dpi_step;
                                m.dpi_stages.push(next.max(spec.dpi_min));
                                self.edit_stage = m.dpi_stages.len() - 1;
                            }
                        });
                    }
                });
            });
            ui.add_space(6.0);
            scale(ui, &mut m.dpi_stages, spec, &mut self.edit_stage, &colour);
            let e = self.edit_stage;
            tidy_ui::row(ui, &format!("Stage {}", e + 1), "The DPI button on the mouse steps through them", |ui| {
                if m.dpi_stages.len() > 1 && tidy_ui::button(ui, "Remove", Button::Normal).clicked() {
                    m.dpi_stages.remove(e);
                    if m.active_stage >= m.dpi_stages.len() || m.active_stage > e {
                        m.active_stage = m.active_stage.saturating_sub(1).min(m.dpi_stages.len() - 1);
                    }
                    self.edit_stage = e.min(m.dpi_stages.len() - 1);
                    return;
                }
                if tidy_ui::button_enabled(ui, m.active_stage != e, if m.active_stage == e { "In use" } else { "Use it" }, Button::Normal).clicked() {
                    m.active_stage = e;
                }
                look::number(ui, egui::DragValue::new(&mut m.dpi_stages[e]).range(spec.dpi_min..=spec.dpi_max).speed(spec.dpi_step as f64).suffix(" DPI"), 100.0);
            });
        });
    }
}

fn sensor(ui: &mut Ui, m: &mut MouseState, spec: &MouseSpec, on_cable: bool, competitive: bool) {
    tidy_ui::card(ui, Some("Sensor"), |ui| {
        let hint = if on_cable { "Up to 1 kHz on the cable, 8 kHz on the receiver" } else { "How often it reports its movement" };
        tidy_ui::row(ui, "Polling rate", hint, |ui| {
            let names: Vec<String> = spec.poll_rates.iter().map(|hz| if *hz >= 1000 { format!("{} kHz", hz / 1000) } else { format!("{hz} Hz") }).collect();
            let choices: Vec<Choice<u32>> = spec.poll_rates.iter().zip(&names).map(|(hz, n)| Choice::new(*hz, n)).collect();
            look::long_choice(ui, "Polling rate", &mut m.poll_hz, &choices, 100.0);
        });
        tidy_ui::rule(ui);
        tidy_ui::row(ui, "Lift-off distance", "", |ui| tidy_ui::segments(ui, &mut m.lift_off, &spec.lift_off));
        let mut switch = |name: &str, hint: &str, on: &mut bool| {
            tidy_ui::rule(ui);
            tidy_ui::row(ui, name, hint, |ui| tidy_ui::switch(ui, name, on));
        };
        switch("Motion sync", "Smoother, a touch more delay", &mut m.motion_sync);
        switch("Ripple control", "Less jitter at high DPI", &mut m.ripple);
        if spec.angle_snap {
            switch("Angle snapping", "Straightens nearly straight moves", &mut m.angle_snap);
        }
        // Shown unless the mouse said it doesn't know this setting (older firmware).
        if competitive {
            switch("Competitive mode", "Lowest delay, uses more battery", &mut m.competitive);
        }
    });
}

fn buttons(ui: &mut Ui, m: &mut MouseState, spec: &MouseSpec) {
    tidy_ui::card(ui, Some("Buttons and power"), |ui| {
        tidy_ui::row(ui, "Click debounce", "Raise it if single clicks register twice", |ui| {
            look::number(ui, egui::DragValue::new(&mut m.debounce_ms).range(0..=spec.debounce_max).speed(0.1).suffix(" ms"), 78.0);
        });
        tidy_ui::rule(ui);
        let known = spec.sleep_options.iter().any(|(s, _)| *s == m.sleep_secs);
        let own = format!("{} s", m.sleep_secs);
        tidy_ui::row(ui, "Sleep after", if known { "" } else { "Set by another program" }, |ui| {
            let mut choices: Vec<Choice<u32>> = spec.sleep_options.iter().map(|(s, n)| Choice::new(*s, n)).collect();
            if !known {
                choices.insert(0, Choice::new(m.sleep_secs, &own));
            }
            look::long_choice(ui, "Sleep after", &mut m.sleep_secs, &choices, 100.0);
        });
    });
}

/// One DPI stage in the groove: its colour, its number and whether the mouse uses it now.
fn stage(ui: &mut Ui, width: f32, index: usize, dpi: u32, colour: Color32, active: bool, chosen: bool) -> bool {
    let t = Theme::of(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 52.0), Sense::click());
    let p = ui.painter();
    if chosen {
        p.add(t.plate_shadow().as_shape(rect, size::RADIUS));
        p.rect_filled(rect, size::RADIUS, t.plate);
    } else if resp.hovered() {
        p.rect_filled(rect, size::RADIUS, t.plate.gamma_multiply(0.4));
    }
    if resp.hovered() {
        ui.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let left = rect.left() + 11.0;
    p.circle_filled(pos2(left + 4.0, rect.top() + 16.0), 4.0, colour);
    p.text(pos2(left + 13.0, rect.top() + 16.0), Align2::LEFT_CENTER, if active { "In use".to_string() } else { format!("{}", index + 1) }, regular(size::SMALL), t.dim);
    p.text(pos2(left, rect.bottom() - 16.0), Align2::LEFT_CENTER, dpi.to_string(), semibold(size::TITLE + 1.0), if chosen { t.accent } else { t.text });
    if resp.has_focus() {
        p.rect_stroke(rect, size::RADIUS, Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
    }
    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, format!("Stage {}, {dpi} DPI", index + 1)));
    resp.clicked()
}

/// All stages on one scale. A handle can be dragged along it.
fn scale(ui: &mut Ui, stages: &mut [u32], spec: &MouseSpec, chosen: &mut usize, colour: &dyn Fn(usize) -> Color32) {
    let t = Theme::of(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click_and_drag());
    let line = Rect::from_min_max(rect.min + vec2(12.0, 15.0), pos2(rect.right() - 12.0, rect.top() + 21.0));
    let (low, high) = ((spec.dpi_min.max(1) as f32).ln(), (spec.dpi_max as f32).ln());
    let x = |v: u32| line.left() + line.width() * (((v.max(1) as f32).ln() - low) / (high - low)).clamp(0.0, 1.0);
    if resp.drag_started() || resp.clicked() {
        if let Some(at) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
            // the nearest one, and of those at the same place the chosen one
            let far = |s: usize| ((x(stages[s]) - at.x).abs() * 4.0) as i32 * 2 - i32::from(s == *chosen);
            *chosen = (0..stages.len()).min_by_key(|s| far(*s)).unwrap_or(0);
        }
    }
    if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
        let dpi = (low + ((at.x - line.left()) / line.width()).clamp(0.0, 1.0) * (high - low)).exp();
        let step = match dpi {
            d if d < 1000.0 => 50,
            d if d < 5000.0 => 100,
            _ => 500,
        }
        .max(spec.dpi_step);
        stages[*chosen] = ((dpi / step as f32).round() as u32 * step).clamp(spec.dpi_min, spec.dpi_max);
    }
    if resp.has_focus() {
        let by = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i64 - i.num_presses(egui::Key::ArrowLeft) as i64);
        stages[*chosen] = (i64::from(stages[*chosen]) + by * i64::from(spec.dpi_step)).clamp(spec.dpi_min.into(), spec.dpi_max.into()) as u32;
    }
    if resp.hovered() {
        ui.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    p.rect_filled(line.expand2(vec2(8.0, 0.0)), 3.0, t.groove);
    for tick in [100u32, 400, 800, 1600, 3200, 6400, 12800, 26000, 42000].into_iter().filter(|v| (spec.dpi_min..=spec.dpi_max).contains(v)) {
        p.vline(x(tick), rect.top() + 27.0..=rect.top() + 31.0, Stroke::new(1.0, t.dim.gamma_multiply(0.6)));
        p.text(pos2(x(tick), rect.top() + 40.0), Align2::CENTER_CENTER, tick.to_string(), regular(10.5), t.dim);
    }
    let order = (0..stages.len()).filter(|s| s != chosen).chain([*chosen]);
    for s in order {
        let at = pos2(x(stages[s]), line.center().y);
        let r = if s == *chosen { 10.0 } else { 7.0 };
        p.add(t.plate_shadow().as_shape(Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r)), r));
        p.circle_filled(at, r, t.handle);
        p.circle_filled(at, r - 3.0, colour(s));
    }
    if resp.has_focus() {
        p.circle_stroke(pos2(x(stages[*chosen]), line.center().y), 13.0, Stroke::new(2.0, t.accent));
    }
    let dpi = f64::from(stages[*chosen]);
    resp.widget_info(|| WidgetInfo::slider(true, dpi, "DPI of the chosen stage"));
}
