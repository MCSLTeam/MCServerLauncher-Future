# MCServerLauncher-Future Agent Guide

Guide for agents working on MCServerLauncher-Future (`feat/full-rewrite` / 2.0 Rust + WebUI rewrite).

## Fast Start

1. Read [PROJECT_PLAN.md](PROJECT_PLAN.md) for product direction, scope, and fixed invariants.
2. Read [RULES.md](RULES.md) and declare touched areas before making changes.
3. Read [EXECUTE_PLAN.md](EXECUTE_PLAN.md) for current phase status and backlog.
4. Read [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md) (SDS v2.4) and [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md) for architecture details.
5. Use [CLAUDE.md](CLAUDE.md) as the compact index when context is tight.

Common touched areas: `docs`, `agent-docs`, `protocol`, `core`, `daemon`, `client`, `mcsl`, `plugin-sdk`, `web`, `packages`, `ecosystem`, `workflow`.

## Project Overview

- **Repository**: `MCServerLauncher-Future`
- **Backend / Single Binary**: Rust (2024 Edition, `rust-version = "1.85"`), Tokio, Axum, SeaORM (SQLite/PostgreSQL), `rust-embed`
- **Frontend**: React 19, TypeScript, Vite, HeroUI, Tailwind CSS v4, Zustand, TanStack Query, xterm.js, Monaco Editor (pnpm Workspace, no Turborepo)
- **Protocol**: MFP v2 over `/api/v2` WebSocket (JSON-RPC 2.0 + 32-byte binary frames)
- **License**: Apache-2.0 (`MCSLTeam`, 2022-2026)

## Essential Commands

```bash
# Rust workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p mcsl -- --help

# pnpm workspace (Node.js 24 LTS + pnpm 12)
pnpm install
pnpm typecheck
pnpm lint
pnpm test
pnpm build:web

# Final hygiene
git diff --check
git status --short --branch
```

## Project Structure

```text
MCServerLauncher-Future/
├── Cargo.toml                 # Cargo Workspace (Rust 2024 Edition)
├── package.json               # pnpm Workspace root scripts
├── pnpm-workspace.yaml        # web/, packages/*, tools/designer, apps/market, services/registry
├── .github/workflows/         # Path-isolated Rust & Web CI workflows
├── docs/                      # SDS v2.4, Engineering Spec, and notices
├── schemas/                   # Extension & protocol JSON Schemas
├── crates/
│   ├── protocol/              # MFP v2 types, 32-byte binary frames, 106 RPCs, 8 events, rpc.discover
│   ├── core/                  # Domain models, SeaORM repositories, Scoped FS
│   ├── daemon/                # mcsl-daemon (/api/v2, P0/P1/P2 scheduler, PTY, Log-only recovery)
│   ├── client/                # mcsl-client (IAM/RBAC, /proxy/{daemon_id}/api/v2 + TOFU, rust-embed WebUI)
│   ├── mcsl/                  # Unified single-binary entrypoint (--daemon-only / --client-only)
│   └── plugin-sdk/            # Thin Rust SDK for out-of-process plugins
├── web/                       # React 19 + HeroUI + Vite pure Web SPA & WCO PWA
├── packages/
│   ├── protocol-ts/           # TypeScript MFP v2 types & frame codec
│   ├── locales/               # Shared i18n (@repo/locales)
│   └── ui-kit/                # Shared HeroUI theme tokens & components
├── tools/designer/            # Visual extension & template designer
├── apps/market/               # Extension marketplace portal
└── services/registry/         # Extension index & distribution service
```

## Commit & Review Discipline

- Use Conventional Commits: `type(scope): subject`.
- Never bypass `crates/protocol` dependency purity or couple `crates/client` directly to `crates/daemon` internals.
- Keep `AGENTS.md`, `CLAUDE.md`, `RULES.md`, `PROJECT_PLAN.md`, and `EXECUTE_PLAN.md` synchronized with any structural changes.
