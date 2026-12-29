//! ASUS's own settings, by product line. What the codes do, and how that is known, is in
//! docs/protocols/asus-monitors.md. Several codes mean something else on another line, so the line is found
//! first and only its settings are used.
//!
//! The value tables follow AsusDisplay (github.com/KharalDipendra/AsusDisplay, MIT, © 2026 Dipendra Kharal) and
//! display-toolkit (github.com/feffelicious/display-toolkit, MIT, © 2026 Feffelicious and contributors), checked
//! against ASUS's reference. See docs/third-party.md.

use super::feature::{Feature, Lock, Names};
use super::standard::{self, BLUE, BRIGHTNESS, CONTRAST, GREEN, INPUT, RED, TEMPERATURE};
use super::Snapshot;
use crate::ddc::caps::Capabilities;
use crate::ddc::Vcp;

/// ASUS in an EDID: `AUS`.
pub const MAKER: u16 = 0x06B3;
/// Which table of settings the monitor uses. Only ASUS's monitors answer it the way they do.
pub const TABLE: u8 = 0xEF;
pub const FIRMWARE: u8 = 0xFF;

pub const CLARITY: u8 = 0xEE;
pub const TOGGLES: u8 = 0xFD;
pub const BLUE_LIGHT: u8 = 0xE6;
const MODE: u8 = 0xDC;
pub const HDR: u8 = 0xE2;
const OVERDRIVE: u8 = 0xE0;
const MORE_TOGGLES: u8 = 0xFC;
const MENU_LOOK: u8 = 0xE9;
const SHORTCUTS: u8 = 0xFB;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Gaming,
    ProArt,
    /// Business and home.
    Office,
    ZenScreen,
}

/// The settings a monitor uses: by its line, and the version of ASUS's table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub line: Line,
    /// Table 2 moved some settings to other codes.
    pub new_table: bool,
}

/// Which kind it is, from its name and its answer to [`TABLE`]. None if it is not one that is known.
pub fn kind(name: &str, table: Option<Vcp>) -> Option<Kind> {
    let table = table?;
    if !matches!(table.current & 0xFF, 0x1A | 0x55..=0x58 | 0x66..=0x69 | 0x77..=0x7A | 0x88..=0x8B | 0x99..=0x9C | 0xA0..=0xA3 | 0xB1..=0xB4 | 0xC2..=0xC5 | 0xD3..=0xD6 | 0xE4..=0xE7 | 0xF5..=0xF8)
    {
        return None;
    }
    Some(Kind { line: line(name)?, new_table: table.max >> 8 == 2 })
}

fn line(name: &str) -> Option<Line> {
    let name = model(name);
    // glasses and their docks use other settings under the same codes
    if name.contains("_D") || name.contains("GCD01") {
        return None;
    }
    match name.get(..2)? {
        "PG" | "XG" | "VG" => Some(Line::Gaming),
        "PA" | "PQ" => Some(Line::ProArt),
        "VA" | "VP" | "VT" | "VU" | "VX" | "VY" | "VZ" | "BE" | "C1" | "C2" => Some(Line::Office),
        "MB" | "MP" | "MQ" => Some(Line::ZenScreen),
        _ => None,
    }
}

/// `ROG PG32UCWM` and `ASUS VA27` without what is in front.
fn model(name: &str) -> String {
    let name = name.to_uppercase();
    let words = name.split_whitespace().filter(|w| !matches!(*w, "ASUS" | "ROG" | "TUF" | "PROART"));
    words.collect::<Vec<_>>().join(" ")
}

/// The firmware as the monitor's own menu writes it.
pub fn firmware(answer: Vcp) -> String {
    let n = answer.max & 0xFF;
    format!("{}{n:03}", if n <= 100 { "MCE" } else { "MCM" })
}

/// What one picture mode keeps for itself, read again after a change to another.
const PICTURE: &[u8] = &[
    BRIGHTNESS,
    CONTRAST,
    0xE5,
    TOGGLES,
    BLUE_LIGHT,
    0x87,
    0xD1,
    TEMPERATURE,
    RED,
    GREEN,
    BLUE,
    0x72,
    0x8A,
    0x59,
    0x5A,
    0x5B,
    0x5C,
    0x5D,
    0x5E,
    MODE,
    OVERDRIVE,
    CLARITY,
];
/// What VRR and ELMB change in each other and around them.
pub const MOTION: &[u8] = &[TOGGLES, CLARITY, BLUE_LIGHT, OVERDRIVE, BRIGHTNESS];

