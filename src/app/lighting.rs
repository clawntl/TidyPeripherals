//! Lighting: the effects at the left, and the chosen one's settings next to the keyboard in its light.

use std::collections::HashMap;

use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};
use tidy_ui::{size, Button, Choice, Row, Theme};

use super::App;
use crate::art;
use crate::look::{self, Tone};
use crate::qmk::menus::{self, Control, ControlKind};
use crate::qmk::{keycodes, Job};

/// Width of the list of effects.
const LIST: f32 = 224.0;

/// How a keyboard is lit, for its picture.
#[derive(Clone, Copy)]
enum Light {
    Off,
    One(Color32),
    /// The colours of the rainbow, moving this fast.
    Rainbow(f32),
    /// Some neighbouring colours, from this one on.
    Group(f32),
}

/// The keyboard in the light of the chosen effect.
fn lit(ui: &mut Ui, keys: &[art::ArtKey], light: Light, bright: f32) {
    let t = Theme::of(ui.ctx());
    let Some(first) = keys.first() else { return };
    let all = keys.iter().flat_map(|k| std::iter::once(k.rect).chain(k.second)).fold(first.rect, |a, b| a.union(b));
    const EDGE: f32 = 9.0;
    let room = vec2(ui.available_width(), (ui.available_height() * 0.42).clamp(120.0, 230.0));
    let scale = ((room.x - 2.0 * EDGE) / all.width()).min((room.y - 2.0 * EDGE) / all.height());
    let (area, _) = ui.allocate_exact_size(vec2(room.x, all.height() * scale + 2.0 * EDGE), Sense::hover());
    let inside = Rect::from_center_size(area.center(), all.size() * scale);
    let p = ui.painter();
    p.rect_filled(inside.expand(EDGE), size::GROOVE_RADIUS, t.groove);
    let now = ui.input(|i| i.time) as f32;
    let gap = (scale * all.width() / 700.0).clamp(0.8, 1.6);
    for k in keys {
        let across = (k.rect.left() - all.left()) / all.width();
        let colour = match light {
            Light::Off => art::unlit(&t),
            Light::One(c) => c,
            Light::Rainbow(speed) => art::hue(across + now * 0.04 * speed),
            Light::Group(from) => art::hue(from + across * 0.1),
        };
        let colour = if matches!(light, Light::Off) { colour } else { t.plate.lerp_to_gamma(colour, 0.15 + 0.63 * bright) };
        for r in std::iter::once(k.rect).chain(k.second) {
            let r = Rect::from_min_size(inside.min + (r.min - all.min) * scale, r.size() * scale).shrink(gap);
            p.rect_filled(r, 3, colour);
        }
    }
    if matches!(light, Light::Rainbow(speed) if speed > 0.0) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    ui.add_space(12.0);
}

/// A list of effects to choose from, with what is chosen raised.
fn effect_list(ui: &mut Ui, names: impl Iterator<Item = (String, bool)>) -> Option<usize> {
    let mut picked = None;
    look::well_list(ui, "effects", |ui| {
        for (i, (name, selected)) in names.enumerate() {
            if tidy_ui::list_row(ui, Row { name: &name, selected, ..Row::default() }).clicked() && !selected {
                picked = Some(i);
            }
        }
    });
    picked
}

/// A slider over whole numbers.
fn whole(ui: &mut Ui, name: &str, value: i64, range: std::ops::RangeInclusive<i64>) -> Option<i64> {
    let mut v = value as f64;
    let track = (ui.available_width() - 78.0 - ui.spacing().item_spacing.x).clamp(80.0, 220.0);
    look::linear(ui, name, &mut v, *range.start() as f64..=*range.end() as f64, 0, "", track).changed().then_some(v.round() as i64).filter(|v| *v != value)
}

impl App {
    // -----------------------------------------------------------------------------------------
    // Keyboards without QMK

