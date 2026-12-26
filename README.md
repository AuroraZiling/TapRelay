<p align="center">
  <img src="crates/taprelay-app/resources/taprelay-128.png" alt="TapRelay logo" width="96" height="96">
</p>

<h1 align="center">TapRelay</h1>

<p align="center">Control nearby devices from the keyboard and mouse already in your hands.</p>

<p align="center">
  <a href="https://github.com/AuroraZiling/TapRelay/releases/latest"><img src="https://img.shields.io/github/v/release/AuroraZiling/TapRelay?style=flat-square" alt="Latest release"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/Rust-nightly-CE422B?style=flat-square" alt="Rust nightly"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-green?style=flat-square" alt="License: GPL-3.0-only"></a>
</p>

<p align="center">
  English · <a href="README.zh-cn.md">简体中文</a>
</p>

> TapRelay lets you control a phone, tablet, or other compatible device over Bluetooth using your computer’s keyboard and mouse. Map shortcuts or mouse buttons to media controls and remote key presses, or pass through your keyboard and mouse input to the other device.

## ⭐ Features

- 🎵 Bluetooth media controls
- ⌨️ Custom shortcuts and receiver-key mappings
- 🗂️ Application scopes that follow the foreground app
- 🖱️ Full keyboard and mouse passthrough

## 📷 Screenshot

<a href=".github/assets/overview-en.webp"><img src=".github/assets/overview-en.webp" alt="overview" width="640"></a>

⭐ If you find TapRelay useful, [give it a star](https://github.com/AuroraZiling/TapRelay).

## 🖥️ Requirements

- Windows x64, or a Mac running macOS 14 or later.
- A Bluetooth adapter and driver that support Bluetooth Low Energy (BLE) peripheral mode.
- A receiver that accepts media controls over BLE HID.
- For custom mappings and passthrough, the receiver must also support the corresponding Bluetooth HID keyboard or mouse input.

## 🚀 Download and use

### Windows

1. Run `TapRelay_<version>_Windows_x64_Setup.exe` from [Releases](https://github.com/AuroraZiling/TapRelay/releases) to install for your user account. For a portable copy, extract the Windows ZIP to a writable folder and run `TapRelay.exe` there.
2. Open TapRelay. The installer does not need administrator access, but the app requests it by default. If you cancel the request, it continues without elevation, but shortcuts may not work in applications running as administrator.
3. Pair your receiver in Bluetooth settings, connect to the PC from the receiver, then choose **Use device** in the setup wizard.
4. Choose **Add shortcut** and press the keys or mouse button you want to use for Play/Pause. You can also keep a saved shortcut or choose **Set up later**.
5. Start playback on the receiver and try your shortcut. If no shortcut is active, choose **Send Play/Pause** to test playback directly.

### macOS

The macOS port is [still in progress](docs/migration-progress.md).

1. Download the macOS installer (`.pkg`) from [Releases](https://github.com/AuroraZiling/TapRelay/releases) and choose:
  - `arm64` for Apple Silicon (M-series) chips
  - `x64` for Intel
2. Open the installer and choose Applications for all users or just for yourself.
3. Open TapRelay and follow the prompts to allow Bluetooth, Accessibility and Input Monitoring.
4. In the receiver’s Bluetooth settings, pair and connect to the Mac, then choose **Use device** in the setup wizard.
5. Choose **Add shortcut** and press the keys or mouse button you want to use for Play/Pause. You can also keep a saved shortcut or choose **Set up later**.
6. Start playback on the receiver and try your shortcut. If no shortcut is active, choose **Send Play/Pause** to test playback directly.

### Check for updates

TapRelay checks for stable releases shortly after startup and every 24 hours while running. Under **Settings → About**, you can turn off automatic checks or check manually at any time. When an update is offered, you can read its release notes before deciding. An installed copy shows the download size and waits for confirmation before downloading that version, saving your settings and restarting. A Windows portable copy opens the ZIP for that version instead; quit TapRelay before replacing the executable.

**Remind me later** dismisses this offer until the next check. **Skip this version** suppresses automatic reminders for that version only; a manual check still shows it.

## ⚙️ Settings and environment

- On Windows, Setup installs the app in `%LOCALAPPDATA%\TapRelay`. Your `config.json` and `logs/` live in `%APPDATA%\TapRelay` and are kept when you uninstall. The portable version stores them beside `TapRelay.exe` instead.
- On macOS, open their folders from Settings.
- The default log level is `info`. To record more detail when troubleshooting, run `TapRelay.exe --log-level debug`. Available levels are `off`, `error`, `warn`, `info`, `debug`, and `trace`.
- A device shown as paired or connected in system Bluetooth settings may not yet be able to receive TapRelay commands. If TapRelay reports that the session is not ready, connect to your computer from the receiver's Bluetooth settings, then check the status in TapRelay again.
- When reporting a connection problem, choose **Copy diagnostics** on the receiver page or startup error screen and paste the summary into your report. It includes Bluetooth and HID status, but no device names, addresses or input history.

## ⚠️ Limitations

- With passthrough off, only the main key or mouse button of a matching shortcut is blocked; modifiers (Shift, Ctrl, Alt and Win on Windows; Shift, Control, Option and Command on Mac) still reach the local application. For example, a `Ctrl+P` binding blocks `P`, not Ctrl. Alt or Win combinations may still open system menus or trigger other local system actions.
- Test with your own receiver, Bluetooth adapter, driver and games to confirm compatibility.

<a id="build"></a>

## 🛠️ Build

To build on Windows x64, install:

- rustup to install and manage Rust toolchains.
- Visual Studio Build Tools with the **Desktop development with C++** workload, including MSVC and a Windows SDK (providing `rc.exe` and `fxc.exe`).

From the repository root, install the nightly toolchain specified in `rust-toolchain.toml` and run the app:

```powershell
rustup toolchain install
cargo run --locked -p taprelay-app
```

For full debug symbols, add `--profile debugging` to the run command.

Build the release executable with the same flags as the release workflow:

```powershell
cargo rustc --release --locked -p taprelay-app -- -C target-feature=+crt-static
```

The output is `target/release/taprelay.exe`.

For macOS, see the [build guide](docs/macos.md).

## 💬 Feedback and contributions

Submit bugs and feature requests to [Issues](https://github.com/AuroraZiling/TapRelay/issues).<br>
Read the [Contributing guide](CONTRIBUTING.md) before submitting changes.<br>
Follow the [Code of conduct](CODE_OF_CONDUCT.md) when participating in discussions.

## 💖 Acknowledgements

- The Genshin Impact team and guide video creators: thank you for the work that inspired TapRelay.
- My computer: thank you for providing a reliable Windows test environment.
- Tibo: thank you to the Chief Reset Officer for supporting my Codex usage quota.
- [@DearVa](https://github.com/DearVa)

## 🚨 Compatibility

![Works on My Machine](.github/assets/works-on-my-machine.webp)

## 📄 License

TapRelay is licensed under [GPL-3.0-only](LICENSE).

See [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md) for copied source code, embedded icons and special attribution requirements.
