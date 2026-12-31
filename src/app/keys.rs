//! Keys: the keyboard as raised caps in a sunken plate, and below it what the chosen key can do. The same for
//! QMK keyboards, whose keys are sent as they are picked, and for the others, which have an Apply button.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Align2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};
use tidy_ui::theme::{regular, semibold};
use tidy_ui::{size, Button, Choice, Theme};

use super::App;
use crate::keycodes::{KeyAction, MouseAction, KEY_GROUPS, MEDIA, MOD_ALT, MOD_CTRL, MOD_SHIFT, MOD_WIN};
use crate::look::{self, Tone};
use crate::qmk::definition::{self, Definition};
use crate::qmk::keycodes::{self, CustomKeycode, KC_NO, KC_TRNS, MOD_CTL, MOD_GUI, MOD_RIGHT, MOD_SFT, QK_KB, QK_MACRO};
use crate::qmk::Job;

/// Width of the card about the chosen key.
const ABOUT: f32 = 232.0;

/// The kinds of function a key of a keyboard without QMK can get.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Key,
    Shortcut,
    Mouse,
    Media,
}

/// What a QMK key can be picked from.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Picker {
    #[default]
    Basic,
    Media,
    Mouse,
    Layers,
    Modifiers,
    Lighting,
    Macros,
    Qmk,
    Custom,
}

impl Picker {
    const ALL: [(Picker, &'static str); 9] = [
        (Picker::Basic, "Keys"),
        (Picker::Media, "Media"),
        (Picker::Mouse, "Mouse"),
        (Picker::Layers, "Layers"),
        (Picker::Modifiers, "Modifiers"),
        (Picker::Lighting, "Lighting"),
        (Picker::Macros, "Macros"),
        (Picker::Qmk, "QMK"),
        (Picker::Custom, "Custom"),
    ];
}

/// How a cap looks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cap {
    Plain,
    /// It does something else than out of the box, or than the layer below.
    Changed,
    /// It does what the layer below does, or nothing.
    Quiet,
    /// It cannot be changed.
    Locked,
}

/// Where keys go on the page: a plate just large enough for a keyboard of `keys` units, in the middle.
fn plate(ui: &mut Ui, keys: Vec2) -> (Rect, f32) {
    const EDGE: f32 = 10.0;
    let t = Theme::of(ui.ctx());
    let room = ui.available_size();
    let height = (room.x * 0.32).min(room.y * 0.5).clamp(180.0, 330.0);
    let scale = ((room.x - 2.0 * EDGE) / keys.x).min((height - 2.0 * EDGE) / keys.y);
    let (area, _) = ui.allocate_exact_size(vec2(room.x, keys.y * scale + 2.0 * EDGE), Sense::hover());
    let inside = Rect::from_center_size(area.center(), keys * scale);
    ui.painter().rect_filled(inside.expand(EDGE), size::GROOVE_RADIUS, t.groove);
    (inside, scale)
}

