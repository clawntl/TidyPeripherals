//! DDC/CI on Linux: the monitors in `/sys/class/drm`, and the I2C line of each at `/dev/i2c-N`.
//!
//! Ported from AsusDisplay (github.com/KharalDipendra/AsusDisplay, `src/transport/ddc_linux.rs`, MIT,
//! © 2026 Dipendra Kharal). See docs/third-party.md.
//!
//! The parts that decide which lines are touched are compiled for the tests of every system.

/// `i2c-7` → 7.
fn bus_number(name: &str) -> Option<u32> {
    name.strip_prefix("i2c-")?.parse().ok()
}

/// A laptop's own screen.
fn built_in(connector: &str) -> bool {
    let c = connector.to_ascii_lowercase();
    ["edp", "dsi", "lvds"].iter().any(|p| c.starts_with(p))
}

/// Whether an adapter belongs to a graphics card. Memory modules and the mainboard's own chips are on I2C
/// too, and must never be written to.
fn is_graphics(adapter: &str) -> bool {
    const NEVER: [&str; 6] = ["smbus", "i801", "piix4", "designware", "synopsys", "spd"];
    const GRAPHICS: [&str; 9] = ["nvidia", "amdgpu", "radeon", "i915", "gmbus", "nouveau", "aux", "dpmst", "dpddc"];
    let name = adapter.to_ascii_lowercase();
    !NEVER.iter().any(|n| name.contains(n)) && GRAPHICS.iter().any(|g| name.contains(g))
}

#[cfg(target_os = "linux")]
pub use io::{find, needs_access, open, present};

#[cfg(target_os = "linux")]
mod io {
    use std::fs::{self, File, OpenOptions};
    use std::io::{Error, ErrorKind, Read, Write};
    use std::os::fd::AsRawFd;
    use std::path::{Path, PathBuf};
    use std::thread::sleep;
    use std::time::Duration;

    use super::super::{edid::Edid, wire, Ddc, Found, Trouble, Vcp, PAUSE};
    use super::{built_in, bus_number, is_graphics};

    const DRM: &str = "/sys/class/drm";
    const I2C_SLAVE: u64 = 0x0703;
    /// How long a monitor takes to have its answer ready.
    const ANSWER: Duration = Duration::from_millis(40);
    const TRIES: usize = 4;

    fn children(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect()
    }

    fn file_name(path: &Path) -> String {
        path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn read_text(path: &Path) -> String {
        fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default()
    }

    /// The connected connectors, `card1-DP-2`, with the part after the card.
    fn connected() -> Vec<(PathBuf, String)> {
        let mut out: Vec<(PathBuf, String)> = children(Path::new(DRM))
            .into_iter()
            .filter_map(|dir| {
                let name = file_name(&dir);
                let connector = name.strip_prefix("card")?.split_once('-')?.1.to_string();
                (read_text(&dir.join("status")) == "connected").then_some((dir, connector))
            })
            .collect();
        out.sort();
        out
    }

    pub fn find() -> Vec<Found> {
        connected()
            .into_iter()
            .filter(|(_, connector)| !built_in(connector))
            .filter_map(|(dir, connector)| {
                let edid = Edid::parse(&fs::read(dir.join("edid")).ok()?)?;
                Some(Found { path: file_name(&dir), connector, edid })
            })
            .collect()
    }

    pub fn present() -> Vec<String> {
        connected().into_iter().map(|(dir, _)| file_name(&dir)).collect()
    }

    /// The lines the kernel says belong to a connector: DisplayPort's own, else the shared one.
    fn linked(dir: &Path) -> Vec<u32> {
        let own = children(dir).iter().find_map(|c| bus_number(&file_name(c)));
        let ddc = fs::canonicalize(dir.join("ddc")).ok().and_then(|t| bus_number(&file_name(&t)));
        own.into_iter().chain(ddc).collect()
    }

    /// Graphics cards' lines that belong to no connector as far as the kernel says (NVIDIA's driver does not
    /// say it for any).
    fn unlinked() -> Vec<u32> {
        let taken: Vec<u32> = connected().iter().flat_map(|(dir, _)| linked(dir)).collect();
        let mut out: Vec<u32> = children(Path::new("/sys/class/i2c-dev"))
            .iter()
            .filter(|d| is_graphics(&read_text(&d.join("name"))))
            .filter_map(|d| bus_number(&file_name(d)))
            .filter(|bus| !taken.contains(bus))
            .collect();
        out.sort_unstable();
        out
    }

    pub fn open(path: &str) -> Result<Box<dyn Ddc>, String> {
        let dir = Path::new(DRM).join(path);
        if read_text(&dir.join("status")) != "connected" {
            return Err("The monitor is not connected.".into());
        }
        if let Some(bus) = linked(&dir).first() {
            return Ok(Box::new(I2c::open(*bus).map_err(|e| format!("/dev/i2c-{bus}: {e}"))?));
        }
        // the line whose monitor has the same EDID
        let data = fs::read(dir.join("edid")).unwrap_or_default();
        let wanted = data.get(..128).ok_or("The monitor does not say what it is.")?;
        let mut same = Vec::new();
        for bus in unlinked() {
            let Ok(mut line) = I2c::open(bus) else { continue };
            let mut edid = [0u8; 128];
            if line.transfer(wire::EDID_ADDRESS, &[0], &mut edid, Duration::ZERO).is_ok() && edid[..] == *wanted {
                same.push(line);
            }
        }
        match same.len() {
            1 => Ok(Box::new(same.remove(0))),
            0 => Err("No I2C line was found for this monitor.".into()),
            _ => Err("Two monitors are the same, and the graphics driver does not say which is which.".into()),
        }
    }

    pub fn needs_access(path: &str) -> bool {
        let own = linked(&Path::new(DRM).join(path));
        let lines = if own.is_empty() { unlinked() } else { own.into_iter().take(1).collect() };
        // none at all: the module that makes them is not loaded
        lines.is_empty() && !Path::new("/sys/class/i2c-dev").exists()
            || lines.iter().any(|bus| match OpenOptions::new().read(true).write(true).open(format!("/dev/i2c-{bus}")) {
                Ok(_) => false,
                Err(e) => matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::NotFound),
            })
    }

