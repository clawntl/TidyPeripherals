//! ASUS's own settings, by product line. What the codes do, and how that is known, is in
//! docs/protocols/asus-monitors.md. Several codes mean something else on another line, so the line is found
//! first and only its settings are used.
//!
//! The value tables follow AsusDisplay (github.com/KharalDipendra/AsusDisplay, MIT, © 2026 Dipendra Kharal) and
//! display-toolkit (github.com/feffelicious/display-toolkit, MIT, © 2026 Feffelicious and contributors), checked
//! against ASUS's reference. See docs/third-party.md.

pub mod extras;
pub mod gaming;
pub mod proart;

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
    /// "Ace". Other settings under some codes, and no capabilities of one are known.
    Esports,
    ProArt,
    /// Business and home.
    Office,
    ZenScreen,
}

/// The settings a monitor uses: by its line, and the version of ASUS's table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub line: Line,
    pub table: Table,
}

/// The same code can be another setting in another table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    /// Version 2, of all monitors of the last years.
    Newer,
    /// Version 1.
    Older,
    /// Before there were versions: the XG27UQ and others of its time, made for ASUS's older DisplayWidget.
    First,
}

/// Which kind it is, from its name, its answer to [`TABLE`] and what it lists. None if it is not one that is known.
pub fn kind(name: &str, table: Option<Vcp>, caps: &Capabilities) -> Option<Kind> {
    // without an answer it is not known which table it is, and guessing could reset something
    let (answer, line) = (table?, line(name)?);
    let known = matches!(answer.current & 0xFF, 0x1A | 0x55..=0x58 | 0x66..=0x69 | 0x77..=0x7A | 0x88..=0x8B | 0x99..=0x9C | 0xA0..=0xA3 | 0xB1..=0xB4 | 0xC2..=0xC5 | 0xD3..=0xD6 | 0xE4..=0xE7 | 0xF5..=0xF8);
    let table = match known {
        true if answer.max >> 8 == 2 => Table::Newer,
        true => Table::Older,
        false if line == Line::Gaming && gaming::lists_first_table(caps) => Table::First,
        false => return None,
    };
    Some(Kind { line, table })
}

/// From ASUS's app, which looks for these before anything else.
const ESPORTS: [&str; 9] = ["XG259QNSR", "PG259QWS", "XG259QWPG", "XG259QWPGE", "XG259QDPG", "XG259QDNS", "XG248QSG", "XG259QNGR", "XG259QWS"];

