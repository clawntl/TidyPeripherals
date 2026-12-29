//! The settings any monitor can have, from VESA's MCCS standard.

use super::feature::{Feature, Names};

pub const BRIGHTNESS: u8 = 0x10;
pub const CONTRAST: u8 = 0x12;
pub const TEMPERATURE: u8 = 0x14;
pub const RED: u8 = 0x16;
pub const GREEN: u8 = 0x18;
pub const BLUE: u8 = 0x1A;
pub const INPUT: u8 = 0x60;
pub const HOURS: u8 = 0xC0;
pub const FIRMWARE: u8 = 0xC9;

/// These are read to see what there is when a monitor gives no capabilities string.
pub const FIRST: [u8; 11] = [BRIGHTNESS, CONTRAST, TEMPERATURE, RED, GREEN, BLUE, INPUT, 0x62, 0x87, 0x8A, 0x8D];

pub const TEMPERATURES: Names = &[
    (1, "sRGB"),
    (2, "Native"),
    (3, "4000 K"),
    (4, "5000 K"),
    (5, "6500 K"),
    (6, "7500 K"),
    (7, "8200 K"),
    (8, "9300 K"),
    (9, "10000 K"),
    (10, "11500 K"),
    (11, "User"),
    (12, "User 2"),
    (13, "User 3"),
];

pub const INPUTS: Names = &[
    (0x01, "VGA"),
    (0x02, "VGA 2"),
    (0x03, "DVI"),
    (0x04, "DVI 2"),
    (0x05, "Composite"),
    (0x06, "Composite 2"),
    (0x07, "S-Video"),
    (0x08, "S-Video 2"),
    (0x09, "Tuner"),
    (0x0A, "Tuner 2"),
    (0x0B, "Tuner 3"),
    (0x0C, "Component"),
    (0x0D, "Component 2"),
    (0x0E, "Component 3"),
    (0x0F, "DisplayPort"),
    (0x10, "DisplayPort 2"),
    (0x11, "HDMI"),
    (0x12, "HDMI 2"),
];

pub const LANGUAGES: Names = &[
    (0x01, "Chinese (traditional)"),
    (0x02, "English"),
    (0x03, "French"),
    (0x04, "German"),
    (0x05, "Italian"),
    (0x06, "Japanese"),
    (0x07, "Korean"),
    (0x08, "Portuguese (Portugal)"),
    (0x09, "Russian"),
    (0x0A, "Spanish"),
    (0x0B, "Swedish"),
    (0x0C, "Turkish"),
    (0x0D, "Chinese (simplified)"),
    (0x0E, "Portuguese (Brazil)"),
    (0x0F, "Arabic"),
    (0x10, "Bulgarian"),
    (0x11, "Croatian"),
    (0x12, "Czech"),
    (0x13, "Danish"),
    (0x14, "Dutch"),
    (0x15, "Estonian"),
    (0x16, "Finnish"),
    (0x17, "Greek"),
    (0x18, "Hebrew"),
    (0x19, "Hindi"),
    (0x1A, "Hungarian"),
    (0x1B, "Latvian"),
    (0x1C, "Lithuanian"),
    (0x1D, "Norwegian"),
    (0x1E, "Polish"),
    (0x1F, "Romanian"),
    (0x20, "Serbian"),
    (0x21, "Slovak"),
    (0x22, "Slovenian"),
    (0x23, "Thai"),
    (0x24, "Ukrainian"),
    (0x25, "Vietnamese"),
];

/// 5 is what the monitor's own power button does; some list only 4.
const TURN_OFF: &[u16] = &[5, 4];

// Gamma (0x72) is not here: its numbers differ between brands.
pub static FEATURES: &[Feature] = &[
    Feature::range("brightness", "Brightness", BRIGHTNESS),
    Feature::range("contrast", "Contrast", CONTRAST),
    Feature::range("sharpness", "Sharpness", 0x87),
    Feature::choice("temperature", "Colour temperature", TEMPERATURE, TEMPERATURES).other("Preset").after(&[RED, GREEN, BLUE], 300),
    Feature::range("red", "Red", RED),
    Feature::range("green", "Green", GREEN),
    Feature::range("blue", "Blue", BLUE),
    Feature::range("saturation", "Saturation", 0x8A),
    Feature::action("reset-colours", "Reset colours", 0x08, &[1]).after_all(1000),
    Feature::choice("input", "Input", INPUT, INPUTS).other("Input"),
    Feature::range("volume", "Volume", 0x62),
    Feature::switch("mute", "Mute", 0x8D).off_on(2, 1),
    Feature::choice("language", "Language", 0xCC, LANGUAGES).other("Language"),
    Feature::action("power", "Turn off", 0xD6, TURN_OFF).listed(),
    Feature::action("reset", "Factory reset", 0x04, &[1]).after_all(4000),
    Feature::fact("hours", "Hours used", HOURS),
];
