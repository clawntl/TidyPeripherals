# Linux

TidyPeripherals runs on x86-64 Linux with glibc 2.35 or newer, under X11 or Wayland.

## Arch Linux and CachyOS

Install the package from a [release](https://github.com/clawntl/TidyPeripherals/releases/latest),
after a full system upgrade:

```
sudo pacman -Syu
sudo pacman -U tidyperipherals-*-x86_64.pkg.tar.zst
```

The package installs `tidyperipherals`, a menu entry, and udev rules for every supported device
(including the SK620's bootloader), so nothing needs root. TidyPeripherals updates the package itself
when a new release comes out. Remove it with `sudo pacman -R tidyperipherals`.

## Debian and Ubuntu

Install the package from a release. It has the same menu entry and udev rules:

```
sudo apt install ./tidyperipherals_*_amd64.deb
```

## Other distributions

Unpack `tidyperipherals-…-linux-x64.tar.gz` from a release and run the program. If you keep it in a folder you
can write to, such as `~/.local/bin`, TidyPeripherals can update itself.

## Device access (udev)

Linux only lets root open HID devices until a udev rule allows it. When a device needs a rule,
TidyPeripherals shows **Allow access**. This adds a rule for that device to
`/etc/udev/rules.d/61-tidyperipherals-local.rules`, asking for your password through `pkexec`. Unplug
the device and plug it back in afterwards.

To do it by hand instead, add a line like this for each device, then run
`sudo udevadm control --reload && sudo udevadm trigger`:

```
KERNEL=="hidraw*", ATTRS{idVendor}=="feed", ATTRS{idProduct}=="0620", MODE="0660", TAG+="uaccess"
```

The USB ids are on each device's page under [devices](devices/).

## Monitors

Monitors are reached through the I2C lines of the graphics card, `/dev/i2c-N`. **This has not been tried on real
hardware yet**; a [report](https://github.com/clawntl/TidyPeripherals/issues/new?template=monitor_report.yml) is welcome.

Two things are needed. The packages bring both, and **Allow access** sets them up otherwise:

- The kernel module **`i2c-dev`**. The packages load it when the graphics card is found. Allow access writes
  `/etc/modules-load.d/tidyperipherals.conf` and loads it at once. By hand: `sudo modprobe i2c-dev`.
- A **udev rule** for the lines of graphics cards, and nothing else on I2C:

  ```
  SUBSYSTEM=="i2c-dev", KERNEL=="i2c-[0-9]*", ATTRS{class}=="0x03*", TAG+="uaccess"
  ```

If the monitor still does not answer:

- **NVIDIA's own driver:** some cards need its software I2C. AsusDisplay gives this line for
  `/etc/modprobe.d/nvidia-i2c.conf`, followed by a restart:

  ```
  options nvidia NVreg_RegistryDwords=RMUseSwI2c=0x01;RMI2cSpeed=100
  ```

  The driver also has to run with `modeset=1`, or monitors are not found.
- The kernel module `ddcci`, if you installed it, uses the same address. The line is then "in use".
- What applies to every system is under [monitors](devices/monitors.md#it-does-not-answer).

## File dialogs

Importing definitions, backups and pictures goes through the desktop's XDG portal. KDE, GNOME and
most desktops provide it (`xdg-desktop-portal`).