    pub(super) fn lighting_page(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let keys = self.keyboard_keys(i).0;
        let d = &mut self.devices[i];
        let driver = d.driver.clone();
        let effects = driver.effects();
        let mut changed = false;
        let (mut left, mut right) = look::halves(ui, LIST, 18.0);
        let now = d.lighting.effect.min(effects.len().saturating_sub(1));
        if let Some(e) = effect_list(&mut left, effects.iter().enumerate().map(|(i, e)| (e.name.to_string(), i == now))) {
            d.lighting.effect = e;
            changed = true;
        }
        let at = d.lighting.effect.min(effects.len().saturating_sub(1));
        let Some(info) = effects.get(at).copied() else { return };
        let set = d.lighting.per_effect.get(at).copied();
        let level = if info.any_colour { Some(d.lighting.any.brightness) } else { set.map(|s| s.brightness) };
        let bright = level.map_or(1.0, |b| f32::from(b) / f32::from(driver.max_brightness()));
        let light = match set.and_then(|s| s.colour) {
            _ if info.off => Light::Off,
            _ if info.any_colour => Light::One(art::rgb(d.lighting.any.rgb)),
            _ if info.groups > 0 => Light::Group(0.55 + 0.1 * f32::from(d.lighting.group)),
            Some(c) if info.colour => Light::One(art::rgb(driver.colours()[c as usize].rgb)),
            _ => Light::Rainbow(if info.speed { set.map_or(3.0, |s| f32::from(s.speed)) } else { 0.0 }),
        };
        let ui = &mut right;
        lit(ui, &keys, light, bright);
        look::scroll(ui, "light", |ui| {
            tidy_ui::card(ui, Some(info.name), |ui| {
                let mut before = false;
                let mut next = |ui: &mut Ui| {
                    if std::mem::replace(&mut before, true) {
                        tidy_ui::rule(ui);
                    }
                };
                if info.off {
                    next(ui);
                    ui.add_space(6.0);
                    tidy_ui::note(ui, "The lights are switched off.");
                    ui.add_space(6.0);
                }
                let labels = driver.brightness_labels();
                let label = |level: u8| labels.get(usize::from(level).saturating_sub(1)).cloned().unwrap_or_default();
                if info.any_colour {
                    let any = &mut d.lighting.any;
                    next(ui);
                    ui.add_space(8.0);
                    let [r, g, b] = any.rgb;
                    let (h, s) = art::parse_hex(&format!("{r:02x}{g:02x}{b:02x}")).unwrap_or((0, 0));
                    if let Some((h, s)) = colour_picker(ui, "x78-any-colour", h, s) {
                        let c = art::hsv(h, s);
                        any.rgb = [c.r(), c.g(), c.b()];
                        changed = true;
                    }
                    ui.add_space(6.0);
                    next(ui);
                    tidy_ui::row(ui, "Brightness", &label(any.brightness), |ui| {
                        if let Some(v) = whole_right(ui, "Brightness", any.brightness.into(), 1..=driver.max_brightness().into()) {
                            any.brightness = v as u8;
                            changed = true;
                        }
                    });
                    next(ui);
                    ui.add_space(4.0);
                    look::small(
                        ui,
                        "The whole keyboard in one colour. It is kept in colour group M5 on the keyboard (Fn+5 switches back to it); groups M1 to M4 stay as they are.",
                        Tone::Dim,
                    );
                    ui.add_space(6.0);
                }
                if info.groups > 0 {
                    next(ui);
                    tidy_ui::row(ui, "Colour group", "The groups are stored on the keyboard", |ui| {
                        let names: Vec<String> = (1..=info.groups).map(|g| format!("M{g}")).collect();
                        let options: Vec<(u8, &str)> = names.iter().enumerate().map(|(g, n)| (g as u8, n.as_str())).collect();
                        changed |= tidy_ui::segments(ui, &mut d.lighting.group, &options);
                    });
                }
                let Some(s) = d.lighting.per_effect.get_mut(at) else { return };
                if info.colour {
                    next(ui);
                    let name = s.colour.and_then(|c| driver.colours().get(c as usize)).map_or("Colourful", |c| c.name);
                    tidy_ui::row(ui, "Colour", name, |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if info.colourful && swatch(ui, None, s.colour.is_none(), "Colourful") {
                                s.colour = None;
                                changed = true;
                            }
                            for (c, colour) in driver.colours().iter().enumerate().rev() {
                                if swatch(ui, Some(art::rgb(colour.rgb)), s.colour == Some(c as u8), colour.name) {
                                    s.colour = Some(c as u8);
                                    changed = true;
                                }
                            }
                        });
                    });
                }
                if info.speed {
                    next(ui);
                    tidy_ui::row(ui, "Speed", "", |ui| {
                        if let Some(v) = whole_right(ui, "Speed", s.speed.into(), 1..=driver.max_speed().into()) {
                            s.speed = v as u8;
                            changed = true;
                        }
                    });
                }
                if info.brightness {
                    next(ui);
                    tidy_ui::row(ui, "Brightness", &label(s.brightness), |ui| {
                        if let Some(v) = whole_right(ui, "Brightness", s.brightness.into(), 1..=driver.max_brightness().into()) {
                            s.brightness = v as u8;
                            changed = true;
                        }
                    });
                }
                if info.direction {
                    next(ui);
                    tidy_ui::row(ui, "Direction", "", |ui| changed |= tidy_ui::segments(ui, &mut s.direction, &[(0, "Forward"), (1, "Reverse")]));
                }
            });
        });
        if changed {
            self.devices[i].lighting_dirty = true;
            self.save();
        }
    }

    // -----------------------------------------------------------------------------------------
    // QMK keyboards: whatever menus their definition has

    /// Which lights the page is about, if the keyboard has more than one kind.
    pub(super) fn light_choice(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let Some(q) = self.devices[i].qmk.as_mut() else { return };
        let Some(snap) = &q.snap else { return };
        let names: Vec<String> = snap.menus.iter().flat_map(|m| m.sections.iter().map(|s| if s.label == m.label { m.label.clone() } else { s.label.clone() })).collect();
        q.section = q.section.min(names.len().saturating_sub(1));
        if names.len() > 1 {
            let choices: Vec<Choice<usize>> = names.iter().enumerate().map(|(i, n)| Choice::new(i, n)).collect();
            look::long_choice(ui, "Lights", &mut q.section, &choices, 180.0);
        }
    }

    pub(super) fn qmk_lighting_page(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let keys = self.keyboard_keys(i).0;
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        let Some(snap) = q.snap.as_mut() else { return };
        let menus = snap.menus.clone();
        // values by name, for showIf
        let named: HashMap<String, i64> = menus
            .iter()
            .flat_map(|m| m.sections.iter())
            .flat_map(|s| s.controls.iter())
            .map(|c| (c.key.clone(), c.number(snap.values.get(&(c.channel, c.id)).map(Vec::as_slice).unwrap_or(&[]))))
            .collect();
        let Some(section) = menus.iter().flat_map(|m| m.sections.iter()).nth(q.section) else { return };
        let shown = |c: &Control| c.show_if.as_ref().is_none_or(|e| menus::show_if(e, &named));
        let bytes = |c: &Control| snap.values.get(&(c.channel, c.id)).cloned().unwrap_or_else(|| vec![0; c.len()]);
        let mut changes: Vec<(u8, u8, Vec<u8>)> = Vec::new();
        // a long list of effects has the left side for itself
        let effects = section.controls.iter().find_map(|c| match &c.kind {
            ControlKind::Dropdown(o) if o.len() > 6 && shown(c) => Some((c, o)),
            _ => None,
        });
        let area = ui.available_rect_before_wrap();
        let mut right = if let Some((c, options)) = effects {
            let (mut left, right) = look::halves(ui, LIST, 18.0);
            let now = c.number(&bytes(c));
            if let Some(n) = effect_list(&mut left, options.iter().map(|(name, v)| (name.clone(), *v == now))) {
                changes.push((c.channel, c.id, c.bytes(options[n].1)));
            }
            right
        } else {
            ui.new_child(egui::UiBuilder::new().max_rect(area))
        };
        let ui = &mut right;
        let colour = section.controls.iter().find(|c| matches!(c.kind, ControlKind::Color));
        let find = |word: &str| section.controls.iter().find(|c| matches!(c.kind, ControlKind::Range { .. }) && c.label.to_lowercase().contains(word));
        let part = |c: Option<&Control>| {
            c.map_or(1.0, |c| if let ControlKind::Range { min, max } = c.kind { (c.number(&bytes(c)) - min) as f32 / (max - min).max(1) as f32 } else { 1.0 })
        };
        let name = effects.and_then(|(c, o)| o.iter().find(|(_, v)| *v == c.number(&bytes(c)))).map(|(n, _)| n.clone());
        let off = name.as_ref().is_some_and(|n| n.to_lowercase().contains("off"));
        let light = match colour {
            _ if off => Light::Off,
            Some(c) if shown(c) => {
                let v = bytes(c);
                Light::One(art::hsv(v.first().copied().unwrap_or(0), v.get(1).copied().unwrap_or(255)))
            }
            _ => Light::Rainbow(1.0 + 4.0 * part(find("speed"))),
        };
        if effects.is_some() || colour.is_some() {
            lit(ui, &keys, light, part(find("brightness")));
        }
        look::scroll(ui, ("light", q.section), |ui| {
            tidy_ui::card(ui, Some(name.as_deref().unwrap_or(&section.label)), |ui| {
                let mut before = false;
                for c in &section.controls {
                    if effects.is_some_and(|(e, _)| std::ptr::eq(e, c)) {
                        continue;
                    }
                    let visible = shown(c);
                    if !visible && !matches!(c.kind, ControlKind::Color) {
                        continue;
                    }
                    if std::mem::replace(&mut before, true) {
                        tidy_ui::rule(ui);
                    }
                    if !visible {
                        // Say why there is no colour, and offer an effect that uses one.
                        let solid = effects.and_then(|(e, o)| o.iter().find(|(l, _)| l.to_lowercase().starts_with("solid")).map(|(l, v)| (e, l, *v)));
                        tidy_ui::row(ui, &c.label, "This effect makes its own colours", |ui| {
                            if let Some((e, label, v)) = solid {
                                if tidy_ui::button(ui, &format!("Switch to {label}"), Button::Normal).clicked() {
                                    changes.push((e.channel, e.id, e.bytes(v)));
                                }
                            }
                        });
                    } else if let Some(new) = control(ui, c, &bytes(c)) {
                        changes.push((c.channel, c.id, new));
                    }
                }
            });
        });
        for (channel, id, data) in &changes {
            snap.values.insert((*channel, *id), data.clone());
        }
        for (channel, id, data) in changes {
            q.send(Job::SetValue { channel, id, data });
        }
    }
}

