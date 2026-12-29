//! The packets of DDC/CI on the I2C bus (VESA DDC/CI 1.1). Only Linux needs them: Windows builds them itself.
//!
//! Ported from AsusDisplay (github.com/KharalDipendra/AsusDisplay, `src/protocol/ddc_wire.rs`, MIT, © 2026
//! Dipendra Kharal). See docs/third-party.md.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use super::Vcp;

/// The monitor's address on the bus.
pub const DDC_ADDRESS: u16 = 0x37;
/// Where its EDID is.
pub const EDID_ADDRESS: u16 = 0x50;
const HOST: u8 = 0x51;
/// The longest answer to a read of a setting.
pub const VCP_REPLY: usize = 11;
/// The longest answer with a part of the capabilities string.
pub const CAPS_REPLY: usize = 38;

/// What came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply<T> {
    Ok(T),
    /// The monitor says it does not have this setting.
    Unsupported,
    /// Damaged, for another question, or not ready yet.
    Retry,
}

/// A request as it goes on the bus, after the address: sender, length, content, checksum.
fn packet(data: &[u8]) -> Vec<u8> {
    let mut p = vec![HOST, 0x80 | data.len() as u8];
    p.extend_from_slice(data);
    p.push(p.iter().fold(0x6E, |sum, b| sum ^ b));
    p
}

pub fn read_vcp(code: u8) -> Vec<u8> {
    packet(&[0x01, code])
}

pub fn write_vcp(code: u8, value: u16) -> Vec<u8> {
    let [high, low] = value.to_be_bytes();
    packet(&[0x03, code, high, low])
}

pub fn read_caps(offset: u16) -> Vec<u8> {
    let [high, low] = offset.to_be_bytes();
    packet(&[0xF3, high, low])
}

/// The content of an answer whose frame and checksum are right.
fn payload(r: &[u8]) -> Option<&[u8]> {
    let len = usize::from(*r.get(1)? & 0x7F);
    if r[0] != 0x6E || r[1] & 0x80 == 0 || len == 0 || r.len() < len + 3 {
        return None;
    }
    let sum = r[..len + 2].iter().fold(0x50, |sum, b| sum ^ b);
    (sum == r[len + 2]).then(|| &r[2..len + 2])
}

/// An answer counts only if it names the code that was asked for: monitors sometimes give the last one again.
pub fn parse_vcp(r: &[u8], code: u8) -> Reply<Vcp> {
    match payload(r) {
        Some(&[0x02, 0x00, c, _, mh, ml, ch, cl]) if c == code => Reply::Ok(Vcp { current: u16::from_be_bytes([ch, cl]), max: u16::from_be_bytes([mh, ml]) }),
        Some(&[0x02, 0x01, c, ..]) if c == code => Reply::Unsupported,
        _ => Reply::Retry,
    }
}

/// A part of the capabilities string; empty at its end.
pub fn parse_caps(r: &[u8], offset: u16) -> Reply<&[u8]> {
    match payload(r) {
        Some([0xE3, high, low, text @ ..]) if u16::from_be_bytes([*high, *low]) == offset => Reply::Ok(text),
        _ => Reply::Retry,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(data: &[u8]) -> Vec<u8> {
        let mut r = vec![0x6E, 0x80 | data.len() as u8];
        r.extend_from_slice(data);
        r.push(r.iter().fold(0x50, |sum, b| sum ^ b));
        r
    }

    #[test]
    fn requests_are_as_in_the_standard() {
        // the examples of the DDC/CI standard for brightness
        assert_eq!(read_vcp(0x10), [0x51, 0x82, 0x01, 0x10, 0xAC]);
        assert_eq!(write_vcp(0x10, 0x32), [0x51, 0x84, 0x03, 0x10, 0x00, 0x32, 0x9A]);
        let caps = read_caps(0x0120);
        assert_eq!(caps[..5], [0x51, 0x83, 0xF3, 0x01, 0x20]);
        assert_eq!(caps.iter().fold(0x6E, |s, b| s ^ b), 0);
    }

    #[test]
    fn an_answer_has_to_name_its_code() {
        let good = answer(&[0x02, 0x00, 0x10, 0x00, 0x00, 0x64, 0x00, 0x3C]);
        assert_eq!(good.len(), VCP_REPLY);
        assert_eq!(parse_vcp(&good, 0x10), Reply::Ok(Vcp { current: 60, max: 100 }));
        assert_eq!(parse_vcp(&good, 0x12), Reply::Retry);
        assert_eq!(parse_vcp(&answer(&[0x02, 0x01, 0xD3, 0, 0, 0, 0, 0]), 0xD3), Reply::Unsupported);
    }

    #[test]
    fn damaged_answers_are_asked_for_again() {
        let mut bad = answer(&[0x02, 0x00, 0x10, 0x00, 0x00, 0x64, 0x00, 0x3C]);
        bad[9] ^= 1;
        assert_eq!(parse_vcp(&bad, 0x10), Reply::Retry);
        assert_eq!(parse_vcp(&[0x6E, 0x80, 0xBE, 0, 0, 0, 0, 0, 0, 0, 0], 0x10), Reply::Retry);
        assert_eq!(parse_vcp(&[], 0x10), Reply::Retry);
        assert_eq!(parse_vcp(&[0xFF; 11], 0x10), Reply::Retry);
    }

    #[test]
    fn capabilities_come_in_parts() {
        let part = answer(&[0xE3, 0x00, 0x20, b'v', b'c', b'p']);
        assert_eq!(parse_caps(&part, 0x20), Reply::Ok(&b"vcp"[..]));
        assert_eq!(parse_caps(&part, 0x00), Reply::Retry);
        assert_eq!(parse_caps(&answer(&[0xE3, 0x01, 0x00]), 0x100), Reply::Ok(&b""[..]));
    }
}
