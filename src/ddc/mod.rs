//! Talking to monitors: DDC/CI, a slow two-wire line inside the video cable over which a computer can read
//! and change a monitor's own settings. See docs/protocols/ddc-ci.md.
//!
//! - Windows: the functions of `dxva2`, with the names and EDIDs from the display configuration and registry.
//! - Linux: `/dev/i2c-N`, found through `/sys/class/drm`.
//!
//! [`find`] and [`present`] do not use that line, so the window may call them. Everything that does, goes
//! through a [`Line`], and a monitor has only one, on its worker thread (`crate::monitor`).

pub mod caps;
pub mod edid;
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(windows)]
mod windows;
pub mod wire;

use std::sync::Arc;
use std::time::{Duration, Instant};

use edid::Edid;

/// One setting as the monitor gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Vcp {
    pub current: u16,
    pub max: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// The monitor says it does not have this setting.
    Unsupported,
    /// No answer, or a damaged one. Trying again may help.
    Silent(String),
    /// The connection is no longer good: the monitor was unplugged, or came back after changing its mode.
    Gone,
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Trouble::Unsupported => f.write_str("the monitor does not have this setting"),
            Trouble::Silent(why) => f.write_str(why),
            Trouble::Gone => f.write_str("the connection to the monitor was lost"),
        }
    }
}

/// A connection to one monitor. Every call is one attempt; [`Line`] adds the waiting and trying again.
pub trait Ddc: Send {
    fn get(&mut self, code: u8) -> Result<Vcp, Trouble>;
    fn set(&mut self, code: u8, value: u16) -> Result<(), Trouble>;
    fn capabilities(&mut self) -> Result<String, Trouble>;
}

/// Time, so that tests need not wait for it.
pub trait Clock: Send + Sync {
    fn now(&self) -> Duration;
    fn wait(&self, time: Duration);
}

pub struct RealClock(Instant);

impl Default for RealClock {
    fn default() -> Self {
        RealClock(Instant::now())
    }
}

impl Clock for RealClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn wait(&self, time: Duration) {
        std::thread::sleep(time);
    }
}

/// Monitors need this long between two calls.
pub const PAUSE: Duration = Duration::from_millis(50);
const READ_TRIES: usize = 4;
/// It is the longest transfer and fails most often.
const CAPABILITIES_TRIES: usize = 5;

/// A connection that keeps to a monitor's pace.
pub struct Line {
    ddc: Box<dyn Ddc>,
    clock: Arc<dyn Clock>,
    ready: Duration,
}

impl Line {
    pub fn new(ddc: Box<dyn Ddc>, clock: Arc<dyn Clock>) -> Line {
        Line { ddc, clock, ready: Duration::ZERO }
    }

    fn call<T>(&mut self, tries: usize, mut f: impl FnMut(&mut dyn Ddc) -> Result<T, Trouble>) -> Result<T, Trouble> {
        let mut last = Trouble::Gone;
        for _ in 0..tries {
            let now = self.clock.now();
            if now < self.ready {
                self.clock.wait(self.ready - now);
            }
            let result = f(self.ddc.as_mut());
            self.ready = self.clock.now() + PAUSE;
            match result {
                Err(e @ Trouble::Silent(_)) => last = e,
                other => return other,
            }
        }
        Err(last)
    }

    pub fn get(&mut self, code: u8) -> Result<Vcp, Trouble> {
        self.call(READ_TRIES, |d| d.get(code))
    }

    /// Once only: whether it arrived is seen by reading the setting again.
    pub fn set(&mut self, code: u8, value: u16) -> Result<(), Trouble> {
        self.call(1, |d| d.set(code, value))
    }

    pub fn capabilities(&mut self) -> Result<String, Trouble> {
        self.call(CAPABILITIES_TRIES, |d| d.capabilities())
    }
}

/// A connected monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What [`open`] and [`present`] know it by. It names the connection, and stays the same over a restart.
    pub path: String,
    /// "DisplayPort", "HDMI-A-1" and so on.
    pub connector: String,
    pub edid: Edid,
}

impl Found {
    pub fn name(&self) -> String {
        match self.edid.name.trim() {
            "" => format!("{} monitor", edid::maker_name(self.edid.maker)),
            name => name.into(),
        }
    }
}

/// An id for each, the same whenever the monitor is connected. Two of the same with no serial number to tell
/// them apart get their connection added.
pub fn ids(found: &[Found]) -> Vec<String> {
    let plain = |f: &Found| clean(&format!("monitor-{}-{:04x}-{}", f.edid.letters(), f.edid.product, f.edid.serial));
    found
        .iter()
        .map(|f| {
            let id = plain(f);
            let twice = found.iter().filter(|o| plain(o) == id).count() > 1;
            if twice {
                clean(&format!("{id}-{}", f.path))
            } else {
                id
            }
        })
        .collect()
}

/// It may become a file name.
fn clean(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').into()
}

#[cfg(target_os = "linux")]
use linux as imp;
#[cfg(windows)]
use windows as imp;

/// Every connected monitor except built-in panels. Does not use DDC.
pub fn find() -> Vec<Found> {
    imp::find()
}

/// The paths of the monitors that are connected now. Cheap, and does not use DDC.
pub fn present() -> Vec<String> {
    imp::present()
}

/// Connects. Only for the monitor's worker thread.
pub fn open(path: &str) -> Result<Box<dyn Ddc>, String> {
    imp::open(path)
}