/// [`whole`] in a row, which is laid out from its right end.
fn whole_right(ui: &mut Ui, name: &str, value: i64, range: std::ops::RangeInclusive<i64>) -> Option<i64> {
    let width = ui.available_width().min(220.0 + 78.0 + ui.spacing().item_spacing.x);
    ui.allocate_ui_with_layout(vec2(width, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| whole(ui, name, value, range)).inner
}

/// One setting of a menu; its new bytes when it was changed.
fn control(ui: &mut Ui, c: &Control, now: &[u8]) -> Option<Vec<u8>> {
    let value = c.number(now);
    match &c.kind {
        ControlKind::Range { min, max } => tidy_ui::row(ui, &c.label, "", |ui| whole_right(ui, &c.label, value.clamp(*min, *max), *min..=*max)).map(|v| c.bytes(v)),
        ControlKind::Dropdown(options) => {
            let mut v = value;
            let letters: usize = options.iter().map(|o| o.0.chars().count()).sum();
            let changed = tidy_ui::row(ui, &c.label, "", |ui| {
                if options.len() <= 4 && letters <= 36 {
                    let all: Vec<(i64, &str)> = options.iter().map(|(n, v)| (*v, n.as_str())).collect();
                    tidy_ui::segments(ui, &mut v, &all)
                } else {
                    let all: Vec<Choice<i64>> = options.iter().map(|(n, v)| Choice::new(*v, n)).collect();
                    look::long_choice(ui, &c.label, &mut v, &all, 200.0)
                }
            });
            changed.then(|| c.bytes(v))
        }
        ControlKind::Toggle { off, on } => {
            let mut b = value == *on;
            let changed = tidy_ui::row(ui, &c.label, "", |ui| tidy_ui::switch(ui, &c.label, &mut b)).changed();
            changed.then(|| c.bytes(if b { *on } else { *off }))
        }
        ControlKind::Color => {
            ui.add_space(8.0);
            let (h, s) = (now.first().copied().unwrap_or(0), now.get(1).copied().unwrap_or(255));
            let new = colour_picker(ui, (c.channel, c.id), h, s);
            ui.add_space(6.0);
            new.map(|(h, s)| vec![h, s])
        }
        ControlKind::Keycode => {
            tidy_ui::row(ui, &c.label, "", |ui| look::mono(ui, &keycodes::name(value as u16), Tone::Plain));
            None
        }
    }
}

/// A round colour to choose; without one, all of them.
fn swatch(ui: &mut Ui, colour: Option<Color32>, on: bool, name: &str) -> bool {
    let t = Theme::of(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let (p, c) = (ui.painter(), rect.center());
    match colour {
        Some(colour) => {
            p.circle_filled(c, 10.0, colour);
            p.circle_stroke(c, 10.0, Stroke::new(1.0, t.border));
        }
        None => {
            const PARTS: u32 = 36;
            let mut wheel = egui::Mesh::default();
            wheel.colored_vertex(c, art::WHITE);
            for i in 0..=PARTS {
                let turn = i as f32 / PARTS as f32;
                wheel.colored_vertex(c + 10.0 * egui::Vec2::angled(turn * std::f32::consts::TAU), art::hue(turn));
                if i > 0 {
                    wheel.add_triangle(0, i, i + 1);
                }
            }
            p.add(egui::Shape::mesh(wheel));
        }
    }
    if on || resp.hovered() || resp.has_focus() {
        p.circle_stroke(c, 13.0, Stroke::new(2.0, if on || resp.has_focus() { t.accent } else { t.border }));
    }
    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, name));
    resp.on_hover_text(name).clicked()
}

