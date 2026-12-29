//! What a setting of a monitor is: where it is kept, what it can be, and how to read a value out of an answer
//! and put one into a request. The settings themselves are in `standard.rs` and `asus.rs`.

use std::borrow::Cow;

use crate::ddc::caps::{Capabilities, Listed};
use crate::ddc::Vcp;

/// Values and what they are called.
pub type Names = &'static [(u16, &'static str)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// From 0 to the monitor's own maximum.
    Range {
        step: u16,
    },
    /// One of these, as far as the monitor lists it. A listed value without a name is called after `other`, or
    /// left out where `other` is empty: then its meaning is not known.
    Choice {
        names: Names,
        other: &'static str,
    },
    Switch {
        off: u16,
        on: u16,
    },
    /// Does something when one of these is written, and has no value to read.
    Action(&'static [u16]),
    Fact,
}

/// How to see that a change has happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    /// It can be read back at once.
    Quick,
    /// The monitor may be gone for some seconds first.
    Mode,
    /// It cannot be seen.
    Unverified,
}

/// What else can change with a setting, and is read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    Nothing,
    Codes(&'static [u8]),
    Everything,
}

/// How sure it is that a setting does what is written here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Confirmed, or known from two sources.
    Sure,
    /// Known from one source: only after the person has tried it on their monitor.
    OneSource,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Feature {
    pub id: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub code: u8,
    /// The bits that are this setting. Its value is shifted down.
    pub mask: u16,
    /// Other settings share the code: read, change only `mask`, write.
    pub shared: bool,
    pub shape: Shape,
    pub settle: Settle,
    pub after: After,
    /// How long the monitor takes before the others can be read, in milliseconds.
    pub after_ms: u16,
    /// A level of ASUS's: a maximum of 0 means that it cannot be changed now, and if the monitor lists no
    /// values, all up to the maximum are there.
    pub level: bool,
    /// Only offered when the monitor lists the value, also where it lists none.
    pub listed: bool,
    pub status: Status,
    /// The monitor's menu shows it this many times as large, if its maximum is not above the second number.
    pub times: (u16, u16),
    /// Where the monitor lists nothing for it: the code whose values it takes. 0 for none.
    pub like: u8,
    /// Written along with it. Not for a shared code.
    pub fill: u16,
    /// The monitor lists only the upper half of its values.
    pub upper: bool,
    /// 0 is off, and is there even where the monitor lists only the others.
    pub zero: bool,
}

impl Feature {
    const fn new(id: &'static str, name: &'static str, code: u8, shape: Shape) -> Feature {
        Feature {
            id,
            name,
            hint: "",
            code,
            mask: 0xFFFF,
            shared: false,
            shape,
            settle: Settle::Quick,
            after: After::Nothing,
            after_ms: 0,
            level: false,
            listed: false,
            status: Status::Sure,
            times: (1, 0),
            like: 0,
            fill: 0,
            upper: false,
            zero: false,
        }
    }

    pub const fn range(id: &'static str, name: &'static str, code: u8) -> Feature {
        Feature::new(id, name, code, Shape::Range { step: 1 })
    }

    pub const fn choice(id: &'static str, name: &'static str, code: u8, names: Names) -> Feature {
        let mut f = Feature::new(id, name, code, Shape::Choice { names, other: "" });
        f.mask = 0x00FF;
        f
    }

    pub const fn switch(id: &'static str, name: &'static str, code: u8) -> Feature {
        let mut f = Feature::new(id, name, code, Shape::Switch { off: 0, on: 1 });
        f.mask = 0x00FF;
        f
    }

    /// A switch that is one bit of a code with several.
    pub const fn bit(id: &'static str, name: &'static str, code: u8, bit: u8) -> Feature {
        Feature::new(id, name, code, Shape::Switch { off: 0, on: 1 }).part(1 << bit)
    }

    pub const fn action(id: &'static str, name: &'static str, code: u8, values: &'static [u16]) -> Feature {
        let mut f = Feature::new(id, name, code, Shape::Action(values));
        f.settle = Settle::Unverified;
        f
    }

    pub const fn fact(id: &'static str, name: &'static str, code: u8) -> Feature {
        Feature::new(id, name, code, Shape::Fact)
    }

    pub const fn hint(mut self, hint: &'static str) -> Feature {
        self.hint = hint;
        self
    }

    /// These bits are read, and the whole code is written.
    pub const fn mask(mut self, mask: u16) -> Feature {
        self.mask = mask;
        self
    }

    /// These bits only; the others belong to other settings.
    pub const fn part(mut self, mask: u16) -> Feature {
        self.mask = mask;
        self.shared = true;
        self
    }

