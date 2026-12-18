<div align="center">

<img src="https://images.mcsl.com.cn/new/MCServerLauncherFuture.png" alt="MCServerLauncher Future Logo" width="112" height="112" />

# MCServerLauncher Future

**新一代 Minecraft 与通用控制台服务器管理套件 —— 全新设计、功能全面、简单上手。**

简体中文 | [English](README.md)

[![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-4ec820?style=flat-square)](LICENSE)
![平台](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?style=flat-square&logo=rust)
![WebUI](https://img.shields.io/badge/WebUI-React%2019%20%2B%20HeroUI-61dafb?style=flat-square&logo=react)

</div>

> **2.0 全量重构（`feat/full-rewrite`）**：MCServerLauncher Future 正在基于 **Rust + React (HeroUI)** 进行全量重构，交付内嵌纯 WebUI 的零依赖单文件产物（`mcsl`）。详见 [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md) 与 [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md)。

## 概览

MCServerLauncher Future 是新一代服务器管理软件，作为 [MCServerLauncher 2](https://github.com/MCSLTeam/MCSL2) 的下一世代产品，提供统一的多节点、多实例、控制台与文件管理体验。

## 架构组件

- **`mcsl`（`crates/mcsl`）**：单产物可执行入口，默认双启 `mcsl-client` 与 `mcsl-daemon`，也支持 `--daemon-only` / `--client-only` 独立运行。
- **`mcsl-daemon`（`crates/daemon`）**：单节点权威运行时，提供 `/api/v2` WebSocket（MFP v2 JSON-RPC 2.0 + 32-byte 二进制帧）、PTY 托管、多车道优先级调度与进程外插件运行。
- **`mcsl-client`（`crates/client`）**：多节点控制面，负责用户认证/RBAC、节点凭据库、`/proxy/{daemon_id}/api/v2` 零解析透明中继（含 TOFU 指纹钉扎）与静态 WebUI 托管。
- **WebUI（`apps/web/`）**：基于 React 19、Vite、HeroUI、Tailwind CSS v4、xterm.js 与 Monaco Editor 构建的纯客户端 SPA（支持 WCO 无边框 PWA）。
- **协议仓库（`mcsl-future-protocol`）**：独立维护 MFP v2 协议文档，与 `crates/protocol` 保持同步。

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

本项目采用 [Apache License, Version 2.0](LICENSE) 进行分发。

版权所有 © 2022-2026 MCSLTeam。保留所有权利。
