# macOS support and known limitations

English · [简体中文](migration-progress.zh-cn.md)

Last reviewed on 2026-12-31 for [v0.6.3](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.6.3). The macOS beta requires Apple Silicon and macOS 14 or later.

The last Intel build was [v0.6.2](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.6.2). The last release for macOS 13 was [v0.5.0](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.5.0).

## Feature status

Features marked **Needs testing** still need verification on a Mac with compatible hardware.

| Feature | Status |
| --- | --- |
| Signed and notarized installer, in-app updates | Available |
| Interface, translations, windows and native menus | Available |
| Saved settings and logs | Available |
| Bluetooth pairing and basic media control | Available |
| Permission status and settings links | Available |
| Custom shortcuts, receiver-key mappings, and application scopes | Needs testing |
| Menu bar icon and passthrough overlay | Needs testing |
| Launch at login | Needs testing |
| System notifications | Needs testing |
| Full keyboard and mouse passthrough | Incomplete |
| Reconnection and long-term stability | Needs testing |

## Input requirements

Allow Bluetooth, Accessibility and Input Monitoring when prompted. Full keyboard and mouse passthrough is still incomplete. The current implementation requires a physical keyboard and a mouse that reports relative movement. Absolute pointer input is unsupported.

See the [FAQ](https://taprelay.ziling.moe/en/faq/) for setup and troubleshooting, or the [macOS build guide](macos.md) for local builds.
