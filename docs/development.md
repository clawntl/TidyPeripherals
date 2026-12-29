# Development

OpenPeriph is written in Rust with [egui](https://github.com/emilk/egui).

## Building

You need the Rust toolchain. On Windows with the GNU toolchain, you also need MinGW's
`dlltool`/`as` on `PATH`.

```
cargo build --release
cargo test
target\release\openperiph.exe      # Windows
./target/release/openperiph         # Linux
```

Options:

- `--demo` adds a simulated SK620 and two simulated monitors, so you can try their pages without them.
- `--look light|dark` for this run only, `--no-update-check`.
- `--screenshot <file.png> --page <page>` draws the window, saves a picture and exits. Pages: `home`,
  `keys`, `lighting`, `colour`, `macros`, `settings`, `mouse`, `mouse-device`, `x78`, `x78-lighting`,
  `x78-any`, `about`, `fw-update`, `fw-replug`, `app-update`, `flashing`, `monitor`, `monitor-colour`,
  `monitor-motion`, `monitor-elmb`, `monitor-sync`, `monitor-overlays`, `monitor-setup`, `monitor-device`,
  `monitor-hdr`, `monitor-silent`. `--small` draws the smallest window. `--click X,Y` (repeatable)
  clicks first, `--find TEXT` looks for a key, `--after SECONDS` waits longer. Nothing is saved, and the
  Apply button sends nothing. **QMK pages do write to a keyboard:** only click on them with the simulated one.
  A picture never
  reaches a real monitor. The pictures in `docs/images` are made this way.

Code is formatted with `cargo fmt` (see `rustfmt.toml`).

The app icon (`assets/icons/`, `packaging/linux/openperiph.svg`) is drawn by
`python3 tools/make_icons.py`. On Windows, `build.rs` puts it into `openperiph.exe`.

The installer and the packages are made by tidy-kit's `tidy-pack` from `tidy.toml`.

## Layout of the code

| Path | What |
| --- | --- |
| `src/app.rs` | The window's state, looking for devices, what comes back from them |
| `src/app/` | The pages: `shell.rs` (list at the left, status bar, Settings), `home.rs` (devices, and the frame of a device's page), `keys.rs`, `lighting.rs`, `mouse.rs`, `macros.rs`, `device.rs` (Device tab and questions), `qmk.rs` (connection, firmware and backups of QMK keyboards) |
| `src/art.rs`, `src/backdrop.rs` | Drawings of devices and the colours of their lights; the background |
| `src/look.rs` | Small controls tidy-ui does not have, drawn with its theme |
| `src/settings.rs`, `src/store.rs` | The app's settings; what is kept for each device |
| `src/drivers/` | One driver per device type |
| `src/qmk/` | VIA protocol, definitions, keycodes, macros, firmware updates |
| `src/hid.rs` | HID on Windows and Linux (hidraw) |
| `src/net.rs` | Keyboard firmware from GitHub |
| `definitions/` | Bundled VIA definitions |
| `tidy.toml`, `packaging/` | What goes into the installer and the packages; icon and udev rules |

### The look: tidy-kit

[tidy-kit](https://github.com/clawntl/tidy-kit) is shared by all our apps, so that they look and work alike:
`tidy-ui` has the theme and the controls, `tidy-app` the window and the pictures, `tidy-store` the
settings file, `tidy-update-ui` the updates. No colours, fonts or sizes in the pages: a test in `main.rs`
checks it. `cargo update -p tidy-ui` takes the newest kit from its `main`.

What is sunk holds a value or a choice, what is raised is there to press. Blue is for the chosen one and the
main action, green only for dots.

## Adding a device

A QMK keyboard with VIA needs no code. Add its VIA definition to `definitions/` and to `BUNDLED`
in `src/qmk/definition.rs`.

Any other device is a driver implementing the `Driver` trait in `src/device.rs`. The keyboard and
mouse parts have empty defaults, so a driver only implements what its hardware has. See
`src/drivers/ciy_x78` (keyboard) and `src/drivers/attack_shark_r5` (mouse), then add the driver to
`src/drivers/mod.rs`. Add its USB ids to `packaging/linux/60-openperiph.rules`, and write down its
protocol in `docs/protocols/`.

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
OpenPeriph offer the update when they start. Ordinary pushes are only built, never released.

## Credits

- The device photos in `assets/devices/` are the makers' product photos (Attack Shark, CIY,
  Cooler Master) with the backgrounds removed. The CIY photo shows the X77 (French layout).
- The QMK/VIA support follows QMK's own source. The device protocols credit their sources in
  `docs/protocols/`.
