# ASRock RGB

A small Windows app that controls the RGB lights on ASRock motherboards.

![The ASRock RGB window](assets/screenshot.png)

**[Download the installer](https://github.com/TotoBakods/Asrock_RGB/releases/latest/download/ASRock-RGB-Setup.exe)** or see [all releases](https://github.com/TotoBakods/Asrock_RGB/releases).

## Features

- Sets the effect, color and speed of each RGB header separately.
- 14 built-in effects: Off, Static, Breathing, Strobe, Spectrum Cycle, Random, Wave, Spring, Stack, Cram, Scan, Neon, Water and Rainbow.
- Settings are saved on the motherboard, which runs the effects itself. The lights keep working when the app is closed.
- Stays in the tray when you close the window, and can start with Windows.

## Requirements

- 64-bit Windows 10 or 11
- An ASRock motherboard with the Polychrome USB controller (USB ID `26CE:01A2`)

To check for the controller, open Device Manager, look at a device's Details > Hardware Ids, and find `VID_26CE&PID_01A2`.

## Install

Run `ASRock-RGB-Setup.exe`. It installs for your user only, so it does not need administrator rights.

The installer is not code-signed, so Windows SmartScreen may show a warning. Each release lists the file's SHA-256 so you can check your download.

## Troubleshooting

- **"Another RGB program is using the controller"**: close other RGB software, such as ASRock Polychrome Sync or OpenRGB, and try again.
- **"The RGB controller did not answer"**: try again. If that does not help, shut down, switch the power supply off for 30 seconds and start again.
- **"No ASRock Polychrome USB controller was found"**: the board has no supported controller.

## Build

You need [Rust](https://rustup.rs). The right version is installed automatically from `rust-toolchain.toml`.

```
cargo build --release
```

The app is then at `target\release\asrock-rgb.exe`. To build the installer into `dist`, run [Inno Setup](https://jrsoftware.org/isinfo.php) afterwards:

```
iscc installer.iss
```

Run the tests with `cargo test`. `cargo test -- --ignored` also runs the tests that need a real board. They change the lights for a moment and then restore them, so quit the app first.

## Credits

- The controller protocol comes from [OpenRGB](https://openrgb.org).
- The interface is made with [Slint](https://slint.dev).

This project is not affiliated with or endorsed by ASRock.

## License

[GPL-3.0](LICENSE)
