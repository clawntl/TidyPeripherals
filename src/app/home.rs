//! The list of devices, and the frame of a device's own page: its name, its state and its tabs.

use std::collections::HashMap;

use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};
use tidy_ui::theme::{regular, semibold};
use tidy_ui::{size, Button, Glyph, Status, Theme};

use super::{App, Msg, Tab, View};
use crate::art::{self, ArtKey};
use crate::device::DeviceKind;
use crate::hid;
use crate::look::{self, Tone};

/// Photos of devices that come with the app, loaded when first shown.
#[derive(Default)]
pub struct Pictures {
    loaded: HashMap<String, Option<egui::TextureHandle>>,
}

impl Pictures {
    /// A photo that comes with the app, for devices that have one.
    fn bundled(&mut self, ctx: &egui::Context, info: &crate::device::DeviceInfo) -> Option<egui::TextureHandle> {
        let (name, bytes): (&str, &'static [u8]) = match (info.id.as_str(), info.vendor_id, info.product_id) {
            ("attack-shark-r5-ultra", _, _) => ("attack-shark-r5-ultra", include_bytes!("../../assets/devices/attack-shark-r5-ultra.png")),
            ("ciy-x78", _, _) | (_, 0x258A, 0x0016) => ("ciy-x78", include_bytes!("../../assets/devices/ciy-x78.png")),
            (_, 0xFEED, 0x0620) => ("cooler-master-sk620", include_bytes!("../../assets/devices/cooler-master-sk620.png")),
            _ => return None,
        };
        self.loaded.entry(name.into()).or_insert_with(|| art::texture_from_bytes(ctx, name, bytes)).clone()
    }
}

/// The colour that says how something is.
pub(super) fn ink(t: &Theme, status: Status) -> Color32 {
    match status {
        Status::Good => t.good,
        Status::Warning => t.warning,
        Status::Error => t.error,
        Status::Plain | Status::Idle => t.dim,
    }
}

/// The picture above the name of a device's page.
fn tab_glyph(tab: Tab, kind: DeviceKind) -> Glyph {
    match tab {
        Tab::Keys => Glyph::Keyboard,
        Tab::Lighting => Glyph::Lamp,
        Tab::Mouse => Glyph::Meter,
        Tab::Macros => Glyph::Play,
        Tab::Picture => Glyph::Picture,
        Tab::Colour => Glyph::Drop,
        Tab::Motion => Glyph::Fast,
        Tab::Overlays => Glyph::Crosshair,
        Tab::Care => Glyph::Shield,
        Tab::Windows => Glyph::Window,
        Tab::Setup => Glyph::Sliders,
        Tab::Settings => match kind {
            DeviceKind::Mouse => Glyph::Mouse,
            DeviceKind::Monitor => Glyph::Monitor,
            // the keyboard itself stands for its keys
            _ => Glyph::Gear,
        },
    }
}

impl App {
    pub(super) fn open_device(&mut self, i: usize) {
        if self.selected != i {
            self.selected = i;
            self.tab = Tab::Keys;
        }
        self.view = View::Device;
    }

    /// "Mouse", "Keyboard", or for VIA keyboards the firmware they run ("QMK keyboard", "SMK keyboard").
    pub(super) fn kind_text(&self, i: usize) -> String {
        let d = &self.devices[i].driver;
        match d.as_qmk() {
            Some(q) => format!("{} keyboard", q.firmware_name()),
            None => d.info().kind.name().to_lowercase(),
        }
    }

    /// How a device is, in a few words.
    pub(super) fn device_state(&self, i: usize) -> (Status, &'static str) {
        let d = &self.devices[i];
        if d.needs_access {
            return (Status::Warning, "Needs access");
        }
        if let Some(q) = &d.qmk {
            if q.flashing() {
                return (Status::Warning, "Getting new firmware");
            }
            if q.awaiting_replug() {
                return (Status::Warning, "Unplug it and plug it back in");
            }
            if q.update_available().is_some() {
                return (Status::Good, "New firmware available");
            }
        }
        if d.monitor.as_ref().is_some_and(|m| m.trouble()) {
            return (Status::Warning, "Does not answer");
        }
        if d.receiver_only {
            return (Status::Warning, "Off or asleep: move it to wake it");
        }
        if d.dirty() {
            return (Status::Warning, "Changes not sent yet");
        }
        match d.connected {
            Some(true) => (Status::Good, "Connected"),
            Some(false) => (Status::Idle, "Not plugged in"),
            None => (Status::Idle, "Looking for it"),
        }
    }

