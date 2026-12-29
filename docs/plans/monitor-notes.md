# Monitor support: notes from the work

What differed from the plan, what was decided on the way, and what is still open.

## Differences from the plan

- The baseline at `a01fc29` is 43 tests passed and 4 ignored on Windows; the plan says 44. The missing one is
  most likely Linux only (`usbfs`).

## Phase 1: DDC/CI

- The one read of the XG27ACSR gave all 50 codes and the values of the plan's appendix, except brightness
  (63 instead of 60). It took about 9 seconds, the capabilities string included.
- When a monitor gives no capabilities string, no string from another source is put in its place, although
  AsusDisplay carries some: a code from such a string is not one that the monitor advertised.
- `/etc/modules-load.d/openperiph.conf` and `modprobe` are part of **Allow access**. The package loads the
  module with a udev rule on the graphics card.

## Phase 2: settings and worker

- `Shape::Action` holds the values that may be sent, because some codes take several (the menu keys, the
  overlay position).
- A mode change, a reset or an action is never overtaken: a slider moved before a mode change keeps its place,
  or its value would end up in the other mode.
- A code that the monitor did not list is read twice with another question in between, on both systems. The one
  in between has to give a different answer, or the check would show nothing.
- `0xFE` counts as locked when it is above the maximum, or on an ASUS level. 254 of 255 stays a value.
- With no capabilities string, only the ranges and mute can be changed. The picks are shown but not offered,
  because the monitor never said which values it takes.

## Open points

- **Linux was not tried.** There was no Linux computer. The code was checked with the compiler for Linux only.
  That includes the udev rule that loads `i2c-dev`.
- **Two monitors with the same picture on Windows** (mirrored): Windows does not say which handle belongs to
  which, so OpenPeriph refuses and says why.
- **Linux without `/sys/class/drm` connectors** (NVIDIA's driver with `modeset=0`): monitors are not found.
