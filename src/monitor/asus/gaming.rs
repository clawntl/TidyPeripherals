//! ASUS's gaming monitors: ROG and TUF. Sources as in `asus.rs`. The first table is from AsusDisplay's branch
//! `xg27uq-old-layout` (MIT, © 2026 Dipendra Kharal), tried there by the owner of an XG27UQ.

use super::super::feature::{Feature, Lock, Names};
use super::super::standard::{BLUE, BRIGHTNESS, GREEN, RED, TEMPERATURE};
use super::super::Snapshot;
use super::{extras, lock, Table, BLUE_LIGHT, CLARITY, HDR, LEVELS, MODE, MOTION, OVERDRIVE, PICTURE, POWER, SHORTCUTS, SIX, TOGGLES, USER_TEMPERATURE};
use crate::ddc::caps::Capabilities;

pub const SRGB: u16 = 3;
pub const MOBA: u16 = 8;
pub const SRGB_CALIBRATED: u16 = 10;

const GAME_MODES: Names = &[
    (1, "Cinema"),
    (2, "Scenery"),
    (SRGB, "sRGB"),
    (4, "User"),
    (5, "Racing"),
    (6, "RTS/RPG"),
    (7, "FPS"),
    (MOBA, "MOBA"),
    (9, "Night Vision"),
    (SRGB_CALIBRATED, "sRGB calibrated"),
];
const SPACES: Names = &[(0, "Wide"), (1, "sRGB"), (2, "DCI-P3")];
const SHADOWS: Names = &[(0, "Off"), (1, "1"), (2, "2"), (3, "3"), (4, "Dynamic")];
const HDR_MODES: Names = &[
    (0x0101, "Cinema"),
    (0x0102, "Gaming"),
    (0x0103, "Console"),
    (0x0104, "DisplayHDR 400"),
    (0x0108, "DisplayHDR 500"),
    (0x0109, "DisplayHDR 600"),
    (0x0205, "Dolby Vision Bright"),
    (0x0206, "Dolby Vision Dark"),
    (0x0207, "Dolby Vision Gaming"),
];
const CROSSHAIRS: Names = &[
    (0, "Off"),
    (7, "Blue dot"),
    (8, "Green dot"),
    (9, "Blue target"),
    (10, "Green target"),
    (11, "Blue cross"),
    (12, "Green cross"),
    (13, "Dynamic dot"),
    (14, "Dynamic, small"),
    (15, "Dynamic, large"),
];
const COUNTER: Names = &[(0, "Off"), (1, "Number"), (2, "Bars")];
const TIMES: Names = &[(0, "Off"), (1, "30"), (2, "40"), (3, "50"), (4, "60"), (5, "90")];
const GAME_KEYS: Names = &[
    (0, "Nothing"),
    (1, "GamePlus"),
    (2, "GameVisual"),
    (3, "Brightness"),
    (4, "Mute"),
    (5, "Shadow Boost"),
    (6, "Contrast"),
    (7, "Input"),
    (8, "HDR"),
    (9, "Blue light filter"),
    (10, "Colour temperature"),
    (11, "Volume"),
    (12, "KVM"),
    (13, "Smart KVM"),
    (14, "Frame rate boost"),
    (15, "Pixel cleaning"),
    (16, "Customised setting 1"),
    (17, "Customised setting 2"),
    (21, "Saturation"),
];

/// Up, down, right, left. What 5 to 8 do is not known.
pub const MOVES: &[u16] = &[1, 2, 3, 4];

