//! The worker with simulated monitors. No test waits for real time.

use std::sync::{mpsc, Mutex};

use super::demo::{self, Fake, Shared};
use super::*;
use crate::ddc::tests::TestClock;

/// Settings with everything that can go wrong, on the codes of the simulated XG27ACSR.
static TRICKY: &[Feature] = &[
    Feature::range("brightness", "Brightness", 0x10),
    Feature::choice("mode", "Mode", 0xDC, &[(4, "User"), (7, "FPS"), (10, "Not here")]).part(0x00FF).after_all(1000),
    Feature::choice("space", "Space", 0xDC, &[(0, "Wide"), (1, "sRGB"), (2, "DCI-P3")]).part(0xFF00),
    Feature::bit("vrr", "VRR", 0xFD, 0).mode().after(&[0xEE, 0xE0], 0),
    Feature::bit("ascr", "ASCR", 0xFD, 1),
    Feature::choice("elmb", "ELMB", 0xEE, &[(0, "Off"), (3, "3")]).level().mode(),
    Feature::range("overdrive", "Overdrive", 0xE0).level(),
];

pub struct Bench {
    pub fake: Shared,
    pub clock: Arc<TestClock>,
    tx: Sender<Job>,
    worker: Worker<Box<dyn Fn(Event)>>,
    events: Arc<Mutex<Vec<Event>>>,
}

impl Bench {
    pub fn new(fake: Fake) -> Bench {
        let edid = fake.edid.clone();
        let fake = fake.shared();
        let clock = Arc::new(TestClock::default());
        let (tx, rx) = mpsc::channel();
        let events = Arc::new(Mutex::new(Vec::new()));
        let log = events.clone();
        let start = Start { edid, connect: demo::connect(&fake), clock: clock.clone(), remember: false };
        let notify: Box<dyn Fn(Event)> = Box::new(move |e| log.lock().unwrap().push(e));
        Bench { fake, clock, tx, worker: Worker::new(start, rx, notify), events }
    }

    /// Does these jobs, all waiting at once, and gives what the worker had to say.
    pub fn run(&mut self, jobs: impl IntoIterator<Item = Job>) -> Vec<Event> {
        for job in jobs {
            self.tx.send(job).unwrap();
        }
        while self.worker.step() {}
        let faults = self.fake.lock().unwrap().faults.clone();
        assert!(faults.is_empty(), "{faults:?}");
        std::mem::take(&mut *self.events.lock().unwrap())
    }

    pub fn load(fake: Fake) -> Bench {
        let mut b = Bench::new(fake);
        let events = b.run([Job::Load]);
        assert!(events.iter().any(|e| matches!(e, Event::Loaded(Ok(())))));
        let parts = b.seen().model.features.iter().filter(|f| f.shared).map(|f| (f.code, f.mask)).collect();
        b.fake.lock().unwrap().parts = parts;
        b
    }

    fn tricky(fake: Fake) -> Bench {
        let mut b = Bench::load(fake);
        let caps = b.seen().model.caps.clone();
        let features: Vec<&'static Feature> = TRICKY.iter().collect();
        b.fake.lock().unwrap().parts = features.iter().filter(|f| f.shared).map(|f| (f.code, f.mask)).collect();
        let model = Model { name: "T".into(), maker: "T".into(), firmware: None, caps, asus: None, features, locks: |_, _| None };
        b.worker.seen = Some(Snapshot::new(Arc::new(model)));
        b.run([Job::Refresh(vec![0x10, 0xDC, 0xFD, 0xEE, 0xE0])]);
        b.fake.lock().unwrap().writes.clear();
        b
    }

    pub fn seen(&self) -> &Snapshot {
        self.worker.seen.as_ref().expect("loaded")
    }

    pub fn writes(&self) -> Vec<(u8, u16)> {
        std::mem::take(&mut self.fake.lock().unwrap().writes)
    }

    pub fn set(&mut self, id: &'static str, value: u16) -> Result<(), String> {
        result(&self.run([Job::Set { id, value }]), id)
    }
}