/// One key: raised, with one or two lines on it. `parts` are its rectangles (ISO Enter has two).
fn cap(ui: &Ui, resp: &Response, parts: &[Rect], look: Cap, chosen: bool, text: (&str, Option<&str>)) {
    let t = Theme::of(ui.ctx());
    let up = resp.hovered() && look != Cap::Locked;
    let (fill, ink, second) = match look {
        _ if chosen => (t.primary, t.on_primary, t.on_primary),
        Cap::Changed => (t.selected, t.selected_text, t.selected_text),
        Cap::Quiet => (t.groove.lerp_to_gamma(t.plate, if up { 0.8 } else { 0.45 }), t.dim, t.dim),
        Cap::Locked => (t.groove.lerp_to_gamma(t.plate, 0.45), t.dim, t.dim),
        Cap::Plain => (if up { t.control } else { t.plate }, t.text, t.dim),
    };
    let p = ui.painter();
    if !matches!(look, Cap::Quiet | Cap::Locked) || chosen {
        for r in parts {
            p.add(t.plate_shadow().as_shape(*r, 5));
        }
    }
    for r in parts {
        p.rect_filled(*r, 5, fill);
    }
    if resp.has_focus() {
        p.rect_stroke(parts[0].expand(2.0), 6, Stroke::new(2.0, t.accent), StrokeKind::Outside);
    }
    if up {
        ui.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let r = parts[0];
    let high = (r.height() * 0.28).clamp(8.5, size::BODY);
    let write = |y: f32, text: &str, size: f32, ink| {
        let mut size = size;
        let mut galley = p.layout_no_wrap(text.into(), regular(size), ink);
        // smaller before it is cut off
        if galley.size().x > r.width() - 5.0 {
            size = (size * (r.width() - 5.0) / galley.size().x).max(7.5);
            let mut job = egui::text::LayoutJob::simple_singleline(text.into(), regular(size), ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 3.0);
            galley = p.layout_job(job);
        }
        p.galley(pos2(r.center().x, r.center().y + y) - galley.size() / 2.0, galley, ink);
    };
    match text.1 {
        Some(second_line) => {
            write(-high * 0.58, text.0, high, ink);
            write(high * 0.68, second_line, high * 0.88, second);
        }
        None => write(0.0, text.0, high, ink),
    }
}

/// The chosen key, large, with what it does and what it is called.
/// Without a label, the place for one.
fn about_key(ui: &mut Ui, label: Option<(&str, Option<&str>)>, title: &str, lines: &[String]) {
    let t = Theme::of(ui.ctx());
    ui.horizontal(|ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(54.0, 54.0), Sense::hover());
        let look = if label.is_some() { Cap::Plain } else { Cap::Locked };
        cap(ui, &resp, &[r], look, label.is_some(), label.unwrap_or_default());
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(4.0);
            ui.add(egui::Label::new(look::inked(title, t.text).font(semibold(size::BODY))).wrap());
            for l in lines {
                look::small(ui, l, Tone::Dim);
            }
        });
    });
    ui.add_space(8.0);
}

/// Raised keys to pick from, under a small title. Those that do not fit `find` are left out.
fn grid<T: PartialEq + Copy>(ui: &mut Ui, title: &str, items: &[(T, String, String)], now: Option<T>, find: &str) -> Option<T> {
    let find = find.trim().to_lowercase();
    let mut fits = items.iter().filter(|(_, label, name)| find.is_empty() || label.to_lowercase().contains(&find) || name.to_lowercase().contains(&find)).peekable();
    fits.peek()?;
    if !title.is_empty() {
        tidy_ui::caption(ui, title);
    }
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
        for (value, label, name) in fits {
            let key = look::key(ui, if label.is_empty() { name } else { label }, now == Some(*value));
            if key.on_hover_text(name).clicked() {
                picked = Some(*value);
            }
        }
    });
    ui.add_space(6.0);
    picked
}

/// The choice of what to pick from: side by side, or a list where there is no room.
fn kinds<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)], room: f32) {
    let wide: f32 = options.iter().map(|o| ui.painter().layout_no_wrap(o.1.into(), regular(size::BODY), Theme::of(ui.ctx()).text).size().x + 28.0).sum();
    if wide * 0.9 < room {
        ui.scope(|ui| {
            ui.set_max_width(room);
            tidy_ui::segments(ui, value, options);
        });
    } else {
        let choices: Vec<Choice<T>> = options.iter().map(|o| Choice::new(o.0, o.1)).collect();
        look::long_choice(ui, "Kind of key", value, &choices, 170.0);
    }
}

