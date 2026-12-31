# Cooler Master SK620

The SK620 (UK ISO) can run QMK with the firmware from
[clawntl/qmk-sk620](https://github.com/clawntl/qmk-sk620). TidyPeripherals includes its VIA definition,
so everything on the [QMK and VIA keyboards](qmk-via.md) page works with no import.

![The SK620's Device tab](../images/settings.png)

## Firmware updates

When the SK620 is plugged in, TidyPeripherals compares the firmware version on the keyboard with the
newest [qmk-sk620 release](https://github.com/clawntl/qmk-sk620/releases). If a newer one exists,
TidyPeripherals asks whether to update. The keyboard's **Device** tab shows the same thing: the new version with
**What is new** and **Update**, or **Up to date**.

Updating takes about 20 seconds. TidyPeripherals:

1. saves your keymap, macros and lighting;
2. restarts the keyboard into its bootloader;
3. downloads the release and checks its SHA-256;
4. erases, writes and checks the firmware;
5. restarts the keyboard and puts your settings back.

Keys you never changed get the new firmware's defaults, so fixes to the default keymap still
reach you. Don't unplug the keyboard while it updates.

The **Device** tab also has **Check**, a switch to start from the defaults instead of keeping your settings,
and **Install another one**: a .bin file (a build of your own), or the latest release again.

## The first flash

The first time, Cooler Master's own firmware has to be replaced with the qmk-sk620 project's
`sk620_flash` tool. The chip is read-protected until it's erased with the SEL2 pads bridged. See
[qmk-sk620's flashing guide](https://github.com/clawntl/qmk-sk620/blob/main/docs/flashing.md).
After that, every update can be done from TidyPeripherals.

## On Linux

The udev rules of the Arch and Debian packages cover both the keyboard (FEED:0620) and its bootloader
(04D9:8010). Otherwise, TidyPeripherals asks for access the first time it needs each one. See
[Linux](../linux.md).

How it works: [protocols/cooler-master-sk620.md](../protocols/cooler-master-sk620.md).