static GAMING: &[Feature] = &[
    Feature::choice("mode", "Picture mode", MODE, GAME_MODES).part(0x00FF).hint("GameVisual").after(PICTURE, 1000),
    Feature::choice("space", "Colour space", MODE, SPACES).part(0xFF00).after(&[TEMPERATURE, RED, GREEN, BLUE], 300),
    Feature::choice("shadows", "Shadow Boost", 0xE5, SHADOWS).level().hint("Brightens what is dark"),
    Feature::choice("blue-light", "Blue light filter", BLUE_LIGHT, LEVELS).level().hint("Warmer, for the evening").after(&[BRIGHTNESS, BLUE, CLARITY], 300),
    Feature::choice("smart-pixel", "Smart Pixel", 0xD1, LEVELS).level().hint("Sharpens lower resolutions"),
    Feature::range("overdrive", "Overdrive", OVERDRIVE).level().times(20, 5).hint("Too much of it leaves bright trails"),
    Feature::choice("fps", "Frame rate", 0xEA, COUNTER).hint("FPS counter"),
    Feature::choice("timer", "Timer", 0xE4, TIMES).hint("Minutes"),
    Feature::action("move", "Move it", 0xE8, MOVES),
    Feature::switch("alignment", "Alignment lines", 0xE7).hint("For lining up several monitors"),
    Feature::choice("key-1", "Shortcut 1", SHORTCUTS, GAME_KEYS).part(0xFF00),
    Feature::choice("key-2", "Shortcut 2", SHORTCUTS, GAME_KEYS).part(0x00FF),
];

/// Only where they are not something else on the older table.
static GAMING_NEW: &[Feature] = &[
    Feature::choice("hdr", "HDR mode", HDR, HDR_MODES).mask(0xFFFF).after(PICTURE, 1000),
    Feature::choice("crosshair", "Crosshair", 0xE3, CROSSHAIRS).zero(),
    Feature::choice("saving", "Power mode", 0xE1, POWER).after(&[BRIGHTNESS], 500),
    Feature::bit("vrr", "Variable refresh rate", TOGGLES, 0).mode().after(MOTION, 300),
    Feature::bit("ascr", "Dynamic contrast", TOGGLES, 1).hint("ASCR: changes the backlight with the picture").after(&[BRIGHTNESS, CLARITY], 300),
    Feature::bit("sniper", "Sniper", TOGGLES, 2).hint("Enlarges the middle of the screen"),
    Feature::range("elmb", "Clarity level", CLARITY).mask(0x00FF).level().hint("Higher is sharper and darker").after(MOTION, 300),
];

/// ROG calls sharpness VividPixel.
static VIVID_PIXEL: Feature = Feature::range("sharpness", "Sharpness", 0x87).step(10).times(10, 10).hint("VividPixel");

/// What the first table lists for its picture modes, and no other does.
pub fn lists_first_table(caps: &Capabilities) -> bool {
    [0x11, 0x12, 0x13].iter().all(|m| caps.values(MODE).iter().any(|l| l.value == *m))
}

/// Version 1 has these on other codes.
static OLDER: &[Feature] = &[
    Feature::choice("hdr", "HDR mode", 0xF8, HDR_MODES).mask(0xFFFF).after(PICTURE, 1000),
    Feature::switch("ascr", "Dynamic contrast", 0xE1).hint("ASCR: changes the backlight with the picture").after(&[BRIGHTNESS], 300),
    Feature::choice("saving", "Power mode", CLARITY, POWER).after(&[BRIGHTNESS], 500),
    Feature::choice("crosshair", "Crosshair", 0xE3, OLDER_CROSSHAIRS),
    Feature::bit("vrr", "Variable refresh rate", TOGGLES, 0).mode().after(MOTION, 300),
    Feature::bit("sniper", "Sniper", TOGGLES, 2).hint("Enlarges the middle of the screen"),
];
const OLDER_CROSSHAIRS: Names = &[(0, "Off"), (1, "Red dot"), (2, "Green dot"), (3, "Red target"), (4, "Green target"), (5, "Red cross"), (6, "Green cross")];

const FIRST_MODES: Names =
    &[(0x03, "Cinema"), (0x0B, "Scenery"), (0x0D, "sRGB"), (0x0E, "User"), (0x11, "Racing"), (0x12, "RTS/RPG"), (0x13, "FPS"), (0x14, "MOBA"), (0x23, "Night Vision")];
