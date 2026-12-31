//! Monitors: reading and changing their settings over DDC/CI (`crate::ddc`). Like a QMK keyboard, each has a
//! worker thread that owns the connection and runs [`Job`]s in order, so the window never waits on a monitor.
//! Changes are sent as they are made, and the monitor keeps them itself.
//!
//! How the worker waits, tries again and lets a monitor settle follows display-toolkit
//! (github.com/feffelicious/display-toolkit, MIT, © 2026 Feffelicious and contributors). See docs/third-party.md.

pub mod asus;
pub mod demo;
pub mod feature;
pub mod frames;
pub mod samples;
pub mod standard;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use crate::ddc::caps::Capabilities;
use crate::ddc::edid::Edid;
use crate::ddc::{Clock, Ddc, Line, Trouble, Vcp};
use crate::store;
pub use frames::Frames;

use feature::{After, Feature, Lock, Settle, Shape, State, Status};

/// How long the cleaning of an OLED panel is left alone. ASUS says about 6 minutes.
pub const CLEANING: Duration = Duration::from_secs(600);
pub const NO_ANSWER: &str = "This monitor does not answer. Turn on DDC/CI in its menu, and close other monitor apps.";

/// Before a change is read back.
const SETTLE: Duration = Duration::from_millis(100);
/// While the monitor is changing its mode.
const MODE_POLL: Duration = Duration::from_millis(500);
const MODE_LIMIT: Duration = Duration::from_secs(12);
const CONNECT_TRIES: usize = 3;
/// After so many settings without an answer, the monitor is taken to be gone.
const SILENCE: usize = 4;

/// What was found out about a monitor when it was connected.
pub struct Model {
    pub name: String,
    pub maker: String,
    pub firmware: Option<String>,
    pub caps: Capabilities,
    /// Whose settings it uses besides the standard ones.
    pub asus: Option<asus::Kind>,
    /// The settings it has.
    pub features: Vec<&'static Feature>,
    /// What locks a setting besides what the monitor itself says.
    pub locks: fn(&Snapshot, &Feature) -> Option<Lock>,
}

impl Model {
    /// The monitor's settings from its capabilities, and for one of ASUS's from the table it uses.
    fn new(edid: &Edid, caps: Capabilities, firmware: Option<Vcp>, table: Option<Vcp>) -> Model {
        let name = if edid.name.is_empty() { caps.model().unwrap_or_default().into() } else { edid.name.clone() };
        let asus = if edid.maker == asus::MAKER { asus::kind(&name, table, &caps) } else { None };
        Model {
            maker: crate::ddc::edid::maker_name(edid.maker),
            firmware: firmware.map(|f| if edid.maker == asus::MAKER { asus::firmware(f) } else { format!("{}.{}", f.current >> 8, f.current & 0xFF) }),
            features: match asus {
                Some(kind) => asus::features(kind, &name, &caps),
                None => standard::FEATURES.iter().filter(|f| f.offered(&caps)).collect(),
            },
            locks: asus.map_or(|_, _| None, asus::locks),
            name,
            asus,
            caps,
        }
    }

    pub fn feature(&self, id: &str) -> Option<&'static Feature> {
        self.features.iter().copied().find(|f| f.id == id)
    }
}

/// What a code gave when it was last read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Got(Vcp),
    /// The monitor does not have it after all.
    Refused,
    Silent,
}

impl Reading {
    fn vcp(self) -> Option<Vcp> {
        match self {
            Reading::Got(v) => Some(v),
            _ => None,
        }
    }
}

/// A monitor's settings as last read. The worker and the window each have one.
#[derive(Clone)]
pub struct Snapshot {
    pub model: Arc<Model>,
    values: BTreeMap<u8, Reading>,
    /// The last answer of a code while its settings were not locked.
    open: BTreeMap<u8, Vcp>,
    /// The settings known from one source that the person has tried on this model and kept.
    pub tried: BTreeSet<String>,
}

impl Snapshot {
    pub fn new(model: Arc<Model>) -> Snapshot {
        Snapshot { model, values: BTreeMap::new(), open: BTreeMap::new(), tried: BTreeSet::new() }
    }

    pub fn put(&mut self, code: u8, reading: Reading) {
        if let Reading::Got(v) = reading {
            if v.max != 0 && v.max & 0xFF != 0xFE && v.max >> 8 != 0xFE {
                self.open.insert(code, v);
            }
        }
        self.values.insert(code, reading);
    }

