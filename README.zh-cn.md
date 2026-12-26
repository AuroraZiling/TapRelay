<p align="center">
  <img src="crates/taprelay-app/resources/taprelay-128.png" alt="TapRelay Logo" width="96" height="96">
</p>

<h1 align="center">TapRelay</h1>

<p align="center">让正在使用的键鼠自然延伸到身边的设备</p>

<p align="center">
  <a href="https://github.com/AuroraZiling/TapRelay/releases/latest"><img src="https://img.shields.io/github/v/release/AuroraZiling/TapRelay?style=flat-square" alt="最新版本"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/Rust-nightly-CE422B?style=flat-square" alt="Rust nightly"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-green?style=flat-square" alt="许可证：GPL-3.0-only"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · 简体中文
</p>

> TapRelay 通过蓝牙，让你使用电脑现有的键盘和鼠标控制手机、平板或其他兼容设备。你可以将快捷键或鼠标按键映射为媒体操作、远端按键，也可以将完整的键鼠输入透传到另一台设备。

## ⭐ 功能

- 🎵 蓝牙媒体控制
- ⌨️ 自定义快捷键与接收端按键映射
- 🗂️ 随前台应用切换的生效范围规则
- 🖱️ 完整键鼠透传

## 📷 截图

<a href=".github/assets/overview-zh.webp"><img src=".github/assets/overview-zh.webp" alt="概览页" width="640"></a>