fn result(events: &[Event], wanted: &str) -> Result<(), String> {
    let found = events.iter().rev().find_map(|e| match e {
        Event::Set { id, result, .. } if *id == wanted => Some(result.clone()),
        _ => None,
    });
    found.expect("an answer to the change")
}

fn set(id: &'static str, value: u16) -> Job {
    Job::Set { id, value }
}

#[test]
fn reads_everything_once() {
    let mut b = Bench::new(Fake::plain());
    let events = b.run([Job::Load]);
    assert!(matches!(events[0], Event::Ready(..)));
    let mut codes: Vec<u8> = events.iter().filter_map(|e| if let Event::Read(c, _) = e { Some(*c) } else { None }).collect();
    let n = codes.len();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), n);
    let s = b.seen();
    assert_eq!((s.value("brightness"), s.value("mute"), s.value("hours")), (Some(75), Some(2), Some(3150)));
    assert_eq!(s.model.firmware.as_deref(), Some("1.2"));
    // not listed by this one
    assert!(s.model.feature("saturation").is_none());
    let inputs: Vec<String> = s.options(s.model.feature("input").unwrap()).into_iter().map(|(_, n)| n).collect();
    assert_eq!(inputs, ["DisplayPort", "HDMI", "HDMI 2", "Input 27"]);
}

#[test]
fn the_open_tab_is_read_first() {
    let mut b = Bench::new(Fake::plain());
    let events = b.run([Job::Refresh(vec![0x62, 0x8D]), Job::Load]);
    let codes: Vec<u8> = events.iter().filter_map(|e| if let Event::Read(c, _) = e { Some(*c) } else { None }).collect();
    assert_eq!(codes[..3], [0x62, 0x8D, 0x10]);
}

#[test]
fn a_change_is_read_back() {
    let mut b = Bench::load(Fake::plain());
    assert_eq!(b.set("brightness", 30), Ok(()));
    assert_eq!((b.writes(), b.seen().value("brightness")), (vec![(0x10, 30)], Some(30)));
    assert_eq!(b.set("mute", 1), Ok(()));
    assert_eq!(b.writes(), [(0x8D, 1)]);
}

#[test]
fn what_is_not_offered_is_never_sent() {
    let mut b = Bench::load(Fake::plain());
    for (id, value) in [("brightness", 101), ("input", 0x0E), ("mute", 0), ("power", 3), ("saturation", 1), ("hours", 0)] {
        assert!(b.set(id, value).is_err(), "{id} {value}");
    }
    assert_eq!(b.writes(), []);
    assert_eq!(b.set("power", 5), Ok(()));
}

#[test]
fn two_settings_of_one_code_do_not_undo_each_other() {
    let mut b = Bench::tricky(Fake::xg27acsr());
    b.run([set("space", 2), set("mode", 7)]);
    assert_eq!(b.writes(), [(0xDC, 0x0204), (0xDC, 0x0207)]);
    b.run([set("ascr", 1), set("vrr", 0)]);
    assert_eq!(b.fake.lock().unwrap().get(0xFD).current, 2);
    // changed with the monitor's own buttons meanwhile: that is kept too
    b.fake.lock().unwrap().put(0xDC, 0x0104, 0x0209);
    assert_eq!(b.set("vrr", 1), Ok(()));
    b.fake.lock().unwrap().put(0xDC, 0x0107, 0x0209);
    assert_eq!(b.set("space", 2), Ok(()));
    assert_eq!(b.fake.lock().unwrap().get(0xDC).current, 0x0207);
}

