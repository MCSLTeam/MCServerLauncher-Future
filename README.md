<div align="center">

<img src="assets/MCServerLauncherFuture.svg" alt="MCServerLauncher Future Logo" width="112" height="112" />

# MCServerLauncher Future

**Next-generation server management suite — Redefined, Versatile, Easy to use.**

English | [简体中文](README_ZH.md)

[![AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0%20%2B%20Commercial-4ec820?style=flat-square)](LICENSE)
![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?style=flat-square&logo=rust)
![WebUI](https://img.shields.io/badge/WebUI-React%2019%20%2B%20HeroUI-61dafb?style=flat-square&logo=react)

</div>

> **2.0 Full Rewrite (`feat/full-rewrite`)**: MCServerLauncher Future is being rewritten in **Rust + React (HeroUI)** as a single zero-dependency binary (`mcsl`) with an embedded pure WebUI.

## Overview

MCServerLauncher Future is the next generation of server management software for Minecraft servers and general console applications, evolving from [MCServerLauncher 2](https://github.com/MCSLTeam/MCSL2).

## Features

- **Single-Binary Deployment**: Ship and run one zero-dependency executable with built-in WebUI, or run node and control plane independently.
- **Multi-Node & Instance Management**: Manage Minecraft servers and general console processes across multiple hosts from a single unified interface with role-based access control (RBAC).
- **Real-Time Terminal & Monitoring**: Low-latency interactive PTY console powered by `xterm.js`, live process status, and resource telemetry.
- **Built-In File Manager & Editor**: Browse, upload/download, and safely edit server configuration files directly in the browser with Monaco Editor.
- **Desktop-Like WebUI & PWA**: Responsive React 19 + HeroUI interface with Window Controls Overlay (WCO) borderless PWA support and multi-language localization.
- **Extensible Plugin Ecosystem**: Extend functionality with sandboxed out-of-process plugins, plus dedicated template/extension designer and marketplace tooling.

## Runtime Requirements

- **Operating System**:
  - **Windows**: Windows 10 / 11 or Windows Server 2019+ (`x86_64`, `ARM64`)
  - **Linux**: Modern distributions with `glibc 2.28+` (`x86_64`, `ARM64`)
  - **macOS**: macOS 12+ (`x86_64`, Apple Silicon `ARM64`)
- **Runtime Dependencies**: **None** — distributed as a standalone single binary with embedded WebUI (no .NET, Node.js, or external WebView required).
- **Browser (for WebUI / PWA)**: Any modern Chromium-based browser (Chrome / Edge 110+), Firefox 115+, or Safari 16.4+.
- **Managed Servers (Optional)**: Install the corresponding runtime only for the servers you manage (e.g., Java `8–25` for Minecraft servers).

## Development Requirements

- **Rust**: Stable toolchain (`2024` edition, MSRV `1.85+`)
- **Node.js & pnpm**: Node.js `24 LTS` + `pnpm` `12+`

## Contribute

- Translations: <https://translate.mcsl.com.cn/engage/mcsl-future/>
- Issues: [Open an issue](https://github.com/MCSLTeam/MCServerLauncher-Future/issues/new/choose)
- Pull Requests: [Submit a PR](https://github.com/MCSLTeam/MCServerLauncher-Future/compare)

## Contact

- Email: [services@mcsl.com.cn](mailto:services@mcsl.com.cn)
- QQ Group 1: [733951376](https://qm.qq.com/q/WtVCQWSBEe)
- QQ Group 2: [1025218881](https://qm.qq.com/q/ljxb0XpSEi)

## License

- **Core Applications** (`mcsl`, `mcsl-daemon`, `mcsl-client`, `apps/*`): Licensed under the [GNU Affero General Public License v3.0 only](LICENSE) (`AGPL-3.0-only`). For closed-source commercial, OEM, or hosted SaaS licensing without AGPL-3.0 obligations, please contact [services@mcsl.com.cn](mailto:services@mcsl.com.cn).
- **SDK & Protocol Libraries** (`crates/protocol`, `crates/plugin-sdk`, `@mcslteam/mcsl-protocol-ts`): Licensed under the [Apache License, Version 2.0](LICENSE-APACHE) (`Apache-2.0`).
- **Contributions**: By submitting a Pull Request, you agree to the [MCSLTeam CLA](CLA.md).

Copyright © 2022-2026 MCSLTeam. All rights reserved.