pub const SRGB: u16 = 3;
pub const MOBA: u16 = 8;
pub const SRGB_CALIBRATED: u16 = 10;
const USER_TEMPERATURE: u16 = 11;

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
const LEVELS: Names = &[(0, "Off"), (1, "1"), (2, "2"), (3, "3"), (4, "4")];
const SHADOWS: Names = &[(0, "Off"), (1, "1"), (2, "2"), (3, "3"), (4, "Dynamic")];
pub const GAMMAS: Names = &[(0x50, "1.8"), (0x64, "2.0"), (0x78, "2.2"), (0x8C, "2.4"), (0xA0, "2.6")];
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
const POWER: Names = &[(0, "Performance"), (1, "Power saving")];
const INPUTS: Names = &[
    (0x01, "VGA"),
    (0x0F, "DisplayPort"),
    (0x10, "DisplayPort 2"),
    (0x11, "HDMI"),
    (0x12, "HDMI 2"),
    (0x13, "HDMI 3"),
    (0x15, "Thunderbolt"),
    (0x16, "Thunderbolt 2"),
    (0x1A, "USB-C"),
    (0x1B, "USB-C 2"),
    (0x1E, "SDI"),
    (0x1F, "SDI 2"),
];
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

/// Close, open, up, down, right, left, enter, back.
pub const MENU_KEYS: &[u16] = &[0, 1, 2, 3, 4, 5, 6, 7];
/// Up, down, right, left. What 5 to 8 do is not known.
pub const MOVES: &[u16] = &[1, 2, 3, 4];

/// What all lines have.
static COMMON: &[Feature] = &[
    Feature::choice("input", "Input", INPUT, INPUTS).other("Input"),
    Feature::choice("temperature", "Colour temperature", TEMPERATURE, standard::TEMPERATURES).other("Preset").after(&[RED, GREEN, BLUE], 300),
    Feature::choice("gamma", "Gamma", 0x72, GAMMAS).mask(0xFF00).hint("2.2 is normal"),
    Feature::bit("auto-input", "Find the input by itself", MORE_TOGGLES, 4).hint("Goes to another input when this one has no signal"),
    Feature::bit("power-light", "Power light", MORE_TOGGLES, 0),
    Feature::bit("power-lock", "Lock the power button", MORE_TOGGLES, 1),
    Feature::bit("key-lock", "Lock the other buttons", MORE_TOGGLES, 2),
    Feature::range("menu-time", "Closes after", MENU_LOOK).part(0x00FF).hint("Seconds"),
    Feature::range("menu-clear", "See-through", MENU_LOOK).part(0xFF00),
    Feature::action("menu", "Menu keys", 0xEB, MENU_KEYS),
    Feature::action("reset-mode", "Reset this mode", 0xEC, &[1]).listed().after(PICTURE, 500),
    Feature::fact("table", "ASUS table", TABLE),
];

static GAMING: &[Feature] = &[
    Feature::choice("mode", "Picture mode", MODE, GAME_MODES).part(0x00FF).hint("GameVisual").after(PICTURE, 1000),
    Feature::choice("space", "Colour space", MODE, SPACES).part(0xFF00).after(&[TEMPERATURE, RED, GREEN, BLUE], 300),
    Feature::choice("shadows", "Shadow Boost", 0xE5, SHADOWS).level().hint("Brightens what is dark"),
    Feature::choice("blue-light", "Blue light filter", BLUE_LIGHT, LEVELS).level().hint("Warmer, for the evening").after(&[BRIGHTNESS, BLUE, CLARITY], 300),
    Feature::choice("smart-pixel", "Smart Pixel", 0xD1, LEVELS).level().hint("Saves power"),
    Feature::range("overdrive", "Overdrive", OVERDRIVE).level().hint("Too much of it leaves bright trails"),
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
    Feature::choice("crosshair", "Crosshair", 0xE3, CROSSHAIRS),
    Feature::choice("saving", "Power mode", 0xE1, POWER).after(&[BRIGHTNESS], 500),
    Feature::bit("vrr", "Variable refresh rate", TOGGLES, 0).mode().after(MOTION, 300),
    Feature::bit("ascr", "Dynamic contrast", TOGGLES, 1).hint("ASCR: changes the backlight with the picture").after(&[BRIGHTNESS, CLARITY], 300),
    Feature::bit("sniper", "Sniper", TOGGLES, 2).hint("Enlarges the middle of the screen"),
    Feature::range("elmb", "Clarity level", CLARITY).mask(0x00FF).level().hint("Higher is sharper and darker").after(MOTION, 300),
];

