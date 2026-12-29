//! What some of ASUS's monitors have besides: the care of an OLED panel, two inputs at once, a KVM and a light
//! on the back. Each is offered where the monitor lists it. Sources as in `asus.rs`.

use super::super::feature::{Feature, Lock, Names, State};
use super::super::standard::{BRIGHTNESS, INPUT};
use super::super::Snapshot;
use super::{lock, BLUE_LIGHT, CLARITY, HDR, TOGGLES};
use crate::ddc::caps::Capabilities;

const PROTECTION: Names = &[(0, "Low"), (1, "Middle"), (2, "High"), (OWN_CHOICE, "Own choice")];
const OWN_CHOICE: u16 = 3;
const ON: Names = &[(0, "Off"), (1, "1"), (2, "2"), (3, "3")];
const HOURS: Names = &[(0, "Off"), (2, "2"), (4, "4"), (8, "8")];
const MOVES: Names = &[(0, "Off"), (1, "Light"), (2, "Middle"), (3, "Strong")];
const DISTANCES: Names = &[(0, "Off"), (3, "60 cm"), (2, "90 cm"), (1, "120 cm"), (0xFF, "Tailored")];
const MINUTES: Names = &[(5, "5"), (10, "10"), (15, "15")];
const CARE: &[u8] = &[TOGGLES, 0xF9];

/// Starting it is one bit of [`TOGGLES`]. It is a command: the monitor does not always take the bit back, and
/// writing it again with another setting could start it again.
pub const CLEAN: u16 = 0x10;

pub static OLED: &[Feature] = &[
    Feature::choice("care-level", "Protection", 0x45, PROTECTION).hint("Own choice frees what is below").after(CARE, 500),
    Feature::bit("dim-still", "Dim a still picture", TOGGLES, 3).hint("Screen dimming"),
    Feature::bit("dim-logo", "Dim logos", TOGGLES, 5).hint("Logo detection"),
    Feature::bit("dim-taskbar", "Dim the taskbar", TOGGLES, 11).hint("Taskbar detection"),
    Feature::bit("dim-edges", "Dim edges between windows", TOGGLES, 12).hint("Boundary detection"),
    Feature::bit("dim-outer", "Dim the outer part", TOGGLES, 13).hint("Outer dimming"),
    Feature::bit("dim-all", "Dim the whole screen", TOGGLES, 14).hint("Global dimming"),
    Feature::bit("clear-pixel", "Target mode", TOGGLES, 7).hint("Clear pixel").one_source(),
    Feature::bit("uniform", "Uniform brightness", TOGGLES, 6).hint("White is as bright in a large area as in a small one").after(&[BRIGHTNESS, BLUE_LIGHT, CLARITY], 300),
    Feature::choice("anti-flicker", "Anti-flicker", 0xC5, ON).level().mode().hint("The screen goes dark for a moment"),
    Feature::action("clean", "Clean the pixels", TOGGLES, &[1]).part(CLEAN).hint("Dark for about 6 minutes"),
    Feature::choice("clean-reminder", "Reminder", 0xF8, HOURS).hint("After so many hours"),
    Feature::choice("care-move", "Move the picture", 0xF9, MOVES).level().hint("Screen move, by a few pixels"),
    Feature::choice("near", "Goes dark without you", 0xED, DISTANCES).part(0x00FF).hint("Proximity sensor"),
    Feature::choice("near-minutes", "After", 0xED, MINUTES).part(0xFF00).hint("Minutes"),
    Feature::fact("near-sense", "Sensitivity", 0x47).hint("Changed in the monitor's menu"),
];

const WINDOWS: Names = &[
    (0, "One input"),
    (1, "Small, top right"),
    (2, "Small, top left"),
    (3, "Small, bottom right"),
    (4, "Small, bottom left"),
    (5, "Side by side"),
    (6, "Left larger"),
    (7, "Right larger"),
];
const SIZES: Names = &[(1, "Small"), (2, "Middle"), (3, "Large")];
const KVM: Names = &[(1, "Smart KVM"), (2, "USB-B"), (3, "USB-C"), (4, "Automatic")];
const EFFECTS: Names = &[(0, "Off"), (AURA_SYNC, "Aura Sync"), (2, "Rainbow"), (3, "Colour cycle"), (4, "Static"), (5, "Breathing"), (6, "Strobing")];
const AURA_SYNC: u16 = 1;
const COLOURS: Names = &[(1, "Red"), (6, "Yellow"), (2, "Green"), (4, "Cyan"), (3, "Blue"), (5, "Magenta")];
const RATES: Names = &[(0, "Off"), (0x10, "Native"), (0x11, "FreeSync Premium Pro"), (0x12, "Up to 240 Hz"), (0x13, "Up to 120 Hz")];

