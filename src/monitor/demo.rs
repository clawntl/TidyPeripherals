//! Simulated monitors, for `--demo`, pictures and tests. They answer like real ones: some answers are lost,
//! picture modes keep their own settings, and after some changes the connection dies and has to be made again.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::{Connect, COMMANDS_ONLY};
use crate::ddc::caps::Capabilities;
use crate::ddc::edid::Edid;
use crate::ddc::{Clock, Ddc, Trouble, Vcp};

/// The owner's monitor: its capabilities, and its values as read on 29 December 2026.
pub const XG27ACSR: &str = "(prot(monitor)type(LCD)model(XG27ACSR)cmds(01 02 03 07 0C E3 F3) vcp(02 04 08 10 12 14(03 04 05 06 07 08 09 0B) 16 18 1A 52 59 5A 5B 5C 5D 5E 5F(0001) 60(0F 11 1A) 61(01 02) 62 72(5000 6400 7800 8C00 A000) 87(00 0A 14 1E 28 32 3C 46 50 5A 64) 8A 8D(01 02) C0 CC(01 02 03 04 05 06 07 08 09 0A 0C 0D 11 12 14 1A 1E 1F 23 24 25 26 27) D1(00 01 02 03) D6(01 05) DC(0000 0100 0200 01 02 03 04 05 06 07 08 09) E0 E1(00 01) E2(0000 0100 00 01 02 03) E3(00 07 08 09 0A 0B 0C 0D 0E 0F) E4(00 01 02 03 04 05) E5(00 01 02 03 04) E6 E7(00 01) E8(01 02 03 04 05 06 07 08) E9 EA(00 01 02) EB(00 01 02 03 04 05 06 07 0A 0B) EC(01) EE EF F0(00 01) FA(00 01 02 03) FB(0100 0200 0300 0400 0500 0600 0700 0800 0900 0A00 0B00 1000 1100 01 02 03 04 05 06 07 08 09 0A 0B 10 11) FC(081F) FD(0007) FF) mswhql(1)asset_eep(40)mccs_ver(2.5))";
pub const XG27ACSR_VALUES: &str = "
    10 003C/0064   12 0050/0064   14 000B/000B   16 0064/0064   18 0059/0064   1A 0064/0064
    59 0032/0064   5A 0032/0064   5B 0032/0064   5C 0032/0064   5D 0032/0064   5E 0032/0064
    60 000F/001A   62 0000/0064   72 7800/A000   87 0032/0064   8A 0032/0064   8D 0001/0002
    C0 0001/0000   CC 0002/0027   D6 0001/0005   DC 0104/0209   E0 000A/0014   E1 0000/0001
    E2 0000/0103   E3 0000/000F   E4 0000/0005   E5 0000/0004   E6 0000/0004   E7 0000/0001
    E9 141E/6478   EA 0000/0002   EE 0000/0000   EF 00B1/0214   F0 0000/0000   FA 0000/0003
    FB 0102/1111   FC 0818/081F   FD 0001/0007   FF 0040/0066
    02 0001/0002   04 0000/0001   08 0000/0001   52 0010/00FF   5F 0000/0001   61 0002/0002
    D1 0000/0003";

const PLAIN: &str = "(prot(monitor)type(LCD)model(Plain)cmds(01 02 03 07 0C E3 F3)vcp(02 04 08 10 12 14(01 05 06 08 0B) 16 18 1A 52 60(0F 11 12 1B) 62 87 8D(01 02) AC AE B2 B6 C0 C6 C8 C9 CC(02 03 04 0A) D6(01 04 05) DF)mccs_ver(2.1))";
const PLAIN_VALUES: &str = "
    02 0001/0002   10 004B/0064   12 004B/0064   14 0005/000B   16 0064/0064   18 0064/0064   1A 0064/0064
    52 0000/00FF   60 0011/0012   62 0032/0064   87 0032/0064   8D 0002/0002   C0 0C4E/FFFF   C6 0045/FFFF
    C8 0009/FFFF   C9 0102/FFFF   CC 0002/000A   D6 0001/0005   DF 0201/FFFF   04 0000/0001   08 0000/0001
    AC 0000/0000   AE 1770/FFFF   B2 0001/0001   B6 0003/0004";

/// What each picture mode keeps for itself.
const PER_MODE: [u8; 17] = [0x10, 0x12, 0x14, 0x16, 0x18, 0x1A, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x72, 0x87, 0x8A, 0xE5, 0xE6];

pub struct Fake {
    pub edid: Edid,
    caps: Capabilities,
    raw: Option<String>,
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
        Fake {
            edid: Edid { maker, product, name: name.into(), serial: "SIMULATED".into() },
            caps: Capabilities::parse(raw),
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
            parts: Vec::new(),
            writes: Vec::new(),
            slow: false,
            faults: Vec::new(),
        }
    }

    /// One with standard settings only.
    pub fn plain() -> Fake {
        Fake::new("Plain 27", 0x10AC, 0x4321, PLAIN, PLAIN_VALUES)
    }

    pub fn xg27acsr() -> Fake {
        Fake::new("XG27ACSR", 0x06B3, 0xAA43, XG27ACSR, XG27ACSR_VALUES)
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
    #[cfg(test)]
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
        let changed = old.current ^ value;
        let parts: Vec<u16> = self.parts.iter().filter(|(c, _)| *c == code).map(|(_, m)| *m).collect();
        if !parts.is_empty() && !parts.iter().any(|m| changed & !m == 0) {
            self.faults.push(format!("{code:02X}: {:04X} became {value:04X}, more than one setting", old.current));
        }
        if self.stubborn.contains(&code) {
            return;
        }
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
            0xEC if value == 1 => {
                for c in PER_MODE {
                    self.back(c);
                }
            }
            0xDC if self.is_asus() => {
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
                self.current(code, value);
            }
            0xFD if self.is_asus() && changed & 1 != 0 => {
                // not while ELMB is on
                if self.get(0xEE).current > 0 {
                    return;
                }
                self.current(code, value);
                self.blink();
            }
            0xEE if self.is_asus() => {
                let max = old.max;
                if max == 0 || value > max {
                    return;
                }
                self.current(code, value);
                if (old.current == 0) != (value == 0) {
                    self.blink();
                }
            }
            _ if COMMANDS_ONLY.contains(&code) => {}
            _ => self.current(code, value),
        }
        self.settle();
    }

    fn back(&mut self, code: u8) {
        if let Some(v) = self.factory.get(&code) {
            self.values.insert(code, *v);
        }
    }

    fn is_asus(&self) -> bool {
        self.edid.maker == 0x06B3
    }

    /// The picture goes away for a moment.
    fn blink(&mut self) {
        self.generation += 1;
        self.away = 3;
    }

    /// What one setting does to the others, as watched on the owner's monitor.
    fn settle(&mut self) {
        // only where EE is the clarity of ELMB
        if self.edid.name != "XG27ACSR" {
            return;
        }
        let vrr = self.get(0xFD).current & 1 != 0;
        let (elmb, blue) = (self.get(0xEE).current, self.get(0xE6).current);
        if vrr {
            self.values.insert(0xEE, Vcp { current: 0, max: 0 });
        } else {
            let max = if self.slow || (blue > 0 && elmb == 0) { 0 } else { 5 };
            self.values.insert(0xEE, Vcp { current: elmb, max });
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
            if COMMANDS_ONLY.contains(&code) {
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