impl App {
    /// Which layer the page is about, at the right end of the tabs.
    pub(super) fn layer_choice(&mut self, ui: &mut Ui) {
        let i = self.selected;
        if let Some(q) = self.devices[i].qmk.as_mut() {
            let layers = q.snap.as_ref().map_or(0, |s| s.layers);
            if layers == 0 {
                return;
            }
            if layers > 8 {
                let names: Vec<String> = (0..layers).map(|l| format!("Layer {l}")).collect();
                let choices: Vec<Choice<usize>> = names.iter().enumerate().map(|(l, n)| Choice::new(l, n)).collect();
                look::long_choice(ui, "Layer", &mut q.layer, &choices, 120.0);
            } else {
                let names: Vec<String> = (0..layers).map(|l| l.to_string()).collect();
                let options: Vec<(usize, &str)> = names.iter().enumerate().map(|(l, n)| (l, n.as_str())).collect();
                tidy_ui::segments(ui, &mut q.layer, &options);
                look::text(ui, "Layer", Tone::Dim);
            }
        } else if self.device().driver.capabilities().fn_layer {
            tidy_ui::segments(ui, &mut self.fn_layer, &[(false, "Normal"), (true, "With Fn held")]);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Keyboards without QMK

    pub(super) fn keys_page(&mut self, ui: &mut Ui) {
        self.draw_keys(ui);
        ui.add_space(12.0);
        self.key_editor(ui);
    }

    fn draw_keys(&mut self, ui: &mut Ui) {
        let d = &self.devices[self.selected];
        let layout = d.driver.layout().clone();
        let map = if self.fn_layer { &d.keys.fn_layer } else { &d.keys.normal };
        let (inside, scale) = plate(ui, vec2(layout.width, layout.height));
        let place = |q: [f32; 4]| Rect::from_min_max(inside.min + vec2(q[0], q[1]) * scale, inside.min + vec2(q[2], q[3]) * scale).shrink(1.0);
        let mut clicked = None;
        for k in &layout.keys {
            let parts: Vec<Rect> = std::iter::once(k.rect).chain(k.second).map(place).collect();
            let sense = if k.locked { Sense::hover() } else { Sense::click() };
            let whole = parts.iter().skip(1).fold(parts[0], |a, b| a.union(*b));
            let resp = ui.interact(whole, ui.scope_id().with(("key", k.id)), sense);
            let action = map.get(&k.id).copied().unwrap_or_default();
            let short = action.short();
            let (look, text) = if action != KeyAction::Default {
                (Cap::Changed, (short.as_ref(), Some(k.label)))
            } else {
                // the character with Shift above the key's own one, as printed on the cap
                let text = k.shifted.map_or((k.label, None), |s| (s, Some(k.label)));
                (if k.locked { Cap::Locked } else { Cap::Plain }, text)
            };
            cap(ui, &resp, &parts, look, self.selected_key == Some(k.id), text);
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, !k.locked, k.label));
            if resp.clicked() {
                clicked = Some((k.id, action));
            }
        }
        if let Some((id, action)) = clicked {
            self.selected_key = Some(id);
            // open what it is set to
            match action {
                KeyAction::Key { mods: 0, .. } => self.kind = Kind::Key,
                KeyAction::Key { mods, .. } => (self.kind, self.mods) = (Kind::Shortcut, mods),
                KeyAction::Mouse(_) => self.kind = Kind::Mouse,
                KeyAction::Media(_) => self.kind = Kind::Media,
                KeyAction::Default | KeyAction::Disabled => {}
            }
        }
    }