/// A hue × saturation area, a hex field and some presets. Brightness has its own slider.
fn colour_picker(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, h: u8, s: u8) -> Option<(u8, u8)> {
    let t = Theme::of(ui.ctx());
    let id = egui::Id::unique(("colour", id));
    let mut out = None;
    // the area: hue left to right, saturation top (full) to bottom (white)
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::click_and_drag());
    let mut mesh = egui::Mesh::default();
    const STEPS: u32 = 48;
    for i in 0..=STEPS {
        let part = i as f32 / STEPS as f32;
        let x = rect.left() + part * rect.width();
        mesh.colored_vertex(pos2(x, rect.top()), art::hsv((part * 255.0).round() as u8, 255));
        mesh.colored_vertex(pos2(x, rect.bottom()), art::WHITE);
        if i > 0 {
            let k = i * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    let p = ui.painter();
    p.add(egui::Shape::mesh(mesh));
    // rounds the corners off
    p.rect_stroke(rect, size::RADIUS + 3, Stroke::new(4.0, t.card), StrokeKind::Outside);
    p.rect_stroke(rect, size::RADIUS, Stroke::new(3.0, t.card), StrokeKind::Middle);
    p.rect_stroke(rect.shrink(1.0), size::RADIUS, Stroke::new(1.0, t.border), StrokeKind::Middle);
    let mark = Pos2::new(rect.left() + f32::from(h) / 255.0 * rect.width(), rect.top() + (1.0 - f32::from(s) / 255.0) * rect.height());
    let mark = rect.shrink(7.0).clamp(mark);
    p.add(t.plate_shadow().as_shape(Rect::from_center_size(mark, vec2(20.0, 20.0)), 10));
    p.circle_filled(mark, 10.0, art::WHITE);
    p.circle_filled(mark, 7.5, art::hsv(h, s));
    if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let part = |v: f32, from: f32, size: f32| (((v - from) / size).clamp(0.0, 1.0) * 255.0).round() as u8;
        out = Some((part(at.x, rect.left(), rect.width()), 255 - part(at.y, rect.top(), rect.height())));
    }
    if resp.hovered() {
        ui.set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    resp.widget_info(|| WidgetInfo::labeled(Role::ColorWell, true, "Colour"));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let now = out.unwrap_or((h, s));
        let c = art::hsv(now.0, now.1);
        let hex = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
        let mut text: String = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| hex.clone());
        let edit = look::code_field(ui, &mut text, "#RRGGBB", 96.0);
        if edit.changed() {
            out = art::parse_hex(&text).or(out);
        }
        if edit.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, text));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let presets = [
                ("Red", 0u8, 255u8),
                ("Orange", 21, 255),
                ("Yellow", 43, 255),
                ("Green", 85, 255),
                ("Cyan", 128, 255),
                ("Blue", 170, 255),
                ("Purple", 191, 255),
                ("Pink", 234, 200),
                ("White", 0, 0),
            ];
            for (name, hh, ss) in presets.into_iter().rev() {
                if swatch(ui, Some(art::hsv(hh, ss)), (h, s) == (hh, ss), name) {
                    out = Some((hh, ss));
                }
            }
        });
    });
    out.filter(|new| *new != (h, s))
}
