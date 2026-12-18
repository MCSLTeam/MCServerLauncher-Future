<div align="center">

<img src="https://images.mcsl.com.cn/new/MCServerLauncherFuture.png" alt="MCServerLauncher Future Logo" width="112" height="112" />

# MCServerLauncher Future

**Next-generation server management suite — Redefined, Versatile, Easy to use.**

English | [简体中文](README_ZH.md)

[![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-4ec820?style=flat-square)](LICENSE)
![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?style=flat-square&logo=rust)
![WebUI](https://img.shields.io/badge/WebUI-React%2019%20%2B%20HeroUI-61dafb?style=flat-square&logo=react)

</div>

> **2.0 Full Rewrite (`feat/full-rewrite`)**: MCServerLauncher Future is being rewritten in **Rust + React (HeroUI)** as a single zero-dependency binary (`mcsl`) with an embedded pure WebUI. See [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md) and [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md).

## Overview

MCServerLauncher Future is the next generation of server management software for Minecraft servers and general console applications, evolving from [MCServerLauncher 2](https://github.com/MCSLTeam/MCSL2).

## Architecture

- **`mcsl` (`crates/mcsl`)**: Unified single-binary distribution launching both `mcsl-client` and `mcsl-daemon` by default, or standalone via `--daemon-only` / `--client-only`.
- **`mcsl-daemon` (`crates/daemon`)**: Authoritative single-node runtime providing `/api/v2` WebSocket (MFP v2 JSON-RPC 2.0 + 32-byte binary frames), PTY supervision, multi-lane scheduling, and out-of-process plugins.
- **`mcsl-client` (`crates/client`)**: Multi-node control plane with IAM/RBAC, encrypted credential vault, `/proxy/{daemon_id}/api/v2` transparent WebSocket relay with TOFU pinning, and embedded static WebUI.
- **WebUI (`apps/web/`)**: Pure client-side SPA built with React 19, Vite, HeroUI, Tailwind CSS v4, xterm.js, and Monaco Editor (WCO borderless PWA supported).
- **Protocol (`mcsl-future-protocol`)**: Standalone MFP v2 specification repository kept in sync with `crates/protocol`.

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

Distributed under the [Apache License, Version 2.0](LICENSE).

Copyright © 2022-2026 MCSLTeam. All rights reserved.
