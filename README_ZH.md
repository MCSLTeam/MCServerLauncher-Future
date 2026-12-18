<div align="center">

<img src="assets/MCServerLauncherFuture.svg" alt="MCServerLauncher Future Logo" width="112" height="112" />

# MCServerLauncher Future

**新一代 Minecraft 与通用控制台服务器管理套件 —— 全新设计、功能全面、简单上手。**

简体中文 | [English](README.md)

[![AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0%20%2B%20Commercial-4ec820?style=flat-square)](LICENSE)
![平台](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?style=flat-square&logo=rust)
![WebUI](https://img.shields.io/badge/WebUI-React%2019%20%2B%20HeroUI-61dafb?style=flat-square&logo=react)

</div>

> **2.0 全量重构（`feat/full-rewrite`）**：MCServerLauncher Future 正在基于 **Rust + React (HeroUI)** 进行全量重构，交付内嵌纯 WebUI 的零依赖单文件产物（`mcsl`）。

## 概览

MCServerLauncher Future 是新一代服务器管理软件，作为 [MCServerLauncher 2](https://github.com/MCSLTeam/MCSL2) 的下一世代产品，提供统一的多节点、多实例、控制台与文件管理体验。

## 核心特性

- **单文件零依赖部署**：内置完整 WebUI 的单一可执行文件，开箱即用，也支持节点端与控制端独立部署。
- **多节点与多实例管理**：在一个统一界面中集中管理多台主机上的 Minecraft 服务端及通用控制台进程，内置基于角色的权限控制（RBAC）。
- **实时终端与状态监控**：基于 `xterm.js` 的低延迟交互式 PTY 控制台，实时查看进程状态与资源占用。
- **内置文件管理与编辑器**：在浏览器中直接浏览、上传/下载文件，并通过 Monaco Editor 在线编辑服务端配置。
- **现代化 WebUI 与 PWA**：基于 React 19 + HeroUI 的响应式界面，支持 WCO 无边框 PWA 桌面级体验与多语言国际化。
- **可扩展插件生态**：支持沙箱隔离的进程外插件机制，并配套扩展模板设计器与插件市场。

## 运行环境

- **操作系统**：
  - **Windows**：Windows 10 / 11 或 Windows Server 2019+（`x86_64`、`ARM64`）
  - **Linux**：主流发行版，`glibc 2.28+`（`x86_64`、`ARM64`）
  - **macOS**：macOS 12+（`x86_64`、Apple Silicon `ARM64`）
- **运行时依赖**：**无** —— 内嵌完整 WebUI 的单一可执行文件，无需预装 .NET、Node.js 或外部 WebView。
- **浏览器（WebUI / PWA）**：现代 Chromium 内核浏览器（Chrome / Edge 110+）、Firefox 115+ 或 Safari 16.4+。
- **托管服务端依赖（按需）**：仅需按你实际运行的服务端安装对应环境（例如运行 Minecraft 服务端所需的 Java `8–25`）。

## 开发环境要求

- **Rust**：Stable 工具链（`2024` Edition，MSRV `1.85+`）
- **Node.js & pnpm**：Node.js `24 LTS` + `pnpm` `12+`

## 贡献

- 国际化翻译：<https://translate.mcsl.com.cn/engage/mcsl-future/>
- 问题反馈：[提交 Issue](https://github.com/MCSLTeam/MCServerLauncher-Future/issues/new/choose)
- 代码贡献：[提交 Pull Request](https://github.com/MCSLTeam/MCServerLauncher-Future/compare)

## 联系我们

- 电子邮件：[services@mcsl.com.cn](mailto:services@mcsl.com.cn)
- QQ群1：[733951376](https://qm.qq.com/q/WtVCQWSBEe)
- QQ群2：[1025218881](https://qm.qq.com/q/V2blZlJOee)

## 开源许可证

- **核心程序**（`mcsl`、`mcsl-daemon`、`mcsl-client`、`apps/*`）：采用 [GNU Affero General Public License v3.0 only](LICENSE)（`AGPL-3.0-only`）许可。如需闭源商用、OEM 贴牌或 SaaS 托管豁免，请联系 [services@mcsl.com.cn](mailto:services@mcsl.com.cn) 获取商业许可。
- **SDK 与协议库**（`crates/protocol`、`crates/plugin-sdk`、`@mcslteam/mcsl-protocol-ts`）：采用 [Apache License, Version 2.0](LICENSE-APACHE)（`Apache-2.0`）许可。
- **贡献协议**：向本仓库提交 Pull Request 即表示同意 [MCSLTeam CLA](CLA.md)。

版权所有 © 2022-2026 MCSLTeam。保留所有权利。
