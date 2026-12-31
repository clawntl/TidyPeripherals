# Monitors

TidyPeripherals changes a monitor's own settings through the video cable, with **DDC/CI**. No USB cable is needed. Most
monitors with DisplayPort, HDMI or USB-C can do it; in some it has to be turned on in the menu. A laptop's own screen
cannot.

![The picture settings of a monitor](../images/monitor.png)

Every change is made at once and kept by the monitor itself.

## Any monitor

As far as the monitor offers them: brightness, contrast, sharpness, saturation, colour temperature, red, green and blue,
input, volume, mute, menu language, turning it off, and its resets.

## ASUS

ASUS monitors have many settings of their own. What TidyPeripherals shows depends on the line and on what the monitor lists.

| Line | Names begin with | What works | Tried on hardware |
|---|---|---|---|
| Gaming | XG, PG, VG | Everything below | **XG27ACSR** under Windows: reading, and a part of the settings |
| Gaming, older | for example XG27UQ | Picture mode, gamma, crosshair, timer, counter; others after **Try it** | No |
| Gaming, OLED | for example PG32UCDM | The same as gaming, and **Panel care**: dimming, pixel cleaning, screen move, presence | No |
| Esports | for example XG259QNS | The settings of any monitor | No |
| ProArt | PA, PQ | Presets, colour, dark tones, room sensors, up to four inputs at once | No |
| Business and home | VA, VX, VY, VZ, VP, VU, VT, BE | The settings of any monitor | No |
| ZenScreen | MB, MQ, MP | The settings of any monitor | No |

"No" means that it was built from what other owners and ASUS's own software show, and tried on simulated monitors only.
If yours is one of them, a report helps, also when all is well.

### Gaming monitors

- **Picture:** GameVisual, Shadow Boost, dynamic contrast (ASCR), VividPixel, Smart Pixel, blue light filter, HDR mode.
- **Colour:** colour space, temperature, gains, gamma, saturation, also of single colours.
- **Motion:** variable refresh rate, ELMB with its clarity level, overdrive.
- **Overlays:** crosshair, frame rate, timer, sniper, alignment lines.
- **Setup:** input, sound, power, the two shortcut buttons, button locks, the monitor's menu.
- Where the monitor has them: two inputs at once, KVM, the Aura light, frame rate boost.

![How frames are shown](../images/monitor-motion.png)

### Only in the monitor's menu

**ELMB Sync** and the clarity position cannot be switched from the PC. ASUS's own software cannot do it either.
TidyPeripherals sees when ELMB Sync is on (XG27ACSR) and has a button that opens the menu. Aspect control, the sniper's zoom,
overclocking, the DisplayPort version, DSC and Power Sync are in the menu only as well.

## Locked settings

Some settings cannot be changed while another one is on: ELMB locks the brightness, for example. The row then says what is
in the way, and **Show** goes there.

## Try it

Some settings are known from one source only. They are off until you press **Try it**: TidyPeripherals changes the setting
once and asks whether the monitor did it. "Yes, keep" makes it an ordinary setting, "Put it back" undoes it.

## It does not answer

- Turn on **DDC/CI** in the monitor's menu.
- Close other programs for monitors. Two at once disturb each other.
- Some docks, adapters and KVM switches do not pass DDC/CI on. Try a direct cable.
- Two screens showing the same picture under Windows: extend the desktop instead.
- On Linux, see [Linux](../linux.md#monitors).

## A setting is missing

On the monitor's **Device** page:

- **Copy report** copies what the monitor can do and how it is set, without its serial number. Paste it into a
  [monitor report](https://github.com/clawntl/TidyPeripherals/issues/new?template=monitor_report.yml).
- **Watch for changes** shows which code a setting in the monitor's menu uses. It only reads.

## Not included

Firmware updates for monitors, self-calibration, and switching HDR on, which the operating system does.

TidyPeripherals is not affiliated with ASUS. Details: [DDC/CI](../protocols/ddc-ci.md),
[ASUS's codes](../protocols/asus-monitors.md).