pub static MORE: &[Feature] = &[
    Feature::choice("windows", "Layout", 0xF4, WINDOWS).level().mode().after(&[0xF5, 0xF7, INPUT], 1000),
    Feature::choice("window-main", "Main input", 0xF5, super::INPUTS).part(0x00FF).level().like(INPUT).mode().after(&[INPUT], 500),
    Feature::choice("window-second", "Second input", 0xF5, super::INPUTS).part(0xFF00).level().like(INPUT).mode(),
    Feature::choice("window-size", "Size of the small one", 0xF7, SIZES).part(0x00FF).level(),
    Feature::choice("kvm", "KVM", 0xF3, KVM).mode().hint("Which computer has the USB ports"),
    Feature::choice("aura", "Effect", 0xF2, EFFECTS).part(0x00FF).hint("Aura"),
    Feature::choice("aura-colour", "Colour", 0xF2, COLOURS).part(0xFF00),
    Feature::bit("boost", "Frame rate boost", TOGGLES, 8).mode().after(&[TOGGLES, CLARITY, HDR], 1000).hint("Fewer pixels, more frames"),
    Feature::choice("rapid", "Rapid rendering", 0xB3, RATES).one_source(),
    Feature::bit("ai-mode", "Choose the picture mode", TOGGLES, 9).hint("AI GameVisual").one_source(),
    Feature::bit("ai-map", "Mark the map in MOBA games", TOGGLES, 10).hint("AI map helper").one_source(),
];

/// The ones that this monitor lists in a way that is understood.
pub fn features(caps: &Capabilities) -> impl Iterator<Item = &'static Feature> + '_ {
    let long = |code: u8| caps.values(code).iter().any(|l| l.long);
    OLED.iter().chain(MORE).filter(move |f| match f.id {
        // without the upper half it is something else
        "near" | "near-minutes" => long(0xED),
        "aura" => long(0xF2),
        _ => true,
    })
}

/// What has to be written before a value, and how long to wait then.
pub fn first(f: &Feature, now: u16, value: u16) -> Option<(u16, u64)> {
    match f.id {
        // display-toolkit saw that it is only left that way
        "aura" if now == AURA_SYNC && value > 0 => Some((0, 300)),
        _ => super::proart::first(f, value),
    }
}

const DIMS: [&str; 6] = ["dim-still", "dim-logo", "dim-taskbar", "dim-edges", "dim-outer", "dim-all"];

