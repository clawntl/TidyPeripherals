//! Simulated monitors, for `--demo`, pictures and tests. They answer like real ones: some answers are lost,
//! picture modes keep their own settings, and after some changes the connection dies and has to be made again.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::asus::{self, gaming, Table};
use super::samples::{self, Sample};
use super::Connect;
use crate::ddc::caps::Capabilities;
use crate::ddc::edid::Edid;
use crate::ddc::{Clock, Ddc, Trouble, Vcp};

/// What each picture mode keeps for itself.
const PER_MODE: [u8; 17] = [0x10, 0x12, 0x14, 0x16, 0x18, 0x1A, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x72, 0x87, 0x8A, 0xE5, 0xE6];

pub struct Fake {
    pub edid: Edid,
    caps: Capabilities,
    raw: Option<String>,
    /// Which of ASUS's tables it uses. None for other monitors.
    table: Option<Table>,
    values: BTreeMap<u8, Vcp>,
    factory: BTreeMap<u8, Vcp>,
    modes: BTreeMap<u16, BTreeMap<u8, u16>>,
    /// The connections made before the last mode change are dead.
    generation: u32,
    /// So many tries to connect fail before the monitor is back.
    away: u32,
    /// Every so many answers, one is lost.
    pub lose: Option<u32>,
    calls: u32,
    /// DDC/CI is switched off in its menu.
    pub silent: bool,
    /// Answers a question about a code it does not have with what it said last, as the XG27ACSR does.
    pub echoes: bool,
    said: Vcp,
    /// Changes it does not take.
    pub stubborn: Vec<u8>,
    /// The parts of codes that hold several settings. A change may touch one of them at a time.
    pub parts: Vec<(u8, u16)>,
    pub writes: Vec<(u8, u16)>,
    /// Picture modes that are always wide.
    pub wide: Vec<u16>,
    /// Every change of the picture mode ends in wide, whatever was sent along.
    pub widens: bool,
    /// The refresh rate is too low for ELMB.
    pub slow: bool,
    /// What should never have been sent.
    pub faults: Vec<String>,
}

pub type Shared = Arc<Mutex<Fake>>;

impl Fake {
    pub fn new(name: &str, maker: u16, product: u16, raw: &str, values: &str) -> Fake {
        let mut table = BTreeMap::new();
        let mut words = values.split_whitespace();
        while let (Some(code), Some(value)) = (words.next(), words.next()) {
            let hex = |t: &str| u16::from_str_radix(t, 16).unwrap_or_default();
            let (current, max) = value.split_once('/').unwrap_or((value, "0"));
            table.insert(hex(code) as u8, Vcp { current: hex(current), max: hex(max) });
        }
        let caps = Capabilities::parse(raw);
        let version = table.get(&asus::TABLE).map_or(0, |v: &Vcp| v.max >> 8);
        Fake {
            table: (maker == asus::MAKER).then(|| match version {
                _ if gaming::lists_first_table(&caps) => Table::First,
                2 => Table::Newer,
                _ => Table::Older,
            }),
            edid: Edid { maker, product, name: name.into(), serial: "SIMULATED".into() },
            caps,
            raw: Some(raw.into()),
            factory: table.clone(),
            values: table,
            modes: BTreeMap::new(),
            generation: 0,
            away: 0,
            lose: None,
            calls: 0,
            silent: false,
            echoes: false,
            said: Vcp::default(),
            stubborn: Vec::new(),
            wide: Vec::new(),
            widens: false,
            parts: Vec::new(),
            writes: Vec::new(),
            slow: false,
            faults: Vec::new(),
        }
    }

    /// One with standard settings only.
    pub fn plain() -> Fake {
        Fake::new("Plain 27", 0x10AC, 0x4321, samples::PLAIN, samples::PLAIN_VALUES)
    }

    /// One of ASUS's whose own settings are not known. It is made up.
    pub fn office() -> Fake {
        let mut fake = Fake::new("VA27EHE", asus::MAKER, 0x2701, samples::PLAIN, samples::PLAIN_VALUES);
        fake.values.insert(asus::TABLE, Vcp { current: 0xB1, max: 0x0205 });
        fake
    }

    pub fn xg27acsr() -> Fake {
        Fake::new("XG27ACSR", asus::MAKER, 0xAA43, samples::XG27ACSR, samples::XG27ACSR_VALUES)
    }

    /// One of ASUS's others. Codes it lists and that nobody has read get the values of the owner's monitor.
    pub fn sample(s: &Sample) -> Fake {
        let mut fake = Fake::new(s.name, asus::MAKER, 0x2700, s.caps, s.values);
        for (code, v) in Fake::xg27acsr().values {
            if fake.caps.has(code) && fake.table != Some(Table::First) {
                fake.values.entry(code).or_insert(v);
            }
        }
        let missing: Vec<u8> = fake.caps.codes().filter(|c| !fake.values.contains_key(c) && !asus::commands(None).contains(c)).collect();
        for code in missing {
            fake.values.insert(code, Vcp::default());
        }
        fake.settle();
        fake.factory = fake.values.clone();
        fake
    }

