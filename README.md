# xn-monitor

一个面向 Windows 的轻量桌面实时监控工具，以原生悬浮窗和系统托盘常驻运行。监控数据包括网速、CPU、内存、GPU、主板传感器以及 AIDA64 共享内存传感器，并支持按需配置悬浮窗展示项。

## 功能

- 实时监控：上传下载网速、CPU 占用、内存占用、GPU 占用与显存占用
- 硬件数据：CPU/GPU/内存温度、功耗、风扇转速、频率、核心电压等
- AIDA64 传感器：读取共享内存中的温度、风扇、电压、电流、功耗等传感器
- 自适应悬浮窗：根据实际勾选内容动态计算窗口尺寸，紧凑左对齐显示
- 独立配置窗口：勾选需要展示的指标，保存后立即生效
- 热加载配置：直接修改配置文件后无需重启即可应用
- 系统托盘：托盘左键打开悬浮窗，托盘菜单可重新打开设置或退出
- 开发热重载：监听源码变更并自动重建、重启

## 项目结构

```text
xn-monitor/
├── crates/
│   ├── app/       应用入口、采集线程与窗口编排
│   ├── core/      Windows 数据采集和硬件传感器桥接
│   ├── hot/       开发模式下的热更新支持
│   ├── model/     数据快照、配置模型与 JSON 持久化
│   ├── platform/  系统托盘、窗口平台和置顶处理
│   └── ui/        GPUI 悬浮窗、配置窗口与主题
├── native/        LibreHardwareMonitor C++/CLI 桥接源码及 DLL
├── scripts/       普通启动和开发监听脚本
├── start.js       Node.js 启动入口
└── rust-toolchain.toml
```

## 技术栈

| 类别 | 技术 |
|---|---|
| 语言 | Rust 2024 Edition |
| Rust 工具链 | `1.100.0`，见 `rust-toolchain.toml` |
| GUI | GPUI `gpui-pre 0.3.16` + `gpui-pre-platform 0.3.16` |
| Windows API | `windows` crate 0.58，包含 Win32 网络、性能、内存等接口 |
| 硬件传感器 | LibreHardwareMonitorLib + C++/CLI DLL 桥接 |
| AIDA64 数据 | 读取 AIDA64 共享内存 |
| 配置持久化 | Serde / Serde JSON |
| 系统托盘 | `tray-icon` + `muda` |
| 线程通信 | `crossbeam-channel` |

## 环境要求

- Windows
- Rust 工具链（仓库会固定使用 Rust `1.100.0`）
- Node.js（用于运行 `start.js`）
- 若需要重新编译硬件桥接：Visual Studio 2022、C++/CLI 支持和 .NET Framework 4.8 SDK

仓库已包含 `native/ohm_bridge.dll` 和 `native/LibreHardwareMonitorLib.dll`，日常运行无需重新编译 C++/CLI 桥接。

## 启动方式

推荐使用仓库启动器：

```powershell
node start.js
```

等价写法：

```powershell
npm start
```

启动器会：

1. 优先探测 PowerShell 7（`pwsh`），不可用时回退到 Windows PowerShell
2. 构建带 `no-console` 特性的程序
3. 将运行所需 DLL 复制到可执行文件目录
4. 常驻运行，并在关闭启动器或按下 Ctrl+C 时结束子进程

也可以直接通过 Cargo 启动：

```powershell
cargo run -p xn-monitor
```

首次运行且没有配置文件时，程序会自动打开配置窗口。此后会直接显示悬浮窗；右键悬浮窗或托盘左键也可以重新打开设置。

## 开发模式与热重载

监听源码并自动重建、重启：

```powershell
node start.js dev
```

等价写法：

```powershell
npm run dev
```

开发脚本会监听 `crates/`、`Cargo.toml` 和 `rust-toolchain.toml`：

- 源码构建失败时保留当前运行实例
- 构建成功且可执行文件发生变化时重启独立副本
- 按 Ctrl+C 时停止监听和当前实例

若只需手动构建：

```powershell
npm run build
npm run build:release
```

## 配置

配置文件位于：

```text
%APPDATA%\xn-monitor\config.json
```

支持在配置窗口中勾选指标，也可以直接编辑该 JSON 文件。监控到配置变更后会自动重新加载，无需重启程序。

悬浮窗支持展示：

- 网速
- CPU 温度、占用率、功耗、风扇、频率、性能核/能效核频率和核心电压
- GPU 温度、热点、核心频率、显存频率、功耗、风扇和显存占用
- 内存占用和温度
- 主板及磁盘传感器
- 新发现的 AIDA64 传感器

AIDA64 新传感器不会默认加入悬浮窗，需要在配置窗口中勾选。

## 权限说明

部分硬件传感器可能需要管理员权限才能读取：

- CPU / 主板温度
- CPU 热设计功耗和部分风扇转速
- 性能核和能效核频率
- 内存温度
- 部分 LibreHardwareMonitor 传感器

缺失传感器时悬浮窗通常显示 `--`。GPU 温度和大部分 AIDA64 共享内存数据通常不需要管理员权限。

如需以管理员身份启动开发模式：

```powershell
gsudo node start.js dev
```

## 重新编译硬件桥接

桥接源码位于 `native/`：

```powershell
cd native
build.bat
cd ..
cargo build -p xn-monitor
```

构建成功后，启动脚本会把更新后的 DLL 同步到目标运行目录。

## 构建检查

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets
```

## 数据采集说明

- 网速使用 Windows `GetIfTable` 的前后两次快照差分计算
- CPU 占用优先使用 PDH，必要时降级到 `GetSystemTimes`
- 内存占用使用 `GlobalMemoryStatusEx`
- 温度、功耗、风扇和部分频率经 LibreHardwareMonitor C++/CLI 桥接读取
- CPU 核心电压读取 AIDA64 共享内存中的 `CPU Core` 标签
- 磁盘温度归入主板板块的 AIDA64 或硬件传感器列表
