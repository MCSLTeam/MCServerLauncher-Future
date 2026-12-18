![大头图](https://socialify.git.ci/MCSLTeam/MCServerLauncher-Future/image?description=1&descriptionEditable=MCSL%E7%9A%84%E5%85%A8%E6%96%B0%E7%89%88%E6%9C%AC%E3%80%82%E5%AE%8C%E5%85%A8%E9%87%8D%E6%96%B0%E8%AE%BE%E8%AE%A1%EF%BC%8C%E5%8A%9F%E8%83%BD%E5%85%A8%E9%9D%A2%EF%BC%8C%E7%AE%80%E5%8D%95%E4%B8%8A%E6%89%8B%E3%80%82&font=Jost&logo=https%3A%2F%2Fimages.mcsl.com.cn%2Fnew%2FMCServerLauncherFuture.png&name=1&pattern=Circuit%20Board&theme=Auto)  
中文 | [English](README.md)

[![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue?color=#4ec820)](LICENSE)
![平台 Windows | macOS | Linux](https://img.shields.io/badge/Platform-Windows%20|%20Linux%20|%20macOS-blue?color=#4ec820)

> **2.0 全量重构（`feat/full-rewrite`）**：MCServerLauncher Future 正在基于 **Rust + React (HeroUI)** 进行全量重构，交付内嵌纯 WebUI 的零依赖单文件产物（`mcsl`）。详见 [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md) 与 [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md)。

## 概览

MCServerLauncher Future 是新一代服务器管理软件，作为 [MCServerLauncher 2](https://github.com/MCSLTeam/MCSL2) 的下一世代产品，提供统一的多节点、多实例、控制台与文件管理体验。

## 架构组件

- **`mcsl`（`crates/mcsl`）**：单产物可执行入口，默认双启 `mcsl-client` 与 `mcsl-daemon`，也支持 `--daemon-only` / `--client-only` 独立运行。
- **`mcsl-daemon`（`crates/daemon`）**：单节点权威运行时，提供 `/api/v2` WebSocket（MFP v2 JSON-RPC 2.0 + 32-byte 二进制帧）、PTY 托管、多车道优先级调度与进程外插件运行。
- **`mcsl-client`（`crates/client`）**：多节点控制面，负责用户认证/RBAC、节点凭据库、`/proxy/{daemon_id}/api/v2` 零解析透明中继（含 TOFU 指纹钉扎）与静态 WebUI 托管。
- **WebUI（`web/`）**：基于 React 19、Vite、HeroUI、Tailwind CSS v4、xterm.js 与 Monaco Editor 构建的纯客户端 SPA（支持 WCO 无边框 PWA）。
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
