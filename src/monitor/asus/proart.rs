//! ASUS's ProArt monitors. They have colour presets instead of game modes, and more to set white and black
//! with. Sources as in `asus.rs`. No monitor of this line was read for this: only strings of two are known.

use super::super::feature::{Feature, Lock, Names, State};
use super::super::standard::{BLUE, BRIGHTNESS, CONTRAST, GREEN, INPUT, RED, TEMPERATURE};
use super::super::Snapshot;
use super::{extras, lock, BLUE_LIGHT, LEVELS, OVERDRIVE, POWER, SHORTCUTS, SIX, SIX_HUES, TOGGLES};
use crate::ddc::caps::Capabilities;

pub const PRESET: u8 = 0xE3;
const SRGB: u16 = 5;

/// The upper half. The lower one is written as FF.
const PRESETS: Names = &[
    (0x01, "Native"),
    (SRGB, "sRGB"),
    (0x08, "Adobe RGB"),
    (0x0E, "Rec.709"),
    (0x09, "Rec.2020"),
    (0x0A, "DCI-P3"),
    (0x1F, "Display P3"),
    (0x0B, "DICOM"),
    (0x20, "M Model P3"),
    (0x16, "User 1"),
    (0x17, "User 2"),
    (0x1E, "User 3"),
];
/// There is one of these while the monitor shows HDR, and one of the others while it does not.
const HDR_PRESETS: Names = &[
    (0x1400, "HDR, optimised"),
    (0x1401, "HDR, cut off"),
    (0x1402, "HDR, basic"),
    (0x0F00, "PQ DCI, optimised"),
    (0x0F01, "PQ DCI, cut off"),
    (0x0F02, "PQ DCI, basic"),
    (0x1000, "PQ Rec.2020, optimised"),
    (0x1001, "PQ Rec.2020, cut off"),
    (0x1002, "PQ Rec.2020, basic"),
    (HLG_BT2100, "HLG BT.2100"),
    (HLG_DCI, "HLG DCI"),
    (0x1303, "Dolby Vision, dark"),
    (0x1304, "Dolby Vision, bright"),
];
const HLG_BT2100: u16 = 0x11FF;
const HLG_DCI: u16 = 0x12FF;

const TEMPERATURES: Names = &[(4, "5000 K"), (0x0E, "5500 K"), (5, "6500 K"), (6, "7500 K"), (8, "9300 K"), (0x10, "12000 K"), (0x0F, "P3-Theater"), (0x11, "M Model")];
const RANGES: Names = &[(0, "Automatic"), (1, "Full"), (2, "16 to 235"), (3, "16 to 254"), (4, "Full over SDI")];
const DEPTHS: Names = &[(0, "Normal"), (1, "Deep")];
const KEYS: Names = &[
    (0, "Nothing"),
    (1, "User 1"),
    (2, "User 2"),
    (15, "User 3"),
    (3, "Brightness"),
    (4, "Power saving"),
    (5, "Motion Sync"),
    (6, "Contrast"),
    (7, "Input"),
    (8, "HDR"),
    (9, "Blue light filter"),
    (10, "Colour temperature"),
    (11, "Volume"),
    (12, "Preset"),
    (14, "Two inputs"),
    (16, "Gamma"),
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
    (8, "Four"),
    (9, "Three, left large"),
    (10, "Three, right large"),
];

/// What one preset keeps for itself.
const PICTURE: &[u8] =
    &[BRIGHTNESS, CONTRAST, TEMPERATURE, RED, GREEN, BLUE, 0x6B, 0x6C, 0x6E, 0x70, 0x72, 0x87, 0x8A, 0x90, 0xE0, 0xE4, 0xE5, BLUE_LIGHT, 0xF2, TOGGLES];

