#![cfg_attr(not(test), windows_subsystem = "windows")]

//! TidyPeripherals: a simple settings app for PC devices, for Windows and Linux. Supported: any QMK
//! keyboard with VIA (keymap, macros, lighting), the CIY X78 keyboard (key remapping and
//! lighting), the Attack Shark R5 ULTRA mouse (DPI, polling, sensor, power) and monitors with DDC/CI.
//! See docs/protocols/ for how the app talks to each.

mod app;
mod art;
mod backdrop;
mod ddc;
mod device;
mod drivers;
mod hid;
mod keycodes;
mod look;
mod monitor;
mod net;
mod qmk;
mod settings;
mod store;
#[cfg(target_os = "linux")]
mod usbfs;

use std::time::Duration;

/// The smallest window everything fits in.
const SMALLEST: [f32; 2] = [1040.0, 680.0];

/// Starts next to the clock, without the window, if the icon is switched on. For the start with Windows.
pub const TRAY: &str = "--tray";

const HELP: &str = "tidyperipherals [--tray] [--demo] [--look light|dark] [--small] [--no-update-check] [--find TEXT] [--monitor MODEL] [--page home|keys|keys-none|lighting|colour|macros|settings|mouse|mouse-device|monitor|monitor-colour|monitor-motion|monitor-elmb|monitor-sync|monitor-overlays|monitor-care|monitor-windows|monitor-setup|monitor-device|monitor-hdr|monitor-silent|x78|x78-lighting|x78-any|about|fw-update|fw-replug|app-update|flashing] [--screenshot FILE.png [--click X,Y] [--after SECONDS]]";

fn main() -> eframe::Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return Ok(());
    }
    let mut shot = tidy_app::Shot::from_args(&mut args);
    if let Some(shot) = &mut shot {
        // the devices are looked for first
        if shot.after.is_zero() {
            shot.after = Duration::from_secs(2);
        }
    }
    let live = shot.is_none();
    // for a check, a second one may be open
    let ordinary = args.iter().all(|a| a == TRAY);
    let hidden = live && args.iter().any(|a| a == TRAY) && settings::open().value.tray;
    if live && ordinary {
        let _ = tidy_app::startup::renamed("OpenPeriph", "openperiph", "TidyPeripherals", TRAY);
    }
    let small = args.iter().any(|a| a == "--small");
    let restart = app::Restart::default();
    let left = restart.clone();
    let mut start = tidy_app::Start::new("TidyPeripherals", "tidyperipherals")
        .size(if small { SMALLEST } else { [1240.0, 800.0] }, SMALLEST)
        .icon(include_bytes!("../assets/icons/tidyperipherals.png"))
        .running("TidyPeripherals.Running")
        .hidden(hidden)
        .shot(shot);
    if ordinary {
        start = start.one_window();
    }
    let result = start.run(move |cc| {
        tidy_ui::theme::install(&cc.egui_ctx);
        Box::new(app::App::new(&cc.egui_ctx, &args, live, hidden, left))
    });
    // Only now, with the old window closed.
    if let Some(updates) = restart.take() {
        if let Err(e) = updates.restart() {
            eprintln!("tidyperipherals: {e}");
        }
    }
    result
}

#[cfg(test)]
mod tests {
    /// Colours, fonts and shapes belong to tidy-ui, so that updating it restyles the app. What it does
    /// not have is in `look.rs`; pictures of devices and the colours of their lights are in `art.rs`.
    #[test]
    fn the_look_is_left_to_the_kit() {
        let files = [
            ("app.rs", include_str!("app.rs")),
            ("app/device.rs", include_str!("app/device.rs")),
            ("app/display.rs", include_str!("app/display.rs")),
            ("app/display/care.rs", include_str!("app/display/care.rs")),
            ("app/display/colour.rs", include_str!("app/display/colour.rs")),
            ("app/display/controls.rs", include_str!("app/display/controls.rs")),
            ("app/display/device.rs", include_str!("app/display/device.rs")),
            ("app/display/motion.rs", include_str!("app/display/motion.rs")),
            ("app/display/overlays.rs", include_str!("app/display/overlays.rs")),
            ("app/display/picture.rs", include_str!("app/display/picture.rs")),
            ("app/display/quick.rs", include_str!("app/display/quick.rs")),
            ("app/display/setup.rs", include_str!("app/display/setup.rs")),
            ("app/home.rs", include_str!("app/home.rs")),
            ("app/keys.rs", include_str!("app/keys.rs")),
            ("app/lighting.rs", include_str!("app/lighting.rs")),
            ("app/macros.rs", include_str!("app/macros.rs")),
            ("app/mouse.rs", include_str!("app/mouse.rs")),
            ("app/qmk.rs", include_str!("app/qmk.rs")),
            ("app/shell.rs", include_str!("app/shell.rs")),
            ("app/tray.rs", include_str!("app/tray.rs")),
        ];
        for (file, code) in files {
            for own in ["from_rgb(", "Color32::WHITE", "FontId", "Visuals", "set_visuals", "RichText"] {
                assert!(!code.contains(own), "{file} uses {own}");
            }
        }
    }
}
