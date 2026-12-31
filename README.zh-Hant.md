<div align="center">

# <img src="images/brand/VRCX-0.png" alt="VRCX-0 Logo" width="25"> VRCX-0

### 更快、更好用，支援 AI。

[English](README.md) | [Français](README.fr-FR.md) | [简体中文](README.zh-CN.md) | 繁體中文 | [日本語](README.ja-JP.md) | [한국어](README.ko-KR.md)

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

VRChat 桌面工具箱：好友與房間、世界與角色、截圖、群組、通知、Chatbox、VR 懸浮層、備份，一個應用程式全都有。它是 [VRCX](https://github.com/vrcx-team/VRCX) 的[姊妹專案](https://github.com/vrcx-team/VRCX/releases/tag/v2026.05.03)，由 VRCX 前任維護者之一從頭重寫而來。可直接匯入 VRCX 的資料與設定，VRCX 的功能幾乎都有，而且更快、更輕，多年累積的資料依然流暢。

此外還有：社交 AI（接入你常用的 AI 服務，回答關於你 VRChat 社交的問題）、依時間軸回顧每次出遊的活動、側邊欄模式、內建 Chatbox 等等。

## 主要特點

- **無縫遷移** — 自動匯入 VRCX 資料庫與設定，不更動 VRCX 原有資料庫，隨時可以切換回去
- **多年紀錄依然流暢** — 資料多到 VRCX 明顯變卡時，VRCX-0 依然流暢；老電腦、NAS 級小主機也能執行
- **記憶體用量比 VRCX 低約 50%–70%** — 背景模式僅需數十 MB，核心功能照常運作
- **比一個角色模型還小** — 下載 10 多 MB，安裝後 30 多 MB，不到 VRCX 的十分之一

### 與 VRCX 的差異

| 功能           | VRCX                                           | VRCX-0（+ 為新增）                                                                                   |
| -------------- | ---------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| **社交自動化** | 依是否獨處切換狀態；自動回覆加入申請           | + 定時規則、多條情境規則與優先順序、結束後還原原本狀態                                               |
| **通知**       | 桌面、語音、XSOverlay、OVR Toolkit、腕部懸浮層 | + 桌面疊加介面、Discord Webhook、勿擾模式；所有通道依事件獨立篩選                                    |
| **VR 懸浮層**  | 瀏覽器算繪（100 MB+）；OpenVR                  | + 原生算繪（數十 MB）；OpenXR（**WiVRn 實測通過**）                                                  |
| 螢幕截圖       | 檢視與搜尋中繼資料                             | + 格狀檢視、收藏、批次管理、匯出 ZIP、加框、傳送到 Discord                                           |
| 角色資訊       | 效能等級、檔案大小                             | + 完整效能指標，對照各平台上限                                                                       |
| 備份           | VRChat 登錄檔設定                              | + 資料庫定期備份、一鍵還原                                                                           |
| 好友位置       | 依同一房間分組                                 | + 世界檢視                                                                                           |
| 群組管理       | 逐一設定可見性                                 | + 批次退出、批次設定可見性；玩家列表顯示群組身分組                                                   |
| 主題           | 內建主題、預設主題色、自訂 CSS 檔案            | + 社群主題、背景圖片、應用程式內 CSS 編輯、自訂強調色                                                |
| 多帳號         | 多帳號遊戲紀錄混在一起                         | 遊戲紀錄依帳號分開儲存；用另一個帳號玩 VRChat 時互不影響；可依 profile 分別啟動 VRChat，各自保留登入 |

VRCX 的其他功能，VRCX-0 也幾乎都有。

### VRCX-0 獨有

#### 社交

- **社交 AI** — 洞察你的 VRChat 社交：常和誰一起玩、和誰漸行漸遠、何時最容易遇到好友；接入你常用的 AI 服務即可使用
- **活動** — 依時間軸回顧每次去過的世界、同房的人與當時的截圖；還能看到常遇見的路人
- **年度回顧** — 一年下來在 VRChat 玩了多久、常在幾點上線、去過哪些世界、和誰待得最久、認識了哪些新朋友，還有這一年拍下的照片
- **分享** — 世界收藏集、世界、角色、房間皆可產生分享連結

#### 遊戲中

- **Chatbox** — 內建類似 [VRCOSC](https://github.com/VolcanicArts/VRCOSC) 的 Chatbox 功能，不必另開軟體：輪播狀態與正在播放的歌曲；透過電腦藍牙直連手環或心率帶顯示心率，Apple Watch、Galaxy Watch 等手錶也能透過 [Pulsoid](https://pulsoid.net/) 接入（預計 2.38.0 發布）；送出的訊息可自動翻譯
- **把世界固定到側邊欄** — 隨時查看它的公開房間與好友所在房間，直接加入

#### 桌面

- **側邊欄模式** — 以窄側邊欄隨時留意好友動態；Windows、macOS 支援貼邊自動隱藏
- **桌面疊加介面** — 為桌面模式玩家準備的通知小視窗，取代系統通知；僅限 Windows
- **快捷鍵** — 常用操作不必碰滑鼠；Windows 支援全域快捷鍵

#### 資料與隱私

- **補錄遊戲紀錄** — 從 VRChat 本身的紀錄檔補回 VRCX-0 未執行期間的遊戲紀錄
- **鎖定** — 密碼鎖定介面，保護你的隱私

### 進階

- **MCP 伺服器** — 用 Claude、ChatGPT、Cursor 等 AI 工具查詢你的 VRChat 歷史：常和誰一起玩、在哪認識某人、好友通常幾點上線，詳見 [接入文件](guides/mcp.md)（英文）
- **整合 API** — 為第三方應用程式提供遊戲內即時資料，詳見 [進階文件](guides/integration-api.md)（英文）
- **自架記錄端（實驗性）** — 部署在你自己的伺服器上，VRCX-0 關閉期間持續記錄好友動態，下次開啟時自動補上，詳見 [部署說明](guides/recorder.zh-Hant.md)
- **無介面模式（Headless）** — 無介面執行，詳見 [進階文件](guides/headless.md)（英文）

## 安裝

在 [最新 Release](https://github.com/Map1en/VRCX-0/releases/latest) 下載對應平台的檔案：

| 平台                        | 檔案                                                                                                                                   |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Windows                     | `VRCX-0_<版本號>_windows_x86_64_setup.exe`                                                                                             |
| macOS（Apple 晶片）         | `VRCX-0_<版本號>_macos_aarch64.dmg`                                                                                                    |
| macOS（Intel）              | `VRCX-0_<版本號>_macos_x86_64.dmg`                                                                                                     |
| Linux                       | `.AppImage`、`.deb` 或 `.rpm`                                                                                                          |
| Arch Linux（AUR，社群維護） | [`vrcx-0-bin`](https://aur.archlinux.org/packages/vrcx-0-bin) 或 [`vrcx-0`](https://aur.archlinux.org/packages/vrcx-0)（從原始碼編譯） |

macOS 首次啟動若被系統阻擋，請前往 **系統設定 → 隱私權與安全性**，點選 **強制打開**。

### Linux

軟體介面的硬體加速預設關閉，可在 **設定 → 系統 → 硬體加速（實驗性）** 中開啟；若介面顯示異常，VRCX-0 會自動關閉硬體加速。NVIDIA 顯示卡在 X11 或 Hyprland 下通常無法使用。自行設定 `WEBKIT_DISABLE_DMABUF_RENDERER` 時不會顯示此選項。

## 隱私

為了改進軟體，VRCX-0 會收集匿名使用資訊，僅包含隨機產生的安裝 ID 與必要資訊，敏感內容在傳送前皆會去識別化。此功能預設開啟，可在 **設定 → 進階 → 收集匿名使用資訊** 中關閉。關閉後，每次更新仍會傳送一筆基本紀錄，用於統計活躍安裝數；若無法接受，建議不要使用本軟體。

詳見[隱私權政策](https://vrcx-0.dev/zh-Hant/privacy/)。

## 常見問題

<details>
<summary>macOS 和 Linux 上有 VRCX 的替代品嗎？</summary>

VRCX-0 支援 Windows、macOS（Apple Silicon 與 Intel）和 Linux。大部分功能三個平台都能使用，桌面疊加介面等少數功能僅限 Windows。

</details>

<details>
<summary>怎麼從 VRCX 遷移過來？還能切換回去嗎？</summary>

安裝 VRCX-0 後會自動匯入 VRCX 資料庫與設定。VRCX 原有資料庫不會被更動，隨時可以切換回去。

</details>

<details>
<summary>能用 ChatGPT、Claude 等 AI 分析我的 VRChat 資料嗎？</summary>

可以。VRCX-0 的社交 AI 接入你常用的 AI 服務即可使用；MCP 伺服器還能讓 Claude、ChatGPT/Codex、Cursor 等 AI 工具查詢你的本機歷史，詳見 [接入文件](guides/mcp.md)（英文）。

</details>

<details>
<summary>VR 裡能用嗎？</summary>

可以。VR 懸浮層提供腕部資訊面板與頭顯內通知，原生算繪，同時支援 OpenVR（SteamVR）與 OpenXR。

</details>

## 回饋與交流

- 交流與提問：[Discord](https://discord.gg/fehKP3SVPN)
- 問題回報與功能建議：[GitHub Issues](https://github.com/Map1en/VRCX-0/issues)
- 參與貢獻：VRCX-0 由社群一起建設，歡迎修正 bug 與貢獻新功能，詳見 [CONTRIBUTING.md](CONTRIBUTING.md)
- 開發部落格：[blog.vrcx-0.dev](https://blog.vrcx-0.dev/zh/)

## 技術架構

- 商業邏輯、VRChat 協定、儲存與背景工作全部由約 30 個 crate 組成的 Rust 工作區負責，React 19 介面只負責算繪
- 桌面版、無介面模式、MCP 伺服器與 社交 AI共用同一套執行環境
- Rust 與介面之間的 IPC 皆有型別定義，TypeScript 綁定由 Rust 自動產生
- CI 裡的架構測試守住分層邊界
- VR 懸浮層原生算繪，同時支援 OpenVR 與 OpenXR
- 兩個解析器也單獨發布，供其他 Rust 專案使用：VRChat 日誌解析 [vrchat-output-log](https://crates.io/crates/vrchat-output-log)、房間位置（location）解析 [vrchat-location](https://crates.io/crates/vrchat-location)；日誌解析也發布到 npm，供 Node.js 使用：[vrchat-output-log](https://www.npmjs.com/package/vrchat-output-log)
  [![vrchat-output-log on crates.io](https://img.shields.io/crates/v/vrchat-output-log?style=flat&label=vrchat-output-log&color=4c566a&labelColor=1f2328)](https://crates.io/crates/vrchat-output-log) [![vrchat-location on crates.io](https://img.shields.io/crates/v/vrchat-location?style=flat&label=vrchat-location&color=4c566a&labelColor=1f2328)](https://crates.io/crates/vrchat-location) [![vrchat-output-log on npm](https://img.shields.io/npm/v/vrchat-output-log?style=flat&label=npm%20vrchat-output-log&color=4c566a&labelColor=1f2328)](https://www.npmjs.com/package/vrchat-output-log)

完整說明請見 [ARCHITECTURE.md](ARCHITECTURE.md)（英文）。

## 從原始碼建置

以下步驟適用於參與開發，或在本機自行建置 VRCX-0。參與貢獻前，請先閱讀 [CONTRIBUTING.md](CONTRIBUTING.md)。

環境需求：Node.js ≥ 24.10、npm ≥ 11.5，以及透過 rustup 安裝的穩定版 Rust 工具鏈。
Windows 使用者還需安裝 **Visual Studio Build Tools**，並勾選 **「使用 C++ 的桌面開發」**。
Linux 使用者還需安裝 Tauri [前置需求](https://v2.tauri.app/start/prerequisites/#linux) 中列出的系統套件。

```bash
git clone https://github.com/Map1en/VRCX-0
cd VRCX-0

npm install
```

啟動開發伺服器：

```bash
npm run tauri:dev
```

建置發布版（略過簽署和安裝程式）：

```bash
npm run tauri:build -- --no-sign --no-bundle
```

## 授權條款

VRCX-0 採用 GNU General Public License v3.0（GPLv3）授權。

其中 [crates/vrchat-output-log](crates/vrchat-output-log) 下的 `vrchat-output-log` crate、[crates/vrchat-location](crates/vrchat-location) 下的 `vrchat-location` crate，以及由 [crates/vrchat-output-log-js](crates/vrchat-output-log-js) 建置的 npm 套件 `vrchat-output-log`，另採用 MIT 或 Apache-2.0 授權。

[![FOSSA Status](https://app.fossa.com/api/projects/git%2Bgithub.com%2FMap1en%2FVRCX-0.svg?type=shield)](https://app.fossa.com/projects/git%2Bgithub.com%2FMap1en%2FVRCX-0?ref=badge_large)

VRCX-0 未獲 VRChat Inc. 認可或背書。VRChat 及所有相關標誌均為 VRChat Inc. 的商標或註冊商標。
