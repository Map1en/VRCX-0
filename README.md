<div align="center">

# <img src="images/brand/VRCX-0.png" alt="VRCX-0 Logo" width="25"> VRCX-0

### Faster. Better. Works with AI.

English | [Français](README.fr-FR.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-Hant.md) | [日本語](README.ja-JP.md) | [한국어](README.ko-KR.md)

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

A desktop toolbox for VRChat — friends and instances, worlds and avatars, screenshots, groups, notifications, chatbox, VR overlay and backups, all in one app. It's a [sibling project](https://github.com/vrcx-team/VRCX/releases/tag/v2026.05.03) of [VRCX](https://github.com/vrcx-team/VRCX), rewritten from the ground up by one of VRCX's former maintainers. It brings over your VRCX data and settings, does nearly everything VRCX does, and stays fast and light even with years of history.

On top of that: Social AI that answers questions about your VRChat social life through the AI service you already use, an Activity timeline of every visit, Sidebar Mode, built-in chatbox features, and more.

## Highlights

- **Seamless migration** — imports your VRCX database and settings
  automatically; VRCX's own database is never modified, so you can switch back
  at any time
- **Years of history stay smooth** — data that makes VRCX sluggish runs
  smoothly in VRCX-0, even on low-end PCs and home servers
- **About 50%–70% less memory than VRCX** — just tens of MB in background
  mode, with all core features still running
- **Smaller than a single avatar bundle** — just over 10 MB to download, just
  over 30 MB installed; less than a tenth the size of VRCX

### Compared with VRCX

| Feature               | VRCX                                                                   | VRCX-0 (+ = added)                                                                                                                          |
| --------------------- | ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| **Social automation** | Switch status when alone or with others; auto-reply to invite requests | + Schedules, multiple context rules with priorities, previous status restored                                                               |
| **Notifications**     | Desktop, TTS, XSOverlay, OVR Toolkit, wrist overlay                    | + Desktop Overlay, Discord webhooks, Do Not Disturb; per-event filtering on every channel                                                   |
| **VR overlay**        | Browser-rendered (100 MB+); OpenVR                                     | + Native rendering (tens of MB); OpenXR (**tested with WiVRn**)                                                                             |
| Screenshots           | View and search metadata                                               | + Grid view, favorites, batch management, ZIP export, frames, send to Discord                                                               |
| Avatar details        | Performance rank and file size                                         | + Full performance stats against each platform's limits                                                                                     |
| Backup                | VRChat registry settings                                               | + Scheduled database backups, one-click restore                                                                                             |
| Friend locations      | Group friends by instance                                              | + Worlds view                                                                                                                               |
| Group management      | Set visibility one group at a time                                     | + Batch leave and batch visibility; group roles in the player list                                                                          |
| Themes                | Built-in themes, preset theme colors, custom CSS file                  | + Community themes, background image, in-app CSS editor, custom accent color                                                                |
| Multiple accounts     | Game logs from all accounts mixed together                             | Game log kept per account; play VRChat on another account without affecting this one; run separate VRChat profiles, each with its own login |

Nearly everything else VRCX does, VRCX-0 does too.

### Only in VRCX-0

#### Social

- **Social AI** — insights into your VRChat social life: who you play with
  most, who you're drifting away from, when friends are most likely online;
  just connect the AI service you already use
- **Activity** — look back on each visit on a timeline, with the world, who was
  there, and your screenshots; see the non-friends you keep running into
- **Year in review** — look back on your year in VRChat: how much you played and
  when, the worlds you visited, the friends you spent the most time with, the
  new friends you made, and your photos
- **Sharing** — share links for world collections, worlds, avatars, and
  instances

#### While you play

