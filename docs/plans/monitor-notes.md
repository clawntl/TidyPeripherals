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
- `/etc/modules-load.d/tidyperipherals.conf` and `modprobe` are part of **Allow access**. The package loads the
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

## Phase 3: pages

- All of a monitor's settings are read as soon as it is connected, as with QMK keyboards, not when its page is
  opened. The open page is read again when it is opened and when the window is gone back to.
- A change to another input is asked about, except from another kind of input back to the kind this PC is on.
- A monitor with a change under way may be missing for 8 looks (12 seconds) before it counts as gone.
- **Watch for changes** and **Copy report** are in a card "Is a setting missing?" on the Device tab.
- `--small` draws the smallest window, and `--page monitor-silent` a monitor that does not answer.
- Pictures: keyboard and mouse pages are the same, pixel for pixel, as before, apart from the list at the left.

## Phase 4: study of DisplayWidget Center

- The result is `docs/protocols/asus-monitors.md`. The installer is an MSI; it was unpacked with 7-Zip and neither run
  nor installed. Zword is not on this computer, so the .NET program was read with a small bytecode reader written for
  it and REA's inspection. The native library was read with a disassembler and with Ghidra through REA.
- **ELMB Sync and the clarity position are not in ASUS's app.** So they stay in the monitor's menu, and nothing about
  them becomes "one source".
- `EE` with a maximum of 1 is a switch, above that a level. The app trusts the maximum over the listed values.
- A small line of esports monitors ("Ace") has its own picture modes and aspect control (`D3`). The plan did not know
  it. No capabilities string of one is known, so what is special to it is shown as "one source".
- The app gives blue light only to Racing on gaming monitors, but the XG27ACSR has it in User. What the monitor
  answers goes before the app's table.

## Phase 5: the XG27ACSR's settings

- `src/monitor/asus.rs` has the settings, `src/monitor/frames.rs` the steps between off, VRR and ELMB.
- The gains are locked unless the colour temperature is User, as the plan's table says. The monitor does not say so
  itself.
- If ELMB stays greyed out after VRR was turned off, TidyPeripherals waits up to 12 seconds, puts VRR back and says that it
  needs more than 85 Hz. The reason is from the manual; the monitor does not give one.
- While ELMB Sync is on, TidyPeripherals does not touch VRR: nobody has tried what happens then.
- The firmware is the maximum of `FF`, written as in the menu: `MCM102`.
- The monitor lists none of the values that mean "nothing" for its two shortcut buttons, so that is not offered.

## Phase 6: pages and drawings

- The four ways to show frames are cards. ELMB with something in the way says what it is and offers to turn that off;
  ELMB Sync says where it is in the monitor's menu and opens the menu.
- **Show** goes to the setting that is in the way and marks it until the next click.
- The frame timeline does not move. It says the same standing still.
- "In the monitor's menu" gives a path only for the three that the plan knows. For aspect control, the sniper's zoom,
  the DisplayPort version, DSC and Power Sync it does not say where they are.
- `--page monitor-elmb`, `monitor-sync` and `monitor-hdr` show the simulated monitor in that state.
- Pictures (`--screenshot`) now always have the plain background, whatever the person has chosen for the app.
- Three hints are shorter than planned, because they were cut off at 1040 x 680.

## Phase 7: the other lines

- **Try it:** the worker changes the setting once, reads it back and keeps the old value. The person then says whether
  the monitor did it. "Yes, keep" is remembered for the model; "Put it back" writes the old value.
- **Three tables, not two.** The XG27UQ's own report shows a third, oldest one, with the crosshair on `EC`, where all
  others reset a picture mode. It is told apart by what it lists.
- The PG49WCD lists codes like the XG27UQ, but nobody has read one. It gets the oldest table by the same test. Its
  `EF` was never read: if it does answer like a newer monitor, it gets that table's settings instead.
- **Smart Pixel** was described wrongly in phase 5: it sharpens, it does not save power.
- The esports models ("Ace") keep to the standard settings. They have their own meanings for some codes, and no
  capabilities string of one is public.
- No string of a monitor with table version 1 is known. Its settings are from the study only, with a made-up test.
- `--monitor NAME` shows one of the simulated monitors. Values nobody has read are made up; `samples.rs` says which.

- **OLED:** offered bit by bit, by what `FD` lists. The start of the pixel cleaning is the one bit that is not written
  back as it was read, see `asus-monitors.md`.
- **ELMB Sync** is only told apart on the XG27ACSR. On others something else may lock the blue light filter, so its card
  is not shown there.
- **Two inputs** are changed one setting at a time, not in ASUS's order of three writes. The picture modes of the two
  and which one is heard are left out: what the monitors list does not fit what the app does.
- Left out for want of facts: triple mode (`4B`), the position sensor (`21` to `2F`), aspect control on esports
  models (`D3`), colour weakness (`49`).
- The values of the PG34WCDM, PG32UCDM, XG27ACDNG and XG27ACDMS, and some of the PG32UCWM, are made up. The XG27AQDMES was
  added because all of its values are known.

- **Business and home** monitors keep to the standard settings. No capabilities string of one could be found in any
  source, and the plan says not to go further then. What ASUS's app does with them is in `asus-monitors.md`. Their
  Device page asks for a report. The same goes for the esports models.
- **ZenScreen** too: no string of one was found. So the battery, the power over USB-C, rotation and two screens are not
  offered, though it is known where ASUS's app reads them.
- `.github/ISSUE_TEMPLATE/monitor_report.yml` asks owners for a report. It also says which settings they tried and kept.
- **ProArt:** only two strings are known, and no value of any monitor. The simulated ones have made-up values, and the
  names PA279CV and PA32UC stand for "with a V" and "without": the strings themselves only say "ProArtDisplay".
- ProArt locks are only said where the app and the preset make them certain (HDR, sRGB, power saving). For the
  others the monitor has to say so itself.
- The hue of single colours (`9B` to `A0`) is offered where it is listed, as the plain number, also where the menu
  counts from -30 to +30.

## Phase 8: documents

- The owner's test is `monitor-test.md`. The XG27ACSR has no setting with **Try it**, so group 9 only checks that.
- NVIDIA's I2C option in `docs/linux.md` is AsusDisplay's advice and was not tried.
- The issue form uses the label "monitor". GitHub leaves it out until the repository has such a label.

## After the owner's test

- The result is at the top of `monitor-test.md`.
- The order of the buttons is known for the XG27ACSR only. For others the drawing has just the shortcut buttons.

## Open points

- **PG27UCWM with a smaller picture:** in its 24.5" and square modes it says "Dolby Vision" while HDR is off. TidyPeripherals
  then takes HDR for on and locks some settings that could be changed.

- **Linux was not tried.** There was no Linux computer. The code was checked with the compiler for Linux only.
  That includes the udev rule that loads `i2c-dev`.
- **Two monitors with the same picture on Windows** (mirrored): Windows does not say which handle belongs to
  which, so TidyPeripherals refuses and says why.
- **Linux without `/sys/class/drm` connectors** (NVIDIA's driver with `modeset=0`): monitors are not found.
- **Menu paths** of aspect control, sniper zoom, DisplayPort version, DSC and Power Sync on the XG27ACSR: the owner can
  read them off the monitor. They go into `MENU_ONLY` in `src/app/display.rs`.
