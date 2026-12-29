//! The controls of a monitor's settings, and how its pages are laid out.

use eframe::egui::{self, pos2, vec2, Rect, Sense, Stroke, Ui, WidgetInfo};
use tidy_ui::{size, Choice, Theme};

use crate::look::{self, Tone};
use crate::monitor::feature::{Feature, Shape};
use crate::monitor::Snapshot;

/// Room for a name before its control.
const NAME: f32 = 118.0;
const LOCKED: f32 = 184.0;
const NUMBER: f32 = 58.0;

/// The control that goes with a setting. Gives a new value if one was chosen.
pub fn control(ui: &mut Ui, f: &Feature, snap: &Snapshot, value: u16) -> Option<u16> {
    match f.shape {
        Shape::Range { .. } => {
            let by = snap.times(f);
            level(ui, f.name, value * by, snap.top(f) * by, f.slider_step(&snap.model.caps) * by, 240.0).map(|v| v / by)
        }
        Shape::Switch { off, on } => {
            let mut is_on = value == on;
            tidy_ui::switch(ui, f.name, &mut is_on).changed().then_some(if is_on { on } else { off })
        }
        // the switch of a setting that has levels on other monitors
        Shape::Choice { .. } if matches!(&snap.options(f)[..], [(0, off), (1, on)] if off == "Off" && on == "1") => {
            let mut is_on = value == 1;
            tidy_ui::switch(ui, f.name, &mut is_on).changed().then_some(u16::from(is_on))
        }
        Shape::Choice { .. } => choice(ui, f.name, value, &f.called(value), &snap.options(f)),
        _ => {
            look::text(ui, &f.called(value), Tone::Plain);
            None
        }
    }
}

/// A choice of a few side by side where there is room, or else from a list.
pub fn choice(ui: &mut Ui, name: &str, value: u16, called: &str, options: &[(u16, String)]) -> Option<u16> {
    if options.is_empty() {
        look::text(ui, called, Tone::Plain);
        return None;
    }
    let mut all: Vec<(u16, &str)> = options.iter().map(|(v, n)| (*v, n.as_str())).collect();
    if !all.iter().any(|(v, _)| *v == value) {
        all.insert(0, (value, called));
    }
    let mut new = value;
    let wide: f32 = all.iter().map(|(_, n)| look::button_width(ui, n)).sum();
    if all.len() <= 6 && wide < ui.available_width() - NAME {
        tidy_ui::segments(ui, &mut new, &all);
    } else {
        let choices: Vec<Choice<u16>> = all.iter().map(|(v, n)| Choice::new(*v, n)).collect();
        look::long_choice(ui, name, &mut new, &choices, 170.0);
    }
    (new != value).then_some(new)
}

/// A slider over whole numbers from 0 in steps, with the number to type after it. For a line whose controls
/// start at the right.
pub fn level(ui: &mut Ui, called: &str, value: u16, top: u16, step: u16, widest: f32) -> Option<u16> {
    const KNOB: f32 = 8.0;
    let step = step.max(1);
    let near = |v: f64| ((v / f64::from(step)).round() * f64::from(step)).clamp(0.0, f64::from(top)) as u16;
    let mut new = value;
    let mut typed = value;
    if look::number(ui, egui::DragValue::new(&mut typed).range(0..=top).speed(f64::from(step) / 4.0), NUMBER).changed() {
        new = near(f64::from(typed));
    }
    let t = Theme::of(ui.ctx());
    // a locked one says by what, which takes more room
    let name = if ui.is_enabled() { NAME } else { LOCKED };
    let width = (ui.available_width() - name).clamp(70.0, widest);
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::CONTROL), Sense::click_and_drag());
    let line = Rect::from_center_size(rect.center(), vec2(rect.width() - 2.0 * KNOB, 6.0));
    if let Some(p) = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked()) {
        new = near(f64::from(((p.x - line.left()) / line.width()).clamp(0.0, 1.0)) * f64::from(top));
    }
    if response.has_focus() {
        // the arrows are for the slider, not for going to the next control
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let by = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i32 - i.num_presses(egui::Key::ArrowLeft) as i32);
        if by != 0 {
            new = near(f64::from(i32::from(value) + by * i32::from(step)));
        }
    }
    let part = if top > 0 { f32::from(new.min(top)) / f32::from(top) } else { 0.0 };
    let long = line.expand2(vec2(KNOB, 0.0));
    let at = pos2(egui::lerp(line.x_range(), part), line.center().y);
    let p = ui.painter();
    p.rect_filled(long, 3.0, t.groove);
    p.rect_filled(long.with_max_x(at.x), 3.0, t.accent);
    if ui.is_enabled() {
        p.add(t.plate_shadow().as_shape(Rect::from_center_size(at, vec2(2.0 * KNOB, 2.0 * KNOB)), KNOB));
    }
    p.circle_filled(at, KNOB, if ui.is_enabled() { t.handle } else { t.handle.lerp_to_gamma(t.background, 0.55) });
    if response.has_focus() {
        p.circle_stroke(at, KNOB + 3.0, Stroke::new(2.0, t.accent));
    }
    if response.hovered() && ui.is_enabled() {
        ui.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(new), called));
    (new != value).then_some(new)
}