/// Saturation of single colours, in the order of a colour wheel.
pub const SIX: [&str; 6] = ["red-strength", "yellow-strength", "green-strength", "cyan-strength", "blue-strength", "magenta-strength"];
static SIX_AXES: &[Feature] = &[
    Feature::range(SIX[0], "Red", 0x59).mask(0x00FF),
    Feature::range(SIX[1], "Yellow", 0x5A).mask(0x00FF),
    Feature::range(SIX[2], "Green", 0x5B).mask(0x00FF),
    Feature::range(SIX[3], "Cyan", 0x5C).mask(0x00FF),
    Feature::range(SIX[4], "Blue", 0x5D).mask(0x00FF),
    Feature::range(SIX[5], "Magenta", 0x5E).mask(0x00FF),
];

/// ROG calls sharpness VividPixel.
static VIVID_PIXEL: Feature = Feature::range("sharpness", "Sharpness", 0x87).step(10).hint("VividPixel");

/// Every setting of any line.
#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static Feature> {
    COMMON.iter().chain(GAMING).chain(GAMING_NEW).chain(SIX_AXES).chain([&VIVID_PIXEL])
}

/// The settings this monitor has. Those of `standard.rs` that ASUS does not change are among them.
pub fn features(kind: Kind, name: &str, caps: &Capabilities) -> Vec<&'static Feature> {
    let mut out: Vec<&'static Feature> = Vec::new();
    if kind.line == Line::Gaming && kind.new_table {
        out.extend(GAMING.iter().chain(GAMING_NEW).chain(SIX_AXES).chain(COMMON));
        if model(name).starts_with(['P', 'X']) {
            out.push(&VIVID_PIXEL);
        }
        // a timer on some
        if caps.values(CLARITY).iter().any(|l| l.value == 0x1E) {
            out.retain(|f| f.id != "elmb");
        }
    }
    let own: Vec<&str> = out.iter().map(|f| f.id).collect();
    out.extend(standard::FEATURES.iter().filter(|f| !own.contains(&f.id)));
    out.retain(|f| f.offered(caps));
    out
}

pub fn locks(kind: Kind) -> fn(&Snapshot, &Feature) -> Option<Lock> {
    match (kind.line, kind.new_table) {
        (Line::Gaming, true) => gaming_locks,
        _ => |_, _| None,
    }
}

const COLOUR: [&str; 9] = ["space", "temperature", "red", "green", "blue", "gamma", "saturation", "reset-colours", "temperature"];

fn lock(by: &'static str, show: &'static str) -> Option<Lock> {
    Some(Lock { by, show })
}

/// From the XG27ACSR's manual. The monitor does not always say itself that something is locked.
fn gaming_locks(s: &Snapshot, f: &Feature) -> Option<Lock> {
    let colour = COLOUR.contains(&f.id) || SIX.contains(&f.id);
    let is = |list: &[&str]| list.contains(&f.id);
    if s.hdr_on() && (colour || is(&["mode", "shadows", "brightness", "contrast", "blue-light", "ascr", "elmb", "sniper", "saving"])) {
        return lock("HDR", "hdr");
    }
    let blurred = is(&["brightness", "overdrive", "blue-light", "ascr", "hdr"]);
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
        Some(MOBA) if f.id == "saturation" || f.id == "sharpness" || SIX.contains(&f.id) => return lock("the MOBA mode", "mode"),
        _ => {}
    }
    if is(&["red", "green", "blue"]) && s.value("temperature").is_some_and(|t| t != USER_TEMPERATURE) {
        return lock("the colour temperature. Choose User", "temperature");
    }
    None
}

impl Snapshot {
    /// Whether the monitor is showing HDR.
    pub fn hdr_on(&self) -> bool {
        self.value("hdr").is_some_and(|v| v != 0)
    }

