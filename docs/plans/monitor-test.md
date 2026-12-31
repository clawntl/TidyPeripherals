# The owner's test: XG27ACSR under Windows

One session, from harmless to disruptive. Tick a box when it is right. If not, leave it empty and write on the **Note**
line what happened instead. **If group 1 fails, stop there:** everything else rests on it.

TidyPeripherals has only read this monitor so far. The first change it makes is yours, in group 2.

What every change should do: the monitor follows within a second, the app shows the new value and keeps showing it,
and nothing else changes unless the list says so.

## Result, 29 December 2026

The owner tried a part of this list and stopped there: "All I've tried seems to work". Which points those were is not
written down, so no box is ticked and no setting became "confirmed" by it.

- The report has all 47 values as they were before the work, except the hours used (2 instead of 1).
- One fault: the drawing of the buttons had the wrong order and only three of the five. Corrected after a photo.

## Before

- [ ] AsusDisplay, display-toolkit's probe and any other monitor program are closed. An installed TidyPeripherals too.
- [ ] `target\release\tidyperipherals.exe` is started from the project folder.
- [ ] **Device → Copy report**, pasted into a file `report-before.txt`. It has every value to go back to.
- [ ] You know where **All Reset** is in the monitor's own menu, in case you want everything back at once.
- [ ] HDR is off in Windows.

## 1. Connection

- [ ] The XG27ACSR is in the list at the left and on **Devices**, once.
- [ ] Its values are the same as in the monitor's own menu. Look at a few on Picture, Colour, Motion and Setup.
- [ ] Device: firmware `MCM102`, connection DisplayPort, hours plausible.
- [ ] The pages of your keyboards and mouse are as before.
- [ ] Monitor switched off with its button: it goes from the list or says that it does not answer. The app stays quick.
- [ ] Monitor switched on again: it comes back by itself, with the right values.
- [ ] Brightness changed in the monitor's menu, then back to the app's window: the app shows the new value.
- [ ] A second monitor, if you have one: both are there, and each page has its own values.

Note:

**If something is wrong here, stop and send this.**

## 2. Plain settings

- [ ] Brightness, dragged slowly and fast: the monitor follows, without jumping back at the end.
- [ ] Contrast.
- [ ] Sharpness (VividPixel): goes in steps of 10, the same as in the menu.
- [ ] Volume and Mute, with something in the earphone jack.

Note:

## 3. Picture and Colour

Picture:

- [ ] Every picture mode: Cinema, Scenery, sRGB, User, Racing, RTS/RPG, FPS, MOBA, Night Vision. The monitor shows the
      same name.
- [ ] After each change the page shows that mode's own values.
- [ ] In sRGB: contrast and the Colour page are locked, with the reason. In MOBA: saturation, single colours, sharpness.
      Is it the same in the monitor's menu?
- [ ] Back in User: colour space, gains, gamma, saturation, blue light and Shadow Boost are as they were.
- [ ] Shadow Boost: Off, 1, 2, 3, Dynamic.
- [ ] Dynamic contrast (ASCR), on and off. While it is on, ELMB says that it is in the way.
- [ ] Smart Pixel: Off, 1, 2, 3.
- [ ] Blue light filter: Off, 1 to 4. At 4 the brightness is locked, below it is not. Off again: brightness as before.

Colour:

- [ ] Colour space: Wide, sRGB, DCI-P3. The picture mode stays.
- [ ] Colour temperature: some from 4000K to 10000K. Red, green and blue are locked. With User they come back as they were.
- [ ] Red, Green, Blue.
- [ ] Gamma: 1.8, 2.0, 2.2, 2.4, 2.6.
- [ ] Saturation.
- [ ] Single colours: each of the six moves the colour it names, and no other.

Note:

## 4. Overlays

- [ ] Crosshair: each picture gives the crosshair it shows, and Off takes it away. The last three adapt to the picture.
- [ ] Frame rate: Number, Bars, Off.
- [ ] Timer: 30, 40, 50, 60, 90 minutes, Off.
- [ ] Move them: up, down, left and right go the right way, one step for each press.
- [ ] Sniper, on and off.
- [ ] Alignment lines, on and off.