/// A choice with a picture above its name. Blue around the one there is now.
pub fn picture_card(ui: &mut Ui, name: &str, short: &str, chosen: bool, room: egui::Vec2, draw: impl FnOnce(&Ui, Rect)) -> egui::Response {
    let t = Theme::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(room, Sense::click());
    let on = ui.is_enabled();
    let fill = if response.hovered() && on { t.control.lerp_to_gamma(t.handle, 0.25) } else { t.control };
    if !chosen && on {
        ui.painter().add(t.plate_shadow().as_shape(rect, size::RADIUS));
    }
    ui.painter().rect_filled(rect, size::RADIUS, if chosen { t.groove } else { fill });
    let lines = if short.is_empty() { 20.0 } else { 36.0 };
    let bare = name.is_empty() || room.y < 60.0;
    let picture = if bare { rect.shrink(6.0) } else { rect.shrink(8.0).with_max_y(rect.bottom() - lines - 4.0) };
    draw(ui, picture);
    if !bare {
        let ink = if chosen { t.accent } else { t.text };
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let y = rect.bottom() - lines + 7.0;
        p.text(pos2(rect.center().x, y), egui::Align2::CENTER_CENTER, name, tidy_ui::theme::regular(size::BODY), ink);
        if !short.is_empty() {
            p.text(pos2(rect.center().x, y + 16.0), egui::Align2::CENTER_CENTER, short, tidy_ui::theme::regular(size::SMALL), t.dim);
        }
    }
    let edge = if chosen { Stroke::new(2.0, t.accent) } else { Stroke::new(1.0, t.border) };
    ui.painter().rect_stroke(rect, size::RADIUS, edge, egui::StrokeKind::Inside);
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), size::RADIUS + 2, Stroke::new(2.0, t.accent), egui::StrokeKind::Outside);
    }
    if !on {
        ui.painter().rect_filled(rect, size::RADIUS, t.card.gamma_multiply(0.5));
    } else if response.hovered() {
        ui.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, on, chosen, name));
    response
}

/// A small raised key with a sign on it, and its name for screen readers.
pub fn small_key(ui: &mut Ui, sign: &str, name: &str) -> egui::Response {
    let key = tidy_ui::button(ui, sign, tidy_ui::Button::Normal);
    key.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name));
    key.on_hover_text(name)
}

/// Fills two columns, or one where there is less room. `add` is told whether it is the right one.
pub fn two_columns(ui: &mut Ui, mut add: impl FnMut(&mut Ui, bool)) {
    const GAP: f32 = 14.0;
    let area = ui.available_rect_before_wrap();
    if area.width() < 680.0 {
        add(ui, false);
        add(ui, true);
        return;
    }
    let half = (area.width() - GAP) / 2.0;
    let mut left = ui.new_child(egui::UiBuilder::new().id_salt("left").max_rect(area.with_max_x(area.left() + half)));
    let mut right = ui.new_child(egui::UiBuilder::new().id_salt("right").max_rect(area.with_min_x(area.right() - half)));
    add(&mut left, false);
    add(&mut right, true);
    let end = left.min_rect().bottom().max(right.min_rect().bottom());
    ui.advance_cursor_after_rect(area.with_max_y(end));
}
