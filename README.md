# Audio Caffein

Tiny system tray utility for Windows, macOS, and Linux that prevents Bluetooth speakers from powering off when no audio is playing.

Many Bluetooth speakers turn themselves off after 5 to 30 minutes of silence, and some ignore pure zero-sample streams. Audio Caffein sleeps between intervals at near-zero CPU, then opens the active OS default output device, plays a 200 ms low-frequency sine pulse at -60 dB with smooth fade-in and fade-out, and closes the stream right away.

<p>
  <img src="media/tray-menu.webp" alt="Audio Caffein system tray menu" width="360">
  <img src="media/20261211_151815.webp" alt="Eggel Bluetooth speaker kept awake by Audio Caffein" width="320">
</p>
<p>
  <img src="media/resource-usage.webp" alt="Audio Caffein Task Manager resource usage (3.9 MB RAM, 0.1% CPU)" width="684">
</p>

## Features

- Targets whichever output device is currently active in the OS
- Native tray icon and menu with Pause/Resume, Ping Now, and Test Sound (Audible)
- Selectable intervals (`30s`, `60s`, `2m`, `5m`, `10m`) and signal levels (`-60 dB`, `-48 dB`, `-36 dB`)
- Single binary with no external runtime or image files

## Download

Download prebuilt binaries for Windows, macOS (Apple Silicon and Intel), and Linux from the [GitHub Releases](https://github.com/animemoeus/audio-caffein/releases) page.

> [!NOTE]
> Currently tested on Windows only. macOS and Linux builds have not been tested yet.

## Build from source

Requires [Rust](https://rustup.rs/) 1.92 or newer.

### Windows and macOS

```sh
cargo build --release
```

Binary output:
- Windows: `target\release\audio-caffein.exe`
- macOS: `target/release/audio-caffein`

### Linux

Install ALSA headers and `pkg-config` first (the tray backend uses pure-Rust KSNI D-Bus, so GTK3 is not needed):

```sh
sudo apt update
sudo apt install -y libasound2-dev pkg-config
cargo build --release
```

Binary output: `target/release/audio-caffein`

## Configuration

Settings are saved automatically when changed from the tray menu:

- Windows: `%APPDATA%\audio-caffein\config.ini`
- macOS: `~/Library/Application Support/audio-caffein/config.ini`
- Linux: `$XDG_CONFIG_HOME/audio-caffein/config.ini` or `~/.config/audio-caffein/config.ini`

Advanced options (`freq_hz` between `20` and `200`, `duration_ms` between `50` and `1000`) can also be edited directly in `config.ini`.

## Autostart

- **Windows**: Press `Win + R`, run `shell:startup`, and place a shortcut to `audio-caffein.exe` in that folder.
- **macOS**: Add `audio-caffein` under System Settings > General > Login Items.
- **Linux**: Add a `.desktop` entry in `~/.config/autostart/` pointing to the binary.
