# MCServerLauncher Future — Agent & Developer Guide

Authoritative specifications:
- System Design (SDS v2.4): [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md)
- Engineering & Migration Spec: [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md)
- Wire Protocol: `MCSLTeam/mcsl-future-protocol` (MFP v2)

## Stack & Baseline

- **Rust**: 2024 Edition (`rust-version = "1.85"`), Tokio, Axum 0.8, SeaORM (SQLite default / PostgreSQL optional), `rust-embed`
- **Web**: Node.js 24 LTS, pnpm 12 Workspace (`apps/*`, `packages/*`, no Turborepo), React 19, TypeScript, Vite, HeroUI, Tailwind CSS v4, Zustand, TanStack Query, xterm.js, Monaco Editor
- **Retired (Do Not Reintroduce)**: `.NET`, `WPF`, `Tauri`, `Next.js`, `Turborepo`, `shadcn/ui`

## Repository Layout

```text
MCServerLauncher-Future/
├── Cargo.toml                 # Cargo Workspace
├── package.json               # pnpm Workspace root scripts
├── pnpm-workspace.yaml        # apps/*, packages/*
├── .github/workflows/         # Path-isolated Rust & Web CI
├── docs/                      # SDS v2.4 & Engineering Spec
├── schemas/                   # Extension & protocol JSON Schemas
├── crates/
│   ├── protocol/              # MFP v2 types, 32B binary frames, 106 RPCs, 8 events, rpc.discover
│   ├── core/                  # Domain models, SeaORM repositories, Scoped FS
│   ├── daemon/                # mcsl-daemon (/api/v2, P0/P1/P2 scheduler, PTY, Log-only recovery)
│   ├── client/                # mcsl-client (IAM/RBAC, /proxy/{daemon_id}/api/v2 + TOFU, rust-embed WebUI)
│   ├── mcsl/                  # Unified single-binary entrypoint (--daemon-only / --client-only)
│   └── plugin-sdk/            # Thin Rust SDK for out-of-process plugins
├── apps/
│   ├── web/                   # React 19 + HeroUI + Vite pure Web SPA & WCO PWA
│   ├── designer/              # Visual extension & template designer
│   ├── market/                # Extension marketplace portal
│   └── registry/              # Extension index & distribution service
└── packages/
    ├── protocol-ts/           # TypeScript MFP v2 types & frame codec
    ├── locales/               # Shared i18n (@mcslteam/mcsl-locales)
    └── ui-kit/                # Shared HeroUI theme tokens & components
```

## Architectural Invariants

- **Strict Crate DAG**: `crates/protocol` has **no** HTTP, SQL/ORM, Tokio, or OS process dependencies. `crates/client` depends on `crates/protocol` and **never** couples to `crates/daemon` or `crates/core` internals.
- **Sole `/api/v2` Endpoint**: JSON-RPC 2.0 + 32-byte binary frames over WebSocket; no V1 fallback. Use `Subscribe-Buffer + Snapshot + Cursor` (`mcsl.event.replay`) and `P0` / `P1` / `P2` priority outbound scheduling (`mcsl.file.upload.ack` bounded window).
- **State & Security**: Keep `Desired State`, `Observed Process State`, and `Service Health State` strictly separated. Enforce Scoped FS path containment in `crates/core` / `crates/daemon` (frontend validation is UX-only). Run out-of-process plugins behind Capability Broker + OS sandbox boundaries.

## Verification & Commits

```bash
# Rust
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Web / pnpm
pnpm typecheck
pnpm lint
pnpm test

# Hygiene
git diff --check
```

- Use Conventional Commits: `type(scope): subject`.
- **Small-batch commits**: After completing each small, self-contained piece of functionality, stage and commit its related files as a single batch.
- **No auto-push**: Automatic `git commit` is allowed, but **never** run `git push` unless the user explicitly asks to push.