const FIRST_CROSSHAIRS: Names = &[
    (0, "Off"),
    (5, "Red dot"),
    (6, "Green dot"),
    (7, "Cyan dot"),
    (1, "Red target"),
    (2, "Green target"),
    (3, "Red cross"),
    (4, "Green cross"),
    (8, "Green cross 2"),
    (9, "Cyan cross 2"),
    (10, "Green cross 3"),
    (11, "Cyan cross 3"),
];
const FIRST_SHADOWS: Names = &[(0, "Off"), (1, "1"), (2, "2"), (3, "3"), (0xFF, "Dynamic")];
const FIRST_TIMES: Names = &[(0, "Off"), (30, "30"), (40, "40"), (50, "50"), (60, "60"), (90, "90")];
const FIRST_GAMMAS: Names = &[(0x50, "1.8"), (0x64, "2.0"), (0x78, "2.2"), (0x8C, "2.4"), (0x96, "2.5"), (0xA0, "2.6")];
const CROSSHAIR_PLACE: &[u8] = &[0x95, 0x96];
const COUNTER_PLACE: &[u8] = &[0x97, 0x98];
const FIRST_PICTURE: &[u8] = &[BRIGHTNESS, 0x12, TEMPERATURE, RED, GREEN, BLUE, 0x72, 0x8A, 0xE2, 0xE4, 0xEF, 0xF0];

/// The first table. What the owner of an XG27UQ did not mention has to be tried.
static FIRST: &[Feature] = &[
    Feature::choice("mode", "Picture mode", MODE, FIRST_MODES).hint("GameVisual").after(FIRST_PICTURE, 1000),
    Feature::choice("gamma", "Gamma", 0x72, FIRST_GAMMAS).hint("2.2 is normal"),
    Feature::choice("crosshair", "Crosshair", 0xEC, FIRST_CROSSHAIRS).after(CROSSHAIR_PLACE, 300),
    Feature::range("crosshair-x", "Across", 0x95),
    Feature::range("crosshair-y", "Down", 0x96),
    Feature::choice("fps", "Frame rate", 0xF6, COUNTER).hint("FPS counter").after(COUNTER_PLACE, 300),
    Feature::choice("timer", "Timer", 0xEE, FIRST_TIMES).hint("Minutes").after(COUNTER_PLACE, 300),
    Feature::range("counter-x", "Across", 0x97),
    Feature::range("counter-y", "Down", 0x98),
    Feature::choice("blue-light", "Blue light filter", 0xF0, LEVELS).hint("Warmer, for the evening").after(&[BRIGHTNESS, BLUE], 300).one_source(),
    Feature::choice("shadows", "Shadow Boost", 0xEF, FIRST_SHADOWS).hint("Brightens what is dark").one_source(),
    Feature::switch("ascr", "Dynamic contrast", 0xE4).hint("ASCR: changes the backlight with the picture").after(&[BRIGHTNESS], 300).one_source(),
    Feature::range("overdrive", "Overdrive", 0xE2).times(20, 5).hint("Too much of it leaves bright trails").one_source(),
    Feature::switch("power-light", "Power light", 0xEA).one_source(),
];

/// TUF monitors name some of the same temperatures.
const TUF_TEMPERATURES: Names = &[(5, "Warm"), (6, "Normal"), (8, "Cool"), (USER_TEMPERATURE, "User")];
static TUF: &[Feature] = &[
    Feature::choice("temperature", "Colour temperature", TEMPERATURE, TUF_TEMPERATURES).other("Preset").after(&[RED, GREEN, BLUE], 300),
    Feature::range("sharpness", "Sharpness", 0x87).times(10, 10),
];
static HUE: Feature = Feature::range("hue", "Hue", 0x90);