    fn key_editor(&mut self, ui: &mut Ui) {
        let (mut left, mut right) = look::halves(ui, ABOUT, 14.0);
        let Some(id) = self.selected_key else {
            look::sheet(&mut left, |ui| tidy_ui::note(ui, "Pick a key above to change it."));
            return;
        };
        let fn_layer = self.fn_layer;
        let d = &self.devices[self.selected];
        let label = d.driver.layout().keys.iter().find(|k| k.id == id).map_or("?", |k| k.label);
        let usual = d.driver.default_description(id, fn_layer);
        let map = if fn_layer { &d.keys.fn_layer } else { &d.keys.normal };
        let now = map.get(&id).copied().unwrap_or_default();
        let any = !map.is_empty();
        let mut new = None;
        let mut clear = false;
        look::sheet(&mut left, |ui| {
            let title = match now {
                KeyAction::Default => usual.clone(),
                KeyAction::Disabled => "Does nothing".into(),
                other => other.short().to_string(),
            };
            let mut lines = vec![if fn_layer { format!("Fn and {label}") } else { format!("Key {label}") }];
            if now != KeyAction::Default {
                lines.push(format!("Usually {usual}"));
            }
            about_key(ui, Some((label, None)), &title, &lines);
            ui.horizontal_wrapped(|ui| {
                if tidy_ui::button_enabled(ui, now != KeyAction::Default, "As usual", Button::Normal).clicked() {
                    new = Some(KeyAction::Default);
                }
                if tidy_ui::button_enabled(ui, now != KeyAction::Disabled, "Off", Button::Normal).clicked() {
                    new = Some(KeyAction::Disabled);
                }
            });
            ui.add_space(2.0);
            clear = tidy_ui::button_enabled(ui, any, "All keys as usual", Button::Normal).clicked();
        });
        look::sheet(&mut right, |ui| {
            ui.horizontal(|ui| {
                let room = ui.available_width() - 220.0;
                kinds(ui, &mut self.kind, &[(Kind::Key, "Keys"), (Kind::Shortcut, "Shortcuts"), (Kind::Mouse, "Mouse"), (Kind::Media, "Media")], room);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| tidy_ui::search(ui, &mut self.find, "Find a key", 180.0));
            });
            ui.add_space(4.0);
            let find = self.find.clone();
            if self.kind == Kind::Shortcut {
                ui.horizontal(|ui| {
                    look::text(ui, "Together with", Tone::Dim);
                    for (bit, name) in [(MOD_CTRL, "Ctrl"), (MOD_SHIFT, "Shift"), (MOD_ALT, "Alt"), (MOD_WIN, "Win")] {
                        let mut on = self.mods & bit != 0;
                        if look::tick(ui, &mut on, name).changed() && (on || self.mods != bit) {
                            self.mods ^= bit;
                            if let KeyAction::Key { mods: 1.., usage } = now {
                                new = Some(KeyAction::Key { mods: self.mods, usage });
                            }
                        }
                    }
                });
                ui.add_space(2.0);
            }
            look::scroll(ui, ("keys", self.kind as u8), |ui| match self.kind {
                Kind::Key | Kind::Shortcut => {
                    let mods = if self.kind == Kind::Key { 0 } else { self.mods };
                    let chosen = if let KeyAction::Key { mods: m, usage } = now { (m == mods).then_some(usage) } else { None };
                    for (title, keys) in KEY_GROUPS {
                        let items: Vec<(u8, String, String)> = keys.iter().map(|(u, n)| (*u, n.to_string(), n.to_string())).collect();
                        if let Some(usage) = grid(ui, &title.replace('&', "and"), &items, chosen, &find) {
                            new = Some(KeyAction::Key { mods, usage });
                        }
                    }
                }
                Kind::Mouse => {
                    let items = MouseAction::ALL.map(|m| (m, m.name().to_string(), m.name().to_string()));
                    let chosen = if let KeyAction::Mouse(m) = now { Some(m) } else { None };
                    new = new.or(grid(ui, "", &items, chosen, &find).map(KeyAction::Mouse));
                }
                Kind::Media => {
                    let items: Vec<(u16, String, String)> = MEDIA.iter().map(|(c, n)| (*c, n.to_string(), n.to_string())).collect();
                    let chosen = if let KeyAction::Media(c) = now { Some(c) } else { None };
                    new = new.or(grid(ui, "", &items, chosen, &find).map(KeyAction::Media));
                }
            });
        });
        let d = &mut self.devices[self.selected];
        let map = if fn_layer { &mut d.keys.fn_layer } else { &mut d.keys.normal };
        match new {
            _ if clear => map.clear(),
            Some(KeyAction::Default) => {
                map.remove(&id);
            }
            Some(action) if action != now => {
                map.insert(id, action);
            }
            _ => return,
        }
        d.keys_dirty = true;
        self.save();
    }

    // -----------------------------------------------------------------------------------------
    // QMK keyboards

    pub(super) fn qmk_keymap_page(&mut self, ui: &mut Ui, def: Option<Arc<Definition>>) {
        let Some(def) = def else {
            self.no_definition_card(ui);
            return;
        };
        let i = self.selected;
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        let Some(snap) = q.snap.as_ref() else { return };
        if snap.keymap.is_empty() {
            // read before the definition was known
            q.send(Job::Load(Some(def.clone())));
            q.snap = None;
            q.loading = true;
            return;
        }
        let keys = def.visible_keys(&def.unpack_options(snap.layout_options));
        let w = keys.iter().map(|k| k.x + k.w.max(k.second.map_or(0.0, |s| s[0] + s[2]))).fold(0.0f32, f32::max);
        let h = keys.iter().map(|k| k.y + k.h.max(k.second.map_or(0.0, |s| s[1] + s[3]))).fold(0.0f32, f32::max);
        let (inside, scale) = plate(ui, vec2(w, h));
        let place = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(inside.min + vec2(x, y) * scale, vec2(w, h) * scale).shrink(1.5);
        let layer = q.layer;
        let mut clicked = None;
        for k in &keys {
            let mut parts = vec![place(k.x, k.y, k.w, k.h)];
            parts.extend(k.second.map(|s| place(k.x + s[0], k.y + s[1], s[2], s[3])));
            let whole = parts.iter().skip(1).fold(parts[0], |a, b| a.union(*b));
            let resp = ui.interact(whole, ui.scope_id().with(("qmkkey", k.row, k.col)), Sense::click());
            let code = snap.keymap.get(layer).and_then(|l| l.get(k.row as usize)).and_then(|r| r.get(k.col as usize)).copied().unwrap_or(0);
            let look = match code {
                KC_TRNS | KC_NO => Cap::Quiet,
                _ if layer > 0 => Cap::Changed,
                _ => Cap::Plain,
            };
            let (main, sub) = keycodes::cap(code, &def.custom_keycodes);
            cap(ui, &resp, &parts, look, q.key == Some((k.row, k.col)), (&main, sub.as_deref()));
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, keycodes::describe(code, &def.custom_keycodes)));
            if resp.on_hover_text(format!("{}, matrix {},{}", keycodes::name(code), k.row, k.col)).clicked() {
                clicked = Some((k.row, k.col));
            }
        }
        q.key = clicked.or(q.key);
        ui.add_space(12.0);
        self.qmk_key_editor(ui, &def, &keys);
    }

    fn qmk_key_editor(&mut self, ui: &mut Ui, def: &Definition, keys: &[definition::Key]) {
        let i = self.selected;
        let find = &mut self.find;
        let Some(q) = self.devices[i].qmk.as_mut() else {
            return;
        };
        let (mut left, mut right) = look::halves(ui, ABOUT, 14.0);
        let Some(snap) = q.snap.as_ref() else { return };
        let layer = q.layer;
        let chosen = q.key;
        let current = chosen.map(|(row, col)| snap.keymap[layer][row as usize][col as usize]);
        let layers = snap.layers;
        let macros = snap.macros.clone();
        let macro_count = snap.macro_count;
        let custom = &def.custom_keycodes;
        let mut assign: Option<u16> = None;
        let kc = |code: u16| (code, keycodes::cap(code, custom).0, keycodes::name(code));

        look::sheet(&mut left, |ui| {
            let Some(((row, col), current)) = chosen.zip(current) else {
                about_key(ui, None, "No key chosen", &["Pick a key above to change it.".into()]);
                return;
            };
            let (main, sub) = keycodes::cap(current, custom);
            let mut lines = vec![keycodes::name(current), format!("Layer {layer}, row {row}, column {col}")];
            if let Some(text) = current.checked_sub(QK_MACRO).and_then(|n| macros.get(n as usize)).filter(|t| !t.is_empty()) {
                lines.push(format!("Types {text}"));
            }
            about_key(ui, Some((&main, sub.as_deref())), &keycodes::describe(current, custom), &lines);
            ui.horizontal_wrapped(|ui| {
                if tidy_ui::button_enabled(ui, current != KC_NO, "Off", Button::Normal).clicked() {
                    assign = Some(KC_NO);
                }
                if layer > 0 {
                    let below = tidy_ui::button_enabled(ui, current != KC_TRNS, "As the layer below", Button::Normal);
                    if below.on_hover_text("Transparent: it does whatever the layer below does").clicked() {
                        assign = Some(KC_TRNS);
                    }
                }
            });
        });
        // what can be picked is there already, for when a key is chosen
        if chosen.is_none() {
            right.disable();
        }
        look::sheet(&mut right, |ui| {
            let mut entered = false;
            ui.horizontal(|ui| {
                let options: Vec<(Picker, &str)> =
                    Picker::ALL.into_iter().filter(|(p, _)| (*p != Picker::Custom || !custom.is_empty()) && (*p != Picker::Macros || macro_count > 0)).collect();
                let room = ui.available_width() - 220.0;
                kinds(ui, &mut q.picker, &options, room);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let field = tidy_ui::search(ui, find, "Find, or type a code", 180.0);
                    entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    field.on_hover_text("Any QMK code works: KC_A, MO(1), LT(2, KC_SPC), LCTL(KC_C), MT(MOD_LSFT, KC_Z), QK_BOOT or a number like 0x7C00");
                });
            });
            ui.add_space(4.0);
            if !find.trim().is_empty() {
                if let Some(code) = keycodes::parse(find, custom) {
                    ui.horizontal(|ui| {
                        if tidy_ui::button(ui, &format!("Set {}", keycodes::name(code)), Button::Primary).clicked() || entered {
                            assign = Some(code);
                        }
                        look::text(ui, &keycodes::describe(code, custom), Tone::Dim);
                    });
                    ui.add_space(4.0);
                }
                look::scroll(ui, "found", |ui| {
                    let mut all: Vec<(u16, String, String)> = keycodes::all().iter().map(|k| (k.code, keycodes::cap(k.code, custom).0, k.short.to_string())).collect();
                    all.extend((0..custom.len() as u16).map(|n| kc(QK_KB + n)));
                    if let Some(c) = grid(ui, "Keys that fit", &all, current, find) {
                        assign = Some(c);
                    }
                });
                return;
            }
            look::scroll(ui, ("picker", q.picker as u8), |ui| {
                let mut one = |ui: &mut Ui, title: &str, items: &[(u16, String, String)]| {
                    if let Some(c) = grid(ui, title, items, current, "") {
                        assign = Some(c);
                    }
                };
                match q.picker {
                    Picker::Basic => {
                        let groups: [(&str, Vec<u16>); 7] = [
                            ("Letters", (0x04..=0x1D).collect()),
                            ("Numbers and symbols", (0x1E..=0x27).chain(0x2D..=0x38).chain([0x64]).collect()),
                            (
                                "Editing and navigation",
                                vec![0x29, 0x28, 0x2A, 0x2B, 0x2C, 0x39, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x52, 0x65],
                            ),
                            ("Function keys", (0x3A..=0x45).chain(0x68..=0x73).collect()),
                            ("Modifiers", (0xE0..=0xE7).collect()),
                            ("Number pad", (0x53..=0x63).chain([0x67, 0x85, 0x86]).collect()),
                            ("International and language", (0x87..=0x98).collect()),
                        ];
                        for (title, codes) in groups {
                            let items: Vec<_> = codes.into_iter().filter(|c| keycodes::lookup(*c).is_some()).map(kc).collect();
                            one(ui, title, &items);
                        }
                    }
                    Picker::Media => {
                        one(ui, "Media", &group_items("media", custom));
                        one(ui, "System", &group_items("system", custom));
                    }
                    Picker::Mouse => one(ui, "", &group_items("mouse", custom)),
                    Picker::Layers => {
                        for (title, base) in [
                            ("MO: on while the key is held", 0x5220u16),
                            ("TG: turns the layer on or off", 0x5260),
                            ("TO: switches to the layer", 0x5200),
                            ("TT: on while held; tapping a few times keeps it", 0x52C0),
                            ("OSL: for the next key only", 0x5280),
                            ("DF: the base layer until it is unplugged", 0x5240),
                        ] {
                            let items: Vec<_> = (0..layers as u16).map(|l| kc(base | l)).collect();
                            one(ui, title, &items);
                        }
                        tidy_ui::caption(ui, "LT: a key when tapped, a layer when held");
                        ui.horizontal(|ui| {
                            look::text(ui, "Layer", Tone::Dim);
                            let names: Vec<String> = (0..layers.min(16)).map(|l| l.to_string()).collect();
                            let options: Vec<(u8, &str)> = names.iter().enumerate().map(|(l, n)| (l as u8, n.as_str())).collect();
                            tidy_ui::segments(ui, &mut q.builder_layer, &options);
                            look::text(ui, "Key", Tone::Dim);
                            basic_choice(ui, "Key when tapped", &mut q.builder_key);
                            if tidy_ui::button(ui, "Set", Button::Normal).clicked() {
                                assign = Some(0x4000 | ((q.builder_layer as u16 & 0xF) << 8) | (q.builder_key & 0xFF));
                            }
                        });
                    }
                    Picker::Modifiers => {
                        one(ui, "Modifier keys", &group_items("modifiers", custom));
                        tidy_ui::caption(ui, "Shortcuts, and keys that do one thing when tapped and another when held");
                        ui.horizontal_wrapped(|ui| {
                            for (bit, name) in [(MOD_CTL, "Ctrl"), (MOD_SFT, "Shift"), (keycodes::MOD_ALT, "Alt"), (MOD_GUI, "Win"), (MOD_RIGHT, "Right-hand ones")] {
                                let mut on = q.builder_mods & bit != 0;
                                if look::tick(ui, &mut on, name).changed() {
                                    q.builder_mods = if on { q.builder_mods | bit } else { q.builder_mods & !bit };
                                }
                            }
                            look::text(ui, "Key", Tone::Dim);
                            basic_choice(ui, "Key", &mut q.builder_key);
                        });
                        let m = q.builder_mods & 0x1F;
                        let k = q.builder_key & 0xFF;
                        ui.horizontal_wrapped(|ui| {
                            let ok = m & 0x0F != 0;
                            if tidy_ui::button_enabled(ui, ok, "Set the shortcut", Button::Normal).clicked() {
                                assign = Some(0x0100 | ((m as u16) << 8) | k);
                            }
                            if tidy_ui::button_enabled(ui, ok, "Key when tapped, modifiers when held", Button::Normal).clicked() {
                                assign = Some(0x2000 | ((m as u16) << 8) | k);
                            }
                            let shot = tidy_ui::button_enabled(ui, ok, "For the next key only", Button::Normal);
                            if shot.on_hover_text("One-shot: the modifiers apply to the next key press").clicked() {
                                assign = Some(0x52A0 | m as u16);
                            }
                        });
                    }
                    Picker::Lighting => {
                        for (title, group) in [("RGB Matrix", "rgb_matrix"), ("Underglow", "underglow"), ("Backlight", "backlight"), ("LED Matrix", "led_matrix")] {
                            one(ui, title, &group_items(group, custom));
                        }
                    }
                    Picker::Macros => {
                        let items: Vec<_> = (0..macro_count as u16).map(|n| kc(QK_MACRO + n)).collect();
                        one(ui, "Plays a macro from the Macros tab", &items);
                    }
                    Picker::Qmk => {
                        one(ui, "QMK", &group_items("quantum", custom));
                        one(ui, "Magic: swap and lock keys", &group_items("magic", custom));
                    }
                    Picker::Custom => {
                        let items: Vec<_> = (0..custom.len() as u16).map(|n| kc(QK_KB + n)).collect();
                        one(ui, "", &items);
                    }
                }
            });
        });

        let Some((code, (row, col))) = assign.zip(chosen) else { return };
        if Some(code) != current {
            if let Some(s) = q.snap.as_mut() {
                s.keymap[layer][row as usize][col as usize] = code;
            }
            q.send(Job::SetKey { layer: layer as u8, row, col, code });
        }
        // move on to the next key, as VIA does
        let mut order: Vec<&definition::Key> = keys.iter().collect();
        order.sort_by(|a, b| (a.y.round() as i32, a.x).partial_cmp(&(b.y.round() as i32, b.x)).unwrap_or(std::cmp::Ordering::Equal));
        let next = order.iter().position(|k| (k.row, k.col) == (row, col)).and_then(|at| order.get(at + 1));
        q.key = next.map(|k| (k.row, k.col)).or(q.key);
    }

    fn no_definition_card(&mut self, ui: &mut Ui) {
        let info = self.device().driver.info().clone();
        let mut import = false;
        tidy_ui::card(ui, Some("This keyboard needs its VIA definition"), |ui| {
            ui.add_space(6.0);
            tidy_ui::note(
                ui,
                &format!(
                    "QMK keyboards do not describe where their keys are, so the keymap needs the keyboard's VIA definition, a JSON file. Look for {:04X}:{:04X} in \
                     github.com/the-via/keyboards (folder v3), or ask the keyboard's maker. Lighting and macros work without it.",
                    info.vendor_id, info.product_id
                ),
            );
            ui.add_space(6.0);
            import = tidy_ui::icon_button(ui, tidy_ui::Glyph::Folder, "Import the definition\u{2026}", Button::Primary).clicked();
            ui.add_space(6.0);
        });
        if import {
            self.import_definition();
        }
    }
}

