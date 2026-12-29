//! DDC/CI on Windows: `dxva2`, with the display configuration and the registry's copy of each EDID.
//!
//! Ported from AsusDisplay (github.com/KharalDipendra/AsusDisplay, `src/transport/ddc_windows.rs`, MIT,
//! © 2026 Dipendra Kharal). See docs/third-party.md.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::core::BOOL;
use windows_sys::Win32::Devices::Display::*;
use windows_sys::Win32::Foundation::{GetLastError, HANDLE, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY};

use super::{edid::Edid, Ddc, Found, Trouble, Vcp};

const VCP_NOT_SUPPORTED: u32 = 0xC026_2584;
const INVALID_HANDLE: u32 = 0xC026_258C;
const NO_LONGER_EXISTS: u32 = 0xC026_258D;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn text(wide: &[u16]) -> String {
    String::from_utf16_lossy(wide.split(|c| *c == 0).next().unwrap_or_default())
}

/// A monitor that shows a picture now.
struct Active {
    /// Windows' name for the connection: the monitor and where it is plugged in.
    path: String,
    /// The desktop it shows, `\\.\DISPLAY1`.
    desktop: String,
    technology: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY,
}

fn active() -> Vec<Active> {
    let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
    // the number of them can change between the two calls
    for _ in 0..3 {
        let (mut n, mut m) = (0u32, 0u32);
        // SAFETY: both are given room for as many entries as they are told.
        unsafe {
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) != 0 {
                return Vec::new();
            }
            let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = vec![zeroed(); m as usize];
            paths = vec![zeroed(); n as usize];
            let result = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, paths.as_mut_ptr(), &mut m, modes.as_mut_ptr(), null_mut());
            paths.truncate(if result == 0 { n as usize } else { 0 });
            if result == 0 {
                break;
            }
        }
    }
    paths
        .iter()
        .filter_map(|p| {
            // SAFETY: each request says its own size and kind.
            unsafe {
                let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = zeroed();
                target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
                target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
                target.header.adapterId = p.targetInfo.adapterId;
                target.header.id = p.targetInfo.id;
                let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = zeroed();
                source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
                source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
                source.header.adapterId = p.sourceInfo.adapterId;
                source.header.id = p.sourceInfo.id;
                let ok = DisplayConfigGetDeviceInfo(&mut target.header) == 0 && DisplayConfigGetDeviceInfo(&mut source.header) == 0;
                ok.then(|| Active { path: text(&target.monitorDevicePath), desktop: text(&source.viewGdiDeviceName), technology: target.outputTechnology })
            }
        })
        .filter(|a| !a.path.is_empty() && !built_in(a.technology))
        .collect()
}

fn built_in(t: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> bool {
    [
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    ]
    .contains(&t)
}

fn connector(t: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> &'static str {
    match t {
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => "DisplayPort",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => "HDMI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => "DVI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15 => "VGA",
        _ => "",
    }
}

/// `\\?\DISPLAY#AUS2784#5&2b…&UID4352#{…}`: the second and third part lead to its key.
fn registry_edid(path: &str) -> Option<Edid> {
    let mut parts = path.split('#').skip(1);
    let key = format!(r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{}\{}\Device Parameters", parts.next()?, parts.next()?);
    let (mut data, mut size) = ([0u8; 1024], 1024u32);
    // SAFETY: the names end in a zero, and `size` is the size of `data`.
    let result =
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(&key).as_ptr(), wide("EDID").as_ptr(), RRF_RT_REG_BINARY, null_mut(), data.as_mut_ptr().cast(), &mut size) };
    (result == 0).then(|| Edid::parse(&data[..size as usize])).flatten()
}

pub fn find() -> Vec<Found> {
    active().into_iter().filter_map(|a| Some(Found { edid: registry_edid(&a.path)?, connector: connector(a.technology).into(), path: a.path })).collect()
}

pub fn present() -> Vec<String> {
    active().into_iter().map(|a| a.path).collect()
}

pub fn needs_access(_path: &str) -> bool {
    false
}

