<p align="center">
  <img src="crates/taprelay-app/resources/taprelay-128.png" alt="TapRelay Logo" width="96" height="96">
</p>

<h1 align="center">TapRelay</h1>

<p align="center">让正在使用的键鼠自然延伸到身边的设备</p>

<p align="center">
  <a href="https://github.com/AuroraZiling/TapRelay/releases/latest"><img src="https://img.shields.io/github/v/release/AuroraZiling/TapRelay?style=flat-square" alt="最新版本"></a>
  <a href="#platforms"><img src="https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square" alt="Windows x64"></a>
  <a href="#platforms"><img src="https://img.shields.io/badge/macOS-Apple%20Silicon%20%C2%B7%20beta-555555?style=flat-square" alt="macOS Apple Silicon 测试版"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/Rust-nightly-CE422B?style=flat-square" alt="Rust nightly"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-green?style=flat-square" alt="许可证：GPL-3.0-only"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · 简体中文
</p>

<p align="center">
  <a href="https://taprelay.ziling.moe/zh/">官网</a> ·
  <a href="https://github.com/AuroraZiling/TapRelay/releases/latest"><strong>下载最新版</strong></a> ·
  <a href="https://taprelay.ziling.moe/zh/faq/">常见问题</a> ·
  <a href="https://taprelay.ziling.moe/zh/changelog/">更新日志</a> ·
  <a href="https://taprelay.ziling.moe/zh/privacy/">隐私声明</a>
</p>

在电脑上玩游戏时，按一下鼠标侧键就能暂停平板上的攻略视频。TapRelay 在电脑上处理键鼠输入，通过蓝牙把指令直接发给你选择的手机或平板。接收设备无需安装 TapRelay。

<p align="center">
  <a href=".github/assets/overview-zh.png"><img src=".github/assets/overview-zh.png" alt="TapRelay 概览页，显示当前接收设备 iPad 和按生效范围分组的快捷键" width="800"></a>
</p>

## ⭐ 可以做什么

截图中的快捷键是配置示例，你可以按自己的习惯设置。

- **控制播放**　用鼠标侧键 2 播放或暂停，侧键 1 短按切到下一首、长按快进。
- **自定义映射**　在「按键绑定 → 自定义映射」中，将 `Shift + 侧键 2` 映射为右方向键，就能在支持该按键的播放器里快进。
- **限定生效范围**　在「应用组」中把浏览器归为一组，再把这条映射的「生效范围」设为该组。只有在电脑上使用组内浏览器时，这个快捷键才会生效。
- **键鼠透传（Windows）**　在「按键绑定 → 内置功能 → TapRelay 控制」中设置并启用「开启/关闭透传」快捷键。按一次就能在接收设备上打字、点击或滚动，**再按一次切回电脑**。透传时可在「概览」查看退出快捷键。

<details>
<summary>查看应用组截图</summary>

<a href=".github/assets/groups-zh.png"><img src=".github/assets/groups-zh.png" alt="应用组页面，浏览器组已勾选 Edge、Chrome 和 Aside" width="800"></a>

</details>

<a id="platforms"></a>

## 🖥️ 平台支持

| 功能 | Windows x64 | macOS 14 及以上 · Apple Silicon 测试版 |
| --- | --- | --- |
| 媒体控制 | 支持 | 支持 |
| 自定义映射和应用组 | 支持 | 待实机验证 |
| 完整键鼠透传 | 支持 | 未完成 |
| 安装包和应用内更新 | 支持 | 支持 |

电脑的蓝牙适配器和驱动需支持**低功耗蓝牙（BLE）外设模式**。接收设备需支持 BLE HID 媒体控制，映射和透传还需要接收端支持对应的键盘或鼠标输入。

实际兼容性取决于蓝牙适配器、驱动、接收设备和应用。Mac 的输入设备要求和待验证功能见 [macOS 支持状态](docs/migration-progress.zh-cn.md)。

## 🚀 下载与安装