    pub fn shared(self) -> Shared {
        Arc::new(Mutex::new(self))
    }

    /// Without a capabilities string, as some monitors are.
    #[cfg(test)]
    pub fn without_capabilities(mut self) -> Fake {
        self.raw = None;
        self
    }

    pub fn get(&self, code: u8) -> Vcp {
        self.values.get(&code).copied().unwrap_or_default()
    }

    /// As if done in the monitor's own menu.
    pub fn put(&mut self, code: u8, current: u16, max: u16) {
        self.values.insert(code, Vcp { current, max });
        self.settle();
    }

    fn current(&mut self, code: u8, value: u16) {
        self.values.entry(code).or_default().current = value;
    }

    fn write(&mut self, code: u8, value: u16) {
        let old = self.get(code);
        self.writes.push((code, value));
        if !self.caps.has(code) {
            self.faults.push(format!("{code:02X} is not advertised"));
            return;
        }
        let mut changed = old.current ^ value;
        if code == asus::TOGGLES && value & asus::extras::CLEAN == 0 {
            // that one is a command
            changed &= !asus::extras::CLEAN;
        }
        let parts: Vec<u16> = self.parts.iter().filter(|(c, _)| *c == code).map(|(_, m)| *m).collect();
        // a picture mode comes with its own colour space
        let mode = code == 0xDC && changed & 0xFF != 0;
        if !parts.is_empty() && !mode && !parts.iter().any(|m| changed & !m == 0) {
            self.faults.push(format!("{code:02X}: {:04X} became {value:04X}, more than one setting", old.current));
        }
        if self.stubborn.contains(&code) {
            return;
        }
        let first = self.table == Some(Table::First);
        match code {
            0x04 => {
                self.values = self.factory.clone();
                self.modes.clear();
            }
            0x08 => {
                for c in [0x14, 0x16, 0x18, 0x1A, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x72, 0x8A] {
                    self.back(c);
                }
            }
            0xEC if value == 1 && !first => {
                for c in PER_MODE {
                    self.back(c);
                }
            }
            0xDC if self.table.is_some() => {
                let (from, to) = (old.current & 0xFF, value & 0xFF);
                if from != to {
                    let kept = PER_MODE.iter().map(|c| (*c, self.get(*c).current)).collect();
                    self.modes.insert(from, kept);
                    // a mode not used yet starts a little different, so that a change is seen
                    let new = self.modes.get(&to).cloned().unwrap_or_else(|| BTreeMap::from([(0x10, 80), (0x72, 0x6400), (0xE5, u16::from(to == 7) * 3)]));
                    for (c, v) in new {
                        if self.values.contains_key(&c) {
                            self.current(c, v);
                        }
                    }
                }
                let wide = self.wide.contains(&to) || (self.widens && from != to);
                self.current(code, if wide { to } else { value });
            }
            0xFD if self.table == Some(Table::Newer) && changed & 1 != 0 => {
                // not while ELMB is on
                if self.get(0xEE).current > 0 {
                    return;
                }
                self.current(code, value);
                self.blink();
            }
            0xEE if self.table == Some(Table::Newer) => {
                let max = old.max;
                if max == 0 || value > max {
                    return;
                }
                self.current(code, value);
                if (old.current == 0) != (value == 0) {
                    self.blink();
                }
            }
            0xF4 if self.table == Some(Table::Newer) => {
                self.current(code, value);
                self.blink();
            }
            _ if self.only_takes(code) => {}
            _ => self.current(code, value),
        }
        self.settle();
    }

    fn back(&mut self, code: u8) {
        if let Some(v) = self.factory.get(&code) {
            self.values.insert(code, *v);
        }
    }

    /// Codes that only take commands.
    fn only_takes(&self, code: u8) -> bool {
        let first = self.table == Some(Table::First);
        !(first && code != 0xE8) && asus::commands(None).contains(&code)
    }

    /// The picture goes away for a moment.
    fn blink(&mut self) {
        self.generation += 1;
        self.away = 3;
    }

