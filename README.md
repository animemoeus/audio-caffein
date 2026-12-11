# Audio Caffein

A tiny system tray app for Windows, macOS, and Linux, built because Bluetooth speaker manufacturers apparently think 5 minutes of silence means you have moved out of the house.

Most Bluetooth speakers power themselves off after 5 to 30 minutes of quiet, and the smarter ones even ignore pure zero-sample silence. Audio Caffein sits in the tray doing almost nothing between intervals, then briefly wakes up, sends a 200 ms low-frequency sine pulse at -60 dB with smooth fade-in and fade-out to whatever output device is active, and closes the stream before your speaker realizes it was tricked.

<p>
  <img src="media/tray-menu.webp" alt="Audio Caffein system tray menu" width="360">
  <img src="media/20261211_151815.webp" alt="Eggel Bluetooth speaker kept awake by Audio Caffein" width="320">
</p>
<p>
  <img src="media/resource-usage.webp" alt="Audio Caffein Task Manager resource usage (3.9 MB RAM, 0.1% CPU)" width="684">
</p>

## Features

- Follows whichever default output device is currently active in the OS, so you do not have to babysit it every time you switch speakers
- Native tray icon and menu with Pause/Resume, Ping Now, and Test Sound (Audible) for when you want proof it is actually doing something
- Pickable intervals (`30s`, `60s`, `2m`, `5m`, `10m`) and signal levels (`-60 dB`, `-48 dB`, `-36 dB`) for extra stubborn speaker firmware
- Single ~400 KB binary using ~4 MB of RAM, because keeping a speaker awake probably does not need a bundled Chromium browser

## Download

Grab the prebuilt binaries for Windows, macOS (Apple Silicon and Intel), and Linux from the [GitHub Releases](https://github.com/animemoeus/audio-caffein/releases) page.

> [!NOTE]
> Tested on Windows only. The macOS and Linux builds are compiled on CI and completely untested on real hardware, so feel free to find out how brave you are.

## Build from source

### Windows and macOS

```sh
cargo build --release
```

Binary output:
- Windows: `target\release\audio-caffein.exe`
- macOS: `target/release/audio-caffein`

### Linux

Install ALSA headers and `pkg-config` first. The tray backend uses pure-Rust KSNI over D-Bus, so at least you get to skip installing GTK3:

```sh
sudo apt update
sudo apt install -y libasound2-dev pkg-config
cargo build --release
```

Binary output: `target/release/audio-caffein`

## Configuration

Every setting you change in the tray menu is saved automatically, so you only have to configure your speaker's caffeine dosage once:

- Windows: `%APPDATA%\audio-caffein\config.ini`
- macOS: `~/Library/Application Support/audio-caffein/config.ini`
- Linux: `$XDG_CONFIG_HOME/audio-caffein/config.ini` or `~/.config/audio-caffein/config.ini`

If the presets still fail to convince your speaker to stay awake, you can manually edit `freq_hz` (`20` to `200`) and `duration_ms` (`50` to `1000`) directly in `config.ini`.

## Autostart

So you never have to hear the "Power Off" chime again after a reboot:

- **Windows**: Press `Win + R`, run `shell:startup`, and drop a shortcut to `audio-caffein.exe` in there.
- **macOS**: Add `audio-caffein` under System Settings > General > Login Items.
- **Linux**: Add a `.desktop` entry in `~/.config/autostart/` pointing to the binary.