    pub fn vcp(&self, code: u8) -> Option<Vcp> {
        self.values.get(&code).and_then(|r| r.vcp())
    }

    pub fn state(&self, f: &Feature) -> State {
        match self.values.get(&f.code) {
            None => State::Unread,
            Some(Reading::Got(v)) => f.state(*v),
            Some(_) => State::NoAnswer,
        }
    }

    /// The value of a setting the monitor has and that can be changed now.
    pub fn value(&self, id: &str) -> Option<u16> {
        self.state(self.model.feature(id)?).value()
    }

    /// The value to show: the one from before while it is locked, if there was one.
    pub fn last(&self, f: &Feature) -> Option<u16> {
        match self.state(f) {
            State::Value(v) => Some(v),
            State::Locked => self.open.get(&f.code).map(|o| f.part_of(o.current)),
            _ => None,
        }
    }

    /// Why a setting cannot be changed now: because it says so itself, or because of another one.
    pub fn lock(&self, f: &Feature) -> Option<Lock> {
        (self.model.locks)(self, f).or_else(|| (self.state(f) == State::Locked).then_some(Lock { by: "", show: "" }))
    }

    /// Whether it has to be tried on this model before it can be used.
    pub fn untried(&self, f: &Feature) -> bool {
        f.status == Status::OneSource && !self.tried.contains(f.id)
    }

    /// Another value of a setting, to see whether it does what it should.
    pub fn trial(&self, f: &Feature) -> Option<u16> {
        let now = self.state(f).value()?;
        match f.shape {
            Shape::Switch { off, on } => Some(if now == on { off } else { on }),
            Shape::Choice { .. } => {
                let all = self.options(f);
                let at = all.iter().position(|(v, _)| *v == now).map_or(0, |i| i + 1);
                all.get(at).or(all.first()).map(|(v, _)| *v).filter(|v| *v != now)
            }
            Shape::Range { .. } => {
                let (top, step) = (self.top(f), f.slider_step(&self.model.caps).max(1));
                // enough to be seen
                let by = (top / 4 / step).max(1) * step;
                now.checked_add(by).filter(|v| *v <= top).or(now.checked_sub(by))
            }
            _ => None,
        }
    }

    /// How many times as large the monitor's menu shows this setting.
    pub fn times(&self, f: &Feature) -> u16 {
        let top = self.top(f);
        if top > 0 && top <= f.times.1 {
            f.times.0
        } else {
            1
        }
    }

    /// A value in the words of the monitor's menu.
    pub fn called(&self, f: &Feature, value: u16) -> String {
        match f.shape {
            Shape::Range { .. } => (value * self.times(f)).to_string(),
            _ => f.called(value),
        }
    }

    /// The largest value of a range, also while it is locked.
    pub fn top(&self, f: &Feature) -> u16 {
        f.part_of(self.open.get(&f.code).copied().or(self.vcp(f.code)).unwrap_or_default().max)
    }

    pub fn options(&self, f: &Feature) -> Vec<(u16, String)> {
        let now = self.vcp(f.code).map(|v| Vcp { current: v.current, max: self.open.get(&f.code).map_or(v.max, |o| o.max) });
        f.options(&self.model.caps, now)
    }