    /// What one setting does to the others, as watched on the owner's monitor.
    fn settle(&mut self) {
        self.settle_windows();
        let listed: Vec<u16> = self.caps.values(0xEE).iter().map(|l| l.value).collect();
        // only where EE is ELMB
        if self.table != Some(Table::Newer) || !self.caps.has(0xEE) || listed.contains(&0x1E) {
            return;
        }
        let top = listed.iter().copied().max().unwrap_or(5);
        let vrr = self.get(0xFD).current & 1 != 0;
        let (elmb, blue) = (self.get(0xEE).current, self.get(0xE6).current);
        if vrr {
            self.values.insert(0xEE, Vcp { current: 0, max: 0 });
        } else {
            let max = if self.slow || (blue > 0 && elmb == 0) { 0 } else { top };
            self.values.insert(0xEE, Vcp { current: elmb, max });
        }
        // what it does to others was only watched there
        if self.edid.name != "XG27ACSR" {
            return;
        }
        let on = !vrr && elmb > 0;
        if on {
            self.values.insert(0xE6, Vcp { current: 0, max: 0 });
            self.values.insert(0xE0, Vcp { current: 0xFE, max: 0xFE });
        } else {
            if self.get(0xE6).max == 0 && !self.menu_sync() {
                self.values.insert(0xE6, Vcp { current: 0, max: 4 });
            }
            if self.get(0xE0).current == 0xFE {
                self.back(0xE0);
            }
        }
    }

    /// The inputs can only be chosen while there are two.
    fn settle_windows(&mut self) {
        if self.table != Some(Table::Newer) {
            return;
        }
        if self.caps.has(0xF5) {
            let both = self.get(0xF4).current > 0;
            let was = self.get(0xF5).current;
            let main = self.get(0x60).current;
            let first = was == 0;
            self.values.insert(
                0xF5,
                if both {
                    Vcp {
                        current: if first {
                            if main == 0x0F {
                                0x110F
                            } else {
                                0x0F00 | main
                            }
                        } else {
                            was
                        },
                        max: 0x1A1A,
                    }
                } else {
                    Vcp::default()
                },
            );
            if self.caps.values(0xF4).iter().any(|l| l.value == 9) {
                let four = matches!(self.get(0xF4).current, 8..=10);
                self.values.insert(
                    0xF6,
                    if four { Vcp { current: if self.get(0xF6).current == 0 { 0x1511 } else { self.get(0xF6).current }, max: 0x1F1F } } else { Vcp::default() },
                );
            }
            self.values.insert(0xF7, if both { Vcp { current: self.get(0xF7).current.max(1), max: 0x0403 } } else { Vcp::default() });
        }
    }

    /// ELMB Sync, which only the monitor's own menu switches: `put(0xE6, 0, 0)` with VRR on.
    fn menu_sync(&self) -> bool {
        self.get(0xFD).current & 1 != 0
    }
}

struct FakeLine {
    fake: Shared,
    generation: u32,
}

impl FakeLine {
    fn call<T>(&mut self, f: impl FnOnce(&mut Fake) -> Result<T, Trouble>) -> Result<T, Trouble> {
        let mut fake = self.fake.lock().unwrap();
        if fake.generation != self.generation {
            return Err(Trouble::Gone);
        }
        fake.calls += 1;
        f(&mut fake)
    }

    fn answer<T>(&mut self, f: impl FnOnce(&mut Fake) -> Result<T, Trouble>) -> Result<T, Trouble> {
        self.call(|fake| {
            if fake.lose.is_some_and(|n| fake.calls % n == 0) {
                return Err(Trouble::Silent("the answer was lost".into()));
            }
            f(fake)
        })
    }
}

impl Ddc for FakeLine {
    fn get(&mut self, code: u8) -> Result<Vcp, Trouble> {
        self.answer(|fake| {
            if fake.only_takes(code) {
                fake.faults.push(format!("{code:02X} was read"));
            }
            match fake.values.get(&code) {
                Some(v) => fake.said = *v,
                None if fake.echoes => {}
                None => return Err(Trouble::Unsupported),
            }
            Ok(fake.said)
        })
    }

    fn set(&mut self, code: u8, value: u16) -> Result<(), Trouble> {
        self.call(|fake| {
            fake.write(code, value);
            Ok(())
        })
    }

    fn capabilities(&mut self) -> Result<String, Trouble> {
        self.answer(|fake| fake.raw.clone().ok_or(Trouble::Silent("there is no string".into())))
    }
}

pub fn connect(fake: &Shared) -> Connect {
    let shared = fake.clone();
    Box::new(move || {
        let mut fake = shared.lock().unwrap();
        if fake.silent {
            return Err(super::NO_ANSWER.into());
        }
        if fake.away > 0 {
            fake.away -= 1;
            return Err("The monitor is not connected.".into());
        }
        Ok(Box::new(FakeLine { generation: fake.generation, fake: shared.clone() }))
    })
}

/// Time for a simulated monitor in the window: it need not be as slow as a real one.
pub struct FastClock(crate::ddc::RealClock);

impl Default for FastClock {
    fn default() -> Self {
        FastClock(Default::default())
    }
}

impl Clock for FastClock {
    fn now(&self) -> Duration {
        self.0.now() * 20
    }

    fn wait(&self, time: Duration) {
        self.0.wait(time / 20);
    }
}