#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static Feature> {
    GAMING.iter().chain(GAMING_NEW).chain(OLDER).chain(FIRST).chain(TUF).chain([&VIVID_PIXEL, &HUE])
}

/// What the gaming monitor with this name has besides what all of ASUS's have.
pub fn features(table: Table, model: &str, caps: &Capabilities) -> Vec<&'static Feature> {
    let lists = |code: u8, value: u16| caps.values(code).iter().any(|l| l.value == value);
    let mut out: Vec<&'static Feature> = if model.starts_with("VG") { TUF.iter().collect() } else { Vec::new() };
    match table {
        Table::First => {
            out.extend(FIRST);
            return out;
        }
        Table::Newer => {
            out.extend(GAMING.iter().chain(GAMING_NEW));
            // a timer on some
            if lists(CLARITY, 0x1E) {
                out.retain(|f| f.id != "elmb");
            }
        }
        Table::Older => {
            out.extend(GAMING.iter().chain(OLDER));
            // the newer names, if it lists those
            if lists(0xE3, 7) {
                out.retain(|f| f.id != "crosshair");
                out.extend(GAMING_NEW.iter().filter(|f| f.id == "crosshair"));
            }
            // hours, so the reminder of an OLED
            if lists(0xF8, 8) {
                out.retain(|f| f.id != "hdr");
            }
            // it can be a timer here too, or something not known
            let saves = caps.values(CLARITY);
            if saves.is_empty() || saves.iter().any(|l| l.value > 1) {
                out.retain(|f| f.id != "saving");
            }
        }
    }
    if model.starts_with(['P', 'X']) {
        out.push(&VIVID_PIXEL);
    }
    out.push(&HUE);
    // version 1 has HDR where the others have the reminder
    out.extend(extras::features(caps).filter(|f| table == Table::Newer || !["clean-reminder", "care-move"].contains(&f.id)));
    out
}

/// On the first table only what every monitor of ASUS's does.
pub fn first_locks(s: &Snapshot, f: &Feature) -> Option<Lock> {
    let gain = ["red", "green", "blue"].contains(&f.id);
    if gain && s.value("temperature").is_some_and(|t| t != USER_TEMPERATURE) {
        return lock("the temperature", "temperature");
    }
    None
}

const COLOUR: [&str; 9] = ["space", "temperature", "red", "green", "blue", "gamma", "saturation", "hue", "reset-colours"];