    /// ELMB Sync cannot be read. But it locks the blue light filter, which nothing else does while VRR is on.
    pub fn sync_on(&self) -> bool {
        let locked = self.vcp(BLUE_LIGHT).is_some_and(|v| v.max == 0) && self.model.feature("blue-light").is_some();
        let uniform = self.model.caps.values(TOGGLES).iter().any(|l| l.value & 0x40 != 0);
        locked && self.value("vrr") == Some(1) && self.model.feature("elmb").is_some() && !self.hdr_on() && !uniform
    }
}

#[cfg(test)]
mod tests {
    use super::super::demo::Fake;
    use super::super::tests::Bench;
    use super::*;

    #[test]
    fn lines_by_name() {
        let of = |name: &str| line(name);
        assert_eq!((of("XG27ACSR"), of("ROG PG32UCWM"), of("VG27AQ")), (Some(Line::Gaming), Some(Line::Gaming), Some(Line::Gaming)));
        assert_eq!((of("ProArt PA32QCV"), of("ASUS VA27EHE"), of("MB16AC")), (Some(Line::ProArt), Some(Line::Office), Some(Line::ZenScreen)));
        assert_eq!((of("XREAL_D"), of("GCD01"), of(""), of("ZZ1")), (None, None, None, None));
        let vcp = |current, max| Some(Vcp { current, max });
        assert_eq!(kind("XG27ACSR", vcp(0xB1, 0x0214)), Some(Kind { line: Line::Gaming, new_table: true }));
        assert_eq!(kind("XG27UQ", vcp(0xB1, 0x0112)).map(|k| k.new_table), Some(false));
        assert_eq!((kind("XG27ACSR", vcp(0x10, 0x0214)), kind("XG27ACSR", None)), (None, None));
    }

    #[test]
    fn the_owners_monitor_reads_as_its_menu_says() {
        let b = Bench::load(Fake::xg27acsr());
        let s = b.seen();
        let said = |id: &str| {
            let f = s.model.feature(id).unwrap_or_else(|| panic!("no {id}"));
            s.state(f).value().map(|v| f.called(v)).unwrap_or("locked".into())
        };
        for (id, value) in [
            ("mode", "User"),
            ("space", "sRGB"),
            ("menu-time", "30"),
            ("menu-clear", "20"),
            ("power-light", "Off"),
            ("power-lock", "Off"),
            ("key-lock", "Off"),
            ("auto-input", "On"),
            ("vrr", "On"),
            ("ascr", "Off"),
            ("sniper", "Off"),
            ("key-1", "GamePlus"),
            ("key-2", "GameVisual"),
            ("elmb", "locked"),
            ("gamma", "2.2"),
            ("temperature", "User"),
            ("brightness", "60"),
            ("contrast", "80"),
            ("red", "100"),
            ("green", "89"),
            ("blue", "100"),
            ("red-strength", "50"),
            ("magenta-strength", "50"),
            ("saturation", "50"),
            ("sharpness", "50"),
            ("smart-pixel", "Off"),
            ("shadows", "Off"),
            ("blue-light", "Off"),
            ("overdrive", "10"),
            ("saving", "Performance"),
            ("hdr", "0"),
            ("crosshair", "Off"),
            ("fps", "Off"),
            ("timer", "Off"),
            ("alignment", "Off"),
            ("input", "DisplayPort"),
            ("volume", "0"),
            ("mute", "On"),
            ("language", "English"),
        ] {
            assert_eq!(said(id), value, "{id}");
        }
        assert_eq!(s.model.firmware.as_deref(), Some("MCM102"));
        assert!(s.model.feature("crosshair").unwrap().options(&s.model.caps, None).len() == 10);
        let inputs: Vec<String> = s.options(s.model.feature("input").unwrap()).into_iter().map(|(_, n)| n).collect();
        assert_eq!(inputs, ["DisplayPort", "HDMI", "USB-C"]);
    }

    #[test]
    fn unknown_codes_are_never_a_setting() {
        let b = Bench::load(Fake::xg27acsr());
        for code in [0xF0, 0x5F, 0x61, 0xFA, 0x02, 0x52] {
            assert!(b.seen().model.features.iter().all(|f| f.code != code), "{code:02X}");
        }
        // bit 3 is mute as well, bit 11 is not known
        assert!(b.seen().model.features.iter().filter(|f| f.code == MORE_TOGGLES).all(|f| f.mask & 0x0808 == 0));
    }