#[test]
fn a_picture_mode_gets_its_own_colour_space_back() {
    // FPS is always wide. User was sRGB, and is so again
    let mut b = Bench::tricky(Fake::xg27acsr());
    b.fake.lock().unwrap().wide = vec![7];
    assert_eq!((b.set("space", 1), b.set("mode", 7), b.seen().value("space")), (Ok(()), Ok(()), Some(0)));
    assert_eq!((b.set("mode", 4), b.seen().value("space")), (Ok(()), Some(1)));
    // chosen with the monitor's own buttons meanwhile
    b.fake.lock().unwrap().put(0xDC, 0x0204, 0x0209);
    assert_eq!((b.set("mode", 7), b.set("mode", 4), b.seen().value("space")), (Ok(()), Ok(()), Some(2)));
    // one that comes back wide all the same is set once more
    let mut b = Bench::tricky(Fake::xg27acsr());
    b.fake.lock().unwrap().widens = true;
    assert_eq!((b.set("space", 1), b.set("mode", 7)), (Ok(()), Ok(())));
    b.writes();
    assert_eq!((b.set("mode", 4), b.seen().value("space")), (Ok(()), Some(1)));
    assert_eq!(b.writes(), [(0xDC, 0x0104), (0xDC, 0x0104)]);
    // two modes in a row, and one that was not seen yet
    b.run([set("mode", 7), set("mode", 4)]);
    assert_eq!(b.seen().value("space"), Some(1));
    // wide on purpose stays wide
    assert_eq!((b.set("space", 0), b.set("mode", 7), b.set("mode", 4)), (Ok(()), Ok(()), Ok(())));
    assert_eq!(b.seen().value("space"), Some(0));
}

#[test]
fn dragging_sends_the_newest_value() {
    let mut b = Bench::tricky(Fake::xg27acsr());
    b.run((0..=50).map(|v| set("brightness", v)));
    assert_eq!(b.writes(), [(0x10, 50)]);
    // the newest of each setting, not of each code
    b.run([set("space", 0), set("ascr", 1), set("space", 2), set("ascr", 0), set("space", 1)]);
    assert_eq!(b.writes(), [(0xDC, 0x0104), (0xFD, 0x0001)]);
}

#[test]
fn nothing_is_moved_past_a_mode_change() {
    let mut b = Bench::tricky(Fake::xg27acsr());
    b.run([set("brightness", 10), set("mode", 7), set("brightness", 20), set("mode", 4), set("brightness", 30), set("brightness", 40)]);
    assert_eq!(b.writes(), [(0x10, 10), (0xDC, 0x0107), (0x10, 20), (0xDC, 0x0104), (0x10, 40)]);
    // each mode has its own brightness
    b.run([set("mode", 7)]);
    assert_eq!(b.seen().value("brightness"), Some(20));
    // of several modes in a row only the last is wanted
    b.writes();
    b.run([set("mode", 7), set("mode", 4)]);
    assert_eq!(b.writes(), [(0xDC, 0x0104)]);
}

#[test]
fn a_change_that_does_not_stick_is_said() {
    let mut b = Bench::load(Fake::plain());
    b.fake.lock().unwrap().stubborn = vec![0x60, 0x10];
    assert_eq!(b.set("brightness", 30), Err("The monitor kept 75.".into()));
    assert_eq!(b.set("input", 0x0F), Err("The monitor kept HDMI.".into()));
    assert_eq!(b.seen().value("brightness"), Some(75));
}

#[test]
fn a_locked_setting_is_not_written() {
    let mut b = Bench::tricky(Fake::xg27acsr());
    let elmb = b.seen().model.feature("elmb").unwrap();
    assert_eq!(b.seen().state(elmb), State::Locked);
    assert!(b.set("elmb", 3).is_err());
    assert_eq!(b.writes(), []);
    // free it, then it locks another one
    assert_eq!(b.set("vrr", 0), Ok(()));
    assert_eq!(b.seen().state(elmb), State::Value(0));
    assert_eq!(b.set("elmb", 3), Ok(()));
    b.run([Job::Refresh(vec![0xE0])]);
    let od = b.seen().model.feature("overdrive").unwrap();
    assert_eq!((b.seen().state(od), b.seen().top(od)), (State::Locked, 20));
}