static PROART: &[Feature] = &[
    Feature::choice("mode", "Preset", PRESET, PRESETS).mask(0xFF00).fill(0x00FF).after(PICTURE, 1000),
    Feature::choice("hdr", "HDR mode", PRESET, HDR_PRESETS).mask(0xFFFF).upper().after(PICTURE, 1000),
    Feature::choice("temperature", "Colour temperature", TEMPERATURE, TEMPERATURES).other("Preset").after(&[RED, GREEN, BLUE], 300),
    Feature::range("sharpness", "Sharpness", 0x87).times(10, 10),
    Feature::range("hue", "Hue", 0x90),
    Feature::choice("black-light", "Black level", 0x6B, DEPTHS).hint("Of the light behind the picture"),
    Feature::range("black-signal", "Black point", 0xF2).times(10, 99),
    Feature::range("red-offset", "Red offset", 0x6C),
    Feature::range("green-offset", "Green offset", 0x6E),
    Feature::range("blue-offset", "Blue offset", 0x70),
    Feature::choice("input-range", "Input range", 0xE4, RANGES).hint("What the PC sends for black and white"),
    Feature::range("overdrive", "Overdrive", OVERDRIVE).level().times(20, 5).hint("Trace Free"),
    Feature::choice("blue-light", "Blue light filter", BLUE_LIGHT, LEVELS).level().hint("Warmer, for the evening").after(&[BRIGHTNESS, BLUE], 300),
    Feature::choice("dimming", "Dynamic dimming", 0xE5, LEVELS).level().hint("Less light behind dark parts"),
    Feature::choice("saving", "Power mode", 0xE1, POWER).after(PICTURE, 500),
    Feature::bit("uniformity", "Even out the screen", TOGGLES, 8).hint("Uniformity compensation"),
    Feature::bit("hdr-preview", "HDR preview", TOGGLES, 0).hint("Shows HDR presets without HDR"),
    Feature::bit("dolby", "Dolby Vision", TOGGLES, 1).one_source(),
    Feature::bit("preset-lock", "Lock the preset", TOGGLES, 2).one_source(),
    Feature::bit("screen-guard", "Protect the screen", TOGGLES, 7).one_source(),
    Feature::bit("panel-light", "Keep the brightness", TOGGLES, 9).hint("By a sensor in the panel").one_source(),
    Feature::bit("panel-white", "Keep the white", TOGGLES, 10).hint("By a sensor in the panel").one_source(),
    Feature::bit("room-light", "Brightness follows the room", TOGGLES, 11).hint("Ambient light sensor").after(&[BRIGHTNESS], 500),
    Feature::bit("room-white", "White follows the room", TOGGLES, 12).hint("Ambient light sensor").after(&[TEMPERATURE, RED, GREEN, BLUE], 500),
    Feature::choice("key-1", "Shortcut 1", SHORTCUTS, KEYS).part(0xFF00),
    Feature::choice("key-2", "Shortcut 2", SHORTCUTS, KEYS).part(0x00FF),
    Feature::choice("windows", "Layout", 0xF4, WINDOWS).level().mode().after(&[0xF5, 0xF6, 0xF7, INPUT], 1000),
    Feature::choice("window-third", "Third input", 0xF6, super::INPUTS).part(0x00FF).level().like(INPUT).mode(),
    Feature::choice("window-fourth", "Fourth input", 0xF6, super::INPUTS).part(0xFF00).level().like(INPUT).mode(),
];

/// Those of `extras.rs` that are the same here.
const SAME: [&str; 3] = ["window-main", "window-second", "window-size"];

#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static Feature> {
    PROART.iter()
}

pub fn features(caps: &Capabilities) -> Vec<&'static Feature> {
    PROART.iter().chain(extras::features(caps).filter(|f| SAME.contains(&f.id))).collect()
}

/// Whether this is a preset for HDR, by its upper half.
pub fn is_hdr(preset: u16) -> bool {
    matches!(preset, 0x0F..=0x14)
}

/// The two for HLG have to be named without their lower half first.
pub fn first(f: &Feature, value: u16) -> Option<(u16, u64)> {
    (f.code == PRESET && f.id == "hdr" && matches!(value, HLG_BT2100 | HLG_DCI)).then_some((value & 0xFF00, 100))
}

