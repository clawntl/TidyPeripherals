//! The capabilities string: which settings a monitor has, and for some of them which values.
//!
//! The way of reading it follows AsusDisplay (github.com/KharalDipendra/AsusDisplay, `src/protocol/caps.rs`,
//! MIT, © 2026 Dipendra Kharal). See docs/third-party.md.

use std::collections::BTreeMap;

/// A value as the string has it. How many digits it was written with matters: ASUS lists the two halves of
/// a shared code as `0100` and `01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    pub value: u16,
    /// Written with more than two digits.
    pub long: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub raw: String,
    codes: BTreeMap<u8, Vec<Listed>>,
}

impl Capabilities {
    /// Takes what is there: two and four digit values, either case, missing spaces and brackets in brackets.
    pub fn parse(raw: &str) -> Capabilities {
        let mut codes: BTreeMap<u8, Vec<Listed>> = BTreeMap::new();
        let mut depth = 0usize;
        // the code whose values are being read; None within brackets that belong to nothing known
        let mut last: Option<u8> = None;
        for token in Tokens(section(raw)) {
            match token {
                Token::Open => depth += 1,
                Token::Close => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        last = None;
                    }
                }
                Token::Word(w) if depth == 0 => {
                    last = None;
                    // without spaces between them, codes are still two digits each
                    let whole = w.len() % 2 == 0 && w.bytes().all(|b| b.is_ascii_hexdigit());
                    if whole {
                        for pair in w.as_bytes().chunks(2) {
                            let code = std::str::from_utf8(pair).ok().and_then(|p| u8::from_str_radix(p, 16).ok());
                            if let Some(code) = code {
                                codes.entry(code).or_default();
                                last = Some(code);
                            }
                        }
                    }
                }
                Token::Word(w) if depth == 1 => {
                    let value = (w.len() <= 4).then(|| u16::from_str_radix(w, 16).ok()).flatten();
                    if let (Some(code), Some(value)) = (last, value) {
                        codes.entry(code).or_default().push(Listed { value, long: w.len() > 2 });
                    }
                }
                Token::Word(_) => {}
            }
        }
        Capabilities { raw: raw.trim_matches(|c: char| c.is_whitespace() || c == '\0').into(), codes }
    }

    /// For a monitor that gives no string: the codes that answered, without values.
    pub fn answered(codes: impl IntoIterator<Item = u8>) -> Capabilities {
        Capabilities { raw: String::new(), codes: codes.into_iter().map(|c| (c, Vec::new())).collect() }
    }

    pub fn has(&self, code: u8) -> bool {
        self.codes.contains_key(&code)
    }

    /// The values listed for a code: empty if it has none, or is not there.
    pub fn values(&self, code: u8) -> &[Listed] {
        self.codes.get(&code).map(Vec::as_slice).unwrap_or_default()
    }

    pub fn codes(&self) -> impl Iterator<Item = u8> + '_ {
        self.codes.keys().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }

    /// The model named in the string.
    pub fn model(&self) -> Option<&str> {
        let at = self.raw.to_ascii_lowercase().find("model(")? + 6;
        self.raw[at..].split(')').next().map(str::trim).filter(|m| !m.is_empty())
    }
}

enum Token<'a> {
    Open,
    Close,
    Word(&'a str),
}

struct Tokens<'a>(&'a str);

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        self.0 = self.0.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        let first = self.0.chars().next()?;
        let end = match first {
            '(' | ')' => 1,
            _ => self.0.find(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',')).unwrap_or(self.0.len()),
        };
        let (token, rest) = self.0.split_at(end);
        self.0 = rest;
        Some(match first {
            '(' => Token::Open,
            ')' => Token::Close,
            _ => Token::Word(token),
        })
    }
}