    #[test]
    fn a_change_leaves_the_rest_of_the_code_alone() {
        let mut b = Bench::load(Fake::xg27acsr());
        for (id, value) in [("mode", 7), ("power-light", 1), ("menu-time", 40), ("menu-clear", 30), ("key-1", 16), ("key-2", 5), ("sniper", 1)] {
            assert_eq!(b.set(id, value), Ok(()), "{id}");
        }
        let sent = [(MODE, 0x0107), (MORE_TOGGLES, 0x0819), (MENU_LOOK, 0x1428), (MENU_LOOK, 0x1E28), (SHORTCUTS, 0x1002), (SHORTCUTS, 0x1005), (TOGGLES, 0x0005)];
        assert_eq!(b.writes(), sent);
        // whole, though it is read in part
        assert_eq!(b.set("gamma", 0x64), Ok(()));
        assert_eq!(b.set("hdr", 0x0102), Ok(()));
        assert_eq!(b.writes(), [(0x72, 0x6400), (HDR, 0x0102)]);
    }

    #[test]
    fn no_other_menu_key_or_direction_is_sent() {
        let mut b = Bench::load(Fake::xg27acsr());
        for (id, value) in [("menu", 10), ("menu", 12), ("move", 5), ("move", 0), ("reset-mode", 0xFF)] {
            assert!(b.set(id, value).is_err(), "{id} {value}");
        }
        assert_eq!(b.writes(), []);
        assert_eq!((b.set("menu", 1), b.set("move", 4)), (Ok(()), Ok(())));
    }

    #[test]
    fn what_locks_what() {
        let mut b = Bench::load(Fake::xg27acsr());
        let by = |b: &Bench, id: &str| b.seen().lock(b.seen().model.feature(id).unwrap()).map(|l| l.by);
        assert_eq!((by(&b, "elmb"), by(&b, "overdrive"), by(&b, "vrr")), (Some("the variable refresh rate"), None, None));
        // the brightness does not say itself that ELMB locks it
        b.fake.lock().unwrap().put(TOGGLES, 0, 7);
        b.fake.lock().unwrap().put(CLARITY, 3, 5);
        b.run([super::super::Job::Refresh(MOTION.to_vec())]);
        for id in ["brightness", "overdrive", "blue-light", "ascr", "vrr", "sniper", "hdr"] {
            assert_eq!(by(&b, id), Some("ELMB"), "{id}");
        }
        assert!(b.set("brightness", 5).is_err());
        assert_eq!(by(&b, "elmb"), None);
        // ELMB Sync, set in the monitor's menu
        let mut b = Bench::load(Fake::xg27acsr());
        b.fake.lock().unwrap().put(BLUE_LIGHT, 0, 0);
        b.run([super::super::Job::Refresh(MOTION.to_vec())]);
        assert!(b.seen().sync_on());
        assert_eq!((by(&b, "overdrive"), by(&b, "sniper")), (Some("ELMB Sync"), None));
        // picture modes
        let mut b = Bench::load(Fake::xg27acsr());
        assert_eq!(b.set("mode", SRGB), Ok(()));
        assert_eq!((by(&b, "gamma"), by(&b, "contrast"), by(&b, "brightness")), (Some("the sRGB mode"), Some("the sRGB mode"), None));
        assert_eq!(b.set("mode", MOBA), Ok(()));
        assert_eq!((by(&b, "saturation"), by(&b, "gamma")), (Some("the MOBA mode"), None));
        assert_eq!((b.set("blue-light", 4), by(&b, "brightness")), (Ok(()), Some("the blue light filter")));
        assert_eq!((b.set("hdr", 0x0101), by(&b, "blue-light"), by(&b, "timer")), (Ok(()), Some("HDR"), None));
    }

    #[test]
    fn an_asus_without_its_table_gets_the_standard_settings() {
        let mut fake = Fake::xg27acsr();
        fake.put(TABLE, 0x10, 0x10);
        let b = Bench::load(fake);
        assert!(b.seen().model.feature("mode").is_none() && b.seen().model.feature("brightness").is_some());
    }
}
