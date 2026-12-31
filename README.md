<p align="center">
  <img src="crates/taprelay-app/resources/taprelay-128.png" alt="TapRelay logo" width="96" height="96">
</p>

<h1 align="center">TapRelay</h1>

<p align="center">Control nearby devices from the keyboard and mouse already in your hands.</p>

<p align="center">
  <a href="https://github.com/AuroraZiling/TapRelay/releases/latest"><img src="https://img.shields.io/github/v/release/AuroraZiling/TapRelay?style=flat-square" alt="Latest release"></a>
  <a href="#platforms"><img src="https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square" alt="Windows x64"></a>
  <a href="#platforms"><img src="https://img.shields.io/badge/macOS-Apple%20Silicon%20%C2%B7%20beta-555555?style=flat-square" alt="macOS on Apple Silicon (beta)"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/Rust-nightly-CE422B?style=flat-square" alt="Rust nightly"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-green?style=flat-square" alt="License: GPL-3.0-only"></a>
</p>

<p align="center">
  English · <a href="README.zh-cn.md">简体中文</a>
</p>

<p align="center">
  <a href="https://taprelay.ziling.moe/en/">Website</a> ·
  <a href="https://github.com/AuroraZiling/TapRelay/releases/latest"><strong>Download</strong></a> ·
  <a href="https://taprelay.ziling.moe/en/faq/">FAQ</a> ·
  <a href="https://taprelay.ziling.moe/en/changelog/">Changelog</a> ·
  <a href="https://taprelay.ziling.moe/en/privacy/">Privacy</a>
</p>

Pause a video guide on your tablet with a mouse button while gaming on your PC. TapRelay processes keyboard and mouse input on your computer and sends commands directly to your phone or tablet over Bluetooth. Only the computer needs TapRelay.

<p align="center">
  <a href=".github/assets/overview-en.png"><img src=".github/assets/overview-en.png" alt="TapRelay Overview with an iPad selected and enabled shortcuts grouped by scope" width="800"></a>
</p>

## ⭐ What you can do

The screenshots use an example setup. You choose the shortcuts.

- **Control playback.** Set mouse side button 2 to play or pause. Bind side button 1 to skip tracks with a tap and fast-forward with a long press.
- **Map a shortcut.** In **Bindings → Custom mappings**, map `Shift + Side button 2` to the right arrow key. Use it to skip ahead in a player that supports that key.
- **Choose where it works.** Group your browsers in **App Groups** and select that group as the mapping’s **Scope**. The shortcut now works only when a browser in that group is in the foreground on your computer.
- **Type and click on the receiver (Windows).** In **Bindings → Built-in → TapRelay controls**, assign and enable a **Toggle passthrough** shortcut. Press it to switch over and **press it again to return**. **Overview** shows the exit shortcut during passthrough.

<details>
<summary>View the App Groups screenshot</summary>

<a href=".github/assets/groups-en.png"><img src=".github/assets/groups-en.png" alt="App Groups with Edge, Chrome and Aside selected for the Browsers group" width="800"></a>

</details>

<a id="platforms"></a>

## 🖥️ Platform support

| Feature | Windows x64 | macOS 14+ on Apple Silicon (beta) |
| --- | --- | --- |
| Media controls | Supported | Supported |
| Custom mappings and app groups | Supported | Awaiting hardware testing |
| Full keyboard and mouse passthrough | Supported | Incomplete |
| Installer and in-app updates | Supported | Supported |

Your computer’s Bluetooth adapter and driver must support **Bluetooth Low Energy (BLE) peripheral mode**. The receiver needs BLE HID media controls plus keyboard or mouse support for mappings and passthrough.

Compatibility varies by adapter, driver, receiver and app. See [macOS support status](docs/migration-progress.md) for input device requirements and features awaiting testing.

## 🚀 Download and install