/// From display-toolkit's notes on the PG32UCWM and PG27UCWM.
pub fn locks(s: &Snapshot, f: &Feature) -> Option<Lock> {
    let locked = s.state(f) == State::Locked;
    if DIMS.contains(&f.id) && s.value("care-level").is_some_and(|v| v != OWN_CHOICE) {
        return lock("the protection", "care-level");
    }
    // the monitor says that it is locked, this only says why
    if locked && ["blue-light", "elmb"].contains(&f.id) && s.value("uniform") == Some(1) {
        return lock("uniform brightness", "uniform");
    }
    if locked && f.id.starts_with("window-") && s.value("windows") == Some(0) {
        return lock("showing one input", "windows");
    }
    let oled = s.model.feature("uniform").is_some();
    if oled && s.value("elmb").is_some_and(|v| v > 0) && ["uniform", "dim-logo", "windows"].contains(&f.id) {
        return lock("ELMB", "elmb");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{sample, Bench};
    use super::super::super::{Frames, Job};
    use super::*;
    use crate::ddc::Clock;

    fn has(b: &Bench, id: &str) -> bool {
        b.seen().model.feature(id).is_some()
    }

    #[test]
    fn each_oled_has_what_it_lists() {
        for (name, there, not) in [
            (
                "PG34WCDM",
                &["dim-still", "uniform", "clean", "clean-reminder", "care-move", "kvm", "windows"][..],
                &["near", "aura", "boost", "dim-taskbar", "anti-flicker"][..],
            ),
            ("PG32UCDM", &["dim-still", "uniform", "clean", "kvm", "windows", "window-main"], &["near", "aura", "boost"]),
            ("XG27ACDNG", &["dim-taskbar", "dim-all", "care-move", "windows", "elmb"], &["clear-pixel", "boost", "aura"]),
            ("XG27ACDMS", &["dim-taskbar", "care-move", "windows"], &["kvm", "clear-pixel"]),
            ("XG27AQDMES", &["dim-edges", "near", "near-minutes", "care-move"], &["kvm", "windows", "aura"]),
            ("PG32UCWM", &["near", "aura", "aura-colour", "boost", "kvm", "windows", "anti-flicker", "near-sense"], &["clear-pixel", "ai-mode"]),
        ] {
            let b = Bench::load(sample(name));
            for id in there {
                assert!(has(&b, id), "{name} has no {id}");
            }
            for id in not {
                assert!(!has(&b, id), "{name} has {id}");
            }
        }
    }

    #[test]
    fn cleaning_starts_once_and_is_not_started_again() {
        let mut b = Bench::load(sample("PG32UCWM"));
        assert_eq!((b.set("clean", 1), b.writes()), (Ok(()), vec![(TOGGLES, 0x6839)]));
        // nothing goes to the same code while it runs
        assert!(b.set("dim-logo", 0).unwrap_err().contains("cleaning") && b.set("clean", 1).is_err());
        assert!(b.run([Job::Frames(Frames::Off)]).iter().any(|e| matches!(e, super::super::super::Event::Frames(Err(_)))));
        assert_eq!(b.writes(), []);
        b.clock.wait(super::super::super::CLEANING);
        // the bit is still there, and is left out
        assert_eq!((b.set("dim-logo", 0), b.writes()), (Ok(()), vec![(TOGGLES, 0x6809)]));
    }

    #[test]
    fn aura_sync_is_left_through_off() {
        let mut b = Bench::load(sample("PG32UCWM"));
        assert_eq!((b.set("aura", AURA_SYNC), b.set("aura", 4), b.set("aura-colour", 2)), (Ok(()), Ok(()), Ok(())));
        assert_eq!(b.writes(), [(0xF2, 0x0401), (0xF2, 0x0400), (0xF2, 0x0404), (0xF2, 0x0204)]);
    }

    #[test]
    fn two_inputs() {
        let mut b = Bench::load(sample("PG32UCDM"));
        // its own list is empty: they are the inputs it has
        let locked = |b: &Bench| b.seen().lock(b.seen().model.feature("window-main").unwrap()).map(|l| l.show);
        assert_eq!((locked(&b), b.set("windows", 5)), (Some("windows"), Ok(())));
        assert_eq!(locked(&b), None);
        assert_eq!(
            (b.set("window-second", 0x12), b.set("window-main", 0x11), b.set("window-main", 0x13)),
            (Ok(()), Ok(()), Err("This monitor does not offer that.".into()))
        );
        assert_eq!(b.writes(), [(0xF4, 5), (0xF5, 0x1200 | 0x0F), (0xF5, 0x1211)]);
        assert!(b.set("windows", 6).is_err(), "it has only the equal split");
        // its crosshairs are listed without "off"
        assert_eq!((b.set("crosshair", 8), b.set("crosshair", 0)), (Ok(()), Ok(())));
    }

    #[test]
    fn elmb_of_an_oled_is_on_or_off() {
        let mut b = Bench::load(sample("PG32UCWM"));
        b.run([Job::Frames(Frames::Elmb)]);
        assert_eq!(b.seen().value("elmb"), Some(1));
        let by = |b: &Bench, id: &str| b.seen().lock(b.seen().model.feature(id).unwrap()).map(|l| l.by);
        assert_eq!((by(&b, "uniform"), by(&b, "vrr"), by(&b, "brightness")), (Some("ELMB"), Some("ELMB"), None));
    }
}