    pub const fn step(mut self, step: u16) -> Feature {
        self.shape = Shape::Range { step };
        self
    }

    pub const fn other(mut self, other: &'static str) -> Feature {
        if let Shape::Choice { names, .. } = self.shape {
            self.shape = Shape::Choice { names, other };
        }
        self
    }

    pub const fn off_on(mut self, off: u16, on: u16) -> Feature {
        self.shape = Shape::Switch { off, on };
        self
    }

    pub const fn mode(mut self) -> Feature {
        self.settle = Settle::Mode;
        self
    }

    pub const fn after(mut self, codes: &'static [u8], ms: u16) -> Feature {
        self.after = After::Codes(codes);
        self.after_ms = ms;
        self
    }

    pub const fn after_all(mut self, ms: u16) -> Feature {
        self.after = After::Everything;
        self.after_ms = ms;
        self
    }

    pub const fn level(mut self) -> Feature {
        self.level = true;
        self
    }

    pub const fn listed(mut self) -> Feature {
        self.listed = true;
        self
    }

    pub const fn one_source(mut self) -> Feature {
        self.status = Status::OneSource;
        self
    }

    pub const fn times(mut self, by: u16, up_to: u16) -> Feature {
        self.times = (by, up_to);
        self
    }

    pub const fn fill(mut self, bits: u16) -> Feature {
        self.fill = bits;
        self
    }

    pub const fn zero(mut self) -> Feature {
        self.zero = true;
        self
    }

    pub const fn upper(mut self) -> Feature {
        self.upper = true;
        self
    }

    pub const fn like(mut self, code: u8) -> Feature {
        self.like = code;
        self
    }