    /// Every code that is worth reading, once each.
    fn codes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for f in &self.model.features {
            if !matches!(f.shape, Shape::Action(_)) && !out.contains(&f.code) {
                out.push(f.code);
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Find out what the monitor has and read it all.
    Load,
    /// Read these codes before the others.
    Refresh(Vec<u8>),
    Set {
        id: &'static str,
        value: u16,
    },
    /// Changes a setting that was not used on this model yet, once.
    Try {
        id: &'static str,
        value: u16,
    },
    /// It did what it should, so it can be used from now on. Or not: then its old value is put back.
    Verdict {
        id: &'static str,
        good: bool,
    },
    /// Variable refresh rate, ELMB, or neither.
    Frames(Frames),
    /// Every advertised code with its value, as text to send to someone.
    Report,
    /// Remember every value.
    WatchStart,
    /// Read them again and say what is different.
    WatchEnd,
}

/// A code that was different at the end of a watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub code: u8,
    pub was: Vcp,
    pub is: Vcp,
    /// The settings it holds that changed, in words.
    pub what: Vec<String>,
}

pub enum Event {
    /// What the monitor has. The values follow.
    Ready(Arc<Model>, BTreeSet<String>),
    Read(u8, Reading),
    /// Everything was read, or nothing could be.
    Loaded(Result<(), String>),
    /// A change was made, or the reason why not.
    Set {
        id: &'static str,
        value: u16,
        result: Result<(), String>,
    },
    /// It was tried: the value it had, or why it did not work.
    Tried {
        id: &'static str,
        result: Result<u16, String>,
    },
    Verdict {
        id: &'static str,
        good: bool,
        result: Result<(), String>,
    },
    Frames(Result<(), String>),
    Report(String),
    Watching,
    Watched(Result<Vec<Change>, String>),
}

pub type Connect = Box<dyn Fn() -> Result<Box<dyn Ddc>, String> + Send>;

/// Which monitor it is, and what goes with it.
pub struct Start {
    pub edid: Edid,
    pub connect: Connect,
    pub clock: Arc<dyn Clock>,
    /// Whether to keep and use what is remembered about monitors.
    pub remember: bool,
}

/// Starts the thread that talks to one monitor. It ends when the sender is dropped.
pub fn spawn_worker(start: Start, notify: impl Fn(Event) + Send + 'static) -> Sender<Job> {
    let (tx, rx) = channel::<Job>();
    std::thread::spawn(move || {
        let mut worker = Worker::new(start, rx, notify);
        while worker.wait() {
            while worker.step() {}
        }
    });
    tx
}

struct Worker<N: Fn(Event)> {
    start: Start,
    rx: Receiver<Job>,
    notify: N,
    line: Option<Line>,
    seen: Option<Snapshot>,
    jobs: VecDeque<Job>,
    /// Codes to read when there is nothing else to do.
    reads: VecDeque<u8>,
    loading: bool,
    silent: usize,
    baseline: Option<BTreeMap<u8, Vcp>>,
    /// The last level of ELMB that was on.
    clarity: Option<u16>,
    /// The colour space last seen in each picture mode.
    spaces: BTreeMap<u16, u16>,
    /// The picture mode is changing: what is read now may not be its own colour space yet.
    moving: bool,
    /// The setting that is being tried, and the value it had.
    trial: Option<(&'static str, u16)>,
    /// When the panel started to clean its pixels.
    cleaning: Option<Duration>,
    /// The window has let go of the monitor.
    left: bool,
}

impl<N: Fn(Event)> Worker<N> {
    fn new(start: Start, rx: Receiver<Job>, notify: N) -> Worker<N> {
        let (jobs, reads) = (VecDeque::new(), VecDeque::new());
        Worker {
            start,
            rx,
            notify,
            line: None,
            seen: None,
            jobs,
            reads,
            loading: false,
            silent: 0,
            baseline: None,
            clarity: None,
            spaces: BTreeMap::new(),
            moving: false,
            trial: None,
            cleaning: None,
            left: false,
        }
    }

    /// Waits for something to do. False when nothing will come any more.
    fn wait(&mut self) -> bool {
        match self.rx.recv() {
            Ok(job) => {
                self.take(job);
                true
            }
            Err(_) => false,
        }
    }

    /// Does one thing. False when there is nothing left to do.
    fn step(&mut self) -> bool {
        self.drain();
        if self.left {
            return false;
        }
        if let Some(job) = self.jobs.pop_front() {
            self.run(job);
            return true;
        }
        if let Some(code) = self.reads.pop_front() {
            self.read(code);
            if self.silent >= SILENCE {
                self.reads.clear();
                self.loading = false;
                self.line = None;
                self.silent = 0;
                (self.notify)(Event::Loaded(Err(NO_ANSWER.into())));
            }
            return true;
        }
        if self.loading {
            self.loading = false;
            (self.notify)(Event::Loaded(Ok(())));
        }
        false
    }

