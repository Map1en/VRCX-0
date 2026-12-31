<div align="center">

# <img src="images/brand/VRCX-0.png" alt="VRCX-0 Logo" width="25"> VRCX-0

### 更快、更好用，支持 AI。

[English](README.md) | [Français](README.fr-FR.md) | 简体中文 | [繁體中文](README.zh-Hant.md) | [日本語](README.ja-JP.md) | [한국어](README.ko-KR.md)

[![Release](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/Map1en/VRCX-0/badge-data/version.json&style=flat&color=4c566a&labelColor=1f2328&logo=github&logoColor=white)](https://github.com/Map1en/VRCX-0/releases/latest)
[![Downloads](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/Map1en/VRCX-0/badge-data/downloads.json&style=flat&color=4c566a&labelColor=1f2328)](https://github.com/Map1en/VRCX-0/releases)
[![Windows installer size](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/Map1en/VRCX-0/badge-data/windows-installer-size.json&style=flat&label=installer&color=4c566a&labelColor=1f2328&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2ZmZiI%2BPHBhdGggZD0iTTIuNCAyLjRoOC41djguNUgyLjR6TTEzLjEgMi40SDIxLjZ2OC41aC04LjV6TTIuNCAxMy4xaDguNVYyMS42SDIuNHpNMTMuMSAxMy4xSDIxLjZWMjEuNmgtOC41eiIvPjwvc3ZnPg%3D%3D)](https://github.com/Map1en/VRCX-0/releases/latest)
[![Discord](https://img.shields.io/discord/1494343220467994644?style=flat&logo=discord&logoColor=white&label=discord&color=5865f2&labelColor=1f2328)](https://discord.gg/fehKP3SVPN)
<br>
[![CI](https://img.shields.io/github/actions/workflow/status/Map1en/VRCX-0/ci.yml?branch=master&label=ci&style=flat&labelColor=1f2328)](https://github.com/Map1en/VRCX-0/actions/workflows/ci.yml)
[![Coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/Map1en/VRCX-0/badge-data/coverage.json&style=flat&color=4c566a&labelColor=1f2328)](https://github.com/Map1en/VRCX-0/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-GPL--3.0-4c566a?style=flat&labelColor=1f2328)](LICENSE)

[![Download](https://img.shields.io/badge/Download%20VRCX--0-4340a2?style=for-the-badge)](https://github.com/Map1en/VRCX-0/releases/latest)

Windows · macOS · Linux

![VRCX-0](images/screenshots/user-dialog.webp)

</div>

VRChat 桌面工具箱：好友与房间、世界与模型、截图、群组、通知、Chatbox、VR 悬浮层、备份，一个应用全都有。它是 [VRCX](https://github.com/vrcx-team/VRCX) 的[姐妹项目](https://github.com/vrcx-team/VRCX/releases/tag/v2026.05.03)，由 VRCX 前维护者之一从头重写而来。可直接导入 VRCX 的数据和设置，VRCX 的功能基本都有，而且更快、更轻，多年积累的数据依然流畅。

此外还有：AI 助手（接入你常用的 AI 服务，回答关于你 VRChat 社交的问题）、按时间线回看每次出行的活动、侧边栏模式、内置 Chatbox 等等。

## 主要特点

- **无缝迁移** — 自动导入 VRCX 数据库和设置，不改动 VRCX 原有数据库，随时可以切换回去
- **多年记录依然流畅** — 数据多到 VRCX 明显变卡时，VRCX-0 依然流畅；低配电脑、NAS 级小主机也能运行
- **内存占用比 VRCX 低约 50%–70%** — 后台模式仅需几十 MB，核心功能照常运行
- **比一个模型包还小** — 下载 10 多 MB，安装后 30 多 MB，不到 VRCX 的十分之一

### 与 VRCX 的对比

| 功能           | VRCX                                           | VRCX-0（+ 为新增）                                                                                   |
| -------------- | ---------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| **社交自动化** | 按是否独处切换状态；自动回复加入请求           | + 定时规则、多条情境规则与优先级、结束后恢复原状态                                                   |
| **通知**       | 桌面、语音、XSOverlay、OVR Toolkit、腕部悬浮层 | + 桌面叠加界面、Discord Webhook、勿扰模式；所有通道按事件独立筛选                                    |
| **VR 悬浮层**  | 浏览器渲染（100 MB+）；OpenVR                  | + 原生渲染（几十 MB）；OpenXR（**WiVRn 实测通过**）                                                  |
| 截图           | 查看和搜索元数据                               | + 网格视图、收藏、批量管理、ZIP 导出、加框、发送到 Discord                                           |
| 模型详情       | 性能等级、文件大小                             | + 完整性能指标，对照各平台上限                                                                       |
| 备份           | VRChat 注册表设置                              | + 数据库定时备份、一键恢复                                                                           |
| 好友位置       | 按同一房间分组                                 | + 世界视图                                                                                           |
| 群组管理       | 逐个设置可见性                                 | + 批量退出、批量设置可见性；玩家列表显示群组身份组                                                   |
| 主题           | 内置主题、预设主题色、自定义 CSS 文件          | + 社区主题、背景图片、应用内 CSS 编辑、自定义强调色                                                  |
| 多账号         | 多账号游戏日志混在一起                         | 游戏日志按账号分开存储；用另一个账号玩 VRChat 时互不影响；可按 profile 分别启动 VRChat，各自保留登录 |

VRCX 的其他功能，VRCX-0 也基本都有。

### VRCX-0 独有

#### 社交

- **AI 助手** — 洞察你的 VRChat 社交：常和谁一起玩、和谁渐行渐远、何时最容易遇到好友；接入你常用的 AI 服务即可使用
- **活动** — 按时间线回看每次去过的世界、同房的人和当时的截图；还能看到常遇见的路人
- **年度回顾** — 一年下来在 VRChat 玩了多久、常在几点上线、去过哪些世界、和谁待得最久、认识了哪些新朋友，还有这一年拍下的照片
- **分享** — 世界合集、世界、模型、房间均可生成分享链接

#### 游戏中

- **Chatbox** — 内置类似 [VRCOSC](https://github.com/VolcanicArts/VRCOSC) 的 Chatbox 功能，无需另开软件：轮播状态和正在播放的歌曲；通过电脑蓝牙直连手环或心率带显示心率，Apple Watch、Galaxy Watch 等手表也能通过 [Pulsoid](https://pulsoid.net/) 接入（预计 2.38.0 发布）；发送的消息可自动翻译
- **把世界固定到侧边栏** — 随时查看它的公开房间和好友所在房间，直接加入

#### 桌面

- **侧边栏模式** — 以窄侧边栏随时关注好友动态；Windows、macOS 支持贴边自动隐藏
- **桌面叠加界面** — 为桌面模式玩家准备的通知小窗，替代系统通知；仅限 Windows
- **快捷键** — 常用操作无需鼠标；Windows 支持全局热键

#### 数据与隐私

- **补录游戏日志** — 从 VRChat 自身的日志补回 VRCX-0 未运行期间的游戏日志
- **锁定** — 密码锁定界面，保护你的隐私

### 进阶

- **MCP 服务器** — 用 Claude、ChatGPT、Cursor 等 AI 工具查询你的 VRChat 历史：常和谁一起玩、在哪认识的某人、好友通常几点在线，详见 [接入文档](guides/mcp.md)（英文）
- **集成 API** — 为第三方应用提供游戏内实时数据，详见 [进阶文档](guides/integration-api.md)（英文）
- **自建记录端（实验性）** — 部署在你自己的服务器上，VRCX-0 关闭期间继续记录好友动态，下次打开时自动补上，详见 [部署说明](guides/recorder.zh-CN.md)
- **无头模式（Headless）** — 无界面运行，详见 [进阶文档](guides/headless.md)（英文）

## 安装

在 [最新 Release](https://github.com/Map1en/VRCX-0/releases/latest) 里下载对应平台的文件：

| 平台                        | 文件                                                                                                                                 |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Windows                     | `VRCX-0_<版本号>_windows_x86_64_setup.exe`                                                                                           |
| macOS（Apple 芯片）         | `VRCX-0_<版本号>_macos_aarch64.dmg`                                                                                                  |
| macOS（Intel）              | `VRCX-0_<版本号>_macos_x86_64.dmg`                                                                                                   |
| Linux                       | `.AppImage`、`.deb` 或 `.rpm`                                                                                                        |
| Arch Linux（AUR，社区维护） | [`vrcx-0-bin`](https://aur.archlinux.org/packages/vrcx-0-bin) 或 [`vrcx-0`](https://aur.archlinux.org/packages/vrcx-0)（从源码编译） |

macOS 首次启动如被系统拦截，请前往 **系统设置 → 隐私与安全性**，点击 **仍要打开**。

### Linux

软件界面的硬件加速默认关闭，可在 **设置 → 系统 → 硬件加速（实验性）** 中开启；若界面显示异常，VRCX-0 会自动关闭硬件加速。NVIDIA 显卡在 X11 或 Hyprland 下通常无法使用。自行设置 `WEBKIT_DISABLE_DMABUF_RENDERER` 时不显示此选项。

## 隐私

为了改进软件，VRCX-0 会收集匿名使用信息，只包括随机生成的安装 ID 和必要信息，敏感内容在发送前都会脱敏。此功能默认开启，可在 **设置 → 高级 → 启用诊断数据收集（匿名）** 中关闭。关闭后，每次更新仍会发送一条基础记录，用于统计活跃安装数；如果无法接受，建议不要使用本软件。

详见[隐私政策](https://vrcx-0.dev/zh-CN/privacy/)。

## 常见问题

<details>
<summary>macOS 和 Linux 上有 VRCX 的替代品吗？</summary>

VRCX-0 支持 Windows、macOS（Apple Silicon 和 Intel）和 Linux。大部分功能三个平台都能用，桌面叠加界面等少数功能仅限 Windows。

</details>

<details>
<summary>怎么从 VRCX 迁移过来？还能切换回去吗？</summary>

安装 VRCX-0 后会自动导入 VRCX 数据库和设置。VRCX 原有数据库不会被改动，随时可以切换回去。

</details>

<details>
<summary>能用 ChatGPT、Claude 等 AI 分析我的 VRChat 数据吗？</summary>

可以。VRCX-0 的 AI 助手接入你常用的 AI 服务即可使用；MCP 服务器还能让 Claude、ChatGPT/Codex、Cursor 等 AI 工具查询你的本地历史，详见 [接入文档](guides/mcp.md)（英文）。

</details>

<details>
<summary>VR 里能用吗？</summary>

可以。VR 悬浮层提供腕部信息面板和头显内通知，原生渲染，同时支持 OpenVR（SteamVR）和 OpenXR。

</details>

## 反馈与交流

- 交流与提问：[Discord](https://discord.gg/fehKP3SVPN)
- 问题反馈与功能建议：[GitHub Issues](https://github.com/Map1en/VRCX-0/issues)
- 参与贡献：VRCX-0 由社区一起建设，欢迎修复 bug 和贡献新功能，详见 [CONTRIBUTING.md](CONTRIBUTING.md)
- 开发博客：[blog.vrcx-0.dev](https://blog.vrcx-0.dev/zh/)

## 技术架构

- 业务逻辑、VRChat 协议、存储和后台任务全部由约 30 个 crate 组成的 Rust 工作区负责，React 19 界面只负责渲染
- 桌面版、无头模式、MCP 服务器和 AI 助手共用同一套运行时
- Rust 与界面之间的 IPC 全程有类型约束，TypeScript 绑定由 Rust 自动生成
- CI 里的架构测试守住分层边界
- VR 悬浮层原生渲染，同时支持 OpenVR 和 OpenXR
- 两个解析器也单独发布，供其他 Rust 项目使用：VRChat 日志解析 [vrchat-output-log](https://crates.io/crates/vrchat-output-log)、房间位置（location）解析 [vrchat-location](https://crates.io/crates/vrchat-location)；日志解析也发布到了 npm，供 Node.js 使用：[vrchat-output-log](https://www.npmjs.com/package/vrchat-output-log)
  [![vrchat-output-log on crates.io](https://img.shields.io/crates/v/vrchat-output-log?style=flat&label=vrchat-output-log&color=4c566a&labelColor=1f2328)](https://crates.io/crates/vrchat-output-log) [![vrchat-location on crates.io](https://img.shields.io/crates/v/vrchat-location?style=flat&label=vrchat-location&color=4c566a&labelColor=1f2328)](https://crates.io/crates/vrchat-location) [![vrchat-output-log on npm](https://img.shields.io/npm/v/vrchat-output-log?style=flat&label=npm%20vrchat-output-log&color=4c566a&labelColor=1f2328)](https://www.npmjs.com/package/vrchat-output-log)

完整说明见 [ARCHITECTURE.md](ARCHITECTURE.md)（英文）。

## 从源码构建

以下步骤适用于参与开发或在本地自行构建 VRCX-0。参与贡献前，请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。

环境要求：Node.js ≥ 24.10、npm ≥ 11.5，以及通过 rustup 安装的稳定版 Rust 工具链。
Windows 用户还需安装 **Visual Studio Build Tools**，并勾选 **"使用 C++ 的桌面开发"**。
Linux 用户还需安装 Tauri [环境准备](https://v2.tauri.app/start/prerequisites/#linux) 中列出的系统依赖。

```bash
git clone https://github.com/Map1en/VRCX-0
cd VRCX-0

npm install
```

启动开发服务器：

```bash
npm run tauri:dev
```

构建发布版（跳过签名和安装包）：

```bash
npm run tauri:build -- --no-sign --no-bundle
```

## 许可

VRCX-0 采用 GNU General Public License v3.0（GPLv3）授权。

其中 [crates/vrchat-output-log](crates/vrchat-output-log) 下的 `vrchat-output-log` crate、[crates/vrchat-location](crates/vrchat-location) 下的 `vrchat-location` crate，以及由 [crates/vrchat-output-log-js](crates/vrchat-output-log-js) 构建的 npm 包 `vrchat-output-log`，单独采用 MIT 或 Apache-2.0 授权。

[![FOSSA Status](https://app.fossa.com/api/projects/git%2Bgithub.com%2FMap1en%2FVRCX-0.svg?type=shield)](https://app.fossa.com/projects/git%2Bgithub.com%2FMap1en%2FVRCX-0?ref=badge_large)

VRCX-0 未获 VRChat Inc. 认可或背书。VRChat 及所有相关标识均为 VRChat Inc. 的商标或注册商标。