fn line(name: &str) -> Option<Line> {
    let name = model(name);
    // glasses and their docks use other settings under the same codes
    if name.contains("_D") || name.contains("GCD01") {
        return None;
    }
    match name.get(..2)? {
        "PG" | "XG" | "VG" if ESPORTS.contains(&name.as_str()) => Some(Line::Esports),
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
    let words = name.split_whitespace().filter(|w| !matches!(*w, "ASUS" | "ROG" | "TUF" | "PROART" | "ZENSCREEN"));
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

const USER_TEMPERATURE: u16 = 11;

const LEVELS: Names = &[(0, "Off"), (1, "1"), (2, "2"), (3, "3"), (4, "4")];
pub const GAMMAS: Names = &[(0x50, "1.8"), (0x64, "2.0"), (0x78, "2.2"), (0x8C, "2.4"), (0xA0, "2.6")];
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
/// Close, open, up, down, right, left, enter, back.
pub const MENU_KEYS: &[u16] = &[0, 1, 2, 3, 4, 5, 6, 7];
/// What all lines have.
static COMMON: &[Feature] = &[
    Feature::choice("input", "Input", INPUT, INPUTS).other("Input"),
    Feature::choice("temperature", "Colour temperature", TEMPERATURE, standard::TEMPERATURES).other("Preset").after(&[RED, GREEN, BLUE], 300),
    Feature::choice("gamma", "Gamma", 0x72, GAMMAS).mask(0xFF00).level().hint("2.2 is normal"),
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

/// Saturation of single colours, in the order of a colour wheel.
pub const SIX: [&str; 6] = ["red-strength", "yellow-strength", "green-strength", "cyan-strength", "blue-strength", "magenta-strength"];
/// Where the monitor shifts them to.
pub const SIX_HUES: [&str; 6] = ["red-hue", "yellow-hue", "green-hue", "cyan-hue", "blue-hue", "magenta-hue"];
static SIX_AXES: &[Feature] = &[
    Feature::range(SIX[0], "Red", 0x59).mask(0x00FF),
    Feature::range(SIX[1], "Yellow", 0x5A).mask(0x00FF),
    Feature::range(SIX[2], "Green", 0x5B).mask(0x00FF),
    Feature::range(SIX[3], "Cyan", 0x5C).mask(0x00FF),
    Feature::range(SIX[4], "Blue", 0x5D).mask(0x00FF),
    Feature::range(SIX[5], "Magenta", 0x5E).mask(0x00FF),
    Feature::range(SIX_HUES[0], "Red, hue", 0x9B).mask(0x00FF),
    Feature::range(SIX_HUES[1], "Yellow, hue", 0x9C).mask(0x00FF),
    Feature::range(SIX_HUES[2], "Green, hue", 0x9D).mask(0x00FF),
    Feature::range(SIX_HUES[3], "Cyan, hue", 0x9E).mask(0x00FF),
    Feature::range(SIX_HUES[4], "Blue, hue", 0x9F).mask(0x00FF),
    Feature::range(SIX_HUES[5], "Magenta, hue", 0xA0).mask(0x00FF),
];

/// Every setting of any line.
#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static Feature> {
    COMMON.iter().chain(SIX_AXES).chain(gaming::all()).chain(extras::OLED).chain(extras::MORE).chain(proart::all())
}

/// The settings this monitor has. Those of `standard.rs` that ASUS does not change are among them.
pub fn features(kind: Kind, name: &str, caps: &Capabilities) -> Vec<&'static Feature> {
    let mut out: Vec<&'static Feature> = match kind.line {
        Line::Gaming => gaming::features(kind.table, &model(name), caps),
        Line::ProArt => proart::features(caps),
        _ => Vec::new(),
    };
    let mut add = |more: &'static [Feature]| {
        let own: Vec<&str> = out.iter().map(|f| f.id).collect();
        out.extend(more.iter().filter(|f| !own.contains(&f.id)));
    };
    // the first table has other settings on these codes, and of the other lines no monitor is known
    if matches!(kind.line, Line::Gaming | Line::ProArt) && kind.table != Table::First {
        add(COMMON);
        add(SIX_AXES);
    }
    add(standard::FEATURES);
    // that one counts minutes
    let minutes = model(name) == "PA32QCV";
    out.retain(|f| f.offered(caps) && !(minutes && f.id == "hours"));
    out
}

pub fn locks(kind: Kind) -> fn(&Snapshot, &Feature) -> Option<Lock> {
    match (kind.line, kind.table) {
        (Line::Gaming, Table::First) => gaming::first_locks,
        (Line::Gaming, _) => gaming::locks,
        (Line::ProArt, _) => proart::locks,
        _ => |_, _| None,
    }
}

/// Codes that only take commands and never answer.
pub fn commands(kind: Option<Kind>) -> &'static [u8] {
    match kind {
        // there `EC` is the crosshair
        Some(Kind { table: Table::First, .. }) => &[0xE8],
        _ => &[0xE8, 0xEB, 0xEC],
    }
}

fn lock(by: &'static str, show: &'static str) -> Option<Lock> {
    Some(Lock { by, show })
}

impl super::Model {
    /// Whether the order of the buttons at its side is known. Its owner sent a photo of an XG27ACSR.
    pub fn knows_buttons(&self) -> bool {
        self.name == "XG27ACSR"
    }

    /// Whether this is a monitor of ASUS's of which only the standard settings are used, because no string of
    /// one of its kind is known yet. A report of its owner would change that.
    pub fn wants_report(&self) -> bool {
        match self.asus {
            Some(kind) => matches!(kind.line, Line::Esports | Line::Office | Line::ZenScreen),
            None => self.maker == crate::ddc::edid::maker_name(MAKER),
        }
    }

    /// Whether it is known how to tell that ELMB Sync is on. On others something else could lock the blue light filter.
    pub fn knows_sync(&self) -> bool {
        self.name == "XG27ACSR"
    }
}