/// Whether the system does not let us reach this monitor yet. Linux only; does not use DDC.
pub fn needs_access(path: &str) -> bool {
    imp::needs_access(path)
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    pub fn find() -> Vec<super::Found> {
        Vec::new()
    }
    pub fn present() -> Vec<String> {
        Vec::new()
    }
    pub fn open(_path: &str) -> Result<Box<dyn super::Ddc>, String> {
        Err("Monitors are not supported on this system.".into())
    }
    pub fn needs_access(_path: &str) -> bool {
        false
    }
}

#[cfg(test)]
pub mod tests {
    use std::sync::Mutex;

    use super::*;

    /// Time that passes only when someone waits.
    #[derive(Default)]
    pub struct TestClock(Mutex<Duration>);

    impl Clock for TestClock {
        fn now(&self) -> Duration {
            *self.0.lock().unwrap()
        }

        fn wait(&self, time: Duration) {
            *self.0.lock().unwrap() += time;
        }
    }

    /// Answers with what it was given, in turn.
    struct Script(Vec<Result<Vcp, Trouble>>, Arc<Mutex<usize>>);

    impl Ddc for Script {
        fn get(&mut self, _code: u8) -> Result<Vcp, Trouble> {
            *self.1.lock().unwrap() += 1;
            self.0.remove(0)
        }
        fn set(&mut self, _code: u8, _value: u16) -> Result<(), Trouble> {
            *self.1.lock().unwrap() += 1;
            Err(Trouble::Silent("no".into()))
        }
        fn capabilities(&mut self) -> Result<String, Trouble> {
            *self.1.lock().unwrap() += 1;
            Err(Trouble::Silent("no".into()))
        }
    }

    fn line(script: Vec<Result<Vcp, Trouble>>) -> (Line, Arc<Mutex<usize>>, Arc<TestClock>) {
        let (calls, clock) = (Arc::new(Mutex::new(0)), Arc::new(TestClock::default()));
        (Line::new(Box::new(Script(script, calls.clone())), clock.clone()), calls, clock)
    }

    fn silent() -> Result<Vcp, Trouble> {
        Err(Trouble::Silent("nothing".into()))
    }

    #[test]
    fn a_lost_reply_is_asked_for_again() {
        let good = Vcp { current: 60, max: 100 };
        let (mut l, calls, clock) = line(vec![silent(), silent(), Ok(good), Ok(good)]);
        assert_eq!(l.get(0x10), Ok(good));
        assert_eq!((*calls.lock().unwrap(), clock.now()), (3, 2 * PAUSE));
        // and the next question waits too
        assert_eq!(l.get(0x10), Ok(good));
        assert_eq!(clock.now(), 3 * PAUSE);
    }

    #[test]
    fn it_gives_up_after_a_few_tries() {
        let (mut l, calls, _) = line(vec![silent(), silent(), silent(), silent()]);
        assert_eq!(l.get(0x10), silent());
        assert_eq!(*calls.lock().unwrap(), 4);
        let (mut l, calls, _) = line(vec![]);
        assert!(l.capabilities().is_err());
        assert_eq!(*calls.lock().unwrap(), 5);
        // a write is never sent twice by itself
        let (mut l, calls, _) = line(vec![]);
        assert!(l.set(0x10, 1).is_err());
        assert_eq!(*calls.lock().unwrap(), 1);
    }

    #[test]
    fn a_clear_no_is_not_asked_again() {
        for no in [Trouble::Unsupported, Trouble::Gone] {
            let (mut l, calls, _) = line(vec![Err(no.clone())]);
            assert_eq!(l.get(0xD3), Err(no));
            assert_eq!(*calls.lock().unwrap(), 1);
        }
    }

    #[test]
    fn every_monitor_gets_its_own_id() {
        let one = |path: &str, serial: &str| Found {
            path: path.into(),
            connector: "DP-1".into(),
            edid: Edid { maker: 0x06B3, product: 0xAA43, name: "XG27ACSR".into(), serial: serial.into() },
        };
        assert_eq!(ids(&[one("card1-DP-1", "A 1"), one("card1-DP-2", "A2")]), ["monitor-aus-aa43-a-1", "monitor-aus-aa43-a2"]);
        assert_eq!(ids(&[one("card1-DP-1", ""), one("card1-DP-2", "")]), ["monitor-aus-aa43-card1-dp-1", "monitor-aus-aa43-card1-dp-2"]);
    }

    /// Reads every connected monitor and writes nothing. Close other monitor programs first. Run with
    /// `cargo test live_monitors -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_monitors() {
        for f in find() {
            println!("{} ({}), {} {:04X}, access needed: {}", f.name(), f.connector, edid::maker_name(f.edid.maker), f.edid.product, needs_access(&f.path));
            assert!(present().contains(&f.path));
            let mut line = match open(&f.path) {
                Ok(d) => Line::new(d, Arc::new(RealClock::default())),
                Err(e) => {
                    println!("  {e}");
                    continue;
                }
            };
            let raw = match line.capabilities() {
                Ok(raw) => raw,
                Err(e) => {
                    println!("  no capabilities: {e}");
                    continue;
                }
            };
            println!("{raw}");
            let caps = caps::Capabilities::parse(&raw);
            println!("{} codes", caps.codes().count());
            // these three only take commands
            for code in caps.codes().filter(|c| !matches!(c, 0xE8 | 0xEB | 0xEC)) {
                match line.get(code) {
                    Ok(v) => println!("{code:02X} {:04X}/{:04X}", v.current, v.max),
                    Err(e) => println!("{code:02X} {e}"),
                }
            }
        }
    }
}
