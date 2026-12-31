# Changelog

Write changes under **Unreleased** as you make them. Releasing (Actions → Build → Run workflow)
turns that heading into the new version, and the section becomes the release notes on GitHub and in the app: under
`### New`, `### Improved` and `### Fixed`, a bold title and one short sentence for each change.

## Unreleased

## v0.8.0 (2026-12-31)

### New

- **New name**: OpenPeriph is now TidyPeripherals, to go with our other apps. Your settings, remapped keys, shortcuts and the start with Windows come along.
- **Arch and CachyOS, this once**: The app cannot install this update itself. Run `sudo pacman -U` with the `.pkg.tar.zst` file, and answer yes when pacman asks to remove `openperiph`.
- **Update question**: TidyPeripherals asks once for each new version, and a button at the left stays until you install it.
- **Updates next to the clock**: On Windows, the icon's menu says so too, with one silent notification for each version.

### Improved

- **Tabs with icons**: The pages of a device and of Settings have a picture above their name.
- **Layers and profiles**: The choice of a layer is in the card about the chosen key, and a mouse's profile is under its picture.
- **Regular checks**: It looks for updates every 6 hours while it runs, unless you switch that off in Settings.
- **Release notes**: They are sorted into new, improved and fixed.
- **Keymap page**: The keys to pick from are in view before you choose a key, in place of a narrow empty box.

## v0.7.1 (2026-12-29)

- The menu of the icon next to the clock has many more settings of a monitor, and some more of a mouse. Its **tiles**
  are on pages that go sideways: turn the wheel, pull them, or click the dots.
- The pen in that menu arranges the tiles: drag them to where you want them, take some away, add others. Each device
  keeps its own.
- Fixed: going to another picture mode of an ASUS gaming monitor and back changed the colour space, such as from sRGB
  to wide. Each mode has its own again.

## v0.7.0 (2026-12-29)

- New: **monitors.** Brightness, contrast, colour, input, volume and more on any monitor with DDC/CI, through the video
  cable. Changes are made at once and kept by the monitor.
- **ASUS gaming monitors:** also GameVisual, colour space, gamma, variable refresh rate, ELMB, overdrive, crosshair,
  frame rate counter, timer, shortcut buttons and button locks. A locked setting says what is in the way.
- **ASUS OLED and ProArt monitors:** also panel care, two or more inputs at once, presets, dark tones and room sensors.
  These were tried on simulated monitors only. A setting that is not certain asks to be tried first.
- **Copy report** and **Watch for changes** on a monitor's Device page help to add what is missing.
- Linux: monitors need the module `i2c-dev` and a udev rule. The packages bring them, **Allow access** does it otherwise.
- **Windows:** an optional icon next to the clock. Its menu has every connected device with the options you change
  often, such as brightness, picture mode, DPI or lighting. The app can keep running there when you close the window,
  and start with Windows. All of it is off at first, in Settings.
- **Windows:** starting OpenPeriph while it is running shows its open window.
- **New look**, shared with our other apps: the devices are at the left, a device's pages are tabs, and there are
  light and dark colours that can follow your desktop. A picture of your own can still be behind the panels; the smoke
  background is gone.
- **Keys:** the keyboard is on top, and what the chosen key does and what it can do instead are below it. A
  search finds keys by name; on QMK keyboards it also takes any keycode, like `LT(2, KC_SPC)`.
- **Lighting:** the effects are a list, next to a picture of the keyboard in the chosen light.
- **Mouse:** the DPI stages can be dragged along their scale.
- **Device:** resetting the keymap, clearing the macros and restarting into the bootloader ask first in a window
  of their own, and can't be started while firmware is being written.
- **Updates** are in the settings, marked with a dot when there is one. They can also offer previews or install a
  certain version.
- New: a **Debian / Ubuntu** package.
- **Windows installer:** it is a new one. Version 0.6.6 and older cannot start it by themselves: download
  `openperiph-…-windows-x64-setup.exe` once and run it. It updates your installation and keeps your settings.
- OpenPeriph now has a licence: AGPL-3.0.

## v0.6.6 (2026-11-27)

- A keyboard that has only just been plugged in is read again a few times before OpenPeriph says
  it can't be read (on Windows its interfaces come up one by one, so the first try could fail
  for a second or two).
- A connected keyboard has to be missing twice running before it counts as unplugged. Windows
  now and then leaves a device out of one listing, which dropped the keyboard's connection and
  showed "can't read" for a couple of seconds while it was read again.
- Plugged-in devices are looked for every 1.5 seconds instead of every 3, so they show up sooner.

## v0.6.5 (2026-11-27)

- Windows: updating OpenPeriph through its installer no longer fails now and then, leaving it
  closed. The installer started while OpenPeriph was still quitting, found it in use and gave
  up; it now waits for OpenPeriph to be gone (and closes it if needed). Its log goes to
  `%TEMP%\openperiph-setup.log`.

## v0.6.4 (2026-11-27)

- Windows, CIY X78 on SMK: fixed "couldn't read the keyboard" and lighting changes not working.
  Its VIA messages go as feature reports, and Windows needs a non-overlapped handle for those;
  with an overlapped one the answer could be read before the keyboard had sent it.