impl Snapshot {
    /// Whether the monitor is showing HDR.
    pub fn hdr_on(&self) -> bool {
        if self.model.asus.is_some_and(|k| k.line == Line::ProArt) {
            return self.vcp(proart::PRESET).is_some_and(|v| proart::is_hdr(v.current >> 8));
        }
        self.value("hdr").is_some_and(|v| v != 0)
    }

    /// ELMB Sync cannot be read. But it locks the blue light filter, which nothing else does while VRR is on.
    pub fn sync_on(&self) -> bool {
        let locked = self.vcp(BLUE_LIGHT).is_some_and(|v| v.max == 0) && self.model.feature("blue-light").is_some();
        self.model.knows_sync() && locked && self.value("vrr") == Some(1) && !self.hdr_on()
    }
}

#[cfg(test)]
mod tests {
    use super::super::demo::Fake;
    use super::super::tests::Bench;
    use super::gaming::{MOBA, SRGB};
    use super::*;

    #[test]
    fn lines_by_name() {
        let of = |name: &str| line(name);
        assert_eq!((of("XG27ACSR"), of("ROG PG32UCWM"), of("VG27AQ")), (Some(Line::Gaming), Some(Line::Gaming), Some(Line::Gaming)));
        assert_eq!((of("ProArt PA32QCV"), of("ASUS VA27EHE"), of("MB16AC")), (Some(Line::ProArt), Some(Line::Office), Some(Line::ZenScreen)));
        assert_eq!((of("XREAL_D"), of("GCD01"), of(""), of("ZZ1")), (None, None, None, None));
        assert_eq!((of("XG259QNS"), of("ROG XG259QNSR")), (Some(Line::Gaming), Some(Line::Esports)));
        let first = Capabilities::parse("vcp(DC(03 0B 0D 0E 11 12 13 14))");
        let none = Capabilities::default();
        let table = |name, current, max, caps| kind(name, Some(Vcp { current, max }), caps).map(|k| k.table);
        assert_eq!(kind("XG27ACSR", Some(Vcp { current: 0xB1, max: 0x0214 }), &none), Some(Kind { line: Line::Gaming, table: Table::Newer }));
        assert_eq!(table("XG27ACSR", 0xB1, 0x0112, &none), Some(Table::Older));
        assert_eq!((table("XG27ACSR", 0x10, 0x0214, &none), table("XG27UQ", 0, 3, &first)), (None, Some(Table::First)));
        // a monitor that did not answer is not guessed at
        assert_eq!((kind("XG27UQ", None, &first), table("PA27", 0, 3, &first)), (None, None));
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

    /// Codes that would do something else on another line, or that nobody has seen listed on these.
    fn only_standard(name: &str) {
        let raw = "(prot(monitor)type(LCD)vcp(04 08 10 12 14(05 06 08 0B) 16 18 1A 60(0F 11) 62 8A 8D(01 02) D6(01 05) DC(01 02 03 04) E0 E1(00 01) E3 E6 E9 EB(00 01) EC(01 FF) ED(00 01 02) EE(00 01) EF F2 F8 F9 FC(001F) FD(1FFF) FF))";
        let values = "10 0032/0064 12 0032/0064 14 0005/000B 60 000F/0011 DC 0004/0009 EF 00B1/0205 FD 1FFF/1FFF E6 0000/0004";
        let mut b = Bench::load(Fake::new(name, MAKER, 0x2701, raw, values));
        let model = b.seen().model.clone();
        assert!(model.asus.is_some() && model.wants_report(), "{name}");
        for f in &model.features {
            assert!(standard::FEATURES.iter().any(|s| s == *f), "{name} has {}", f.id);
        }
        assert_eq!((b.set("brightness", 60), b.writes()), (Ok(()), vec![(BRIGHTNESS, 60)]));
    }

    #[test]
    fn portable_monitors_keep_to_the_standard() {
        ["MB16AC", "ZENSCREEN MB16QHG", "MQ16AH"].into_iter().for_each(only_standard);
    }

    #[test]
    fn business_and_home_monitors_keep_to_the_standard() {
        ["VA27EHE", "ASUS VY279", "VP32UQ", "BE279CLB", "VZ24EHE"].into_iter().for_each(only_standard);
        only_standard("XG259QNGR");
        assert!(!Bench::load(Fake::xg27acsr()).seen().model.wants_report());
    }
}