Note:

## 5. Motion

- [ ] Overdrive: some values, then back to where it was.
- [ ] **Off:** variable refresh rate goes off. The picture may vanish for a moment; the page stays open and settles.
- [ ] **Variable rate:** on again.
- [ ] **ELMB:** the app turns variable refresh rate off first, then ELMB on. The monitor's menu says so too.
- [ ] Clarity level 1 to 5: the menu shows the same number.
- [ ] While ELMB is on, these are locked in the app: variable refresh rate is off, brightness, overdrive, blue light,
      dynamic contrast, HDR mode, sniper. The same ones in the monitor's menu? Which are not?
- [ ] **Show** on a locked row goes to what is in the way.
- [ ] Back to **Variable rate** in one click.
- [ ] ELMB again: it comes back with the clarity level you used last.
- [ ] With a refresh rate of 60 Hz in Windows, ELMB: the app gives up after some seconds, says why and puts variable
      refresh rate back.
- [ ] Blue light filter on, then ELMB: the app says what is in the way and offers to turn it off.
- [ ] **ELMB Sync**, with variable refresh rate on: the button opens the monitor's menu. Turned on there, the app
      shows ELMB Sync as chosen after a few seconds. Turned off there, it shows Variable rate again.

Note:

## 6. Setup

- [ ] Power light, on and off.
- [ ] Find the input by itself, on and off.
- [ ] Power mode: Power saving and back to Performance. Which settings does it lock in the monitor's menu?
- [ ] Shortcut 1 and Shortcut 2: change one. The other stays, and the button does what the app says. Shortcut 1 is the
      button that the drawing says.
- [ ] Language: another one, and back.
- [ ] Closes after, See-through.
- [ ] On the screen: Open and Close. Its buttons: each arrow goes the right way, OK enters, Back goes back.
- [ ] The drawing of the back has the right connections.

Key locks, **last in this group**. First check, before using them: locking the buttons in the monitor's own menu and
holding the 5-way button down for 5 seconds unlocks them again.

- [ ] That works.
- [ ] Lock the power button: on, then off.
- [ ] Lock the other buttons: on, the buttons are dead, then off in the app.

Note:

## 7. HDR

Turn HDR on in Windows, on this monitor.

- [ ] The card **HDR** appears on Picture: Cinema, Gaming, Console work.
- [ ] Locked, with HDR as the reason: picture mode, Shadow Boost, brightness, contrast, blue light, dynamic contrast, all of
      Colour, ELMB, sniper, power mode. The same ones in the monitor's menu? Which are not?
- [ ] HDR off in Windows: the card goes, and all of them can be changed again with their old values.

Note:

## 8. Asks first

Each asks in a window. **Cancel** changes nothing: try that once.

- [ ] Input: another one (connected, if you can). It switches, and the monitor's buttons or its own search bring you
      back. The app finds the monitor again.
- [ ] Turn off: it goes off, and its button turns it on.
- [ ] Reset this mode: only the present picture mode goes back to how it came.
- [ ] Reset colours: only the colours do.
- [ ] Factory reset: **only if you want to.** Everything goes back, the monitor's menu included.

Note:

## 9. Try it

- [ ] The XG27ACSR should have none. If a **Try it** button is somewhere, write down where and do not press it.

Note:

## 10. Look

In light and dark, and once with the window as small as it goes:

- [ ] Picture, Colour, Motion, Overlays, Setup, Device: nothing is cut off, overlapping or hard to read.
- [ ] The drawings follow the sliders while you drag.
- [ ] Tab, the arrow keys and Enter reach everything, and you see where you are.

These can be read off the monitor while you are there. The app does not say where they are yet:

- Aspect control:
- How much the sniper enlarges:
- DisplayPort version:
- DSC:
- Power Sync:

Note:

## After

- [ ] **Device → Copy report** again, into `report-after.txt`.
- [ ] Send this file and both reports.

What differs between the reports and was not changed on purpose is a fault. The faults are fixed in one round, and what
worked is then marked as confirmed in `docs/protocols/asus-monitors.md`. Linux and every other ASUS monitor stay
marked as not tried on hardware.
