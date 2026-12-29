//! What a monitor says about itself in its EDID: who made it, its product number, name and serial number.
//!
//! Ported from AsusDisplay (github.com/KharalDipendra/AsusDisplay, `src/protocol/edid.rs`, MIT, © 2026
//! Dipendra Kharal), with the numbers added. See docs/third-party.md.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edid {
    /// The maker's number: three letters of five bits. ASUS is 0x06B3, "AUS".
    pub maker: u16,
    pub product: u16,
    pub name: String,
    pub serial: String,
}

const HEADER: [u8; 8] = [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];

impl Edid {
    pub fn parse(data: &[u8]) -> Option<Edid> {
        if data.len() < 128 || data[..8] != HEADER {
            return None;
        }
        let mut edid = Edid { maker: u16::from_be_bytes([data[8], data[9]]), product: u16::from_le_bytes([data[10], data[11]]), ..Edid::default() };
        for d in data[54..126].chunks_exact(18) {
            if d[..3] != [0, 0, 0] || !matches!(d[3], 0xFC | 0xFF) {
                continue;
            }
            let raw = d[5..].split(|b| *b == b'\n').next().unwrap_or_default();
            let text = String::from_utf8_lossy(raw).trim_matches(|c: char| c.is_whitespace() || c == '\0').to_string();
            if d[3] == 0xFC {
                edid.name = text;
            } else {
                edid.serial = text;
            }
        }
        if edid.serial.is_empty() {
            // many have only the number
            let number = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
            if !matches!(number, 0 | 0x0101_0101 | u32::MAX) {
                edid.serial = number.to_string();
            }
        }
        Some(edid)
    }

    /// The maker's three letters.
    pub fn letters(&self) -> String {
        letters(self.maker)
    }

    /// What this one monitor is remembered under.
    pub fn key(&self) -> String {
        format!("{} {:04X} {}", self.letters(), self.product, self.serial)
    }
}

pub fn letters(maker: u16) -> String {
    [10, 5, 0].into_iter().map(|shift| char::from(b'@' + ((maker >> shift) & 0x1F) as u8)).collect()
}

/// The maker's name, for the common ones.
pub fn maker_name(maker: u16) -> String {
    let id = letters(maker);
    let known = match id.as_str() {
        "AUS" | "ACI" => "ASUS",
        "ACR" => "Acer",
        "AOC" => "AOC",
        "APP" => "Apple",
        "BNQ" => "BenQ",
        "DEL" => "Dell",
        "EIZ" | "ENC" => "EIZO",
        "GBT" => "Gigabyte",
        "GSM" => "LG",
        "HPN" | "HWP" => "HP",
        "HYO" => "HYTE",
        "IVM" => "iiyama",
        "LEN" => "Lenovo",
        "MSI" => "MSI",
        "NEC" => "NEC",
        "PHL" => "Philips",
        "SAM" => "Samsung",
        "SNY" => "Sony",
        "VSC" => "ViewSonic",
        _ => return id,
    };
    known.into()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An EDID with these facts and nothing else.
    pub fn made(maker: u16, product: u16, name: &str, serial: &str) -> Vec<u8> {
        let mut d = vec![0u8; 128];
        d[..8].copy_from_slice(&HEADER);
        d[8..10].copy_from_slice(&maker.to_be_bytes());
        d[10..12].copy_from_slice(&product.to_le_bytes());
        for (at, tag, text) in [(54, 0xFC, name), (72, 0xFF, serial)] {
            d[at + 3] = tag;
            d[at + 5..at + 18].fill(b' ');
            d[at + 5..at + 5 + text.len()].copy_from_slice(text.as_bytes());
            d[at + 5 + text.len()] = b'\n';
        }
        d
    }

    #[test]
    fn reads_name_numbers_and_serial() {
        let e = Edid::parse(&made(0x06B3, 0xAA43, "XG27ACSR", "T1LMQS000001")).unwrap();
        assert_eq!(e, Edid { maker: 0x06B3, product: 0xAA43, name: "XG27ACSR".into(), serial: "T1LMQS000001".into() });
        assert_eq!((e.letters().as_str(), maker_name(e.maker).as_str()), ("AUS", "ASUS"));
        assert_eq!(maker_name(0x10AC), "Dell");
        assert_eq!(maker_name(0x0421), "AAA");
    }

    #[test]
    fn a_number_stands_in_for_a_missing_serial() {
        let mut d = made(0x10AC, 1, "U2720Q", "");
        d[72 + 3] = 0;
        assert_eq!(Edid::parse(&d).unwrap().serial, "");
        d[12..16].copy_from_slice(&77u32.to_le_bytes());
        assert_eq!(Edid::parse(&d).unwrap().serial, "77");
        d[12..16].fill(1);
        assert_eq!(Edid::parse(&d).unwrap().serial, "");
    }

    #[test]
    fn refuses_what_is_no_edid() {
        assert_eq!(Edid::parse(&[]), None);
        assert_eq!(Edid::parse(&[0; 128]), None);
        assert_eq!(Edid::parse(&made(1, 1, "a", "b")[..100]), None);
    }
}
