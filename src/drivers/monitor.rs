//! Any monitor that answers over DDC/CI. Like the QMK driver it is created for each one found; the pages in
//! the window do the rest through `crate::monitor`.

use std::sync::{Arc, RwLock};

use crate::ddc::{self, edid, Found};
use crate::device::{Capabilities, DeviceInfo, DeviceKind, Driver};
use crate::monitor::{self, demo, Connect};

pub struct MonitorDriver {
    info: DeviceInfo,
    found: Arc<RwLock<Found>>,
    /// Simulated (`--demo`): always connected.
    pub demo: Option<demo::Shared>,
}

impl MonitorDriver {
    pub fn new(id: String, found: Found) -> MonitorDriver {
        let info = DeviceInfo {
            id,
            name: found.name(),
            maker: edid::maker_name(found.edid.maker),
            kind: DeviceKind::Monitor,
            vendor_id: found.edid.maker,
            product_id: found.edid.product,
        };
        MonitorDriver { info, found: Arc::new(RwLock::new(found)), demo: None }
    }

    pub fn simulated(fake: demo::Fake) -> MonitorDriver {
        let edid = fake.edid.clone();
        let found = Found { path: format!("demo-{}", edid.name), connector: "DisplayPort".into(), edid };
        let mut driver = MonitorDriver::new(ddc::ids(std::slice::from_ref(&found)).remove(0), found);
        driver.demo = Some(fake.shared());
        driver
    }

    pub fn found(&self) -> Found {
        self.found.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Takes it for the same monitor if it is, also when it is on another connection now.
    pub fn matches(&self, id: &str, found: &Found) -> bool {
        if self.demo.is_some() {
            return false;
        }
        let known = self.found();
        if self.info.id != id && (known.path != found.path || known.edid != found.edid) {
            return false;
        }
        if known != *found {
            *self.found.write().unwrap_or_else(|e| e.into_inner()) = found.clone();
        }
        true
    }

    /// What the worker needs to reach it.
    pub fn start(&self, remember: bool) -> monitor::Start {
        let edid = self.found().edid;
        match &self.demo {
            Some(fake) => monitor::Start { edid, connect: demo::connect(fake), clock: Arc::new(demo::FastClock::default()), remember: false },
            None => {
                let found = self.found.clone();
                // the path may be another one by the time it is connected to again
                let connect: Connect = Box::new(move || {
                    let path = found.read().unwrap_or_else(|e| e.into_inner()).path.clone();
                    ddc::open(&path)
                });
                monitor::Start { edid, connect, clock: Arc::new(ddc::RealClock::default()), remember }
            }
        }
    }
}

impl Driver for MonitorDriver {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities { monitor: true, ..Default::default() }
    }

    /// Asked every 1.5 seconds, so it does not use DDC.
    fn detect(&self) -> bool {
        self.demo.is_some() || ddc::present().contains(&self.found().path)
    }

    fn usb_ids(&self) -> Vec<(u16, u16)> {
        Vec::new()
    }

    fn needs_access(&self) -> bool {
        self.demo.is_none() && ddc::needs_access(&self.found().path)
    }

    fn as_monitor(&self) -> Option<&MonitorDriver> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ddc::edid::Edid;

    fn found(path: &str, serial: &str) -> Found {
        Found { path: path.into(), connector: "HDMI".into(), edid: Edid { maker: 0x10AC, product: 7, name: "One".into(), serial: serial.into() } }
    }

    #[test]
    fn the_same_monitor_on_another_connection_is_not_a_new_one() {
        let d = MonitorDriver::new("monitor-del-0007-a".into(), found("one", "A"));
        assert!(d.matches("monitor-del-0007-a", &found("two", "A")));
        assert_eq!(d.found().path, "two");
        assert!(!d.matches("monitor-del-0007-b", &found("two", "B")));
        // its id got the connection added because another of its kind came
        assert!(d.matches("monitor-del-0007-a-two", &found("two", "A")));
    }

    #[test]
    fn a_simulated_one_is_never_a_real_one() {
        let d = MonitorDriver::simulated(demo::Fake::plain());
        assert!(!d.matches(&d.info.id.clone(), &d.found()));
        assert!(d.detect());
    }
}
