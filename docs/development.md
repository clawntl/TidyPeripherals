# Development

TidyPeripherals is written in Rust with [egui](https://github.com/emilk/egui).

## Building

You need the Rust toolchain. On Windows with the GNU toolchain, you also need MinGW's
`dlltool`/`as` on `PATH`.

```
cargo build --release
cargo test
target\release\tidyperipherals.exe      # Windows
./target/release/tidyperipherals         # Linux
```

Options:

- `--tray` starts without the window if the icon next to the clock is switched on. **Start with Windows** uses it.
- `--demo` adds a simulated SK620 and two simulated monitors, so you can try their pages without them.
- `--look light|dark` for this run only, `--no-update-check`.
- `--releases <address>`, in debug builds only, looks for updates at a pretend GitHub: a server that has
  `/repos/clawntl/TidyPeripherals/releases?per_page=100`. With `--screenshot`, it shows the question about an update.
- `--screenshot <file.png> --page <page>` draws the window, saves a picture and exits. Pages: `home`,
  `keys`, `keys-none` (no key chosen), `lighting`, `colour`, `macros`, `settings`, `mouse`, `mouse-device`, `x78`, `x78-lighting`,
  `x78-any`, `about`, `fw-update`, `fw-replug`, `app-update`, `flashing`, `monitor`, `monitor-colour`,
  `monitor-motion`, `monitor-elmb`, `monitor-sync`, `monitor-overlays`, `monitor-care`, `monitor-windows`,
  `monitor-setup`, `monitor-device`, `monitor-hdr`, `monitor-silent`. `--small` draws the smallest window. `--click X,Y` (repeatable)
  clicks first, and at once: on a monitor's page, put some clicks on an empty spot before the real one, or its values
  are not read yet. `--find TEXT` looks for a key, `--after SECONDS` waits longer. Nothing is saved, and the
  Apply button sends nothing. **QMK pages do write to a keyboard:** only click on them with the simulated one.
  A picture never
  reaches a real monitor. `--monitor NAME` shows another of the simulated monitors in `src/monitor/samples.rs`, for
  example `--monitor PG32UCDM`; `va27` is one with standard settings only. The pictures in `docs/images` are made this way.

Code is formatted with `cargo fmt` (see `rustfmt.toml`).

The app icon (`assets/icons/`, `packaging/linux/tidyperipherals.svg`) is drawn by
`python3 tools/make_icons.py`. On Windows, `build.rs` puts it into `tidyperipherals.exe`.

The installer and the packages are made by tidy-kit's `tidy-pack` from `tidy.toml`.

## Layout of the code

| Path | What |
| --- | --- |
| `src/app.rs` | The window's state, looking for devices, what comes back from them |
| `src/app/` | The pages: `shell.rs` (list at the left, status bar, Settings), `home.rs` (devices, and the frame of a device's page), `keys.rs`, `lighting.rs`, `mouse.rs`, `macros.rs`, `device.rs` (Device tab and questions), `qmk.rs` (connection, firmware and backups of QMK keyboards), `display.rs` and `display/` (monitors), `tray.rs` (the icon next to the clock and its menu; what a monitor has there is in `display/quick.rs`) |
| `src/art.rs`, `src/backdrop.rs` | Drawings of devices and the colours of their lights, those of monitors in `src/art/monitor.rs`; the background |
| `src/look.rs` | Small controls tidy-ui does not have, drawn with its theme |
| `src/settings.rs`, `src/store.rs` | The app's settings; what is kept for each device |
| `src/drivers/` | One driver per device type |
| `src/qmk/` | VIA protocol, definitions, keycodes, macros, firmware updates |
| `src/ddc/` | DDC/CI: finding monitors, packets, EDIDs, capabilities strings |
| `src/monitor/` | Settings of monitors, the thread that reads and changes them, simulated monitors |
| `src/hid.rs` | HID on Windows and Linux (hidraw) |
| `src/net.rs` | Keyboard firmware from GitHub |
| `definitions/` | Bundled VIA definitions |
| `tidy.toml`, `packaging/` | What goes into the installer and the packages; icon and udev rules |

### The look: tidy-kit

[tidy-kit](https://github.com/clawntl/tidy-kit) is shared by all our apps, so that they look and work alike:
`tidy-ui` has the theme and the controls, `tidy-app` the window and the pictures, `tidy-store` the
settings file, `tidy-tray` the icon next to the clock, `tidy-update-ui` the updates. No colours, fonts or sizes in the pages: a test in `main.rs`
checks it. `cargo update -p tidy-ui` takes the newest kit from its `main`.

What is sunk holds a value or a choice, what is raised is there to press. Blue is for the chosen one and the
main action, green only for dots.

## Adding a device

A QMK keyboard with VIA needs no code. Add its VIA definition to `definitions/` and to `BUNDLED`
in `src/qmk/definition.rs`.

Any other device is a driver implementing the `Driver` trait in `src/device.rs`. The keyboard and
mouse parts have empty defaults, so a driver only implements what its hardware has. See
`src/drivers/ciy_x78` (keyboard) and `src/drivers/attack_shark_r5` (mouse), then add the driver to
`src/drivers/mod.rs`. Add its USB ids to `packaging/linux/60-tidyperipherals.rules`, and write down its
protocol in `docs/protocols/`.

### A setting of a monitor

A setting is one line of data, a `Feature` in `src/monitor/standard.rs` or, for ASUS, in `src/monitor/asus/`:

```rust
Feature::choice("shadows", "Shadow Boost", 0xE5, SHADOWS).level().hint("Brightens what is dark"),
```

1. Write down the code, its values and where you know them from in `docs/protocols/asus-monitors.md`.
2. Add the `Feature`. `.part(mask)` is for a code that several settings share, `.after(…)` names the codes that
   change along with it, `.mode()` is for a change that can make the monitor vanish for a moment.
3. Known from one source only? Then `.one_source()`. It gets a **Try it** button, and cannot be changed before the person
   has said that it worked.
4. Put its id on a card in `CARDS` in `src/app/display.rs`. A test fails if a setting is on no card or on two.
5. Add what locks it to `locks()` of its line.
6. Add the capabilities string of a monitor that has it to `src/monitor/samples.rs`. The tests then try every value on
   it, and check that nothing else changes.

Rules that hold everywhere: never write a code that the monitor does not list, or one whose meaning is not known.
**Do not find out by trying values.** Watch for changes on the Device page reads while the monitor's own menu is
used, and shows what a setting did.

`cargo test live_monitors -- --ignored --nocapture` reads the real monitors and writes nothing.

To regenerate the QMK keycode table from a QMK checkout:
`python3 tools/gen_qmk_keycodes.py /path/to/qmk_firmware > src/qmk/keycodes_table.rs`.

## Releasing

GitHub Actions tests and builds every push and pull request for Windows and Linux, with the installer and
the packages.

To release:

1. Write what changed under **Unreleased** in [CHANGELOG.md](../CHANGELOG.md). This becomes the
   release notes.
2. On GitHub, open **Actions → Build → Run workflow** and pick what kind of release it is.

The workflow raises the version, builds everything and publishes the release. Installed copies of
TidyPeripherals offer the update when they start, or within 6 hours. Ordinary pushes are only built, never released.

## Credits

- The device photos in `assets/devices/` are the makers' product photos (Attack Shark, CIY,
  Cooler Master) with the backgrounds removed. The CIY photo shows the X77 (French layout).
- The QMK/VIA support follows QMK's own source. The device protocols credit their sources in
  `docs/protocols/`.
- The monitor support has parts from AsusDisplay and display-toolkit (both MIT), see
  [third-party.md](third-party.md).