    /// What the monitor lists for it.
    fn listing<'a>(&self, caps: &'a Capabilities) -> Cow<'a, [Listed]> {
        let own = caps.values(self.code);
        if !own.is_empty() || self.like == 0 {
            return Cow::Borrowed(own);
        }
        let upper = self.mask == 0xFF00;
        let moved = |l: &Listed| Listed { value: if upper { l.value << 8 } else { l.value }, long: upper };
        Cow::Owned(caps.values(self.like).iter().map(moved).collect())
    }

    fn one_bit(&self) -> bool {
        self.mask.is_power_of_two()
    }

    /// Its own part of a whole value.
    pub fn part_of(&self, whole: u16) -> u16 {
        (whole & self.mask) >> self.mask.trailing_zeros()
    }

    /// The whole value to write for `value`, when the code reads `now`.
    pub fn whole(&self, value: u16, now: u16) -> u16 {
        let own = (value << self.mask.trailing_zeros()) & self.mask;
        if self.shared {
            (now & !self.mask) | own
        } else {
            own | self.fill
        }
    }

    pub fn state(&self, vcp: Vcp) -> State {
        let (value, max) = (self.part_of(vcp.current), self.part_of(vcp.max));
        if self.shape == Shape::Fact || self.one_bit() {
            return State::Value(value);
        }
        // ASUS monitors answer 0xFE for "not now". A value above the maximum is one everywhere.
        let not_now = (value == 0xFE && max < 0xFE) || (self.level && max == 0xFE);
        if not_now || (self.level && max == 0) {
            return State::Locked;
        }
        State::Value(value)
    }

    /// Whether the monitor has this setting, going by what it lists.
    pub fn offered(&self, caps: &Capabilities) -> bool {
        let list = &*self.listing(caps);
        caps.has(self.code)
            && match self.shape {
                Shape::Range { .. } | Shape::Fact => true,
                Shape::Action(values) => values.iter().any(|v| self.action_allowed(list, *v)),
                Shape::Switch { on, .. } => self.switch_allowed(list, on),
                // without a list, its value can be shown
                Shape::Choice { .. } if list.is_empty() => !self.shared || (self.level && self.like == 0),
                Shape::Choice { names, other } => !other.is_empty() || names.iter().any(|(v, _)| self.lists(list, *v)),
            }
    }

    /// Whether this value may be written.
    pub fn allows(&self, caps: &Capabilities, now: Option<Vcp>, value: u16) -> bool {
        let list = &*self.listing(caps);
        let below_max = now.is_some_and(|n| value <= self.part_of(n.max));
        caps.has(self.code)
            && match self.shape {
                Shape::Fact => false,
                // some list only the maximum of both halves: `E9(6478)`
                Shape::Range { .. } => below_max && (list.iter().all(|l| self.shared && l.long) || self.lists(list, value)),
                Shape::Action(values) => values.contains(&value) && self.action_allowed(list, value),
                Shape::Switch { off, on } => (value == off || value == on) && self.switch_allowed(list, value),
                Shape::Choice { names, other } => {
                    // `E2(01 02 03)` leaves out the upper half. Then its maximum has to have one
                    if self.mask == 0xFFFF && !self.upper && value > 0xFF && !list.iter().any(|l| l.long) && now.is_none_or(|n| n.max <= 0xFF) {
                        return false;
                    }
                    let known = !other.is_empty() || names.iter().any(|(v, _)| *v == value);
                    known && if list.is_empty() { self.level && below_max } else { self.lists(list, value) || (self.zero && value == 0) }
                }
            }
    }

    fn action_allowed(&self, list: &[Listed], value: u16) -> bool {
        if self.shared && self.one_bit() {
            return self.switch_allowed(list, value);
        }
        self.lists(list, value) || (list.is_empty() && !self.listed)
    }

    fn switch_allowed(&self, list: &[Listed], value: u16) -> bool {
        if self.one_bit() {
            // the one value listed says which bits there are
            return list.iter().any(|l| l.value & self.mask != 0);
        }
        list.is_empty() || self.lists(list, value)
    }

    /// Whether the monitor lists this value. ASUS lists the two halves of a shared code apart: the upper one
    /// with four digits, `0100`, the lower one with two.
    fn lists(&self, list: &[Listed], value: u16) -> bool {
        match self.mask {
            _ if self.upper => list.iter().any(|l| !l.long && l.value == value >> 8),
            0xFFFF => {
                // some list only the lower half, and mean the first group
                let group = if list.iter().any(|l| l.long) { list.iter().any(|l| l.long && l.value == value & 0xFF00) } else { value >> 8 == 1 };
                let halves = value > 0xFF && group && list.iter().any(|l| !l.long && l.value == value & 0xFF);
                halves || list.iter().any(|l| l.value == value)
            }
            0xFF00 => list.iter().any(|l| if l.long { l.value >> 8 == value } else { !self.shared && l.value == value }),
            _ => list.iter().any(|l| !(self.shared && l.long) && l.value & !self.mask == 0 && self.part_of(l.value) == value),
        }
    }

    /// The values that can be chosen, with their names.
    pub fn options(&self, caps: &Capabilities, now: Option<Vcp>) -> Vec<(u16, String)> {
        let Shape::Choice { names, other } = self.shape else { return Vec::new() };
        let mut out: Vec<(u16, String)> = names.iter().filter(|(v, _)| self.allows(caps, now, *v)).map(|(v, n)| (*v, n.to_string())).collect();
        if !other.is_empty() {
            for l in self.listing(caps).iter() {
                let v = self.part_of(l.value);
                if !out.iter().any(|(o, _)| *o == v) && self.allows(caps, now, v) {
                    out.push((v, self.called(v)));
                }
            }
        }
        out
    }

    /// The step of a slider: what the monitor lists, or its own.
    pub fn slider_step(&self, caps: &Capabilities) -> u16 {
        let mut listed: Vec<u16> = self.listing(caps).iter().map(|l| self.part_of(l.value)).collect();
        listed.sort_unstable();
        let steps: Vec<u16> = listed.windows(2).map(|w| w[1] - w[0]).collect();
        match (self.shape, steps.first()) {
            (_, Some(s)) if *s > 0 && steps.iter().all(|x| x == s) => *s,
            (Shape::Range { step }, _) => step,
            _ => 1,
        }
    }

    /// A value in words.
    pub fn called(&self, value: u16) -> String {
        match self.shape {
            Shape::Choice { names, other } => match names.iter().find(|(v, _)| *v == value) {
                Some((_, n)) => n.to_string(),
                None if other.is_empty() => format!("{value}"),
                None => format!("{other} {value}"),
            },
            Shape::Switch { on, .. } => if value == on { "On" } else { "Off" }.into(),
            _ => value.to_string(),
        }
    }
}

/// What is known of a setting now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Unread,
    Value(u16),
    /// The monitor does not let it be changed at the moment.
    Locked,
    NoAnswer,
}

impl State {
    pub fn value(self) -> Option<u16> {
        match self {
            State::Value(v) => Some(v),
            _ => None,
        }
    }
}

