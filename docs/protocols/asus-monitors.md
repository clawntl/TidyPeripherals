# ASUS monitors over DDC/CI

What ASUS's monitors do with the maker's own DDC/CI codes, by product line. These are facts in our own words, gathered
to make TidyPeripherals work with the monitors. No code, text or picture of ASUS's is in here.

All codes are hexadecimal. `E9 low` and `E9 high` are the two bytes of one 16 bit value.

## Sources

| Short | Source |
|---|---|
| **App** | ASUS DisplayWidget Center 1.5.4.2, read without installing or running it |
| **Ref** | ASUS's published [asus-display-control](https://github.com/ASUS-Display/asus-display-control) (Apache-2.0): its command line reference and its library |
| **AD** | [AsusDisplay](https://github.com/KharalDipendra/AsusDisplay) (MIT) |
| **DT** | [display-toolkit](https://github.com/feffelicious/display-toolkit) (MIT), tried on real ROG monitors |
| **Own** | The owner's XG27ACSR, 29 December 2026 |

| Status | Means |
|---|---|
| Confirmed | Written and read back on a real monitor, or seen to follow its menu |
| Two sources | ASUS's own code, plus ASUS's reference or a reading from a real monitor |
| One source | Anything less. TidyPeripherals shows the value and offers **Try it** |
| Unknown | Only in the report, never written |

A setting that a monitor does not list in its capabilities string is never offered, whatever a table here says.

### Files that were read

| File | Version | SHA-256 |
|---|---|---|
| `DisplayWidgetCenter.zip` | 1.5.4.2 | `9093D7EAC130163996CF68BCFC22F6740171AF0DE12CFF11FCEEACC08F175799` |
| `DisplayWidgetCenterSetup.msi`, signed by ASUSTeK, valid | 1.5.4.2 | `3498E22E9296BCC2054728341505F527F0B2AD5C013BF4A1EC5106EADE2C1F1B` |
| `DisplayWidgetCenter.exe` (.NET) | 1.5.4.2 | `C0DFDE5B7B47A3BED68728EC499D2519B7EF8B1CBA3D08E9D48929488388305C` |
| `MonitorInfoCLR.dll` (size, connector and names only) | 1.0.16.0 | `DBC7C2A0FADD94B156F0D48529C12D7832E5D36736D949A0468124C15EA42D86` |
| `DisplayModeCapability_Gaming` | 1.0.0.0 | `287CFFE4E67AC7A7F7C806DD1E0890E00506504B3199B42398C8CB1188AA6DF2` |
| `DisplayModeCapability_Esport` | 1.0.0.0 | `DC04F1BBD3A9EC8249A4D7DC2F5424E696AAFF0EA5125EE2F0B53B2D4D44FD02` |
| `DisplayModeCapability_ProArt` | 1.0.0.0 | `E39152189B782AE426C00D9C0ABEB04C6C695801D5DA5A5CF3F10AF3F4F3C884` |
| `DisplayModeCapability_MainStream` | 1.0.0.0 | `EE843C40E6480A642A50733C7ED025D78CC59FED1AF6B6D4F0F493D586FACCCB` |
| `DisplayModeCapability_Portable` | 1.0.0.0 | `A972EFFF1C2FE7904E76BCC97C296A1D7AAC957C0E27CEFC968E88941A3DC322` |
| `AsusDisplayControlAPI.dll` from Ref (native) | commit `b991646` | `B26DA07894D7BCC2878A497F419C67956CD079287D6A5240BD34DC7FCB1E06E3` |

The .NET program was read from its bytecode; it is not obfuscated. In the native library the codes were read with a
disassembler, and 23 of the functions that write were read again with Ghidra. Both gave the same.

## Answers to the open questions

1. **ELMB Sync: not found.** The app has VRR (`FD` bit 0) and ELMB (`EE`) as two separate settings, and nothing for
   ELMB Sync or the clarity position. Neither does Ref. Both stay in the monitor's menu.
2. **`F0`, `5F`, `61`, `FA`: not found.** Neither the app nor Ref uses them for monitors. `FC` bits 8 and 9 are
   ambient brightness and ambient colour temperature on monitors that have them there instead of in `FD`; bits 7, 10
   and 11 are used by nothing that was read.
3. **`D3` is aspect control on monitors**, for the "Ace" models below that list it. Others have it in the menu only.
4. **`FD` bit 8** is frame rate boost on gaming monitors and uniformity compensation on ProArt.
5. **Lines:** by the start of the name, see below.
6. **Tables:** four settings move, see below. On the older table the app uses `EE` for power saving.
7. **Values and scaling:** in the tables of each line.
8. **Locks:** see "What locks what".
9. **Order and waits:** see "Order and waits".
10. **No capabilities string:** the app tries 20 times, keeps the last good string per monitor, and carries strings for
    the PG49WCD, PG34WCDM, PG32UCDM, XG27ACDNG and two for ProArt. They are the ones AsusDisplay has. TidyPeripherals does
    not use them in place of a missing one.
11. **Everything else the app offers:** ambient light (ProArt), position sensor, triple mode, six-axis hue, KVM
    inputs, all below.

## Telling monitors apart

An ASUS monitor answers `EF` with a current value of 1A, 55–58, 66–69, 77–7A, 88–8B, 99–9C, A0–A3, B1–B4, C2–C5, D3–D6,
E4–E7 or F5–F8. The app asks up to 60 times before it gives up (App, AD).

| Line | Names |
|---|---|
| Esports ("Ace") | XG259QNSR, PG259QWS, XG259QWPG, XG259QWPGE, XG259QDPG, XG259QDNS, XG248QSG, XG259QNGR, XG259QWS. Checked before the others |
| Gaming | VG, PG, XG |
| OLED gaming | Gaming with a `d` or `w` as the 7th character, or the OLED bits of `FD` |
| ProArt | PA, PQ. Newer models have a V in the name (PA279CV); the ones without it have a User 3 preset and other fallbacks |
| Business and home | VX, VP, VY, VZ, VU, VA, VT, BE, C1, C2 |
| ZenScreen | MB, MQ, MP |
| Not a monitor of these | names with `_d` (docks), GCD01, R1 (glasses), ALB (light bar) |

### Two tables

`EF` has the version of the table in the high byte of its **maximum**: 2 is the newer table.

| Setting | Newer | Older |
|---|---|---|
| Power saving | `E1` | `EE` |
| ASCR | `FD` bit 1 | `E1` |
| HDR mode | `E2` | `F8` |
| Overdrive shown as | 0 to the maximum | the value × 20 |
| ELMB | `EE` | none |

### The table before those

The XG27UQ was made for ASUS's earlier DisplayWidget. There `EF` is Shadow Boost, so it does not answer like a monitor
with a table. AsusDisplay worked it out on its branch `xg27uq-old-layout`, and the owner of an XG27UQ tried it
(its issue 11). TidyPeripherals takes a gaming monitor for one of these if `EF` can be read but is no vendor value, and `DC`
lists 11, 12 and 13, which no other table has.

| Code | Setting | Values | Status |
|---|---|---|---|
| `DC` | GameVisual | 3 Cinema, B Scenery, D sRGB, E User, 11 Racing, 12 RTS/RPG, 13 FPS, 14 MOBA, 23 Night Vision | Confirmed |
| `72` | Gamma, low byte | 50 1.8, 64 2.0, 78 2.2, 8C 2.4, 96 2.5, A0 2.6 | Two sources |
| `EC` | Crosshair. **Not the reset of a mode** | 0 off; dot 5 red, 6 green, 7 cyan; target 1 red, 2 green; cross 3 red, 4 green; more in 8 to B | Confirmed |
| `95`, `96` | Where the crosshair is, across and down | 0 to a maximum that changes with the crosshair. The largest is 52 more than it says for the two targets; TidyPeripherals keeps to what it says | Confirmed |
| `EE` | Timer | minutes: 0, 30, 40, 50, 60, 90 | Confirmed |
| `F6` | FPS counter | 0 off, 1 number, 2 bars | Confirmed |
| `97`, `98` | Where the timer and the counter are | 0 to maximum | Confirmed |
| `F0` | Blue light filter | 0–4 | One source |
| `EF` | Shadow Boost | 0–3, FF dynamic | One source |
| `E4` | ASCR | 0, 1 | One source |
| `E2` | Overdrive | 0–5 | One source |
| `EA` | Power light | 0, 1 | One source |
| `E9`, `EB`, `F3`, `F4` | Key lock, power key lock, dynamic dimming, USB hub | 0, 1 | One source, not offered |
| `E6`, `F2` | | | Unknown |

The owner said that everything works but the far edge of the crosshair. "One source" is what TidyPeripherals makes of the
settings that were not named one by one.

`EE` on the older table needs care: the PG49WCD and XG27UQ list `EE(00 1E 28 32 3C 5A)`, which is 0, 30, 40, 50, 60 and
90, so a timer and no power saving. TidyPeripherals offers `EE` as power saving only when it lists nothing but 0 and 1.

## Settings that all lines share

| Code | Setting | Values | Sources | Status |
|---|---|---|---|---|
| `04`, `08` | Factory reset, colour reset | 1 | App, Ref | Two sources |
| `10`, `12` | Brightness, contrast | 0 to maximum | App, Ref, DT | Confirmed |
| `16` `18` `1A` | Red, green, blue gain | 0–100 | App, Ref, Own | Two sources |
| `60` | Input | 01 VGA, 0F and 10 DisplayPort, 11 to 13 HDMI, 15 and 16 Thunderbolt, 1A and 1B USB-C, 1E and 1F SDI | App, Ref, DT | Confirmed |
| `62`, `8D` | Volume, mute | 0–100; 1 muted, 2 not | App, Ref, Own | Two sources |
| `8A` | Saturation | 0–100 | App, Ref, Own | Two sources |
| `CC` | Menu language | MCCS numbers | App, Ref | Two sources |
| `D6` | Power | 1 on, 5 off | MCCS, Own | Two sources |
| `E6` | Blue light filter | 0 to maximum | App, Ref, DT | Confirmed |
| `E9` | Menu timeout (low, seconds), transparency (high) | 0 to maximum of each byte | Ref, Own | Two sources |
| `EB` | Menu keys | 0 close, 1 open, 2 up, 3 down, 4 right, 5 left, 6 enter, 7 back. 8 input, 9 QuickFit, A and B the shortcut keys, C self-calibration: not sent by TidyPeripherals | App, Ref, DT | Confirmed for 0–7 |
| `EC` | Reset this picture mode | 1; `FF` all modes | App, Ref | Two sources |
| `EF`, `FF` | Table and vendor; firmware and panel | read only | App, AD, Own | Two sources |
| `FB` | Shortcut key 1 (high), 2 (low) | see each line | App, Ref, Own | Two sources |
| `FC` | bit 0 power light, 1 power key lock, 2 key lock, 3 mute, 4 input detection | switches | Ref, DT, Own | Confirmed |

The PG32UCDM lists its crosshairs without 0. TidyPeripherals offers "off" all the same, or one could not be switched off again.

In `FC`, 1 is on. Changing one bit reads the value first, changes that bit and writes the rest back.

Every value of `FE` (or a maximum of `FE`) means that the setting cannot be used right now. A maximum of 0 means the
same for a setting with levels.

## Gaming, newer table

| Code | Bits | Setting | Values | Sources | Status |
|---|---|---|---|---|---|
| `DC` | low | GameVisual | 1 Cinema, 2 Scenery, 3 sRGB, 4 User, 5 Racing, 6 RTS/RPG, 7 FPS, 8 MOBA, 9 Night Vision, A sRGB calibrated | App, Ref, DT, Own | Confirmed |
| `DC` | high | Colour space | 0 wide, 1 sRGB, 2 DCI-P3 | Ref, DT, Own | Confirmed |
| `14` | | Colour temperature | 3 4000K, 4 5000K, 5 6500K, 6 7500K, 7 8200K, 8 9300K, 9 10000K, B User. On VG: 5 Warm, 6 Normal, 8 Cool, B User | App, Ref, DT | Confirmed |
| `72` | high | Gamma | 50 1.8, 64 2.0, 78 2.2, 8C 2.4, A0 2.6. Some list two digits only | App, Ref, DT | Confirmed |
| `87` | | Sharpness, "VividPixel" on ROG | as is; × 10 when the maximum is 10 or less | App, Ref, Own | Two sources |
| `90` | | Hue | 0–100 | App, Ref | Two sources |
| `59`–`5E` | | Saturation of red, yellow, green, cyan, blue, magenta | 0–100; a maximum of 60 is −30 to +30 | App, Ref, Own | Two sources |
| `9B`–`A0` | | Hue of the same six | the same | App, Ref | Two sources |
| `D1` | | Smart Pixel: sharpens pictures of a lower resolution | 0 off, 1–3 | DT, Own | Confirmed |
| `E0` | | Overdrive | 0 to maximum; × 20 at 5, × 10 at 10 | App, Ref, Own | Two sources |
| `E1` | | Power saving | 0 performance, 1 power saving | App, Ref, Own | Two sources |
| `E2` | | HDR mode, while HDR is on | 0101 Cinema, 0102 Gaming, 0103 Console, 0104 DisplayHDR 400, 0108 DisplayHDR 500, 0109 DisplayHDR 600; Dolby Vision 0205 Bright, 0206 Dark, 0207 Gaming | App, DT | Two sources; 0101–0103 confirmed |
| `E3` | | Crosshair | 0 off, 7 and 8 dot, 9 and A target, B and C cross (blue, then green), D dot, E small, F large, adaptive. Older monitors: 1–6 | App, Ref, DT | Confirmed |
| `E4` | | Timer | 0 off, 1–5: 30, 40, 50, 60, 90 minutes | App, Ref, DT | Confirmed |
| `E5` | | Shadow Boost | 0 off, then levels. The highest is "dynamic" if 4 is listed | App, Ref, Own | Two sources |
| `E7` | | Display alignment | 0, 1 | App, Ref, Own | Two sources |
| `E8` | | Move the overlay | 1 up, 2 down, 3 right, 4 left, one step per write. Never answers | App, DT | Confirmed |
| `EA` | | FPS counter | 0 off, 1 number, 2 bars | App, Ref, DT | Confirmed |
| `EE` | | ELMB | maximum 1: a switch. Above that: 0 off, 1 to maximum the clarity level. The maximum counts, not the listed values | App, Ref, Own | Confirmed on the XG27ACSR |
| `ED` | high, low | Proximity sensor: minutes until the screen goes off, distance | distance 0 off, 1 to 120 cm, 2 to 90 cm, 3 to 60 cm, FF tailored (asks at the monitor) | App, Ref, DT | Confirmed |
| `F2` | low, high | Aura: effect, colour | effect 0 off, 1 Aura Sync, 2 rainbow, 3 colour cycle, 4 static, 5 breathing, 6 strobing. Colour 1 red, 2 green, 3 blue, 4 cyan, 5 magenta, 6 yellow | Ref, DT | Confirmed |
| `F3` | | KVM | 1 smart KVM, 2 the computer on USB-B, 3 on USB-C, 4 automatic. The app switches smart KVM off by writing 2 | App, AD | Two sources |
| `F4`–`F7` | | Several inputs at once | see below | App, Ref | Two sources |
| `FD` | bit 0 | VRR | switch | App, Ref, DT, Own | Confirmed |
| `FD` | bit 1 | ASCR | switch | App, Ref | Two sources |
| `FD` | bit 2 | Sniper | switch | App, Ref | Two sources |
| `FD` | bit 8 | Frame rate boost (dual mode) | switch; the screen goes dark and the resolution changes | App, Ref, DT | Confirmed |
| `FD` | bit 9, A | AI GameVisual, AI MOBA map helper | switches | Ref | One source |
| `4B` | | Triple mode | 0 to maximum, usually 2 | App, Ref | One source: what each value does is not said |
| `B3`, `C5` | | Rapid rendering | 0 off, 10 native, 11 FreeSync Premium Pro, 12 up to 240 Hz, 13 up to 120 Hz | Ref | One source |
| `49` | | Colour weakness | not known | App, Ref (name only) | Unknown |
| `21`–`2F` | | Position sensor: tilt and swivel, height, distance | read only | App, Ref | One source |

Shortcuts (`FB`): 0 none, 1 GamePlus, 2 GameVisual, 3 brightness, 4 mute, 5 Shadow Boost, 6 contrast, 7 input, 8 HDR,
9 blue light, A colour temperature, B volume, C KVM, D smart KVM, E frame rate boost, F pixel cleaning, 10 and 11
customised settings 1 and 2, 15 saturation (App, Ref, Own).

`D3` on the esports models: low byte the ratio (1 1:1, 2 3:2, 3 4:3, 4 5:4, 5 16:9, 6 16:10, 7 21:9, 8 32:9, 20 square
for 4:3 and 5:4 together, written as 3), high byte how it is filled (0 fill, 1 dot to dot, 2 equivalent, 21 27"
simulation, 22 24.5" simulation). Two-byte entries in the capabilities string are the ways to fill, one-byte entries the
ratios. The two simulations only go with 16:9, "equivalent" only with the other ratios. The app and the library agree,
but no capabilities string of such a monitor is known. **One source.** Other monitors have aspect control in their menu
without listing `D3`: display-toolkit found nothing readable on its PG32UCWM, and the XG27ACSR does not answer.

`GameVisual` on the esports models: 4, 12 and 13 are User 1 to 3, B, C and D are FPS 1 to 3, 8 MOBA, A sRGB.

The XG27ACSR has five buttons at its right edge, from the top: 5-way button, close, shortcut 1, shortcut 2, power (Own).
Only the two shortcuts can be given another function.

## Gaming, older table

As above, with these differences: power saving, ASCR and HDR mode as in "Two tables", overdrive × 20, crosshair styles
1–6 (dot, target and cross, red then green) unless 7 to C are listed, no VRR switch unless `FD` lists it.

## OLED

| Code | Bits | Setting | Values | Sources | Status |
|---|---|---|---|---|---|
| `45` | | Protection | 0 low, 1 middle, 2 high, 3 own choice. Only at 3 do the switches below matter one by one. Read `FD` and `F9` again half a second later | App, Ref | Two sources |
| `47` | | Sensitivity of the proximity sensor | read only for TidyPeripherals: display-toolkit saw a write reset it | App, Ref, DT | Confirmed |
| `C5` | | Anti-flicker | maximum 1: switch, else levels. The screen changes mode; 0 of 0 is locked | App, Ref, DT | Confirmed |
| `F8` | | Pixel cleaning reminder | 0 off, 2, 4, 8 hours | App, Ref, AD | Two sources |
| `F9` | | Screen move | 0 off, 1 light, 2 middle, 3 strong. All four if nothing is listed. Newer table only | App, Ref | Two sources |
| `FD` | bit 3 | Dim the screen when nothing moves | switch | App, Ref, DT | Confirmed |
| `FD` | bit 4 | Pixel cleaning | 1 starts it. About 6 minutes, screen dark | App, Ref, DT | Confirmed |
| `FD` | bit 5 | Dim logos | switch | App, Ref, DT | Confirmed |
| `FD` | bit 6 | Uniform brightness | switch | App, Ref, DT | Confirmed |
| `FD` | bit 7 | Target mode, "clear pixel" | switch | App, Ref | One source: two names for it |
| `FD` | bit B, C | Dim the taskbar, dim split-screen edges | switches | App, Ref, DT | Confirmed |
| `FD` | bit D, E | Outer dimming, whole-screen dimming | switches | App, Ref, DT | Confirmed |

**Bit 4 of `FD` is a command.** Some monitors do not take it back after the cleaning (AD). So TidyPeripherals sends it only
to start the cleaning. In every other change of `FD` it is 0, whatever was read. That is the one exception to "write the
rest back". For ten minutes after a start, nothing is written to `FD` at all.

From the menus of the PG32UCWM and PG27UCWM (DT): uniform brightness locks ELMB and the blue light filter. ELMB locks
VRR, uniform brightness, blue light, logo detection, HDR mode, sniper and showing two inputs, and it needs 120 Hz.
On the PG27UCWM `E2` read 0205 with HDR off, in its 24.5" and square modes.

`FD` bit 6 means overclocking, and bit B a second frame rate boost, only on ASUS's glasses and their dock.

## ProArt

| Code | Bits | Setting | Values | Sources | Status |
|---|---|---|---|---|---|
| `E3` | high | Preset | 1 Native, 5 sRGB, 8 Adobe RGB, 9 Rec.2020, A DCI-P3, B DICOM, E Rec.709, 16 User 1, 17 User 2, 1E User 3, 1F Display P3, 20 M Model P3. Written as preset × 100 + `FF` | App, Ref, AD | Two sources |
| `E3` | both | HDR presets | 0F00–0F02 PQ DCI, 1000–1002 PQ Rec.2020 (optimised, clip, basic), 11FF HLG BT.2100, 12FF HLG DCI, 1303 and 1304 Dolby Vision dark and bright, 1400–1402 HDR | App, AD | Two sources |
| `14` | | Colour temperature | 4 5000K, E 5500K, 5 6500K, 6 7500K, 8 9300K, F P3-Theater, 10 12000K, 11 M Model | App, AD | Two sources |
| `15` | | M Model colours | 0100 MacBook, 0101–0105 MacBook Pro M1–M5, 0200 iPhone, 0201–0203 iPhone 16–18, 0300 iPad | App, Ref | Two sources |
| `72` | high | Gamma | as gaming | App, Ref | Two sources |
| `87` | | Sharpness | × 10 at a maximum of 10 or less | App, Ref | Two sources |
| `90` | | Hue | 0–100 | App, Ref | Two sources |
| `6C` `6E` `70` | | Red, green, blue offset | 0–100 | App, Ref | Two sources |
| `6B` | | Black level of the backlight | 0 normal, 1 deep | App, Ref | Two sources |
| `F2` | | Black level of the signal | × 10 below a maximum of 100 | App, Ref | Two sources |
| `E0` | | Trace Free | × 20 at 5 | App, Ref | Two sources |
| `E1` | | Power saving | 0, 1 | App, Ref | Two sources |
| `E4` | | Input range | 0 automatic, 1 full, 2 16–235, 3 16–254, 4 SDI full | App, Ref | Two sources |
| `E5` | | Dynamic dimming | 0 off, then levels | App, Ref | Two sources |
| `F3` | high, low | USB input of computer 1 and 2 | 0 automatic, otherwise as `60`. Not both the same | App, Ref | Two sources |
| `F4`–`F8` | | Several inputs at once | see below | App, Ref | Two sources |
| `FD` | bit 0 | HDR preview | switch | App, Ref | Two sources |
| `FD` | bit 1 | Dolby Vision | switch | App, Ref | One source: only named in the app |
| `FD` | bit 2 | Preset lock | switch | App, Ref | One source: only named in the app |
| `FD` | bit 7 | Screen protection | switch | App, Ref | One source |
| `FD` | bit 8 | Uniformity compensation | switch | App, Ref | Two sources |
| `FD` | bit 9, A | Brightness, colour temperature follow the panel's sensor | switches | App, Ref | One source |
| `FD` | bit B, C | Brightness, colour temperature follow the room | switches. On some monitors `FC` bits 8 and 9 | App, Ref | Two sources in `FD`, one in `FC` |
| `0F` | | Who may use ASUS's dial | not offered | App, Ref | One source |
| `E7` | | QuickFit | listed values are not explained | AD | Unknown |
| `7A`–`81`, `79` | | Self-calibration | never offered | Ref | |

The two capabilities strings that ASUS's app carries for ProArt list only the upper halves in `E3`. Not offered, because
the string and the tables do not agree: `F3` (listed as 01 02 03, which are no inputs), and `E5` where it is listed as
0503. `F8` (presets of two pictures), `15` and the ambient bits in `FC` are left out too: no string has them in a way
that says how.

`C0` counts minutes on the PA32QCV and hours on others (AD).

Shortcuts: 0 none, 1 User 1, 2 User 2, 3 brightness, 4 energy saving, 5 Motion Sync, 6 contrast, 7 input, 8 HDR, 9 blue
light, A colour temperature, B volume, C preset, E PIP/PBP, F User 3, 10 gamma (App, Ref).

## Business and home

| Code | Setting | Values | Sources | Status |
|---|---|---|---|---|
| `DC` | Splendid | 1 Theater, 2 Scenery, 3 sRGB, 4 Standard, 5 Game, 6 Night View, 7 Reading, 8 Darkroom, 9 User | App, Ref | Two sources |
| `14` | Colour temperature | 5 Warm, 6 Normal, 8 Cool, B User | App, AD | Two sources |
| `E0` | Trace Free | × 20 at 5 | App, Ref | Two sources |
| `E1` | Power saving | newer table; `EE` on the older one | App, Ref | Two sources |
| `ED` | Rest reminder | 0 off, 1–C: 5 to 60 minutes in steps of 5 | App, Ref | Two sources |
| `59` `5B` `5D` `5A` | Colour augmentation: red, green, blue, yellow | always × 10 | App, Ref | Two sources |
| `C5` or `B3` | Comfort rate | 0 off, 1 to maximum. The app looks for `C5` first | App, Ref | One source |

Shortcuts: 1 QuickFit, 2 Splendid, 3 brightness, 4 energy saving, 5 rest reminder, 6 contrast, 7 input, 9 blue light,
A colour temperature, B volume, C colour augmentation, D Nano-ion, E PIP/PBP (App, Ref).

No capabilities string of such a monitor was found in any source.

## ZenScreen

| Code | Setting | Values | Sources | Status |
|---|---|---|---|---|
| `DC` | Splendid | as business and home | App, Ref | Two sources |
| `14` | Colour temperature | as business and home | App, AD | Two sources |
| `D5` | Battery | percent, read only | App, Ref | Two sources |
| `D8`, `D9` | Power taken in, power given out over USB-C | the listed values; 0 none. The app picks the lowest listed one to give out less | App, Ref | One source: what the numbers stand for is not said |
| `F2` low | Two screens (MQ149CD) | 1 mirrored, 2 extended, 3 in turn, 4 USB-C 1 and 2, 5 USB-C 1 and HDMI, 6 USB-C 2 and HDMI | App, Ref | Two sources |

Shortcuts: 1 rotation, 2 Splendid, 3 brightness, 5 display settings, 6 contrast, 7 input, 9 blue light, A colour
temperature, B volume (App, Ref).

No capabilities string of such a monitor was found in any source.

## Several inputs at once (PIP and PBP)

| Code | Gaming | ProArt |
|---|---|---|
| `F4` | 0 off; a small picture at the 1 top right, 2 top left, 3 bottom right, 4 bottom left; side by side 5 equal, 6 left larger, 7 right larger | the same, and 8 four pictures, 9 three with the large one left, A three with the large one right |
| `F5` | inputs: low the main one, high the second | the same |
| `F6` | picture modes: low the main one, high the second | inputs of the third and fourth picture |
| `F7` | low size of the small picture, 1 small, 2 middle, 3 large; high which one is heard | the same |
| `F8` | pixel cleaning reminder on OLED | presets: low the main one, high the second |

While `F4` is 0, `F5` to `F7` read 0 of 0 on the PG27UCWM (DT), so they cannot be changed before. Some monitors list no
values for `F5`; then those of `60` count.

TidyPeripherals does not offer `F6` and the upper half of `F7`: the PG32UCWM lists 0000, 0100 and 0200 as the upper half
of `F6`, which are colour spaces in `DC` and not picture modes, and 0 to 4 for `F7`, whose meaning is not known.

`F4` is offered up to its maximum: 5 has only the equal split, 6 one of the others, 7 and up both.

## What locks what

Besides what a register says by itself (`FE`, or a maximum of 0):

| While this is on | The app leaves only |
|---|---|
| Power saving, gaming | Brightness, sharpness (esports: brightness, contrast) |
| Power saving, ProArt | Everything but blue light, gamma, Shadow Boost, ASCR, dynamic dimming and six-axis saturation |
| Power saving, business and home | Brightness, sharpness |
| HDR, gaming and business and home | Nothing |
| HDR, ProArt | Rotation; and by preset: sharpness, gains, input range, black levels, with brightness except in PQ and Dolby Vision |

Picture modes that lock something beyond that:

| Line | Mode | Cannot be changed |
|---|---|---|
| Gaming | sRGB, sRGB calibrated | Everything but brightness, overdrive and sharpness |
| Gaming | MOBA | Saturation, hue, Shadow Boost, sharpness, blue light, six-axis |
| Gaming | Night Vision | Saturation, hue, blue light, six-axis |
| Gaming | Cinema, Scenery, User, RTS/RPG, FPS | Blue light (Racing has it). The XG27ACSR allows it in User, so the monitor's own answer goes first |
| Esports | MOBA, sRGB | MOBA: Shadow Boost, saturation, VividPixel, six-axis. sRGB: all but brightness, sharpness and aspect |
| ProArt | sRGB | Everything but brightness, contrast, Trace Free, sharpness, input range and black levels |
| ProArt | Adobe RGB, DICOM, User | Gamma, blue light; also colour temperature in Adobe RGB and User |
| ProArt | Native, Rec.2020, DCI-P3, Rec.709, Display P3 | Blue light (Native has it) |
| Business and home | sRGB | Everything but Trace Free, sharpness and blue light |
| Business and home | Reading | Contrast, saturation, colour temperature, gains, gamma, ASCR |
| Business and home | Darkroom | Hue |
| ZenScreen | sRGB | Everything but brightness, Trace Free and sharpness |
| ZenScreen | Night View, Reading | Night View: sharpness. Reading: gamma |

ProArt monitors never offer Shadow Boost, ASCR and six-axis saturation this way.

From the XG27ACSR's manual and the owner's readings: ELMB needs VRR off and more than 85 Hz, and locks brightness,
overdrive, blue light, ASCR, HDR mode and sniper; ELMB Sync needs VRR on and locks the same, sniper apart.

## Order and waits

- 20 ms before every question and every write. 50 ms between two tries; 3 tries, or 10 when a page opens.
- After a slider was let go, the value is read back and written once more if it differs.
- HLG presets on ProArt (11FF, 12FF): first the preset with a low byte of 00, 100 ms later the full value.
- sRGB on gaming monitors that list `DC` A: write A instead of 3. When the app keeps the brightness over the change, it
  waits 100 ms before and after.
- `DC` on gaming monitors: each GameVisual mode has its own colour space (Own: the owner's sRGB in User was wide after
  another mode and back, with the last mode's high byte sent along). So the high byte to send is the one last seen in
  the mode that is chosen, and it is read again afterwards.
- Mode reset: 250 ms, then all settings of the mode are read again.
- HDR switched on or off in Windows: 1.5 s before the first reading, repeated up to 3 times until the preset is an HDR
  one.
- Several inputs on gaming: `F5`, 500 ms, `F6`, 1 s, `F4`. On ProArt: `F5`, 500 ms, `F6` for three or four pictures,
  500 ms, `F8`, 500 ms, `F7`, 1 s, `F4`. Each is read back, with up to 3 tries.
- KVM on ProArt: read back after 300 ms, up to 3 tries.
- Shortcut keys: read back, and once more after 500 ms.
- `FD` and `FC`: read, change one bit, write. If the read fails, nothing is written.
- Aura Sync is left through "off" (DT). Leaving HDR ends in Racing on ROG monitors (DT).