pub fn locks(s: &Snapshot, f: &Feature) -> Option<Lock> {
    let is = |list: &[&str]| list.contains(&f.id);
    let preset = s.vcp(PRESET).map(|v| v.current >> 8);
    let single = SIX.contains(&f.id) || SIX_HUES.contains(&f.id);
    let colour = single || is(&["temperature", "gamma", "saturation", "hue", "red-offset", "green-offset", "blue-offset", "reset-colours"]);
    if s.hdr_on() {
        // HLG leaves the brightness
        let light = is(&["brightness"]) && !matches!(preset, Some(0x11 | 0x12));
        if light || colour || is(&["mode", "contrast", "blue-light", "dimming"]) {
            return lock("HDR", "hdr");
        }
    } else if f.id == "hdr" {
        return lock("the signal, which has no HDR", "");
    }
    if s.value("saving") == Some(1) && (single || is(&["blue-light", "gamma", "dimming"])) {
        return lock("power saving", "saving");
    }
    if preset == Some(SRGB) && (colour || is(&["red", "green", "blue", "blue-light", "dimming"])) {
        return lock("the sRGB preset", "mode");
    }
    let locked = s.state(f) == State::Locked;
    if locked && is(&["gamma", "blue-light", "temperature"]) {
        return lock("the preset", "mode");
    }
    if locked && is(&["window-third", "window-fourth"]) {
        return lock("the layout, for two or fewer", "windows");
    }
    if locked && f.id.starts_with("window-") && s.value("windows") == Some(0) {
        return lock("showing one input", "windows");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{sample, Bench};
    use super::*;

    fn feature(b: &Bench, id: &str) -> Option<&'static Feature> {
        b.seen().model.feature(id)
    }

    fn names(b: &Bench, id: &str) -> Vec<String> {
        b.seen().options(feature(b, id).unwrap()).into_iter().map(|(_, n)| n).collect()
    }

    #[test]
    fn presets_are_written_with_their_lower_half() {
        let mut b = Bench::load(sample("PA279CV"));
        assert_eq!(names(&b, "mode")[..3], ["Native", "sRGB", "Adobe RGB"]);
        assert_eq!((b.set("mode", 0x0A), b.writes()), (Ok(()), vec![(PRESET, 0x0AFF)]));
        // HDR ones are not offered as modes, and wait for HDR
        assert!(b.set("mode", 0x14).is_err() && b.set("hdr", 0x1400).is_err());
        assert!(!b.seen().hdr_on());
        assert_eq!(b.writes(), []);
        let lock = b.seen().lock(feature(&b, "gamma").unwrap());
        assert_eq!((b.set("mode", SRGB), lock), (Ok(()), None));
        assert_eq!(b.seen().lock(feature(&b, "gamma").unwrap()).map(|l| l.show), Some("mode"));
    }

    #[test]
    fn hdr_presets() {
        let mut b = Bench::load(sample("PA32UC"));
        b.fake.lock().unwrap().put(PRESET, 0x0F00, 0x20FF);
        b.run([super::super::super::Job::Refresh(vec![PRESET])]);
        assert!(b.seen().hdr_on() && b.set("mode", SRGB).is_err() && b.set("brightness", 10).is_err());
        assert_eq!((b.set("hdr", HLG_DCI), b.set("hdr", 0x1001)), (Ok(()), Ok(())));
        assert_eq!(b.writes(), [(PRESET, 0x1200), (PRESET, HLG_DCI), (PRESET, 0x1001)]);
        assert!(b.set("hdr", 0x1400).is_err(), "it does not list that one");
    }

    #[test]
    fn each_has_what_it_lists() {
        let b = Bench::load(sample("PA279CV"));
        for id in ["black-light", "black-signal", "red-offset", "input-range", "room-light", "preset-lock", "key-2", "windows", "window-third"] {
            assert!(feature(&b, id).is_some(), "{id}");
        }
        // one half only, a pair that is not understood, bits it does not list, and what belongs to other lines
        for id in ["key-1", "dimming", "uniformity", "kvm", "vrr", "ascr", "shadows", "crosshair", "clean", "care-move", "aura"] {
            assert!(feature(&b, id).is_none(), "{id}");
        }
        assert!(b.seen().untried(feature(&b, "preset-lock").unwrap()));
        assert_eq!(names(&b, "windows").last().map(String::as_str), Some("Three, right large"));
    }
}
