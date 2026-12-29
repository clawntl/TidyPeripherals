//! What the menu of the icon next to the clock has of a monitor: a few settings that are changed often.

use tidy_ui::Glyph;

use super::{MonitorState, Tab, CARDS};
use crate::app::tray::{Id, Item, Level};
use crate::monitor::feature::{Feature, Shape};
use crate::monitor::Job;

/// The tiles that are there at first, in this order.
const TILES: [(&str, &str, Glyph); 15] = [
    ("mode", "Mode", Glyph::Picture),
    ("blue-light", "Blue light filter", Glyph::Eye),
    ("shadows", "Shadow Boost", Glyph::Contrast),
    ("overdrive", "Overdrive", Glyph::Fast),
    ("crosshair", "Crosshair", Glyph::Crosshair),
    ("fps", "Frame rate", Glyph::Meter),
    ("space", "Colour space", Glyph::Drop),
    ("temperature", "Colour temp.", Glyph::Drop),
    ("gamma", "Gamma", Glyph::Drop),
    ("contrast", "Contrast", Glyph::Contrast),
    ("vrr", "Variable refresh", Glyph::Fast),
    ("hdr", "HDR mode", Glyph::Sun),
    ("timer", "Timer", Glyph::Meter),
    ("dimming", "Dimming", Glyph::Contrast),
    ("aura", "Aura", Glyph::Lamp),
];
/// Not as tiles: what can take the picture away asks first, in the window; the menu has sliders for the light and
/// the sound; and nobody changes the monitor's own menu from here.
const EXCEPT: [&str; 17] = [
    "input",
    "windows",
    "window-main",
    "window-second",
    "window-third",
    "window-fourth",
    "window-size",
    "kvm",
    "boost",
    "power",
    "reset",
    "brightness",
    "volume",
    "mute",
    "language",
    "menu-time",
    "menu-clear",
];
/// More values than this are a slider, not a list.
const LIST: u16 = 12;
const LEVELS: [(&str, Glyph); 2] = [("brightness", Glyph::Sun), ("volume", Glyph::Speaker)];

impl MonitorState {
    /// A setting that can be used: not one that has to be tried first.
    fn quick(&self, id: &str) -> Option<&'static Feature> {
        let (f, snap) = (self.feature(id)?, self.snap.as_ref()?);
        (!snap.untried(f)).then_some(f)
    }

    /// Every setting that can be a tile: those that are there at first, then the others as on the pages.
    pub fn quick_items(&self) -> Vec<Item> {
        let others = CARDS.iter().flat_map(|c| c.ids.iter().map(move |id| (*id, c)));
        let others = others.filter(|(id, _)| !EXCEPT.contains(id) && !TILES.iter().any(|t| t.0 == *id));
        let first = TILES.iter().filter_map(|(id, name, glyph)| self.quick_item(id, Some(name), *glyph));
        first.chain(others.filter_map(|(id, card)| self.quick_item(id, None, glyph(id, card.tab)))).collect()
    }

    /// `name` is for the tile, if it is there at first.
    fn quick_item(&self, id: &str, name: Option<&str>, glyph: Glyph) -> Option<Item> {
        let snap = self.snap.as_ref()?;
        let (f, now) = (self.quick(id)?, self.value(id)?);
        let step = f.slider_step(&snap.model.caps).max(1);
        let (mut options, mut slide) = (Vec::new(), None);
        match f.shape {
            Shape::Choice { .. } => options = snap.options(f).into_iter().map(|(v, n)| (v.into(), n)).collect(),
            Shape::Range { .. } if snap.top(f) / step > LIST => slide = Some((snap.top(f).into(), step.into(), snap.times(f).into())),
            Shape::Range { .. } => options = (0..=snap.top(f)).step_by(step.into()).map(|v| (v.into(), snap.called(f, v))).collect(),
            Shape::Switch { off, on } => options = vec![(off.into(), "Off".into()), (on.into(), "On".into())],
            _ => return None,
        }
        if options.len() < 2 && slide.is_none() {
            return None;
        }
        // on its page, the card says what it belongs to
        let label = match id {
            "crosshair-x" | "crosshair-y" => format!("Crosshair {}", f.name.to_lowercase()),
            "counter-x" | "counter-y" => format!("Counter {}", f.name.to_lowercase()),
            _ if id.ends_with("-strength") => format!("{} strength", f.name),
            _ => f.name.to_string(),
        };
        let off = options.iter().find(|(_, n)| n == "Off").map(|(v, _)| *v);
        let (name_, value) = (name.or(short(id)).unwrap_or(&label), snap.called(f, now));
        let known = options.is_empty() || options.iter().any(|(v, _)| *v == i64::from(now));
        let both = format!("{name_} {value}");
        let shown = match off {
            Some(_) => name_.to_string(),
            None if id == "mode" => value,
            None if !known => name_.to_string(),
            None if both.chars().count() <= 17 => both,
            // the value says more, if it is not only a number
            None if value.chars().any(char::is_alphabetic) => value,
            None => name_.to_string(),
        };
        Some(Item { id: Id::Monitor(f.id), label, shown, glyph, now: now.into(), options, slide, off, locked: snap.lock(f).is_some(), first: name.is_some() })
    }

    pub fn quick_levels(&self) -> Vec<Level> {
        let Some(snap) = &self.snap else { return Vec::new() };
        let level = |(id, glyph): &(&str, Glyph)| {
            let (f, now) = (self.quick(id)?, self.value(id)?);
            let mute = self.quick("mute").filter(|_| *id == "volume").zip(self.value("mute")).and_then(|(m, v)| match m.shape {
                Shape::Switch { off, on } => Some((Id::Monitor(m.id), v == on, off.into(), on.into())),
                _ => None,
            });
            let step = f.slider_step(&snap.model.caps).max(1).into();
            let top = snap.top(f);
            let locked = snap.lock(f).is_some();
            (top > 0).then(|| Level { id: Id::Monitor(f.id), name: f.name.into(), glyph: *glyph, now: now.into(), range: (0, top.into()), step, mute, locked })
        };
        LEVELS.iter().filter_map(level).collect()
    }

    /// Reads what the menu shows again: it can be changed in the monitor's own menu too. `tiles` are the chosen ones.
    pub fn quick_refresh(&self, tiles: Option<&[String]>) {
        let first = || TILES.iter().map(|t| t.0);
        let tiles: Vec<&str> = tiles.map_or_else(|| first().collect(), |t| t.iter().map(String::as_str).collect());
        let ids = tiles.into_iter().chain(["brightness", "volume", "mute"]);
        let mut codes: Vec<u8> = ids.filter_map(|id| self.quick(id)).map(|f| f.code).collect();
        codes.sort_unstable();
        codes.dedup();
        if !codes.is_empty() && !self.loading {
            self.send(Job::Refresh(codes));
        }
    }

    /// Changes one of them, if it is there and the monitor takes this value now.
    pub fn quick_set(&mut self, id: &str, value: i64) {
        let Some((f, snap)) = self.quick(id).zip(self.snap.as_ref()) else { return };
        let Ok(value) = u16::try_from(value) else { return };
        let there = match f.shape {
            Shape::Range { .. } => value <= snap.top(f),
            Shape::Choice { .. } => snap.options(f).iter().any(|(v, _)| *v == value),
            Shape::Switch { off, on } => value == off || value == on,
            _ => false,
        };
        let level = LEVELS.iter().any(|l| l.0 == id) || id == "mute";
        let offered = level || (!EXCEPT.contains(&id) && CARDS.iter().any(|c| c.ids.contains(&id)));
        if there && offered && snap.lock(f).is_none() {
            self.set(f.id, value);
        }
    }
}