fn group_items(group: &str, custom: &[CustomKeycode]) -> Vec<(u16, String, String)> {
    keycodes::all().iter().filter(|k| k.group == group).map(|k| (k.code, keycodes::cap(k.code, custom).0, k.short.to_string())).collect()
}

/// A list of plain keys: letters, numbers, editing keys, F-keys, modifiers.
pub(super) fn basic_choice(ui: &mut Ui, name: &str, code: &mut u16) {
    if *code == 0 {
        *code = 0x04;
    }
    let plain: Vec<(u16, String, &str)> = keycodes::all()
        .iter()
        .filter(|k| k.code <= 0xFF && (k.group == "basic" || k.group == "modifiers"))
        .map(|k| (k.code, keycodes::cap(k.code, &[]).0, k.short))
        .collect();
    let choices: Vec<Choice<u16>> = plain.iter().map(|(c, label, short)| Choice { note: short, ..Choice::new(*c, label) }).collect();
    look::long_choice(ui, name, code, &choices, 170.0);
}

/// A name in the middle of a place, for a drawing without room for more.
pub(super) fn middle(ui: &Ui, at: Rect, text: &str) {
    ui.painter().text(at.center(), Align2::CENTER_CENTER, text, regular(size::BODY), Theme::of(ui.ctx()).dim);
}