- Windows: keyboards are found much faster, and the window no longer stops responding while
  one is being found. Device names are asked for once per device instead of on every look
  (each is a USB request that waits behind whatever the device is doing), connecting only looks
  at the keyboard's own interfaces, and the lookup runs off the window's thread.

## v0.6.3 (2026-11-27)

- CIY X78 on SMK: fixed updates stopping with "The keyboard didn't switch to its update mode".
  The keyboard did switch, but on Linux the kernel's HID driver doesn't take its update mode, so
  there was nothing for OpenPeriph to open. OpenPeriph now talks to it over raw USB in that case
  (as sinowisp does), asking once for permission to use it. The update mode is also found by its
  report numbers (5 and 6) rather than their sizes. If it still can't be used, the message says
  what was seen, and nothing on the keyboard is changed.
- During an update the keyboard's page stays open, instead of going back to Home when the
  keyboard drops off USB into its update mode.

## v0.6.2 (2026-11-27)

- CIY X78 on SMK, after an update: a window walks you through unplugging and plugging the
  keyboard back in (the keyboard stays in its update mode until you do), ticking off each step as
  it happens, and closes once the keyboard is back. The Firmware card shows the same steps.
- The Firmware card no longer says an update is available while the keyboard hasn't been read
  yet (it compared the release with "no version"); it says it's reading the keyboard instead.

## v0.6.1 (2026-11-27)

- CIY X78 running SMK: **firmware updates** from the Device page, as on the SK620. New releases of
  [smk-ciy-x78](https://github.com/clawntl/smk-ciy-x78) are offered; OpenPeriph switches the
  keyboard to its update mode, checks its bootloader is the known one (before erasing anything),
  writes, reads back and checks, and then asks you to unplug and replug the keyboard. "More
  options" can also flash a `.hex` build of your own.
- Keyboards running SMK are labelled as SMK keyboards, not QMK ones.

## v0.6.0 (2026-11-27)

- CIY X78 running [SMK](https://github.com/clawntl/smk-ciy-x78) firmware (0.2.0 or newer): shown
  as **CIY X78 (SMK)** with the keymap (four layers) and lighting pages, through VIA. Its
  definition is bundled. VIA messages can now go over a feature report, for firmware like SMK
  that has no endpoint for QMK's raw HID interface.
- CIY X78: the keyboard running SMK is no longer also listed as the CIY firmware one.

## v0.5.3 (2026-11-27)

- CIY X78: Any colour now lights every LED (some stayed dark in v0.5.2).

## v0.5.2 (2026-11-27)

- CIY X78: the Enter key is drawn as the ISO Enter it is (L-shaped, over two rows).
- CIY X78: every key with a Shift character shows it above the key's own one, as on the caps
  (UK layout: ¬ ! " £ $ % ^ & * ( ) _ + { } : @ ~ | < > ?).
- CIY X78: **Any colour** on the Lighting page: the whole keyboard in any colour (colour picker,
  hex box, presets, brightness). Stored in the keyboard's colour group M5; M1–M4 aren't touched.
- Attack Shark R5 ULTRA: with only the receiver plugged in, the mouse is shown only while it's
  switched on and awake (OpenPeriph asks it for its battery level to check).

## v0.5.1 (2026-11-27)

- Windows installer (`openperiph-setup-x64.exe`): installs for your user, with a Start menu entry
  and an uninstaller; installed copies update through it. The portable `openperiph.exe` stays.
- New app icon, the same in the taskbar, the Start menu, the Linux menu and the app's top bar.
- The Device page opens with an "About this device" card: the picture, name and a few facts as
  tiles. The Picture section is gone.

## v0.5.0 (2026-11-27)

- Attack Shark R5 ULTRA: **Hunting Shark competitive mode** on the Performance page (runs the
  sensor at full performance; uses more battery). Hidden if the mouse's firmware doesn't have it.

## v0.4.0 (2026-11-27)

- New look: a neutral navy-grey theme with pale green buttons, the Inter typeface, smaller and
  tidier controls, and line icons.
- A tab for each plugged-in device along the top, and a Home page with a card for each one.
- Each device has its own navigation (Keymap, Lighting, Macros, Performance, Device) with a
  picture of it: drawn from its real key layout (in its current lighting colour for QMK
  keyboards), product photos of the SK620, X78 and R5 ULTRA, or a photo of your own (Device page → Picture).
- Appearance (About page): plain, faint smoke, or a picture of your own behind the panels.
- Firmware updates: asks whether to update when newer SK620 firmware is out, with the release
  notes. The Device page shows one status line (installed → latest) and one Update button; the
  rest is under More options. Readable progress, shown on every page while updating.
- OpenPeriph asks whether to update itself when a new version is out.
- Colour picker for QMK lighting: a hue × saturation area, a hex box and presets. Effects that
  make their own colours say so and offer Solid colour.
- Only plugged-in devices are shown; About lists every supported device.
- British spelling in labels.
- Documentation split into pages per device (`docs/`).

## v0.2.0 (2026-11-26)

- Firmware updates for the SK620 from GitHub, keeping your keymap, macros and lighting.
- OpenPeriph updates itself from GitHub releases (Windows, Linux, Arch package).
- Arch Linux / CachyOS package.

## v0.1.0 (2026-11-20)

- QMK/VIA keyboards: keymap, macros, lighting, backups. Linux support. CIY X78 and Attack Shark
  R5 ULTRA.