/// The handle of a desktop by its name.
fn desktop_handle(name: &str) -> Option<HMONITOR> {
    unsafe extern "system" fn each(h: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        // SAFETY: `all` is the list below, which outlives the call.
        unsafe { (*(all as *mut Vec<HMONITOR>)).push(h) };
        1
    }
    let mut all: Vec<HMONITOR> = Vec::new();
    // SAFETY: `each` runs only during this call.
    unsafe { EnumDisplayMonitors(null_mut(), std::ptr::null(), Some(each), &mut all as *mut _ as LPARAM) };
    all.into_iter().find(|h| {
        // SAFETY: the structure says that it is the longer kind.
        unsafe {
            let mut info: MONITORINFOEXW = zeroed();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            GetMonitorInfoW(*h, &mut info as *mut _ as *mut MONITORINFO) != 0 && text(&info.szDevice).eq_ignore_ascii_case(name)
        }
    })
}

pub fn open(path: &str) -> Result<Box<dyn Ddc>, String> {
    let all = active();
    let this = all.iter().find(|a| a.path == path).ok_or("The monitor is not connected.")?;
    // Windows gives the monitors of one desktop without saying which is which
    let mirrored = all.iter().filter(|a| a.desktop == this.desktop).count() > 1;
    let handle = desktop_handle(&this.desktop).ok_or("Windows does not show this monitor.")?;
    // SAFETY: the list has room for as many as Windows says there are.
    unsafe {
        let mut n = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(handle, &mut n) == 0 || n == 0 {
            return Err(format!("Windows cannot reach this monitor ({}).", last_error()));
        }
        let mut physical: Vec<PHYSICAL_MONITOR> = vec![zeroed(); n as usize];
        if GetPhysicalMonitorsFromHMONITOR(handle, n, physical.as_mut_ptr()) == 0 {
            return Err(format!("Windows cannot reach this monitor ({}).", last_error()));
        }
        let handles: Vec<Dxva> = physical.iter().map(|p| Dxva(p.hPhysicalMonitor)).collect();
        if mirrored || handles.len() != 1 {
            return Err("This monitor shows the same picture as another one. Windows cannot tell them apart; extend the desktop to change its settings.".into());
        }
        Ok(Box::new(handles.into_iter().next().expect("there is one")))
    }
}

fn last_error() -> String {
    // SAFETY: always safe.
    let code = unsafe { GetLastError() };
    format!("error {code:08X}")
}

fn trouble() -> Trouble {
    // SAFETY: always safe.
    match unsafe { GetLastError() } {
        VCP_NOT_SUPPORTED => Trouble::Unsupported,
        INVALID_HANDLE | NO_LONGER_EXISTS => Trouble::Gone,
        code => Trouble::Silent(format!("the monitor did not answer (error {code:08X})")),
    }
}

/// Windows' handle of a monitor.
struct Dxva(HANDLE);

// SAFETY: the handle belongs to no thread, and `&mut self` makes the calls follow each other.
unsafe impl Send for Dxva {}

impl Drop for Dxva {
    fn drop(&mut self) {
        // SAFETY: it came from GetPhysicalMonitorsFromHMONITOR and is let go once.
        unsafe { DestroyPhysicalMonitor(self.0) };
    }
}

// SAFETY of the calls below: the handle is ours, and every pointer is to something that outlives the call.
impl Ddc for Dxva {
    fn get(&mut self, code: u8) -> Result<Vcp, Trouble> {
        let (mut kind, mut current, mut max) = (0, 0, 0);
        if unsafe { GetVCPFeatureAndVCPFeatureReply(self.0, code, &mut kind, &mut current, &mut max) } == 0 {
            return Err(trouble());
        }
        Ok(Vcp { current: current as u16, max: max as u16 })
    }

    fn set(&mut self, code: u8, value: u16) -> Result<(), Trouble> {
        if unsafe { SetVCPFeature(self.0, code, value.into()) } == 0 {
            return Err(trouble());
        }
        Ok(())
    }

    fn capabilities(&mut self) -> Result<String, Trouble> {
        let mut len = 0u32;
        if unsafe { GetCapabilitiesStringLength(self.0, &mut len) } == 0 {
            return Err(trouble());
        }
        std::thread::sleep(super::PAUSE);
        let mut buf = vec![0u8; len as usize];
        if unsafe { CapabilitiesRequestAndCapabilitiesReply(self.0, buf.as_mut_ptr(), len) } == 0 {
            return Err(trouble());
        }
        Ok(String::from_utf8_lossy(&buf).trim_end_matches(['\0', ' ']).into())
    }
}