    struct I2c {
        bus: u32,
        file: File,
        address: Option<u16>,
    }

    fn trouble(bus: u32, e: &Error) -> Trouble {
        match e.raw_os_error() {
            // the line itself went away
            Some(libc::ENODEV | libc::ENOENT | libc::EBADF) => Trouble::Gone,
            Some(libc::EBUSY) => Trouble::Silent(format!("/dev/i2c-{bus} is in use by another program or driver")),
            _ => Trouble::Silent(format!("the monitor did not answer (/dev/i2c-{bus}: {e})")),
        }
    }

    impl I2c {
        fn open(bus: u32) -> Result<I2c, Error> {
            let file = OpenOptions::new().read(true).write(true).open(format!("/dev/i2c-{bus}"))?;
            Ok(I2c { bus, file, address: None })
        }

        fn transfer(&mut self, address: u16, request: &[u8], reply: &mut [u8], wait: Duration) -> Result<(), Trouble> {
            let bus = self.bus;
            if self.address != Some(address) {
                // SAFETY: the file is open, and this request takes a number.
                if unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SLAVE as _, libc::c_ulong::from(address)) } < 0 {
                    return Err(trouble(bus, &Error::last_os_error()));
                }
                self.address = Some(address);
            }
            self.file.write_all(request).map_err(|e| trouble(bus, &e))?;
            if reply.is_empty() {
                return Ok(());
            }
            sleep(wait);
            self.file.read_exact(reply).map_err(|e| trouble(bus, &e))
        }

        fn part(&mut self, offset: u16) -> Result<Vec<u8>, Trouble> {
            let mut reply = [0u8; wire::CAPS_REPLY];
            self.transfer(wire::DDC_ADDRESS, &wire::read_caps(offset), &mut reply, ANSWER)?;
            match wire::parse_caps(&reply, offset) {
                wire::Reply::Ok(text) => Ok(text.to_vec()),
                wire::Reply::Unsupported => Err(Trouble::Unsupported),
                wire::Reply::Retry => Err(Trouble::Silent("the capabilities came damaged".into())),
            }
        }
    }

    impl Ddc for I2c {
        fn get(&mut self, code: u8) -> Result<Vcp, Trouble> {
            let mut reply = [0u8; wire::VCP_REPLY];
            self.transfer(wire::DDC_ADDRESS, &wire::read_vcp(code), &mut reply, ANSWER)?;
            match wire::parse_vcp(&reply, code) {
                wire::Reply::Ok(v) => Ok(v),
                wire::Reply::Unsupported => Err(Trouble::Unsupported),
                wire::Reply::Retry => Err(Trouble::Silent("the monitor's answer was damaged".into())),
            }
        }

        fn set(&mut self, code: u8, value: u16) -> Result<(), Trouble> {
            self.transfer(wire::DDC_ADDRESS, &wire::write_vcp(code, value), &mut [], Duration::ZERO)
        }

        fn capabilities(&mut self) -> Result<String, Trouble> {
            let mut text = Vec::with_capacity(1024);
            // a monitor that never comes to an end is not waited for
            while text.len() < 8192 {
                let mut tries = 0;
                let part = loop {
                    match self.part(text.len() as u16) {
                        Err(Trouble::Silent(why)) => {
                            tries += 1;
                            if tries == TRIES {
                                return Err(Trouble::Silent(why));
                            }
                            sleep(PAUSE);
                        }
                        other => break other?,
                    }
                };
                if part.is_empty() {
                    break;
                }
                text.extend_from_slice(&part);
                sleep(PAUSE);
            }
            Ok(String::from_utf8_lossy(&text).trim_end_matches(['\0', ' ']).into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_and_mainboard_lines_are_never_touched() {
        for name in
            ["SMBus I801 adapter at efa0", "SMBus PIIX4 adapter port 0 at 0b00", "Synopsys DesignWare I2C adapter", "AMDGPU SMU 0 smbus", "ddr5 spd", "i2c-7-mux", ""]
        {
            assert!(!is_graphics(name), "{name}");
        }
        for name in ["AMDGPU DM i2c hw bus 0", "NVIDIA i2c adapter 3 at 1:00.0", "i915 gmbus dpb", "AUX B/DDI B/PHY B", "nouveau-0000:01:00.0-bus-0", "DPMST"] {
            assert!(is_graphics(name), "{name}");
        }
    }

    #[test]
    fn built_in_screens_are_left_out() {
        assert!(built_in("eDP-1") && built_in("LVDS-1") && built_in("DSI-1"));
        assert!(!built_in("DP-1") && !built_in("HDMI-A-1") && !built_in("DVI-D-1"));
        assert_eq!((bus_number("i2c-12"), bus_number("i2c-dev"), bus_number("drm_dp_aux0")), (Some(12), None, None));
    }
}