⭐ 如果 TapRelay 对你有帮助，欢迎[点个 Star](https://github.com/AuroraZiling/TapRelay) 支持这个项目。

## 🖥️ 运行条件

- Windows x64 或运行 macOS 14 及以上版本的 Mac。
- 支持低功耗蓝牙（BLE）外围设备模式的蓝牙适配器及驱动。
- 能通过 BLE HID 接收媒体控制指令的接收设备。
- 对于自定义映射和透传，需要接收端支持相应的蓝牙 HID 键盘或鼠标输入。

## 🚀 下载与使用

### Windows

1. 从 [Releases](https://github.com/AuroraZiling/TapRelay/releases) 下载并运行 `TapRelay_<version>_Windows_x64_Setup.exe`，为当前用户安装。如需便携版，下载 Windows ZIP，解压到可写入的文件夹后运行其中的 `TapRelay.exe`。
2. 打开 TapRelay。安装不需要管理员权限，但应用启动时默认会请求管理员权限；取消授权后仍会以普通权限运行，但快捷键可能无法用于以管理员身份运行的应用。
3. 在系统蓝牙设置中与接收设备配对，从接收设备连接这台电脑，再到配置向导中选择“使用此设备”。
4. 选择“添加快捷键”，按下要用来控制播放／暂停的按键组合或鼠标按键。也可沿用已有快捷键或选择“稍后设置”。
5. 在接收设备上开始播放，试用快捷键。若未启用快捷键，点击“手动发送播放／暂停”直接测试。

### macOS

macOS 版本[仍在迁移中](docs/migration-progress.zh-cn.md)。

1. 从 [Releases](https://github.com/AuroraZiling/TapRelay/releases) 下载与你的芯片匹配的 macOS 安装包（`.pkg`）：
  - Apple Silicon (M系列) 芯片选 `arm64`
  - Intel 选 `x64`
2. 打开安装包，将 TapRelay 安装到所有用户或自己的“应用程序”目录。
3. 打开 TapRelay，按提示允许蓝牙、辅助功能和输入监控权限。
4. 在接收设备的蓝牙设置中与 Mac 配对并连接，再到配置向导中选择“使用此设备”。
5. 选择“添加快捷键”，按下要用来控制播放／暂停的按键组合或鼠标按键。也可沿用已有快捷键或选择“稍后设置”。
6. 在接收设备上开始播放，试用快捷键。若未启用快捷键，点击“手动发送播放／暂停”直接测试。

### 检查更新

TapRelay 在启动后稍作等待，再检查稳定版；持续运行时每 24 小时检查一次。可在**设置 → 关于**关闭自动检查，也可随时手动检查。收到新版提示后，可先查看更新日志，再决定是否更新。安装版会显示下载大小，确认后才下载所选版本、保存配置并重启。Windows 便携版只打开该版本的 ZIP 下载链接；替换可执行文件前请先退出 TapRelay。

**稍后提醒**会关闭本次提示，下次检查仍可提醒。**跳过此版本**只关闭这一版的自动提醒，手动检查仍能看到它。

## ⚙️ 设置与环境

- Windows 安装版的程序位于 `%LOCALAPPDATA%\TapRelay`，配置文件 `config.json` 和日志文件夹 `logs/` 位于 `%APPDATA%\TapRelay`，卸载时保留。便携版的配置和日志保存在 `TapRelay.exe` 旁。
- macOS 可在“设置”中打开相应文件夹。
- 日志默认使用 `info` 等级。排查问题时，可运行 `TapRelay.exe --log-level debug` 记录更多细节；可选等级为 `off`、`error`、`warn`、`info`、`debug`、`trace`。
- 系统蓝牙显示“已配对”或“已连接”，不代表接收设备已经能接收 TapRelay 的指令。如果 TapRelay 显示会话未就绪，请在接收设备的蓝牙设置中连接这台电脑，再检查 TapRelay 中的状态。
- 反馈连接问题时，可在接收设备页或启动检查出错时选择**复制连接诊断**，把摘要粘贴到反馈中。摘要包含蓝牙和 HID 状态，不含设备名称、地址或输入记录。

## ⚠️ 使用限制

- 未开启透传时，命中快捷键只会拦截普通按键或鼠标按钮，修饰键（Windows 上的 Shift、Ctrl、Alt、Win，Mac 上的 Shift、Control、Option、Command）仍会传给本机。例如，`Ctrl+P` 只拦截 `P`；使用 Alt 或 Win 组合键时，仍可能触发本机的系统菜单等操作。
- 接收设备、蓝牙适配器、驱动和游戏是否兼容，需要实际试用确认。

## 🛠️ 构建

在 Windows x64 上构建，需要安装：

- rustup，用于安装和管理 Rust 工具链。
- Visual Studio Build Tools 的“使用 C++ 的桌面开发”工作负载，包含 MSVC 和 Windows SDK（提供 `rc.exe` 和 `fxc.exe`）。

在仓库根目录执行，安装 `rust-toolchain.toml` 指定的 nightly 工具链并运行：

```powershell
rustup toolchain install
cargo run --locked -p taprelay-app
```

需要完整调试信息时，在运行命令末尾加 `--profile debugging`。

使用与发布流程相同的参数构建发布版本：

```powershell
cargo rustc --release --locked -p taprelay-app -- -C target-feature=+crt-static
```

输出文件为 `target/release/taprelay.exe`。

macOS 构建方式见[构建说明](docs/macos.md)。

## 💬 反馈与贡献

Bug、功能建议提交到 [Issues](https://github.com/AuroraZiling/TapRelay/issues)  
提交改动前阅读[贡献指南](CONTRIBUTING.md)  
参与讨论时遵守[行为规范](CODE_OF_CONDUCT.md)

## 🚨 兼容性

![Works on My Machine](.github/assets/works-on-my-machine.webp)

## 💖 致谢

- 原神项目组和攻略视频制作者：感谢他们的作品启发了 TapRelay。
- 我的电脑：感谢它提供不掉链子的 Windows 测试环境。
- Tibo：感谢 Chief Reset Officer 在 Codex 上的额度支持。
- [@DearVa](https://github.com/DearVa)

## 📄 许可

TapRelay 使用 [GPL-3.0-only](LICENSE) 许可。

复制的源码、内嵌图标及特殊署名要求见 [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md)。
