# MCServerLauncher Future Project Plan

## Product Direction

MCServerLauncher Future (`mcsl-future`) is a cross-platform server management suite for Minecraft servers and general console applications. The 2.0 full rewrite consolidates the platform into a **Rust single-binary distribution** (`mcsl`) embedding a pure **React 19 + HeroUI WebUI**, backed by `mcsl-daemon` (single-node authoritative runtime) and `mcsl-client` (multi-node control plane, IAM/RBAC, transparent WebSocket relay with TOFU pinning, and static WebUI host).

## Authoritative Specifications

- **System Design Specification (SDS v2.4)**: [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md)
- **Engineering & Migration Specification**: [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md)
- **Wire Protocol Repository**: `MCSLTeam/mcsl-future-protocol` (MFP v2)

## Scope

- **Unified Binary (`crates/mcsl`)**: Zero-dependency executable launching `mcsl-client` + `mcsl-daemon` together by default (skipping browser/PWA launch on headless terminals), or individually via `--daemon-only` / `--client-only`.
- **Protocol (`crates/protocol`)**: MFP v2 over `/api/v2` WebSocket (JSON-RPC 2.0 + 32-byte binary frames), 106 built-in RPCs across 21 domains, 8 typed events, `mcsl.event.replay` + `cursor` gapless sync, and OpenRPC `rpc.discover`.
- **Core & Daemon (`crates/core`, `crates/daemon`)**: `Instance` / `Process` / `Runtime` / `Operation` / `LeaseLock` domain models, SeaORM (SQLite default / PostgreSQL optional), Scoped File I/O, multi-lane outbound priority scheduler (`P0` Control / `P1` Realtime / `P2` Bulk), process verification with `Log-only` restart degradation, and out-of-process plugin hosting.
- **Client & Relay (`crates/client`)**: User auth/RBAC, node registry, encrypted credential vault, `/proxy/{daemon_id}/api/v2` zero-parse transparent WebSocket relay with TOFU certificate pinning, `rust-embed` WebUI hosting, and optional desktop tray.
- **WebUI & Ecosystem (`apps/web/`, `apps/designer/`, `apps/market/`, `apps/registry/`, `packages/*`)**: Pure client-side SPA (React 19, Vite, HeroUI, Tailwind CSS v4, Zustand, TanStack Query, xterm.js, Monaco Editor, WCO borderless PWA) plus migrated extension tooling.

## Out Of Scope

- Legacy `.NET 10`, `WPF`, `Tauri`, `Next.js`, `Turborepo`, and `shadcn/ui` stacks are retired and must not be reintroduced.
- Microservice decomposition of the daemon core is out of scope (Modular Monolith).

## Fixed Invariants

- **Strict Crate Dependency DAG**: `crates/protocol` has zero HTTP, database, or OS process dependencies. `crates/core` -> `crates/protocol`; `crates/daemon` -> `crates/core` + `crates/protocol`; `crates/client` -> `crates/protocol` (never couples to `crates/daemon` internals); `crates/mcsl` -> `crates/client` + `crates/daemon`.
- **Single `/api/v2` Protocol**: JSON-RPC 2.0 + 32-byte binary frames only; no V1 fallback or envelope heuristics.
- **Subscribe-Buffer + Snapshot + Cursor**: Clients subscribe before snapshot and replay gaps via `mcsl.event.replay` (`cursor`) to avoid state races.
- **Multi-Lane Outbound Scheduling**: `P0` (Control), `P1` (Realtime PTY/logs/metrics), and `P2` (Bulk file transfers with `mcsl.file.upload.ack` bounded in-flight window) prevent head-of-line starvation.
- **Daemon Authority & Scoped FS**: Frontend validation is UX-only; `mcsl-daemon` enforces all permissions, path containment, and lease locks.
- **Latest Stable / LTS Baseline**: Rust 2024 Edition (`rust-version = "1.85"`), Node.js 24 LTS, pnpm Workspace (no Turborepo); no `alpha`/`beta`/`rc`/`nightly` in production baselines.
- **Commit Format**: Conventional Commits (`type(scope): subject`).