#[test]
fn lost_answers_do_not_matter() {
    let mut fake = Fake::plain();
    fake.lose = Some(3);
    let mut b = Bench::load(fake);
    assert!(b.seen().model.features.iter().all(|f| matches!(f.shape, Shape::Action(_)) || b.seen().state(f).value().is_some()));
    for v in 1..20 {
        assert_eq!(b.set("brightness", v), Ok(()));
    }
}

#[test]
fn the_monitor_is_found_again_after_a_mode_change() {
    let mut b = Bench::tricky(Fake::xg27acsr());
    let before = b.clock.now();
    assert_eq!(b.set("vrr", 0), Ok(()));
    let took = b.clock.now() - before;
    assert!(took >= MODE_POLL && took < MODE_LIMIT, "{took:?}");
    // and the rest works as before
    assert_eq!(b.set("brightness", 5), Ok(()));
}

#[test]
fn a_mode_change_that_does_not_happen_ends() {
    let mut b = Bench::tricky(Fake::xg27acsr());
    b.fake.lock().unwrap().stubborn = vec![0xFD];
    assert_eq!(b.set("vrr", 0), Err("The monitor kept On.".into()));
    assert!(b.clock.now() >= MODE_LIMIT);
}

#[test]
fn a_monitor_without_capabilities() {
    let mut b = Bench::load(Fake::plain().without_capabilities());
    let s = b.seen();
    // what answered: ranges and mute can be changed, choices only shown
    assert_eq!((s.value("brightness"), s.value("input"), s.value("mute")), (Some(75), Some(0x11), Some(2)));
    assert_eq!((s.value("contrast"), s.value("saturation")), (Some(75), None));
    assert!(s.options(s.model.feature("input").unwrap()).is_empty());
    assert!(s.model.feature("power").is_none() && s.model.feature("reset").is_none());
    assert_eq!(b.set("mute", 1), Ok(()));
    assert!(b.set("input", 0x0F).is_err());
}

#[test]
fn an_answer_given_twice_is_not_believed() {
    let mut fake = Fake::plain().without_capabilities();
    fake.echoes = true;
    let b = Bench::load(fake);
    assert!(b.seen().model.feature("saturation").is_none());
    assert!(b.seen().model.feature("brightness").is_some());
}

#[test]
fn a_monitor_that_does_not_answer() {
    let mut fake = Fake::plain();
    fake.lose = Some(1);
    let mut b = Bench::new(fake);
    let events = b.run([Job::Load]);
    assert!(events.iter().any(|e| matches!(e, Event::Loaded(Err(why)) if why == NO_ANSWER)));
    assert!(b.clock.now() < Duration::from_secs(10), "{:?}", b.clock.now());
}

