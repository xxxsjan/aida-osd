# xn-monitor

Windows 桌面实时监控工具。以悬浮窗显示网速、CPU、内存、GPU 与温度数据，提供独立配置窗口与系统托盘入口。参考 [TrafficMonitor](https://github.com/zhongyang219/TrafficMonitor) 的采集口径实现，架构参考 Argus / Arke 的多 crate 分层。

## 技术栈

| 层面 | 技术 |
|---|---|
| 语言 | Rust 1.100+，edition 2024（由 `rust-toolchain.toml` 固定） |
| GUI | `gpui-pre` 0.3.16 + `gpui-pre-platform` 0.3.16，GPUI 原生自绘 |
| 系统 API | `windows` crate 0.58（Win32/PDH） |
| 温度采集 | C++/CLI 桥接 + LibreHardwareMonitorLib.dll |
| 托盘 | `tray-icon` 0.28 + `muda` 0.22 |
| 线程通信 | `crossbeam-channel` |
| 配置持久化 | `serde` + `serde_json`，存于 `%APPDATA%\xn-monitor\config.json` |

## 架构

```text
crates/
  model/     快照模型、显示配置与 JSON 持久化
  core/      Windows 采集器、PDH、网卡、CPU/内存/GPU、温度桥接
  platform/  系统托盘与窗口平台适配（置顶）
  ui/        GPUI 视图、主题、组件、格式化与历史序列
  app/       启动入口：采集线程、GPUI Application、窗口编排
native/       C++/CLI 温度桥接源码与构建脚本
```

采集代码保持原有实现：网速使用 `GetIfTable` 差分，CPU 使用 PDH 并降级到 `GetSystemTimes`，内存使用 `GlobalMemoryStatusEx`，硬件传感器经 C++/CLI 桥接读取 LibreHardwareMonitor，CPU 核心电压读取 AIDA64 共享内存。

## 功能

- 悬浮窗：无边框、半透明、置顶、可拖动的单行横条，按网速 / CPU / 内存 / GPU / 主板横向排列；数值随负载或温度变色，宽度随勾选项自动调整
- CPU 页可选：温度、占用率、热功耗、风扇转速、频率、性能核频率、能效核频率、核心电压；核心电压读取 AIDA64 共享内存中标签为 `CPU Core` 的值，不使用 `CPU VID`；P/E 核频率来自 LibreHardwareMonitor 每核时钟，功耗/风扇/P/E 频率通常需要管理员权限，AIDA64 共享数据缺失时电压显示 `--`
- GPU 页可选：温度、核心热点温度、核心/显存频率、热功耗、风扇转速、显存占用百分比、显存占用量、显存温度；显存温度取决于显卡是否暴露传感器，缺失时显示 `--`
- 内存页可选：占用率、温度；内存温度来自主板 DIMM 传感器，通常需要管理员权限，主板未暴露时显示 `--`
- AIDA64 扩展传感器：CPU / GPU / 内存 / 主板页会列出 AIDA64 共享内存中的温度、风扇、占用、电压、电流和功耗项（磁盘相关项归入主板页），按标签自动归组；新发现的项默认不显示，勾选后才加入横条并自动扩宽
- 配置窗口：独立原生窗口，勾选要显示的数据项，应用后保存到本地；直接编辑 `%APPDATA%\xn-monitor\config.json` 会自动热加载，无需重启
- 系统托盘：左键点击或右键菜单“设置”重新打开配置窗口；右键“退出”关闭程序
- 首次运行（无配置文件）自动弹出配置窗口；此后直接显示悬浮窗。右键悬浮窗可重新打开配置。

> CPU / 主板温度读取硬件传感器通常需要管理员权限；未授权时对应项显示 `--`。GPU 温度一般无需管理员权限。

## 构建与运行

环境要求：Rust 工具链；重新编译温度桥接时需要 Visual Studio 2022（C++/CLI 支持 + .NET Framework 4.8 SDK）。

```bat
:: 日常启动
node start.js

:: 开发监听：改 crates/hot 只重建 dll 并热更新悬浮条；其余改动重建并重启
node start.js dev

:: 交互式监听（需 cargo install bacon；b 构建 / r 运行 / c clippy）
bacon

:: 直接使用 Cargo
cargo run -p xn-monitor

:: 若修改了温度桥接源码
cd native
build.bat
cd ..
cargo build -p xn-monitor
```

`node start.js` 会用 `no-console` 特性构建 GUI 版本并启动，启动器窗口保持运行：按 Ctrl+C 或关闭该窗口会同时结束 xn-monitor；从托盘退出程序后启动器也会自动退出。`node start.js dev` 仍保留控制台，用于查看构建和监听日志。

`node start.js dev` 使用仓库自带的 `scripts/dev.ps1` 监听，不依赖 `cargo-watch`：构建失败时保留当前运行实例，构建成功后从 cargo target 目录下的 `dev-runs/xn-monitor` 独立副本重启，避免 Windows 锁定正在运行的 exe。

`crates/core/build.rs` 会把 `ohm_bridge.dll` 与 `LibreHardwareMonitorLib.dll` 复制到可执行文件目录；程序运行时需要这两个 DLL 同目录。仓库根目录已附带预编译 DLL，通常无需重新编译桥接。

## 质量检查

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets
```