/// Names that fit below a tile.
fn short(id: &str) -> Option<&'static str> {
    Some(match id {
        "auto-input" => "Find the input",
        "power-lock" => "Lock power",
        "key-lock" => "Lock buttons",
        _ => return None,
    })
}

fn glyph(id: &str, tab: Tab) -> Glyph {
    match (id, tab) {
        ("timer" | "saving", _) => Glyph::Meter,
        ("room-light" | "power-light" | "aura-colour", _) => Glyph::Lamp,
        ("key-1" | "key-2" | "key-lock" | "power-lock", _) => Glyph::Keyboard,
        ("auto-input", _) => Glyph::Swap,
        (_, Tab::Picture) => Glyph::Contrast,
        (_, Tab::Colour) => Glyph::Drop,
        (_, Tab::Motion) => Glyph::Fast,
        (_, Tab::Overlays) => Glyph::Crosshair,
        (_, Tab::Care) => Glyph::Shield,
        _ => Glyph::Sliders,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::tests::Bench;
    use crate::monitor::{demo::Fake, Snapshot};
    use std::sync::mpsc::{channel, Receiver};

    fn state(fake: Fake) -> (MonitorState, Receiver<Job>) {
        let (tx, rx) = channel();
        let snap: Snapshot = Bench::load(fake).seen().clone();
        (MonitorState { snap: Some(snap), jobs: Some(tx), ..MonitorState::default() }, rx)
    }

    #[test]
    fn every_offered_value_can_be_written_and_no_other() {
        let mut fakes = vec![Fake::xg27acsr(), Fake::office(), Fake::plain()];
        fakes.extend(crate::monitor::samples::SAMPLES.iter().map(Fake::sample));
        for fake in fakes {
            let (mut m, jobs) = state(fake);
            let items = m.quick_items();
            let labels: std::collections::BTreeSet<&str> = items.iter().map(|i| i.label.as_str()).collect();
            let all: Vec<_> = items.iter().map(|i| (i.id, &i.label)).collect();
            assert_eq!(labels.len(), items.len(), "tiles are told apart by their labels: {all:?}");
            for i in items.into_iter().filter(|i| !i.locked) {
                let Id::Monitor(id) = i.id else { panic!() };
                assert!(!EXCEPT.contains(&id));
                let slide = i.slide.map(|(top, step, _)| vec![0, step, top - top % step]).unwrap_or_default();
                for v in i.options.iter().map(|o| o.0).chain(slide) {
                    m.quick_set(id, v);
                    assert_eq!(jobs.try_recv().unwrap(), Job::Set { id, value: v as u16 });
                    let (snap, f) = (m.snap.as_ref().unwrap(), m.feature(id).unwrap());
                    assert!(f.allows(&snap.model.caps, snap.vcp(f.code), v as u16), "{id} {v}");
                }
                m.quick_set(id, 0xFFFF);
                assert!(jobs.try_recv().is_err());
            }
            for l in m.quick_levels() {
                let Id::Monitor(id) = l.id else { panic!() };
                m.quick_set(id, l.range.1 + 1);
            }
            m.quick_set("input", 0x11);
            m.quick_set("power", 4);
            m.quick_set("reset", 1);
            m.quick_set("kvm", 1);
            m.quick_set("windows", 1);
            assert!(jobs.try_recv().is_err());
        }
    }
}