/// Why a setting cannot be changed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lock {
    /// What is in the way: "ELMB". Empty if the monitor does not say.
    pub by: &'static str,
    /// The setting to go to, to change that. Empty if there is none.
    pub show: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOW: Feature = Feature::choice("low", "Low", 0xDC, &[(4, "User"), (7, "FPS")]).part(0x00FF);
    const HIGH: Feature = Feature::choice("high", "High", 0xDC, &[(0, "Wide"), (1, "sRGB")]).part(0xFF00);
    const BIT: Feature = Feature::bit("bit", "Bit", 0xFC, 4);
    const GAMMA: Feature = Feature::choice("gamma", "Gamma", 0x72, &[(0x50, "1.8"), (0x78, "2.2")]).mask(0xFF00);

    fn vcp(current: u16, max: u16) -> Vcp {
        Vcp { current, max }
    }

    #[test]
    fn a_shared_code_keeps_its_other_bits() {
        assert_eq!((LOW.part_of(0x0104), HIGH.part_of(0x0104)), (4, 1));
        assert_eq!((LOW.whole(7, 0x0104), HIGH.whole(0, 0x0104)), (0x0107, 0x0004));
        assert_eq!((BIT.whole(0, 0x0818), BIT.whole(1, 0x0808), BIT.part_of(0x0818)), (0x0808, 0x0818, 1));
        // read through a mask, written whole
        assert_eq!((GAMMA.part_of(0x7800), GAMMA.whole(0x50, 0x7812)), (0x78, 0x5000));
    }

    #[test]
    fn only_listed_values_may_be_written() {
        let caps = Capabilities::parse("vcp(DC(0000 0100 01 02 04) FC(081F) 72(5000) 12 E3(00 01 63) FB(0100))");
        assert!(LOW.allows(&caps, None, 4) && !LOW.allows(&caps, None, 7) && HIGH.allows(&caps, None, 1));
        assert_eq!(LOW.options(&caps, None), [(4, "User".to_string())]);
        assert!(BIT.offered(&caps) && !Feature::bit("b", "b", 0xFC, 5).offered(&caps));
        // a code that is not there, or bits that nobody listed
        assert!(!Feature::bit("b", "b", 0xFD, 0).offered(&caps) && !Feature::bit("b", "b", 0x12, 0).offered(&caps));
        assert!(GAMMA.allows(&caps, None, 0x50) && !GAMMA.allows(&caps, None, 0x78));
        // the lower half of a code that lists only upper ones
        assert!(!Feature::choice("s", "s", 0xFB, &[(1, "One")]).part(0x00FF).offered(&caps));
        // values whose meaning is not known are left out, or get a number
        let some = Feature::choice("c", "c", 0xE3, &[(0, "Off"), (1, "Dot")]);
        assert_eq!(some.options(&caps, None).len(), 2);
        assert_eq!(some.other("Style").options(&caps, None)[2], (0x63, "Style 99".into()));
    }

    #[test]
    fn a_pair_needs_both_halves_listed() {
        let caps = Capabilities::parse("vcp(E2(0000 0100 00 01 02 03))");
        let hdr = Feature::choice("hdr", "HDR", 0xE2, &[(0x0101, "Cinema"), (0x0104, "400"), (0x0205, "Dolby")]).mask(0xFFFF);
        assert_eq!(hdr.options(&caps, None), [(0x0101, "Cinema".to_string())]);
    }

    #[test]
    fn a_range_ends_at_the_maximum() {
        let caps = Capabilities::parse("vcp(10 87(00 0A 14 1E))");
        let brightness = Feature::range("b", "b", 0x10);
        assert!(brightness.allows(&caps, Some(vcp(1, 100)), 100) && !brightness.allows(&caps, Some(vcp(1, 100)), 101));
        assert!(!brightness.allows(&caps, None, 1));
        let sharpness = Feature::range("s", "s", 0x87);
        assert!(sharpness.allows(&caps, Some(vcp(0, 30)), 20) && !sharpness.allows(&caps, Some(vcp(0, 30)), 15));
        assert_eq!((sharpness.slider_step(&caps), brightness.slider_step(&caps)), (10, 1));
    }

    #[test]
    fn locked_is_not_off() {
        let level = Feature::choice("e", "e", 0xEE, &[(0, "Off")]).level();
        assert_eq!(level.state(vcp(0, 0)), State::Locked);
        assert_eq!(level.state(vcp(0, 5)), State::Value(0));
        assert_eq!(level.state(vcp(0xFE, 0xFE)), State::Locked);
        // a maximum of 0 says nothing for a standard switch
        assert_eq!(Feature::switch("m", "m", 0x8D).off_on(2, 1).state(vcp(1, 0)), State::Value(1));
        // 254 of 255 is a brightness, 254 of 100 is not
        let b = Feature::range("b", "b", 0x10);
        assert_eq!((b.state(vcp(254, 255)), b.state(vcp(254, 100))), (State::Value(254), State::Locked));
        // one bit is never locked by its value
        assert_eq!(BIT.state(vcp(0x00FE, 0x00FE)), State::Value(1));
    }
}