- **Chatbox** — built-in chatbox features like those in [VRCOSC](https://github.com/VolcanicArts/VRCOSC), with no extra
  app to run: rotate your status and the song that's playing, show your heart
  rate straight from a band or chest strap over your PC's Bluetooth, or from an
  Apple Watch, Galaxy Watch and more via [Pulsoid](https://pulsoid.net/)
  (coming in 2.38.0), and translate the messages you send automatically
- **Pinned worlds** — pin a world to the sidebar to see its public instances
  and which friends are there, and join from right there

#### On your desktop

- **Sidebar Mode** — keep an eye on friends from a narrow sidebar; docks to the
  screen edge and auto-hides on Windows and macOS
- **Desktop Overlay** — a small desktop window of recent notifications for
  desktop-mode players, in place of system notifications; Windows only
- **Keyboard shortcuts** — common actions without the mouse; global hotkey on
  Windows

#### Data and privacy

- **Game Log import** — fill in the Game Log from VRChat's own logs for times
  VRCX-0 wasn't running
- **Lock** — lock the interface with a code to protect your privacy

### For advanced users

- **MCP server** — ask Claude, ChatGPT, Cursor and other AI tools about your
  VRChat history: who you play with most, where you met someone, when friends
  are usually online; see [guides/mcp.md](guides/mcp.md)
- **Integration API** — real-time in-game data for third-party apps; see
  [guides/integration-api.md](guides/integration-api.md)
- **Self-hosted Recorder (experimental)** — runs on your own server and keeps
  your Feed recording while VRCX-0 is closed; the gap fills in the next time
  you open it; see [guides/recorder.md](guides/recorder.md)
- **Headless mode** — run without a UI; see
  [guides/headless.md](guides/headless.md)

## Install

Grab the file for your platform from the [latest release](https://github.com/Map1en/VRCX-0/releases/latest):

| Platform                               | File                                                                                                                                        |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Windows                                | `VRCX-0_<version>_windows_x86_64_setup.exe`                                                                                                 |
| macOS (Apple Silicon)                  | `VRCX-0_<version>_macos_aarch64.dmg`                                                                                                        |
| macOS (Intel)                          | `VRCX-0_<version>_macos_x86_64.dmg`                                                                                                         |
| Linux                                  | `.AppImage`, `.deb`, or `.rpm`                                                                                                              |
| Arch Linux (AUR, community-maintained) | [`vrcx-0-bin`](https://aur.archlinux.org/packages/vrcx-0-bin) or [`vrcx-0`](https://aur.archlinux.org/packages/vrcx-0) (builds from source) |

On macOS, if the first launch is blocked, open **System Settings → Privacy &
Security** and click **Open Anyway**.

### Linux

Hardware acceleration for the app interface is off by default. Turn it on under
**Settings → System → Hardware acceleration (experimental)**; if the interface
doesn't display properly, VRCX-0 turns it back off automatically. NVIDIA GPUs
on X11 or Hyprland usually can't use it. Setting
`WEBKIT_DISABLE_DMABUF_RENDERER` yourself hides this option.

## Privacy

To help improve the app, VRCX-0 collects anonymous usage information: a random
install ID and only the information it needs. Sensitive data is removed before
anything is sent. It's on by default; turn it off under **Settings → Advanced →
Collect Anonymous Usage Information**. Even when it's off, VRCX-0 still sends
one basic record after each update, so active installs can be counted. If
you're not comfortable with that, this software may not be the right fit for
you.

For details, see the [Privacy Policy](https://vrcx-0.dev/privacy/).

## FAQ

<details>
<summary>Is there a VRCX alternative for macOS and Linux?</summary>

VRCX-0 runs on Windows, macOS (Apple Silicon and Intel) and Linux. Most
features work on all three; a few, such as the Desktop Overlay, are Windows
only.

</details>

<details>
<summary>How do I move from VRCX? Can I go back?</summary>

Install VRCX-0 and it imports your VRCX database and settings automatically.
VRCX's own database is never modified, so you can switch back at any time.

</details>

<details>
<summary>Can I use ChatGPT, Claude or other AI with my VRChat data?</summary>

Yes. Social AI in VRCX-0 works with the AI service you already use, and the
MCP server lets AI tools such as Claude, ChatGPT/Codex and Cursor query your
local history. See [guides/mcp.md](guides/mcp.md).

</details>

<details>
<summary>Does it work in VR?</summary>

Yes. The VR overlay adds a wrist panel and notifications in your headset. It
renders natively and supports both OpenVR (SteamVR) and OpenXR.

</details>

## Feedback

- Questions and chat: [Discord](https://discord.gg/fehKP3SVPN)
- Bug reports and feature requests: [GitHub Issues](https://github.com/Map1en/VRCX-0/issues)
- Contributing: VRCX-0 is built together with its community, and bug fixes and features are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md)
- Dev blog: [blog.vrcx-0.dev](https://blog.vrcx-0.dev/en/)

## How it's built

- A Rust workspace of about 30 crates owns all business logic, the VRChat protocol, storage and background work; the React 19 interface only renders
- One runtime powers the desktop app, headless mode, the MCP server and the AI assistant
- IPC between Rust and the interface is fully typed, with TypeScript bindings generated from Rust
- Layer boundaries are enforced by architecture tests in CI
- The VR overlay renders natively and supports both OpenVR and OpenXR
- Two parsers are also published on their own for other Rust projects: [vrchat-output-log](https://crates.io/crates/vrchat-output-log) for VRChat logs and [vrchat-location](https://crates.io/crates/vrchat-location) for instance locations. The log parser is also on npm as [vrchat-output-log](https://www.npmjs.com/package/vrchat-output-log) for Node.js
  [![vrchat-output-log on crates.io](https://img.shields.io/crates/v/vrchat-output-log?style=flat&label=vrchat-output-log&color=4c566a&labelColor=1f2328)](https://crates.io/crates/vrchat-output-log) [![vrchat-location on crates.io](https://img.shields.io/crates/v/vrchat-location?style=flat&label=vrchat-location&color=4c566a&labelColor=1f2328)](https://crates.io/crates/vrchat-location) [![vrchat-output-log on npm](https://img.shields.io/npm/v/vrchat-output-log?style=flat&label=npm%20vrchat-output-log&color=4c566a&labelColor=1f2328)](https://www.npmjs.com/package/vrchat-output-log)

See [ARCHITECTURE.md](ARCHITECTURE.md) for the full picture.

## Building from source

Use these steps to contribute or build VRCX-0 locally. Before contributing, see [CONTRIBUTING.md](CONTRIBUTING.md). If you're using an AI assistant, have it read that file first too.

Requirements: Node.js ≥ 24.10, npm ≥ 11.5, and a stable Rust toolchain via rustup.
On Windows, also install **Visual Studio Build Tools** with the **Desktop development with C++** workload.
On Linux, also install the system packages listed in Tauri's [prerequisites](https://v2.tauri.app/start/prerequisites/#linux).

```bash
git clone https://github.com/Map1en/VRCX-0
cd VRCX-0

npm install
```

Start the dev server:

```bash
npm run tauri:dev
```

Build for release (skip code signing and installer):

```bash
npm run tauri:build -- --no-sign --no-bundle
```

## License

VRCX-0 is licensed under the GNU General Public License v3.0 (GPLv3).

The `vrchat-output-log` and `vrchat-location` crates in [crates/vrchat-output-log](crates/vrchat-output-log) and [crates/vrchat-location](crates/vrchat-location), and the `vrchat-output-log` npm package built from [crates/vrchat-output-log-js](crates/vrchat-output-log-js), are licensed separately under MIT or Apache-2.0.

[![FOSSA Status](https://app.fossa.com/api/projects/git%2Bgithub.com%2FMap1en%2FVRCX-0.svg?type=shield)](https://app.fossa.com/projects/git%2Bgithub.com%2FMap1en%2FVRCX-0?ref=badge_large)

VRCX-0 is not endorsed by VRChat Inc. VRChat and all associated properties are
trademarks or registered trademarks of VRChat Inc.