    /// Takes in what was asked for meanwhile.
    fn drain(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(job) => self.take(job),
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // what was asked for is still done, but nothing is read any more
                    self.left = self.jobs.is_empty();
                    return;
                }
            }
        }
    }

    /// Whether other changes may not be moved past this one: it changes what they mean.
    fn stands(&self, job: &Job) -> bool {
        match job {
            Job::Set { id, .. } => self.feature(id).is_none_or(|f| f.after != After::Nothing || f.settle != Settle::Quick || matches!(f.shape, Shape::Action(_))),
            Job::Refresh(_) => false,
            _ => true,
        }
    }

    /// Queues a job. While a slider is dragged only the newest value counts. That goes by setting, never by
    /// code: two settings of one code would undo each other.
    fn take(&mut self, job: Job) {
        match job {
            Job::Refresh(codes) => {
                self.reads.retain(|c| !codes.contains(c));
                for code in codes.into_iter().rev() {
                    self.reads.push_front(code);
                }
            }
            Job::Set { id, value } => {
                let action = self.feature(id).is_some_and(|f| matches!(f.shape, Shape::Action(_)));
                for i in (0..self.jobs.len()).rev() {
                    if let Job::Set { id: waiting, value: old } = &mut self.jobs[i] {
                        if *waiting == id && !action {
                            *old = value;
                            return;
                        }
                    }
                    // a mode chosen now must not get in front of what was changed before it
                    if self.stands(&self.jobs[i]) || self.stands(&Job::Set { id, value }) {
                        break;
                    }
                }
                self.jobs.push_back(Job::Set { id, value });
            }
            other => self.jobs.push_back(other),
        }
    }

    fn feature(&self, id: &str) -> Option<&'static Feature> {
        self.seen.as_ref()?.model.feature(id)
    }

    fn run(&mut self, job: Job) {
        match job {
            Job::Load => {
                if let Err(e) = self.load() {
                    self.loading = false;
                    self.reads.clear();
                    (self.notify)(Event::Loaded(Err(e)));
                }
            }
            Job::Refresh(_) => {}
            Job::Set { id, value } => {
                let result = self.set(id, value);
                (self.notify)(Event::Set { id, value, result });
            }
            Job::Try { id, value } => {
                let result = self.try_out(id, value);
                (self.notify)(Event::Tried { id, result });
            }
            Job::Verdict { id, good } => {
                let result = self.verdict(id, good);
                (self.notify)(Event::Verdict { id, good, result });
            }
            Job::Frames(to) => {
                let result = self.frames(to);
                (self.notify)(Event::Frames(result));
            }
            Job::Report => {
                let text = self.report();
                (self.notify)(Event::Report(text));
            }
            Job::WatchStart => {
                self.baseline = Some(self.everything());
                (self.notify)(Event::Watching);
            }
            Job::WatchEnd => {
                let result = self.changes();
                (self.notify)(Event::Watched(result));
            }
        }
    }

    // ---------------------------------------------------------------------------------------------
    // The connection

    fn connect(&mut self) -> Result<(), String> {
        self.line = None;
        self.line = Some(Line::new((self.start.connect)()?, self.start.clock.clone()));
        Ok(())
    }

    /// Uses the connection. If it was lost, makes a new one, once.
    fn call<T>(&mut self, mut f: impl FnMut(&mut Line) -> Result<T, Trouble>) -> Result<T, Trouble> {
        if self.line.is_none() {
            self.connect().map_err(|_| Trouble::Gone)?;
        }
        match f(self.line.as_mut().expect("connected above")) {
            Err(Trouble::Gone) => {
                self.connect().map_err(|_| Trouble::Gone)?;
                f(self.line.as_mut().expect("connected above"))
            }
            other => other,
        }
    }

    fn get(&mut self, code: u8) -> Result<Vcp, Trouble> {
        self.call(|l| l.get(code))
    }

    /// Reads a code the monitor did not list. Some monitors answer that with what they said before, and Windows
    /// does not show it, so it is asked twice with another question in between.
    fn get_unlisted(&mut self, code: u8) -> Option<Vcp> {
        let first = self.get(code).ok()?;
        // the one in between has to answer something else, or it shows nothing
        for other in [standard::BRIGHTNESS, standard::INPUT, standard::CONTRAST, standard::RED] {
            if other != code && self.get(other).is_ok_and(|v| v != first) {
                return (self.get(code).ok()? == first).then_some(first);
            }
        }
        None
    }

    /// Reads a code, remembers it and tells the window.
    fn read(&mut self, code: u8) -> Reading {
        let reading = match self.get(code) {
            Ok(v) => Reading::Got(v),
            Err(Trouble::Unsupported) => Reading::Refused,
            Err(_) => Reading::Silent,
        };
        self.silent = if reading == Reading::Silent { self.silent + 1 } else { 0 };
        self.put(code, reading);
        reading
    }

    fn put(&mut self, code: u8, reading: Reading) {
        if let Some(seen) = self.seen.as_mut() {
            seen.put(code, reading);
            if code == asus::CLARITY {
                let level = seen.value("elmb").filter(|v| *v > 0);
                self.keep_clarity(level);
            }
            self.keep_space(code);
        }
        (self.notify)(Event::Read(code, reading));
    }

    /// The colour space, if it is in one code with the picture mode `mode`.
    fn space_beside(&self, mode: &Feature) -> Option<&'static Feature> {
        self.feature("space").filter(|s| mode.id == "mode" && s.code == mode.code)
    }

    /// Remembers the colour space of this picture mode, to send it along on the way back to the mode.
    fn keep_space(&mut self, code: u8) {
        let Some(seen) = self.seen.as_ref().filter(|s| !self.moving && !s.hdr_on()) else { return };
        let Some(space) = seen.model.feature("mode").filter(|m| m.code == code).and_then(|m| self.space_beside(m)) else { return };
        let (Some(mode), Some(now)) = (seen.value("mode"), seen.value("space")) else { return };
        if !space.allows(&seen.model.caps, seen.vcp(code), now) || self.spaces.insert(mode, now) == Some(now) || !self.start.remember {
            return;
        }
        let key = self.start.edid.key();
        store::remember_monitor(|m| {
            m.spaces.entry(key).or_default().insert(mode, now);
        });
    }

    /// Whether the monitor came to a picture mode with another colour space than the mode had. Sets it again, once.
    fn same_space(&mut self, mode: &'static Feature, value: u16, space: &'static Feature, wanted: u16) -> Result<(), Trouble> {
        let now = self.get(mode.code)?;
        self.put(mode.code, Reading::Got(now));
        let locked = self.seen.as_ref().is_none_or(|s| s.lock(space).is_some());
        if mode.part_of(now.current) == value && space.part_of(now.current) != wanted && !locked {
            let whole = space.whole(wanted, now.current);
            self.call(|l| l.set(space.code, whole))?;
            self.start.clock.wait(Duration::from_millis(space.after_ms.into()));
        }
        Ok(())
    }

    /// Remembers the level of ELMB, to go back to when it is switched on again.
    fn keep_clarity(&mut self, level: Option<u16>) {
        if level.is_none() || self.clarity == level {
            return;
        }
        self.clarity = level;
        if let (true, Some(level)) = (self.start.remember, level) {
            let key = self.start.edid.key();
            store::remember_monitor(|m| {
                m.clarity.insert(key, level);
            });
        }
    }

    // ---------------------------------------------------------------------------------------------
    // Reading it all

    fn load(&mut self) -> Result<(), String> {
        let mut tries = 0;
        while let Err(e) = self.connect() {
            tries += 1;
            if tries == CONNECT_TRIES {
                return Err(e);
            }
            // one that was only just switched on takes a moment
            self.start.clock.wait(Duration::from_secs(1));
        }
        let is_asus = self.start.edid.maker == asus::MAKER;
        let firmware = self.get_unlisted(if is_asus { asus::FIRMWARE } else { standard::FIRMWARE });
        let table = if is_asus { self.get_unlisted(asus::TABLE) } else { None };
        let caps = self.capabilities(firmware)?;
        if self.start.remember {
            let (all, key) = (store::monitors(), self.start.edid.key());
            self.clarity = all.clarity.get(&key).copied();
            self.spaces = all.spaces.get(&key).cloned().unwrap_or_default();
        }
        let model = Arc::new(Model::new(&self.start.edid, caps, firmware, table));
        let mut seen = Snapshot::new(model.clone());
        if self.start.remember {
            seen.tried = store::monitors().tried.get(&model.name).cloned().unwrap_or_default();
        }
        self.loading = true;
        for code in seen.codes() {
            if !self.reads.contains(&code) {
                self.reads.push_back(code);
            }
        }
        self.reads.retain(|c| model.caps.has(*c));
        self.seen = Some(seen);
        (self.notify)(Event::Ready(model, self.seen.as_ref().map(|s| s.tried.clone()).unwrap_or_default()));
        Ok(())
    }

    /// What the monitor has: remembered, or asked for, or found out by reading.
    fn capabilities(&mut self, firmware: Option<Vcp>) -> Result<Capabilities, String> {
        let edid = &self.start.edid;
        let key = format!("{} {}", edid.key(), firmware.map_or(String::new(), |f| format!("{:04X}/{:04X}", f.current, f.max)));
        if self.start.remember {
            if let Some(raw) = store::monitors().capabilities.get(&key) {
                return Ok(Capabilities::parse(raw));
            }
        }
        if let Ok(raw) = self.call(|l| l.capabilities()) {
            let caps = Capabilities::parse(&raw);
            if !caps.is_empty() {
                if self.start.remember {
                    store::remember_monitor(|m| {
                        m.capabilities.insert(key, raw);
                    });
                }
                return Ok(caps);
            }
        }
        let mut there = Vec::new();
        for (n, code) in standard::FIRST.into_iter().enumerate() {
            if self.get_unlisted(code).is_some() {
                there.push(code);
            } else if n + 1 == SILENCE && there.is_empty() {
                break;
            }
        }
        if there.is_empty() {
            return Err(NO_ANSWER.into());
        }
        Ok(Capabilities::answered(there))
    }

    // ---------------------------------------------------------------------------------------------
    // Changing

    /// What the monitor says now of a code that is about to be changed in part. A surprise has to be confirmed.
    fn fresh(&mut self, code: u8) -> Result<Vcp, String> {
        let known = self.seen.as_ref().and_then(|s| s.vcp(code));
        let ask = |w: &mut Self, c: u8| w.get(c).map_err(|e| format!("Nothing was changed: {e}."));
        let first = ask(self, code)?;
        if known == Some(first) {
            return Ok(first);
        }
        let other = if code == standard::BRIGHTNESS { standard::CONTRAST } else { standard::BRIGHTNESS };
        let _ = self.get(other);
        let second = ask(self, code)?;
        if first != second {
            return Err("Nothing was changed: the monitor's answers do not agree. Try again.".into());
        }
        self.put(code, Reading::Got(first));
        Ok(first)
    }

    fn set(&mut self, id: &'static str, value: u16) -> Result<(), String> {
        let f = self.feature(id).ok_or("This monitor does not have that setting.")?;
        if self.seen.as_ref().is_none_or(|s| s.untried(f)) {
            return Err("It has to be tried first.".into());
        }
        self.change(f, value)
    }

    /// Changes a setting of which only one source is known. The person has said yes to this one change.
    fn try_out(&mut self, id: &'static str, value: u16) -> Result<u16, String> {
        let f = self.feature(id).ok_or("This monitor does not have that setting.")?;
        let was = self.fresh(f.code)?;
        let State::Value(was) = f.state(was) else { return Err("The monitor does not let this be changed now.".into()) };
        self.change(f, value)?;
        self.trial = Some((id, was));
        Ok(was)
    }

    fn verdict(&mut self, id: &'static str, good: bool) -> Result<(), String> {
        let (_, was) = self.trial.take().filter(|t| t.0 == id).ok_or("It was not tried.")?;
        let f = self.feature(id).ok_or("This monitor does not have that setting.")?;
        if !good {
            return self.change(f, was);
        }
        let Some(seen) = self.seen.as_mut() else { return Err(NO_ANSWER.into()) };
        seen.tried.insert(id.into());
        if self.start.remember {
            let name = seen.model.name.clone();
            store::remember_monitor(|m| {
                m.tried.entry(name).or_default().insert(id.into());
            });
        }
        Ok(())
    }

    /// What to change a shared code from. The bit that starts the cleaning is never sent along.
    fn base(&self, f: &Feature, now: u16) -> u16 {
        let cleans = f.code == asus::TOGGLES && self.feature("clean").is_some();
        if cleans {
            now & !asus::extras::CLEAN
        } else {
            now
        }
    }

    /// Another change to the same code could stop the cleaning of the panel, or start it again.
    fn not_cleaning(&self, f: &Feature) -> Result<(), String> {
        let since = self.cleaning.map(|t| self.start.clock.now().saturating_sub(t));
        if f.code == asus::TOGGLES && since.is_some_and(|t| t < CLEANING) {
            return Err("The panel is cleaning its pixels. Try again in some minutes.".into());
        }
        Ok(())
    }

    fn change(&mut self, f: &'static Feature, value: u16) -> Result<(), String> {
        self.not_cleaning(f)?;
        let unread = self.seen.as_ref().is_some_and(|s| s.vcp(f.code).is_none());
        let now = if f.shared || (unread && !matches!(f.shape, Shape::Action(_))) { self.fresh(f.code)?.current } else { 0 };
        let seen = self.seen.as_ref().ok_or(NO_ANSWER)?;
        if let Some(lock) = seen.lock(f) {
            return Err(if lock.by.is_empty() { "The monitor does not let this be changed now.".into() } else { format!("Locked by {}.", lock.by) });
        }
        if !f.allows(&seen.model.caps, seen.vcp(f.code), value) {
            return Err("This monitor does not offer that.".into());
        }
        let now = self.base(f, now);
        if let Some((step, wait)) = asus::extras::first(f, f.part_of(now), value) {
            let whole = f.whole(step, now);
            self.call(|l| l.set(f.code, whole)).map_err(|e| format!("It could not be changed: {e}."))?;
            self.start.clock.wait(Duration::from_millis(wait));
        }
        // each picture mode has its own colour space, and the one of the last mode would replace it
        let space = self.space_beside(f).and_then(|s| Some((s, *self.spaces.get(&value)?)));
        let now = space.map_or(now, |(s, own)| s.whole(own, now));
        let whole = f.whole(value, now);
        self.call(|l| l.set(f.code, whole)).map_err(|e| format!("It could not be changed: {e}."))?;
        if f.id == "reset" {
            self.spaces.clear();
            if self.start.remember {
                store::remember_monitor(|m| _ = m.spaces.remove(&self.start.edid.key()));
            }
        }
        self.moving = space.is_some();
        if f.id == "clean" {
            self.cleaning = Some(self.start.clock.now());
        }
        let result = match f.settle {
            Settle::Unverified => Ok(()),
            Settle::Quick => self.check(f, value),
            Settle::Mode => self.check_mode(f, value),
        };
        let mut wait = Duration::from_millis(f.after_ms.into());
        if let (Some((space, own)), true, false) = (space, result.is_ok(), self.outdated(f)) {
            self.start.clock.wait(std::mem::take(&mut wait));
            // if it cannot be read, that shows below
            let _ = self.same_space(f, value, space, own);
        }
        if std::mem::take(&mut self.moving) {
            self.read(f.code);
        }
        self.after(f, wait);
        result
    }

    /// Whether a newer value of this setting is already waiting.
    fn outdated(&mut self, f: &Feature) -> bool {
        self.drain();
        self.jobs.iter().any(|j| matches!(j, Job::Set { id, .. } if *id == f.id))
    }

    fn check(&mut self, f: &'static Feature, value: u16) -> Result<(), String> {
        if self.outdated(f) {
            return Ok(());
        }
        let mut last = Reading::Silent;
        for wait in [SETTLE, 2 * SETTLE] {
            self.start.clock.wait(wait);
            last = self.read(f.code);
            if last.vcp().is_some_and(|v| f.part_of(v.current) == value) {
                return Ok(());
            }
        }
        Err(match last.vcp().map(|v| f.state(v)) {
            Some(State::Value(kept)) => format!("The monitor kept {}.", self.kept(f, kept)),
            Some(_) => "The monitor does not let this be changed now.".into(),
            None => "It was sent, but the monitor did not answer.".into(),
        })
    }

    fn kept(&self, f: &Feature, value: u16) -> String {
        self.seen.as_ref().map_or_else(|| f.called(value), |s| s.called(f, value))
    }

    /// The monitor may be gone for some seconds, and its connection dies with it.
    fn check_mode(&mut self, f: &'static Feature, value: u16) -> Result<(), String> {
        let last = self.until(f.code, |v| f.part_of(v.current) == value && !matches!(f.state(v), State::Locked));
        last.map(|_| ()).map_err(|last| match last.map(|v| f.state(v)) {
            Some(State::Value(kept)) => format!("The monitor kept {}.", self.kept(f, kept)),
            Some(_) => "The monitor does not let this be changed now.".into(),
            None => "The monitor has not come back yet.".into(),
        })
    }

    /// Reads a code until it is as wanted. The last answer if that does not happen in time.
    fn until(&mut self, code: u8, good: impl Fn(Vcp) -> bool) -> Result<Vcp, Option<Vcp>> {
        let end = self.start.clock.now() + MODE_LIMIT;
        let mut last = None;
        loop {
            self.start.clock.wait(MODE_POLL);
            match self.get(code) {
                Ok(v) => {
                    self.put(code, Reading::Got(v));
                    if good(v) {
                        return Ok(v);
                    }
                    last = Some(v);
                }
                Err(_) => self.line = None,
            }
            if self.start.clock.now() >= end {
                return Err(last);
            }
        }
    }

    /// Reads again what may have changed along.
    fn after(&mut self, f: &Feature, wait: Duration) {
        let Some(seen) = self.seen.as_ref() else { return };
        let codes = match f.after {
            After::Nothing => return,
            After::Codes(list) => list.iter().copied().filter(|c| seen.model.features.iter().any(|f| f.code == *c)).collect(),
            After::Everything => seen.codes(),
        };
        self.start.clock.wait(wait);
        self.take(Job::Refresh(codes));
    }

    // ---------------------------------------------------------------------------------------------
    // Reports

    /// Every advertised code that answers.
    fn everything(&mut self) -> BTreeMap<u8, Vcp> {
        let Some(seen) = self.seen.as_ref() else { return BTreeMap::new() };
        let codes: Vec<u8> = seen.model.caps.codes().filter(|c| !asus::commands(seen.model.asus).contains(c)).collect();
        codes.into_iter().filter_map(|c| Some((c, self.get(c).ok()?))).collect()
    }

    /// Without the serial number: it is made to be passed on.
    fn report(&mut self) -> String {
        let values = self.everything();
        let Some(seen) = self.seen.as_ref() else { return NO_ANSWER.into() };
        let m = &seen.model;
        let edid = &self.start.edid;
        let mut out = format!("{} {} ({} {:04X})\n", m.maker, m.name, edid.letters(), edid.product);
        out += &format!("Firmware: {}\n", m.firmware.as_deref().unwrap_or("not known"));
        if let Some(kind) = m.asus {
            out += &format!("Settings: {:?}, {} table\n", kind.line, format!("{:?}", kind.table).to_lowercase());
        }
        if !seen.tried.is_empty() {
            out += &format!("Tried and kept: {}\n", seen.tried.iter().cloned().collect::<Vec<_>>().join(", "));
        }
        out += &format!("TidyPeripherals {}, {}\n\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS);
        out += if m.caps.raw.is_empty() { "The monitor gives no capabilities string. These codes answered:" } else { &m.caps.raw };
        out += "\n\nCode  value/maximum\n";
        for code in m.caps.codes() {
            let names: Vec<&str> = m.features.iter().filter(|f| f.code == code).map(|f| f.name).collect();
            let value = match values.get(&code) {
                Some(v) => format!("{:04X}/{:04X}", v.current, v.max),
                None if asus::commands(m.asus).contains(&code) => "not read ".into(),
                None => "no answer".into(),
            };
            out += format!("{code:02X}    {value}  {}", names.join(", ")).trim_end();
            out += "\n";
        }
        out
    }

    fn changes(&mut self) -> Result<Vec<Change>, String> {
        let before = self.baseline.take().ok_or("Nothing was being watched.")?;
        let now = self.everything();
        if now.is_empty() {
            return Err(NO_ANSWER.into());
        }
        let mut out = Vec::new();
        for (code, was) in before {
            let Some(is) = now.get(&code).copied().filter(|n| *n != was) else { continue };
            self.put(code, Reading::Got(is));
            let words = |f: &Feature, v: Vcp| match f.state(v) {
                State::Value(n) => f.called(n),
                _ => "locked".into(),
            };
            let features = self.seen.as_ref().map(|s| s.model.features.clone()).unwrap_or_default();
            let what =
                features.iter().filter(|f| f.code == code && f.state(was) != f.state(is)).map(|f| format!("{}: {} → {}", f.name, words(f, was), words(f, is))).collect();
            out.push(Change { code, was, is, what });
        }
        Ok(out)
    }
}

#[cfg(test)]
pub mod tests;