#[test]
fn the_report_leaves_out_the_serial_number() {
    let mut b = Bench::load(Fake::xg27acsr());
    let events = b.run([Job::Report]);
    let Some(Event::Report(text)) = events.into_iter().last() else { panic!("no report") };
    assert!(!text.contains("SIMULATED"));
    for line in [
        "ASUS XG27ACSR (AUS AA43)",
        "10    003C/0064  Brightness",
        "E8    not read",
        "FC    0818/081F  Find the input by itself, Power light",
        "Settings: Gaming, newer table",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert_eq!(b.writes(), []);
}

#[test]
fn a_watch_says_what_changed() {
    let mut b = Bench::load(Fake::plain());
    let events = b.run([Job::WatchStart]);
    assert!(matches!(events.last(), Some(Event::Watching)));
    b.fake.lock().unwrap().put(0x10, 20, 100);
    b.fake.lock().unwrap().put(0xC6, 1, 0xFFFF);
    let events = b.run([Job::WatchEnd]);
    let Some(Event::Watched(Ok(changes))) = events.last() else { panic!("nothing watched") };
    assert_eq!(changes.len(), 2);
    assert_eq!((changes[0].code, changes[0].what.as_slice()), (0x10, &["Brightness: 75 → 20".to_string()][..]));
    assert!(changes[1].what.is_empty());
    assert_eq!(b.writes(), []);
}

/// The monitors of `samples.rs`, by a part of their name.
pub fn sample(name: &str) -> Fake {
    Fake::sample(super::samples::SAMPLES.iter().find(|s| s.name.contains(name)).expect("a sample"))
}

/// Everything a monitor offers, one after the other. The simulated one complains about anything it does not
/// list, and about a change that touches more than one setting.
#[test]
fn every_value_of_every_monitor_changes_only_its_own_setting() {
    for s in super::samples::SAMPLES {
        let mut b = Bench::load(Fake::sample(s));
        let features = b.seen().model.features.clone();
        assert!(features.len() > 12, "{}: {}", s.name, features.len());
        for f in features {
            let now = b.seen().vcp(f.code);
            let mut values: Vec<u16> = match f.shape {
                Shape::Fact => continue,
                Shape::Action(v) => v.to_vec(),
                Shape::Switch { off, on } => vec![on, off],
                Shape::Choice { .. } => b.seen().options(f).into_iter().map(|(v, _)| v).collect(),
                Shape::Range { .. } => vec![0, b.seen().top(f)],
            };
            values.retain(|v| f.allows(&b.seen().model.caps, now, *v));
            for v in values {
                b.writes();
                let result = b.set(f.id, v);
                if b.seen().untried(f) {
                    assert_eq!((result, b.writes()), (Err("It has to be tried first.".into()), vec![]), "{} {}", s.name, f.id);
                } else if result.is_err() {
                    // locked by something chosen before: then nothing may have been sent
                    let sent = b.writes();
                    let elmb = f.code == asus::CLARITY || f.code == asus::TOGGLES;
                    assert!(sent.is_empty() || elmb, "{} {} {v}: {result:?} {sent:02X?}", s.name, f.id);
                }
            }
        }
    }
}

#[test]
fn a_setting_from_one_source_is_tried_before_it_is_used() {
    let mut b = Bench::load(sample("XG27UQ"));
    let shadows = b.seen().model.feature("shadows").unwrap();
    assert!(b.seen().untried(shadows) && b.set("shadows", 2).is_err());
    assert_eq!(b.seen().trial(shadows), Some(1));
    let tried = |events: Vec<Event>| events.into_iter().find_map(|e| if let Event::Tried { result, .. } = e { Some(result) } else { None }).expect("an answer");
    // it did not do what it should: put back, and still not to be used
    assert_eq!(tried(b.run([Job::Try { id: "shadows", value: 1 }])), Ok(0));
    b.run([Job::Verdict { id: "shadows", good: false }]);
    assert_eq!(b.writes(), [(0xEF, 1), (0xEF, 0)]);
    assert!(b.set("shadows", 2).is_err());
    // it did
    assert_eq!(tried(b.run([Job::Try { id: "shadows", value: 1 }])), Ok(0));
    b.run([Job::Verdict { id: "shadows", good: true }]);
    assert_eq!((b.set("shadows", 2), b.writes()), (Ok(()), vec![(0xEF, 1), (0xEF, 2)]));
    let report = b.run([Job::Report]).into_iter().find_map(|e| if let Event::Report(t) = e { Some(t) } else { None }).unwrap();
    assert!(report.contains("Tried and kept: shadows\n"), "{report}");
    // a monitor that does not take it
    b.fake.lock().unwrap().stubborn = vec![0xE2];
    assert_eq!(tried(b.run([Job::Try { id: "overdrive", value: 1 }])), Err("The monitor kept 0.".into()));
    // no answer to a question that was not asked, and no value that is not offered
    b.writes();
    b.run([Job::Verdict { id: "overdrive", good: true }, Job::Verdict { id: "power-light", good: false }]);
    assert!(tried(b.run([Job::Try { id: "shadows", value: 9 }])).is_err());
    assert!(b.seen().untried(b.seen().model.feature("overdrive").unwrap()));
    assert_eq!(b.writes(), []);
}