Choose your file from the [latest release](https://github.com/AuroraZiling/TapRelay/releases/latest).

### Windows x64

- Run `TapRelay_<version>_Windows_x64_Setup.exe` to install for your account. For a portable copy, extract the Windows ZIP to a writable folder and run `TapRelay.exe`.
- Setup needs no administrator access. TapRelay requests it by default at startup. If you decline, shortcuts may not work in elevated apps.

### macOS 14 or later · Apple Silicon

- Open `TapRelay_<version>_macOS_arm64.pkg` and install for all users or just yourself. Allow Bluetooth, Accessibility and Input Monitoring when prompted.
- For **Intel Macs running macOS 14 or later**, the last x64 build is [v0.6.2](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.6.2). For **macOS 13**, choose the matching package from [v0.5.0](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.5.0).

## 🎬 Try your first shortcut

1. Open TapRelay. In your phone or tablet’s Bluetooth settings, pair with the computer and connect to it.
2. In the setup wizard, choose **Use device** next to your receiver. If it’s missing, choose **Refresh devices**.
3. Choose **Add shortcut** and press a key, a combination or a mouse side button for Play/Pause. You can also keep a saved shortcut or choose **Set up later**.
4. Start a video on the receiver. Choose **Start listening** if prompted, then press your shortcut to pause. If no shortcut is active, choose **Send Play/Pause**.

Left and right mouse buttons need a modifier such as Shift to trigger a shortcut. Middle and side buttons work on their own. With passthrough off, TapRelay blocks only the main key or button. For example, `Ctrl+P` still sends Ctrl to the local app. Alt or Win may open system menus.

## 🔎 Troubleshooting

- **Paired but no response?** Reconnect from the receiver’s Bluetooth settings. Once ready, try **Overview → Test Play/Pause**. If it works, check that TapRelay is listening and that the shortcut is enabled for the current app.
- **Reporting a connection issue?** Choose **Receiver → … (More actions) → Copy diagnostics**, or use **Copy diagnostics** on the startup error screen. The summary includes Bluetooth and HID status and omits device names, addresses and input history. Review and redact any logs or screenshots before sharing.

## ⚙️ Updates and local files

By default, TapRelay checks for stable releases shortly after startup and every 24 hours while running. In **Settings → About & updates**, you can disable automatic checks, check manually or run setup again.

Read the release notes before updating. Installed copies show the download size and wait for confirmation before downloading, saving settings and restarting. The Windows portable version opens a ZIP download. Quit TapRelay before replacing the executable.

**Remind me later** defers the offer until the next check. **Skip this version** hides automatic reminders for that version only. A manual check still shows it.

<details>
<summary>Find settings and logs</summary>

- **Windows installation.** The app lives in `%LOCALAPPDATA%\TapRelay`. Your `config.json` and `logs/` stay in `%APPDATA%\TapRelay` after uninstall.
- **Windows portable.** Both are next to `TapRelay.exe`.
- **macOS.** Find settings in `~/Library/Application Support/TapRelay/config.json` and logs in `~/Library/Logs/TapRelay/`.

Open **Settings → About & updates → Log folder**. For more detail, quit TapRelay and run `TapRelay.exe --log-level debug` on Windows or `open -a TapRelay --args --log-level debug` on macOS. Available levels are `off`, `error`, `warn`, `info` (default), `debug` and `trace`.

</details>

<a id="build"></a>

## 🛠️ Build

On Windows x64, install rustup and Visual Studio Build Tools with the **Desktop development with C++** workload, including MSVC and a Windows SDK that provides `rc.exe` and `fxc.exe`.

From the repository root, install the nightly toolchain specified in `rust-toolchain.toml` and run the app.

```powershell
rustup toolchain install
cargo run --locked -p taprelay-app
```

Add `--profile debugging` for full debug symbols. For `target/release/taprelay.exe`, use the same command as CI.

```powershell
cargo build --release --locked -p taprelay-app --bin taprelay
```

For macOS, see the [build guide](docs/macos.md).

## 💬 Feedback and contributions

- [Report a bug or request a feature](https://github.com/AuroraZiling/TapRelay/issues). For security issues, follow the [private reporting instructions](SECURITY.md).
- Read the [contributing guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md).
- ⭐ If you find TapRelay useful, [give it a star](https://github.com/AuroraZiling/TapRelay).

## 💖 Acknowledgements

- The Genshin Impact team and guide video creators: thank you for the work that inspired TapRelay.
- My computer: thank you for providing a reliable Windows test environment.
- Tibo: thank you to the Chief Reset Officer for supporting my Codex usage quota.
- [@DearVa](https://github.com/DearVa)

![Works on My Machine](.github/assets/works-on-my-machine.webp)

## 📄 License

TapRelay is licensed under [GPL-3.0-only](LICENSE).

See [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md) for copied source code, embedded icons and special attribution requirements.