请在[最新版本](https://github.com/AuroraZiling/TapRelay/releases/latest)中选择对应的文件。

### Windows x64

- 运行 `TapRelay_<version>_Windows_x64_Setup.exe` 为当前用户安装。便携版请将 Windows ZIP 解压到可写入的文件夹，再运行 `TapRelay.exe`。
- 安装无需管理员权限。TapRelay 启动时默认会请求管理员权限，取消后仍可使用，但快捷键可能无法用于以管理员身份运行的应用。

### macOS 14 及以上 · Apple Silicon

- 打开 `TapRelay_<version>_macOS_arm64.pkg`，选择为所有用户或仅为自己安装。按提示允许蓝牙、辅助功能和输入监控权限。
- **Intel Mac（macOS 14 及以上）** 请下载最后提供 x64 安装包的 [v0.6.2](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.6.2)。**macOS 13** 请按芯片型号选择 [v0.5.0](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.5.0) 的安装包。

## 🎬 第一次连接

1. 打开 TapRelay。在手机或平板的蓝牙设置里与电脑配对并连接。
2. 回到配置向导，在接收设备旁点击「使用此设备」。如果列表里没有它，先点击「刷新设备」。
3. 点击「添加快捷键」，按下想用来控制播放／暂停的单键、组合键或鼠标侧键。也可以沿用已保存的快捷键或选择「稍后设置」。
4. 在接收设备上播放视频。若监听已停止，先点击「开始监听」，再按快捷键试试能否暂停。若未启用快捷键，点击「手动发送播放／暂停」。

鼠标左键、右键需搭配 Shift 等修饰键才能用作快捷键，中键和侧键可以单独使用。未开启透传时，TapRelay 只拦截命中的主按键或鼠标按钮。例如按下 `Ctrl+P` 时，电脑仍会收到 Ctrl。含 Alt 或 Win 的组合键可能唤起系统菜单。

## 🔎 排查问题

- **已配对但没反应？** 在接收设备的蓝牙设置里重新连接电脑。会话就绪后，点击「概览 → 测试播放／暂停」。如果视频能暂停，请检查是否已开始监听、快捷键是否启用，以及生效范围是否包含当前应用。
- **反馈连接问题时**，点击「接收设备 → …（更多操作）→ 复制连接诊断」。启动出错时也可直接点击「复制连接诊断」。摘要含蓝牙和 HID 状态，不含设备名称、地址或输入记录。分享日志或截图前请先移除敏感信息。

## ⚙️ 更新与本地文件

默认情况下，TapRelay 会在启动后不久检查稳定版，之后每 24 小时检查一次。可在「设置 → 关于与更新」关闭自动检查、手动检查更新或重新运行向导。

更新前可以先查看更新日志。安装版会显示下载大小，确认后才下载、保存配置并重启。Windows 便携版会打开 ZIP 下载链接，请先退出 TapRelay 再替换程序。

「稍后提醒」会推迟到下次检查。「跳过此版本」只关闭该版本的自动提醒，手动检查仍可看到它。

<details>
<summary>查看配置和日志位置</summary>

- **Windows 安装版**的程序位于 `%LOCALAPPDATA%\TapRelay`。`config.json` 和 `logs/` 位于 `%APPDATA%\TapRelay`，卸载时保留。
- **Windows 便携版**的配置和日志保存在 `TapRelay.exe` 旁。
- **macOS** 的配置位于 `~/Library/Application Support/TapRelay/config.json`，日志位于 `~/Library/Logs/TapRelay/`。

点击「设置 → 关于与更新 → 日志文件夹」可打开日志目录。如需更详细的日志，请先退出 TapRelay，再在 Windows 上运行 `TapRelay.exe --log-level debug`，或在 macOS 上运行 `open -a TapRelay --args --log-level debug`。可选等级有 `off`、`error`、`warn`、`info`（默认）、`debug` 和 `trace`。

</details>

## 🛠️ 构建

在 Windows x64 上安装 rustup 和 Visual Studio Build Tools。选择「使用 C++ 的桌面开发」工作负载，包含 MSVC 和提供 `rc.exe`、`fxc.exe` 的 Windows SDK。

在仓库根目录执行以下命令，安装 `rust-toolchain.toml` 指定的 nightly 工具链并运行应用。

```powershell
rustup toolchain install
cargo run --locked -p taprelay-app
```

需要完整调试信息时，在运行命令末尾加 `--profile debugging`。使用与发布流程相同的命令构建 `target/release/taprelay.exe`。

```powershell
cargo build --release --locked -p taprelay-app --bin taprelay
```

macOS 构建方式见[构建说明](docs/macos.md)。

## 💬 反馈与贡献

- 在 [Issues](https://github.com/AuroraZiling/TapRelay/issues) 提交 Bug 和功能建议。发现安全漏洞请按[安全报告指南](SECURITY.md)私下反馈。
- 提交改动前阅读[贡献指南](CONTRIBUTING.md)，参与讨论时遵守[行为规范](CODE_OF_CONDUCT.md)。
- ⭐ 如果 TapRelay 对你有帮助，欢迎[点个 Star](https://github.com/AuroraZiling/TapRelay) 支持这个项目。

## 💖 致谢

- 原神项目组和攻略视频制作者：感谢他们的作品启发了 TapRelay。
- 我的电脑：感谢它提供不掉链子的 Windows 测试环境。
- Tibo：感谢 Chief Reset Officer 在 Codex 上的额度支持。
- [@DearVa](https://github.com/DearVa)

![Works on My Machine](.github/assets/works-on-my-machine.webp)

## 📄 许可

TapRelay 使用 [GPL-3.0-only](LICENSE) 许可。

复制的源码、内嵌图标及特殊署名要求见 [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md)。