/// What is within `vcp( … )`.
fn section(raw: &str) -> &str {
    // not `find` on the bytes of the original: other letters may be in there
    let lower = raw.to_ascii_lowercase();
    let mut from = 0;
    let start = loop {
        let Some(at) = lower[from..].find("vcp").map(|i| i + from) else { return "" };
        let after = &raw[at + 3..];
        let bracket = after.trim_start();
        // not `vcp_p02(`, `vcpname(`
        if bracket.starts_with('(') {
            break at + 3 + (after.len() - bracket.len()) + 1;
        }
        from = at + 3;
    };
    let mut depth = 1;
    for (i, c) in raw[start..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return &raw[start..start + i];
        }
    }
    // cut off: what is there still counts
    &raw[start..]
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const XG27ACSR: &str = "(prot(monitor)type(LCD)model(XG27ACSR)cmds(01 02 03 07 0C E3 F3) vcp(02 04 08 10 12 14(03 04 05 06 07 08 09 0B) 16 18 1A 52 59 5A 5B 5C 5D 5E 5F(0001) 60(0F 11 1A) 61(01 02) 62 72(5000 6400 7800 8C00 A000) 87(00 0A 14 1E 28 32 3C 46 50 5A 64) 8A 8D(01 02) C0 CC(01 02 03 04 05 06 07 08 09 0A 0C 0D 11 12 14 1A 1E 1F 23 24 25 26 27) D1(00 01 02 03) D6(01 05) DC(0000 0100 0200 01 02 03 04 05 06 07 08 09) E0 E1(00 01) E2(0000 0100 00 01 02 03) E3(00 07 08 09 0A 0B 0C 0D 0E 0F) E4(00 01 02 03 04 05) E5(00 01 02 03 04) E6 E7(00 01) E8(01 02 03 04 05 06 07 08) E9 EA(00 01 02) EB(00 01 02 03 04 05 06 07 0A 0B) EC(01) EE EF F0(00 01) FA(00 01 02 03) FB(0100 0200 0300 0400 0500 0600 0700 0800 0900 0A00 0B00 1000 1100 01 02 03 04 05 06 07 08 09 0A 0B 10 11) FC(081F) FD(0007) FF) mswhql(1)asset_eep(40)mccs_ver(2.5))";

    fn plain(c: &Capabilities, code: u8) -> Vec<u16> {
        c.values(code).iter().map(|v| v.value).collect()
    }

    #[test]
    fn reads_the_owners_monitor() {
        let c = Capabilities::parse(XG27ACSR);
        assert_eq!(c.codes().count(), 50);
        assert_eq!(c.model(), Some("XG27ACSR"));
        assert_eq!(plain(&c, 0x60), [0x0F, 0x11, 0x1A]);
        assert_eq!(plain(&c, 0x72), [0x5000, 0x6400, 0x7800, 0x8C00, 0xA000]);
        assert_eq!(plain(&c, 0xFC), [0x081F]);
        assert_eq!(c.values(0xDC)[1], Listed { value: 0x0100, long: true });
        assert_eq!(c.values(0xDC)[3], Listed { value: 1, long: false });
        assert!(c.has(0xEE) && c.values(0xEE).is_empty());
        // `cmds` has E3 and F3 too
        assert!(!c.has(0xF3) && !c.has(0xD3) && !c.has(0x07));
    }

    #[test]
    fn takes_careless_strings() {
        let c = Capabilities::parse("(PROT(monitor)VCP( 10 12 60( 0f 11 ) dc(01 0a)e3(07(01 02) 08)fd(00fd) ff))");
        assert_eq!(c.codes().collect::<Vec<_>>(), [0x10, 0x12, 0x60, 0xDC, 0xE3, 0xFD, 0xFF]);
        assert_eq!(plain(&c, 0x60), [0x0F, 0x11]);
        assert_eq!(plain(&c, 0xE3), [7, 8]);
        assert_eq!(plain(&c, 0xFD), [0x00FD]);
        // no spaces at all
        let c = Capabilities::parse("(vcp(101214(0508)60(0F))");
        assert_eq!(c.codes().collect::<Vec<_>>(), [0x10, 0x12, 0x14, 0x60]);
        assert_eq!(plain(&c, 0x60), [0x0F]);
        // rubbish between, and values after it that belong to nothing
        let c = Capabilities::parse("vcp(10 zz(01 02) 12(xx 03) 123(04))");
        assert_eq!(c.codes().collect::<Vec<_>>(), [0x10, 0x12]);
        assert!(plain(&c, 0x10).is_empty());
        assert_eq!(plain(&c, 0x12), [3]);
    }

    #[test]
    fn takes_what_is_left_of_a_cut_string() {
        assert_eq!(Capabilities::parse("(prot(monitor)vcp(10 12 14(05 0").codes().count(), 3);
        for text in ["", "(prot(monitor))", "vcp", "vcp(", "vcpname(10(Brightness))"] {
            assert!(Capabilities::parse(text).is_empty(), "{text}");
        }
        assert_eq!(Capabilities::parse("vcpname(10(a)) vcp (12)").codes().collect::<Vec<_>>(), [0x12]);
        // other letters do not matter
        assert!(Capabilities::parse("(model(Ünïcödé)vcp(10))").has(0x10));
    }
}