    pub(super) fn home_page(&mut self, ui: &mut Ui) {
        let there = self.visible_devices();
        let hint = if there.is_empty() { "They show up here as soon as they are connected." } else { "Pick one to change its settings." };
        tidy_ui::heading(ui, "Devices", hint);
        if there.is_empty() {
            return self.nothing_there(ui);
        }
        const GAP: f32 = 14.0;
        let room = ui.available_width() - 8.0;
        let columns = (((room + GAP) / (280.0 + GAP)) as usize).clamp(1, there.len().max(3));
        let width = (room - GAP * (columns - 1) as f32) / columns as f32;
        let mut open = None;
        look::scroll(ui, "devices", |ui| {
            for line in there.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for &i in line {
                        if self.device_card(ui, i, vec2(width, 246.0)) {
                            open = Some(i);
                        }
                    }
                });
                ui.add_space(GAP - 6.0);
            }
        });
        if let Some(i) = open {
            self.open_device(i);
        }
    }

    fn nothing_there(&mut self, ui: &mut Ui) {
        let mut show = false;
        tidy_ui::stage(
            ui,
            460.0,
            |ui, place| {
                let kb = Rect::from_center_size(place.center() - vec2(50.0, 0.0), vec2(330.0, 150.0));
                art::keyboard_art(ui.painter(), kb, &art::generic_keys(), None, false);
                art::mouse_art(ui.painter(), Rect::from_center_size(place.center() + vec2(185.0, 5.0), vec2(75.0, 130.0)));
            },
            |ui| {
                tidy_ui::row(ui, "Connect a keyboard, a mouse or a monitor", "QMK keyboards with VIA, monitors with DDC/CI, and a few others", |ui| {
                    show = tidy_ui::button(ui, "Supported devices", Button::Normal).clicked();
                });
            },
        );
        if show {
            self.view = View::Settings;
            self.section = super::shell::Section::Devices;
        }
    }

    /// A device as a card to press: its picture, its name and how it is.
    fn device_card(&mut self, ui: &mut Ui, i: usize, room: egui::Vec2) -> bool {
        let t = Theme::of(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(room, Sense::click());
        let up = resp.hovered() || resp.has_focus();
        if up {
            ui.painter().add(t.plate_shadow().as_shape(rect, size::CARD_RADIUS));
            ui.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        ui.painter().rect_filled(rect, size::CARD_RADIUS, if up { t.plate } else { t.card });
        ui.painter().rect_stroke(rect, size::CARD_RADIUS, Stroke::new(1.0, if resp.has_focus() { t.accent } else { t.border }), StrokeKind::Inside);
        let picture = Rect::from_min_max(rect.min + vec2(18.0, 14.0), pos2(rect.right() - 18.0, rect.bottom() - 82.0));
        self.device_art(ui, i, picture, false);
        let info = self.devices[i].driver.info().clone();
        let what = format!("{}, {}", info.maker, self.kind_text(i));
        let (status, state) = self.device_state(i);
        let p = ui.painter();
        let line = |y: f32| pos2(rect.left() + 18.0, rect.bottom() - y);
        p.text(line(74.0), Align2::LEFT_TOP, &info.name, semibold(size::TITLE + 1.0), t.text);
        p.text(line(53.0), Align2::LEFT_TOP, what, regular(size::SMALL + 0.5), t.dim);
        let dot = line(24.0) + vec2(4.0, 0.0);
        match status {
            Status::Idle | Status::Plain => p.circle_stroke(dot, 3.3, Stroke::new(1.4, t.dim)),
            _ => p.circle_filled(dot, 4.0, ink(&t, status)),
        };
        let words = if status == Status::Warning { t.warning } else { t.text };
        p.text(dot + vec2(12.0, 0.0), Align2::LEFT_CENTER, state, regular(size::SMALL + 0.5), words);
        if let Some(b) = self.devices[i].mouse_status.battery {
            p.text(pos2(rect.right() - 18.0, dot.y), Align2::RIGHT_CENTER, format!("{b} %"), regular(size::SMALL + 0.5), t.dim);
        }
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}, {state}", info.name)));
        resp.clicked()
    }

    // -----------------------------------------------------------------------------------------
    // A device

    /// The pages a device has, with their names.
    fn tabs(&self) -> Vec<(Tab, &'static str)> {
        let caps = self.device().driver.capabilities();
        if caps.qmk {
            return self.qmk_tabs_available();
        }
        if caps.monitor {
            return self.monitor_tabs();
        }
        let has =
            [(caps.key_remap, Tab::Keys, "Keys"), (caps.lighting, Tab::Lighting, "Lighting"), (caps.mouse, Tab::Mouse, "Performance"), (true, Tab::Settings, "Device")];
        has.into_iter().filter(|h| h.0).map(|h| (h.1, h.2)).collect()
    }

    pub(super) fn device_page(&mut self, ui: &mut Ui) {
        self.fix_tab();
        let name = self.device().driver.info().name.clone();
        tidy_ui::heading_with(ui, &name, "", |ui| self.device_actions(ui));
        let kind = self.device().driver.info().kind;
        let tabs: Vec<(Tab, Glyph, &str)> = self.tabs().into_iter().map(|(tab, name)| (tab, tab_glyph(tab, kind), name)).collect();
        ui.horizontal(|ui| {
            tidy_ui::icon_tabs(ui, &mut self.tab, &tabs);
            // what the whole page is about: a layer, a profile
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match self.tab {
                Tab::Keys => self.layer_choice(ui),
                Tab::Mouse => self.profile_choice(ui),
                Tab::Lighting => self.light_choice(ui),
                _ => {}
            });
        });
        ui.add_space(8.0);
        let updating = self.device().qmk.as_ref().and_then(|q| q.fw_progress());
        if let Some((stage, done)) = updating.filter(|_| self.tab != Tab::Settings) {
            tidy_ui::card(ui, None, |ui| firmware_progress(ui, &stage, done));
        }
        let qmk = self.device().qmk.is_some();
        let monitor = self.device().monitor.is_some();
        tidy_ui::appear(ui, "tab", self.tab as u8, |ui| match (qmk, self.tab) {
            (_, tab) if monitor => self.monitor_page(ui, tab),
            (true, tab) => self.qmk_page(ui, tab),
            (_, Tab::Keys) => self.keys_page(ui),
            (_, Tab::Lighting) => self.lighting_page(ui),
            (_, Tab::Mouse) => self.mouse_page(ui),
            (_, Tab::Settings) => self.facts_page(ui),
            _ => {}
        });
    }

    /// At the right end of the title: how the device is, and what there is to do about it.
    fn device_actions(&mut self, ui: &mut Ui) {
        let t = Theme::of(ui.ctx());
        let d = self.device();
        let connected = d.connected == Some(true);
        if d.needs_access {
            let hint = "Adds a udev rule so that you can use this device without root. It asks for your password.";
            if tidy_ui::button(ui, "Allow access", Button::Primary).on_hover_text(hint).clicked() {
                let monitor = d.monitor.is_some();
                let ids = d.driver.usb_ids();
                self.off_thread(move || Msg::Access(if monitor { hid::install_monitor_access() } else { hid::install_udev_rules(&ids) }, monitor));
            }
            look::state(ui, "Linux needs your permission to use this device", t.warning);
            return;
        }
        if let Some(q) = &d.qmk {
            let (words, colour) = if q.awaiting_replug() {
                ("Unplug it and plug it back in", t.warning)
            } else if q.flashing() {
                ("Getting new firmware", t.warning)
            } else if connected {
                ("Saved on the keyboard as you go", t.good)
            } else {
                ("Plug it in to change it", t.dim)
            };
            if let Some(tag) = q.update_available() {
                if tidy_ui::icon_button(ui, Glyph::Download, &format!("Firmware {tag}"), Button::Normal).clicked() {
                    self.fw_popup = Some(self.selected);
                }
            }
            look::state(ui, words, colour);
            return;
        }
        if let Some(m) = &d.monitor {
            let (words, colour) = if m.trouble() { ("Does not answer", t.warning) } else { ("Saved on the monitor as you go", t.good) };
            look::state(ui, words, colour);
            return;
        }
        let dirty = d.dirty();
        let (words, colour) = match (connected, dirty) {
            (false, _) if d.receiver_only => ("Switch it on or move it", t.warning),
            (false, _) => ("Plug it in to apply changes", t.dim),
            (_, true) => ("Changes not sent yet", t.warning),
            _ => ("Up to date", t.good),
        };
        let battery = connected.then(|| battery_text(&d.mouse_status)).flatten();
        if d.driver.capabilities().key_remap || d.driver.capabilities().lighting || d.driver.capabilities().mouse {
            let name = if self.busy { "Sending\u{2026}" } else { "Apply" };
            if tidy_ui::button_enabled(ui, connected && dirty && !self.busy, name, Button::Primary).clicked() {
                self.apply(ui.ctx());
            }
        }
        look::state(ui, words, colour);
        if let Some((text, low)) = battery {
            look::state(ui, &text, if low { t.error } else { t.good });
        }
    }

    // -----------------------------------------------------------------------------------------
    // Pictures of the hardware

    /// The device's photo if the app has one, otherwise a drawing of it.
    pub(super) fn device_art(&mut self, ui: &Ui, i: usize, rect: Rect, legends: bool) {
        let info = self.devices[i].driver.info().clone();
        if let Some(texture) = self.pictures.bundled(ui.ctx(), &info) {
            art::photo(ui.painter(), rect, &texture);
        } else if info.kind == DeviceKind::Mouse {
            art::mouse_art(ui.painter(), rect);
        } else if info.kind == DeviceKind::Monitor {
            art::monitor::front(ui.painter(), rect);
        } else {
            let (keys, glow) = self.keyboard_keys(i);
            art::keyboard_art(ui.painter(), rect, &keys, glow, legends);
        }
    }

    /// The keys of a keyboard as they are drawn, and the colour of its light.
    pub(super) fn keyboard_keys(&self, i: usize) -> (Vec<ArtKey>, Option<Color32>) {
        let d = &self.devices[i];
        if let Some(q) = d.driver.as_qmk() {
            let snap = d.qmk.as_ref().and_then(|s| s.snap.as_ref());
            let glow = snap.and_then(|s| {
                let effect = s.values.get(&(3, 2)).and_then(|v| v.first().copied()).unwrap_or(0);
                let colour = s.values.get(&(3, 4))?;
                (effect != 0).then(|| art::hsv(colour[0], *colour.get(1).unwrap_or(&255)))
            });
            let Some(def) = q.definition() else {
                return (art::generic_keys(), glow);
            };
            let choices = snap.map(|s| def.unpack_options(s.layout_options)).unwrap_or_else(|| def.unpack_options(0));
            let custom = def.custom_keycodes.clone();
            let keys = def.visible_keys(&choices).into_iter().filter(|k| !k.encoder).map(|k| {
                let code = snap.and_then(|s| s.keymap.first()).and_then(|l| l.get(k.row as usize)).and_then(|r| r.get(k.col as usize)).copied();
                ArtKey {
                    rect: Rect::from_min_size(Pos2::new(k.x, k.y), vec2(k.w, k.h)),
                    second: k.second.map(|s| Rect::from_min_size(Pos2::new(k.x + s[0], k.y + s[1]), vec2(s[2], s[3]))),
                    label: code.map(|c| crate::qmk::keycodes::cap(c, &custom).0).unwrap_or_default(),
                }
            });
            return (keys.collect(), glow);
        }
        let layout = d.driver.layout();
        if layout.keys.is_empty() {
            return (art::generic_keys(), None);
        }
        let rect = |r: [f32; 4]| Rect::from_min_max(Pos2::new(r[0], r[1]), Pos2::new(r[2], r[3]));
        let keys = layout.keys.iter().map(|k| ArtKey { rect: rect(k.rect), second: k.second.map(rect), label: k.label.to_string() });
        (keys.collect(), None)
    }
}

/// The battery in words, and whether it is low.
pub(super) fn battery_text(s: &crate::device::MouseStatus) -> Option<(String, bool)> {
    let b = s.battery?;
    let more = if s.charging {
        ", charging"
    } else if s.wired {
        ", on the cable"
    } else {
        ""
    };
    Some((format!("Battery {b} %{more}"), b <= 15 && !s.charging))
}

/// How far an update of the firmware is.
pub(super) fn firmware_progress(ui: &mut Ui, stage: &str, done: f32) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        look::text(ui, stage, Tone::Plain);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| look::strong(ui, &format!("{:.0} %", done.clamp(0.0, 1.0) * 100.0)));
    });
    tidy_ui::progress(ui, stage, done);
    ui.add_space(4.0);
    look::small(ui, "Do not unplug the keyboard.", Tone::Warning);
    ui.add_space(6.0);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
}
