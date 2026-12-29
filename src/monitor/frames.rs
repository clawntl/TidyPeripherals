//! Variable refresh rate and ELMB. The monitor has a setting for each, but they exclude each other, so here
//! they are one choice and the steps in between are done in order.

use super::asus::{CLARITY, MOTION, TOGGLES};
use super::feature::Lock;
use super::{Event, Feature, Job, Snapshot, Worker};

/// How the monitor shows moving pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frames {
    Off,
    /// The monitor waits for each frame.
    Vrr,
    /// The backlight flashes, which takes away blur.
    Elmb,
    /// Both. Only the monitor's own menu can switch it on or off.
    Sync,
}

/// When no level was seen on this monitor yet.
const USUAL_LEVEL: u16 = 3;

impl Snapshot {
    /// What is on now. None if it is not known.
    pub fn frames(&self) -> Option<Frames> {
        if self.value("elmb").is_some_and(|v| v > 0) {
            return Some(Frames::Elmb);
        }
        match self.value("vrr")? {
            0 => Some(Frames::Off),
            _ if self.sync_on() => Some(Frames::Sync),
            _ => Some(Frames::Vrr),
        }
    }

    /// What has to be switched off before ELMB can be on.
    pub fn in_the_way(&self, to: Frames) -> Option<Lock> {
        let elmb = matches!(to, Frames::Elmb | Frames::Sync) && !matches!(self.frames(), Some(Frames::Elmb | Frames::Sync));
        if !elmb {
            return None;
        }
        if self.hdr_on() {
            return Some(Lock { by: "HDR", show: "hdr" });
        }
        for (id, by) in [("blue-light", "the blue light filter"), ("ascr", "dynamic contrast"), ("uniform", "uniform brightness")] {
            if self.value(id).is_some_and(|v| v > 0) {
                return Some(Lock { by, show: id });
            }
        }
        None
    }
}

impl<N: Fn(Event)> Worker<N> {
    /// Goes from what is on to `to`. If a step fails, puts back what was there.
    pub(super) fn frames(&mut self, to: Frames) -> Result<(), String> {
        let missing = "This monitor does not have that setting.";
        let vrr = self.feature("vrr").ok_or(missing)?;
        let elmb = self.feature("elmb").ok_or(missing)?;
        self.not_cleaning(vrr)?;
        let toggles = self.fresh(TOGGLES)?;
        let clarity = self.fresh(CLARITY)?;
        self.read(super::asus::BLUE_LIGHT);
        let seen = self.seen.as_ref().ok_or(super::NO_ANSWER)?;
        if let Some(lock) = seen.in_the_way(to) {
            return Err(format!("Turn off {} first.", lock.by));
        }
        if seen.frames() == Some(Frames::Sync) && to != Frames::Sync {
            return Err("ELMB Sync can only be turned off in the monitor's menu.".into());
        }
        let was = (vrr.part_of(toggles.current), elmb.state(clarity).value().unwrap_or(0));
        let result = self.go(vrr, elmb, was, to);
        if result.is_err() {
            // as it was, as far as that can be done
            let back = if was.1 > 0 {
                Frames::Elmb
            } else if was.0 == 1 {
                Frames::Vrr
            } else {
                Frames::Off
            };
            let now = (self.known(vrr).unwrap_or(was.0), self.known(elmb).unwrap_or(0));
            if now != was {
                let _ = self.go(vrr, elmb, now, back);
            }
        }
        self.start.clock.wait(super::SETTLE);
        self.take(Job::Refresh(MOTION.to_vec()));
        result
    }

    fn known(&self, f: &Feature) -> Option<u16> {
        self.seen.as_ref()?.state(f).value()
    }

