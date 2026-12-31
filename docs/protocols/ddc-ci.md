# Protocol: DDC/CI, settings of monitors

DDC/CI is a slow two-wire line (I2C) inside the video cable. A computer can read and change a monitor's own
settings over it. The settings are numbered codes, called VCP codes.

Sources: VESA's DDC/CI 1.1 and MCCS (the list of standard codes), as used by
[AsusDisplay](https://github.com/KharalDipendra/AsusDisplay) and
[display-toolkit](https://github.com/feffelicious/display-toolkit) (both MIT; parts are ported, see
[third-party.md](../third-party.md)), and Microsoft's documentation of `dxva2`. Tried on an XG27ACSR
under Windows: reading, and a part of the settings. **The Linux part has not been tried on hardware.**

ASUS's own codes are in [asus-monitors.md](asus-monitors.md).

## The line

| What | Value | Where in the code |
|---|---|---|
| Address | 0x37; the EDID is at 0x50 | `src/ddc/wire.rs` |
| Read a setting | `51 82 01 code sum` | |
| Answer | `6E 88 02 result code type max-high max-low value-high value-low sum`; result 0 is good, 1 is "no such setting" | |
| Change a setting | `51 84 03 code high low sum`. There is no answer | |
| Capabilities | `51 83 F3 offset-high offset-low sum`, answered in parts of up to 32 characters after `E3 offset-high offset-low`; an empty part ends it | |
| Sum | all bytes XOR, starting with 6E for a request and 50 for an answer | |
| Checking an answer | Frame and sum must be right, and it must name the code that was asked for. Monitors sometimes give their last answer again | |
| Waits | 40 ms between question and answer (Linux), 50 ms between two calls | `src/ddc/mod.rs` |
| Tries | 4 for a setting, 5 for the capabilities string, 1 for a change, which is then read back | |

On Windows the system builds the packets, and does not show which code an answer is for.

## Finding monitors

| | Windows | Linux |
|---|---|---|
| Which are there | `QueryDisplayConfig`, active ones only | `/sys/class/drm/card*-*` with status "connected" |
| EDID | the registry's copy | the connector's `edid` file |
| The line | `GetPhysicalMonitorsFromHMONITOR` | `/dev/i2c-N`: the connector's own, then its `ddc` link, then the graphics card's line whose EDID is the same |
| Left out | built-in panels | eDP, LVDS and DSI; every I2C line that is not a graphics card's |

- Memory modules and mainboard chips are on I2C too. TidyPeripherals opens a line only if the kernel ties it to a
  connector, or if its name is that of a graphics card's.
- Looking for monitors does not use the line, so it can be done often.
- Two monitors with the same picture (mirrored) on Windows cannot be told apart. TidyPeripherals then refuses.

## The capabilities string

A monitor lists its codes, and for some of them their values: `vcp(10 12 60(0F 11) DC(0000 0100 01 02))`. Real ones
have values of two and four digits, lower case, missing spaces and nested brackets.

- **A code that is not listed is never written.** With no string at all, only the ranges and mute can be changed.
- Two-digit values belong to the lower byte. Four-digit ones that end in 00 belong to the upper byte, where a code has two
  settings.
- The string is kept for each model, serial number and firmware, because reading it takes seconds. It stays on the computer.

## Standard settings

| Code | Setting | Values |
|---|---|---|
| `04`, `08` | Factory reset, colour reset | 1 |
| `10`, `12` | Brightness, contrast | 0 to maximum |
| `14` | Colour temperature | by the list |
| `16` `18` `1A` | Red, green, blue | 0 to maximum |
| `60` | Input | low byte: 01 VGA, 03 DVI, 0F and 10 DisplayPort, 11 and 12 HDMI |
| `62`, `8D` | Volume, mute | 0 to maximum; 1 muted, 2 not |
| `87`, `8A` | Sharpness, saturation | 0 to maximum |
| `C0` | Hours used | read only |
| `CC` | Menu language | by the list |
| `D6` | Power | 5 off, or 4 where 5 is not listed |

Gamma (`72`) is not among them: its numbers differ between brands.

## How changes are made

- A monitor has one worker thread, and only that thread uses its line (`src/monitor/mod.rs`).
- Each code is read once, however many settings share it.
- Settings that share a code: read, change only the bits of this one, write. If the read fails, nothing is written.
- While a slider is dragged, only the newest value of that setting counts. Nothing overtakes a reset or a change of
  picture mode.
- After a change: 100 ms, then it is read back. If the monitor kept another value, that one is shown.
- A change of mode (VRR, ELMB) can make the monitor vanish for a moment. It is looked for every 500 ms, for up to
  12 seconds.
- A setting is locked if it reads `FE`, or if an ASUS level has a maximum of 0.

## Never sent

- Codes whose meaning is not known.
- Settings that are known from one source only, before the person has pressed **Try it** and said that it worked.
- Firmware updates, the DisplayPort version, self-calibration.
