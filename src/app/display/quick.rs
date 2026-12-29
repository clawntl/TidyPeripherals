//! What the menu of the icon next to the clock has of a monitor: a few settings that are changed often.

use tidy_ui::Glyph;

use super::MonitorState;
use crate::app::tray::{Id, Item, Level};
use crate::monitor::feature::{Feature, Shape};
use crate::monitor::Job;

/// As tiles, in this order. None that can take the picture away: those ask first, in the window.
const TILES: [(&str, &str, Glyph); 8] = [
    ("mode", "Mode", Glyph::Picture),
    ("blue-light", "Blue light filter", Glyph::Eye),
    ("shadows", "Shadow Boost", Glyph::Contrast),
    ("overdrive", "Overdrive", Glyph::Fast),
    ("crosshair", "Crosshair", Glyph::Crosshair),
    ("fps", "Frame rate", Glyph::Meter),
    ("dimming", "Dimming", Glyph::Contrast),
    ("aura", "Aura", Glyph::Lamp),
];
const LEVELS: [(&str, Glyph); 2] = [("brightness", Glyph::Sun), ("volume", Glyph::Speaker)];

impl MonitorState {
    /// A setting that can be used: not one that has to be tried first.
    fn quick(&self, id: &str) -> Option<&'static Feature> {
        let (f, snap) = (self.feature(id)?, self.snap.as_ref()?);
        (!snap.untried(f)).then_some(f)
    }

    pub fn quick_items(&self) -> Vec<Item> {
        let Some(snap) = &self.snap else { return Vec::new() };
        let item = |(id, name, glyph): &(&str, &str, Glyph)| {
            let (f, now) = (self.quick(id)?, self.value(id)?);
            let options: Vec<(i64, String)> = match f.shape {
                Shape::Choice { .. } => snap.options(f).into_iter().map(|(v, n)| (v.into(), n)).collect(),
                Shape::Range { .. } => (0..=snap.top(f)).step_by(usize::from(f.slider_step(&snap.model.caps).max(1))).map(|v| (v.into(), snap.called(f, v))).collect(),
                _ => return None,
            };
            let off = options.iter().find(|(v, n)| *v == 0 && n == "Off").map(|(v, _)| *v);
            let shown = match (*id, off) {
                ("mode", _) => snap.called(f, now),
                (_, Some(_)) => name.to_string(),
                _ => format!("{name} {}", snap.called(f, now)),
            };
            let label = f.name.to_string();
            Some(Item { id: Id::Monitor(f.id), label, shown, glyph: *glyph, now: now.into(), options, off, locked: snap.lock(f).is_some() })
        };
        TILES.iter().filter_map(item).filter(|i| i.options.len() > 1).collect()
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

    /// Reads all of it again: it can be changed in the monitor's own menu too.
    pub fn quick_refresh(&self) {
        let ids = TILES.iter().map(|t| t.0).chain(["brightness", "volume", "mute"]);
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
        let offered = TILES.iter().any(|t| t.0 == id) || LEVELS.iter().any(|l| l.0 == id) || id == "mute";
        if there && offered && snap.lock(f).is_none() {
            self.set(f.id, value);
        }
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
            for i in m.quick_items().into_iter().filter(|i| !i.locked) {
                let Id::Monitor(id) = i.id else { panic!() };
                assert!(!["input", "kvm", "power", "reset"].contains(&id));
                for (v, _) in &i.options {
                    m.quick_set(id, *v);
                    assert_eq!(jobs.try_recv().unwrap(), Job::Set { id, value: *v as u16 });
                    let (snap, f) = (m.snap.as_ref().unwrap(), m.feature(id).unwrap());
                    assert!(f.allows(&snap.model.caps, snap.vcp(f.code), *v as u16), "{id} {v}");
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
            assert!(jobs.try_recv().is_err());
        }
    }
}