    fn go(&mut self, vrr: &'static Feature, elmb: &'static Feature, was: (u16, u16), to: Frames) -> Result<(), String> {
        if to != Frames::Elmb && was.1 > 0 {
            self.write(elmb, 0)?;
            self.until(CLARITY, |v| v.current & 0xFF == 0).map_err(|_| "ELMB could not be turned off.")?;
        }
        let refresh = u16::from(matches!(to, Frames::Vrr | Frames::Sync));
        if was.0 != refresh {
            let now = self.fresh(TOGGLES)?.current;
            self.write(vrr, vrr.whole(refresh, self.base(vrr, now)))?;
            self.until(TOGGLES, |v| vrr.part_of(v.current) == refresh).map_err(|_| "The variable refresh rate could not be changed.")?;
        }
        if to == Frames::Elmb && was.1 == 0 {
            let model = self.seen.as_ref().ok_or(super::NO_ANSWER)?.model.clone();
            let ready = self.until(CLARITY, |v| v.max & 0xFF != 0 && v.max & 0xFF != 0xFE).map_err(|_| {
                // the usual reason, from the manual
                match model.knows_sync() {
                    true => "ELMB needs a refresh rate above 85 Hz. Choose one in the display settings of your system.",
                    false => "ELMB needs a higher refresh rate, such as 120 Hz. Choose one in the display settings of your system.",
                }
            })?;
            let level = self.clarity.unwrap_or(USUAL_LEVEL).clamp(1, ready.max & 0xFF);
            self.write(elmb, level)?;
            self.until(CLARITY, |v| v.current & 0xFF == level).map_err(|_| "ELMB could not be turned on.")?;
        }
        Ok(())
    }

    fn write(&mut self, f: &Feature, whole: u16) -> Result<(), String> {
        self.call(|l| l.set(f.code, whole)).map_err(|e| format!("It could not be changed: {e}."))
    }
}

#[cfg(test)]
mod tests {
    use super::super::asus::BLUE_LIGHT;
    use super::super::demo::Fake;
    use super::super::tests::Bench;
    use super::*;

    fn go(b: &mut Bench, to: Frames) -> Result<(), String> {
        let events = b.run([Job::Frames(to)]);
        events.into_iter().find_map(|e| if let Event::Frames(r) = e { Some(r) } else { None }).expect("an answer")
    }

    #[test]
    fn all_ways_between_them() {
        let mut b = Bench::load(Fake::xg27acsr());
        assert_eq!(b.seen().frames(), Some(Frames::Vrr));
        assert_eq!((go(&mut b, Frames::Elmb), b.seen().frames()), (Ok(()), Some(Frames::Elmb)));
        // VRR off, and only then the level
        assert_eq!(b.writes(), [(TOGGLES, 0), (CLARITY, 3)]);
        // another level, which is the one to come back to
        assert_eq!(b.set("elmb", 5), Ok(()));
        assert_eq!((go(&mut b, Frames::Off), b.seen().frames()), (Ok(()), Some(Frames::Off)));
        assert_eq!(go(&mut b, Frames::Elmb), Ok(()));
        assert_eq!(b.writes(), [(CLARITY, 5), (CLARITY, 0), (CLARITY, 5)]);
        assert_eq!((go(&mut b, Frames::Vrr), b.seen().frames()), (Ok(()), Some(Frames::Vrr)));
        assert_eq!(b.writes(), [(CLARITY, 0), (TOGGLES, 1)]);
        assert_eq!((go(&mut b, Frames::Vrr), b.writes()), (Ok(()), vec![]));
        // the locked ones are free again
        assert_eq!(b.set("overdrive", 12), Ok(()));
    }

    #[test]
    fn says_what_is_in_the_way() {
        for (id, value, by) in [("blue-light", 2, "the blue light filter"), ("ascr", 1, "dynamic contrast"), ("hdr", 0x0101, "HDR")] {
            let mut b = Bench::load(Fake::xg27acsr());
            assert_eq!(b.set(id, value), Ok(()));
            b.writes();
            assert_eq!(go(&mut b, Frames::Elmb), Err(format!("Turn off {by} first.")));
            assert_eq!(b.writes(), []);
        }
    }

    #[test]
    fn puts_back_what_was_there() {
        let mut b = Bench::load(Fake::xg27acsr());
        // as at 60 Hz: ELMB stays greyed out
        b.fake.lock().unwrap().slow = true;
        let why = go(&mut b, Frames::Elmb).unwrap_err();
        assert!(why.contains("85 Hz"), "{why}");
        assert_eq!((b.writes(), b.seen().frames()), (vec![(TOGGLES, 0), (TOGGLES, 1)], Some(Frames::Vrr)));
    }

    #[test]
    fn elmb_sync_is_left_to_the_menu() {
        let mut b = Bench::load(Fake::xg27acsr());
        b.fake.lock().unwrap().put(BLUE_LIGHT, 0, 0);
        b.run([Job::Refresh(vec![BLUE_LIGHT])]);
        assert_eq!(b.seen().frames(), Some(Frames::Sync));
        assert!(go(&mut b, Frames::Off).is_err());
        assert_eq!(b.writes(), []);
    }
}