/// From the XG27ACSR's manual. The monitor does not always say itself that something is locked.
pub fn locks(s: &Snapshot, f: &Feature) -> Option<Lock> {
    let colour = COLOUR.contains(&f.id) || SIX.contains(&f.id);
    let is = |list: &[&str]| list.contains(&f.id);
    if s.hdr_on() && (colour || is(&["mode", "shadows", "brightness", "contrast", "blue-light", "ascr", "elmb", "sniper", "saving"])) {
        return lock("HDR", "hdr");
    }
    if let Some(lock) = extras::locks(s, f) {
        return Some(lock);
    }
    // an OLED has no backlight to flash
    let blurred = if s.model.feature("uniform").is_some() { is(&["blue-light", "hdr"]) } else { is(&["brightness", "overdrive", "blue-light", "ascr", "hdr"]) };
    if s.value("elmb").is_some_and(|v| v > 0) && (blurred || is(&["vrr", "sniper"])) {
        return lock("ELMB", "elmb");
    }
    if s.sync_on() && blurred {
        return lock("ELMB Sync", "elmb");
    }
    if f.id == "elmb" && s.value("vrr") == Some(1) {
        return lock("the variable refresh rate", "vrr");
    }
    if let Some(level @ 1..) = s.value("blue-light") {
        if f.id == "elmb" || (f.id == "brightness" && level >= 4) {
            return lock("the blue light filter", "blue-light");
        }
    }
    if f.id == "elmb" && s.value("ascr") == Some(1) {
        return lock("dynamic contrast", "ascr");
    }
    match s.value("mode") {
        Some(SRGB | SRGB_CALIBRATED) if colour || f.id == "contrast" => return lock("the sRGB mode", "mode"),
        Some(MOBA) if f.id == "saturation" || f.id == "hue" || f.id == "sharpness" || SIX.contains(&f.id) => return lock("the MOBA mode", "mode"),
        _ => {}
    }
    if is(&["red", "green", "blue"]) && s.value("temperature").is_some_and(|t| t != USER_TEMPERATURE) {
        return lock("the temperature", "temperature");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{sample, Bench};
    use super::*;

    fn said(b: &Bench, id: &str) -> String {
        let s = b.seen();
        let f = s.model.feature(id).unwrap_or_else(|| panic!("no {id}"));
        s.state(f).value().map_or("locked".into(), |v| s.called(f, v))
    }

    #[test]
    fn the_first_table_is_another_one() {
        let mut b = Bench::load(sample("XG27UQ"));
        assert_eq!(b.seen().model.asus.map(|k| k.table), Some(Table::First));
        for (id, value) in
            [("mode", "sRGB"), ("gamma", "2.2"), ("crosshair", "Off"), ("timer", "Off"), ("fps", "Off"), ("crosshair-x", "1920"), ("temperature", "6500 K")]
        {
            assert_eq!(said(&b, id), value, "{id}");
        }
        // on these codes it has the crosshair, and locks for its buttons
        for id in ["reset-mode", "menu", "move", "menu-time", "table", "vrr", "elmb", "hdr", "saving", "key-lock"] {
            assert!(b.seen().model.feature(id).is_none(), "{id}");
        }
        assert_eq!((b.set("crosshair", 1), b.set("mode", 0x13), b.set("timer", 30)), (Ok(()), Ok(()), Ok(())));
        assert_eq!(b.writes(), [(0xEC, 1), (MODE, 0x13), (0xEE, 30)]);
        // 7 is not one it lists
        assert!(b.set("crosshair", 7).is_err());
        assert!(b.set("red", 50).is_err(), "only with the colour temperature on User");
    }

    #[test]
    fn a_tuf_monitor() {
        let mut b = Bench::load(sample("VG27AQML5F"));
        for (id, value) in [("temperature", "User"), ("sharpness", "60"), ("overdrive", "60"), ("mode", "Racing"), ("space", "Wide")] {
            assert_eq!(said(&b, id), value, "{id}");
        }
        let temperature = b.seen().model.feature("temperature").unwrap();
        let names: Vec<String> = b.seen().options(temperature).into_iter().map(|(_, n)| n).collect();
        assert_eq!(names, ["Warm", "Normal", "Cool", "User"]);
        // no sniper, mute or gamma. Its `E9(6478)` is a maximum, not the one value there is
        assert!(["sniper", "mute", "gamma"].iter().all(|id| b.seen().model.feature(id).is_none()));
        assert_eq!(b.set("menu-time", 60), Ok(()));
    }

    #[test]
    fn version_1_has_some_on_other_codes() {
        // made up: no string of such a monitor is known
        let caps = Capabilities::parse("vcp(DC(01 02 03 04) E1(00 01) EE(00 01) F8(00 01 02) E3(00 01 02 03 04 05 06))");
        let of = |caps: &Capabilities, id: &str| features(Table::Older, "XG32X", caps).into_iter().find(|f| f.id == id && f.offered(caps)).map(|f| f.code);
        assert_eq!((of(&caps, "ascr"), of(&caps, "saving"), of(&caps, "hdr"), of(&caps, "elmb")), (Some(0xE1), Some(0xEE), Some(0xF8), None));
        let timer = Capabilities::parse("vcp(EE(00 1E 28 32 3C 5A) E3(00 07 08))");
        assert_eq!(of(&timer, "saving"), None);
        assert!(features(Table::Older, "XG32X", &timer).iter().filter(|f| f.id == "crosshair").count() == 1);
    }
}
