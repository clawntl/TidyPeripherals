# TidyPeripherals

Settings for your keyboards, mice and monitors, without the vendor software. TidyPeripherals is a small app for
**Windows and Linux** that talks to devices directly, over USB or the video cable. You don't need an account, it
works offline, and nothing has to keep running in the background afterwards.

![The keymap editor](docs/images/keys.png)

## What it does

- **Remap keys** on every layer: other keys, shortcuts, media and mouse keys, layers, macros.
- **Lighting**: effects, colour (with a proper colour picker), speed and brightness.
- **Macros** that type text, press shortcuts and wait.
- **Mouse settings**: DPI stages, polling rate, lift-off distance, debounce, sleep.
- **Monitor settings**: brightness, input, volume and more on any monitor with DDC/CI. On ASUS monitors also picture
  modes, colour, blur reduction, overlays, and care for OLED panels.
- **Firmware updates** for keyboards that support them, keeping your settings.
- **Backups** of a keyboard's keymap, macros and lighting.
- **An icon next to the clock** on Windows, if you want one, with every connected device and its main options.
- **Updates itself** from GitHub releases.

Plug a device in and it shows up at the left and on the **Devices** page. Devices that aren't plugged in
stay out of the way; **Settings → Supported devices** lists everything the app knows.

| | |
| --- | --- |
| ![Home](docs/images/home.png) | ![Lighting with the colour picker](docs/images/colour.png) |
| ![Mouse settings](docs/images/mouse.png) | ![Firmware and device settings](docs/images/settings.png) |
| ![Picture settings of a monitor](docs/images/monitor.png) | ![Overlays of a monitor](docs/images/monitor-overlays.png) |

## Supported devices

| Device | What you can change | Details |
| --- | --- | --- |
| Any **QMK keyboard with VIA** | Keymap, macros, lighting, layout options, backups | [QMK and VIA keyboards](docs/devices/qmk-via.md) |
| **Cooler Master SK620** (running [our QMK firmware](https://github.com/clawntl/qmk-sk620)) | Everything above, plus firmware updates | [Cooler Master SK620](docs/devices/cooler-master-sk620.md) |
| **CIY X78** keyboard (UK ISO) | Keys on the normal and Fn layers, lighting | [CIY X78](docs/devices/ciy-x78.md) |
| **Attack Shark R5 ULTRA** mouse | DPI, polling, sensor, buttons, power | [Attack Shark R5 ULTRA](docs/devices/attack-shark-r5-ultra.md) |
| Any **monitor with DDC/CI** | Brightness, contrast, colour, input, volume | [Monitors](docs/devices/monitors.md) |
| **ASUS** gaming and ProArt monitors | Also picture modes, motion, overlays, panel care, buttons. New, and tried on few models so far | [Monitors](docs/devices/monitors.md#asus) |

## Download

Get the latest version from [Releases](https://github.com/clawntl/TidyPeripherals/releases/latest):

- **Windows:** `tidyperipherals-…-windows-x64-setup.exe` installs it with a Start menu entry and an
  uninstaller (no administrator rights needed). Or unpack `tidyperipherals-…-windows-x64.zip` and just
  run the program: it installs nothing.
- **Arch Linux and CachyOS:** download the `.pkg.tar.zst` file, then
  `sudo pacman -Syu && sudo pacman -U tidyperipherals-*-x86_64.pkg.tar.zst`.
- **Debian and Ubuntu:** download the `.deb` file, then `sudo apt install ./tidyperipherals_*_amd64.deb`.
- **Other Linux:** unpack `tidyperipherals-…-linux-x64.tar.gz` and run the program.

If you have version 0.6.6 or older from the Windows installer, run the new installer once yourself:
the old version can't start it. It updates your installation and keeps your settings.

On Linux, devices need a udev rule before you can use them without root. The Arch and Debian
packages install these rules. Otherwise, TidyPeripherals shows **Allow access** and adds the rule for you. See
[Linux](docs/linux.md). Monitors need one more rule and a kernel module, which come the same way.

## Updates

TidyPeripherals looks for a newer version when it starts and every 6 hours while it runs. It asks you once for each
version, and keeps a button for it at the bottom of the list at the left. On Windows, the icon next to the clock
says so too. Nothing is installed before you click: then the download is checked, installed, and the app starts
again. In **Settings → Updates** you can also get previews, go back to an older version, or switch the check off.

Keyboards with firmware updates (the SK620) are checked when you plug them in, and you're asked first.

## Look

The app looks and works like our other apps, [TidyCAN](https://github.com/clawntl/TidyCAN) and
[TidyLogic](https://github.com/clawntl/TidyLogic): it is built with
[tidy-kit](https://github.com/clawntl/tidy-kit). **Settings → General** has the theme (light, dark, or as
your desktop) and what's behind the panels: plain, or a picture of your own.

## More

- [Linux](docs/linux.md): installing, udev rules, the packages.
- [Development](docs/development.md): building, adding a device, releasing.
- [Protocols](docs/protocols/): how TidyPeripherals talks to each device, with sources.
- [Changelog](CHANGELOG.md).

## Licence

[AGPL-3.0](LICENSE). The monitor support has parts from two projects under the MIT licence, see
[third-party code](docs/third-party.md).

TidyPeripherals isn't affiliated with QMK, VIA, Cooler Master, CIY, Attack Shark or ASUS. It writes settings
to your devices' own memory: use it at your own risk.
