# macOS 支持状态与已知限制

[English](migration-progress.md) · 简体中文

本页于 2026 年 12 月 31 日按 [v0.6.3](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.6.3) 核对。macOS 测试版需要搭载 Apple Silicon 芯片且运行 macOS 14 或更高版本的 Mac。

最后提供 Intel 安装包的版本是 [v0.6.2](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.6.2)。最后支持 macOS 13 的版本是 [v0.5.0](https://github.com/AuroraZiling/TapRelay/releases/tag/v0.5.0)。

## 功能状态

标为「待验证」的功能仍需在 Mac 上配合兼容硬件进行实测。

| 功能 | 状态 |
| --- | --- |
| 已签名并公证的安装包、应用内更新 | 已提供 |
| 界面、多语言、窗口与原生菜单 | 已提供 |
| 设置保存与日志 | 已提供 |
| 蓝牙配对与基础媒体控制 | 已提供 |
| 权限状态与设置入口 | 已提供 |
| 自定义快捷键、接收端按键映射、应用范围规则 | 待验证 |
| 菜单栏图标与透传浮层 | 待验证 |
| 登录时启动 | 待验证 |
| 系统通知 | 待验证 |
| 完整键鼠透传 | 未完成 |
| 断线恢复与长时间稳定性 | 待验证 |

## 输入设备要求

请按提示授予蓝牙、辅助功能和输入监控权限。完整键鼠透传仍在开发中。目前需要物理键盘和能报告相对位移的鼠标，暂不支持使用绝对坐标的指针输入。

安装与排障请参阅[常见问题](https://taprelay.ziling.moe/zh/faq/)，本地构建请参阅 [macOS 构建说明](macos.md)。
