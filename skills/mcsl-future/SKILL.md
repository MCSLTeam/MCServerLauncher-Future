---
name: mcsl-future
description: Guides work that changes or reviews MCServerLauncher Future domain behavior, MFP v2 protocol, Rust crates, or WebUI architecture on feat/full-rewrite.
---

# MCServerLauncher Future

## Quick Start

1. Read [PROJECT_PLAN.md](../../PROJECT_PLAN.md).
2. Read [RULES.md](../../RULES.md).
3. Declare touched areas before editing.
4. Preserve the crate boundaries and MFP v2 invariants below.
5. Run the smallest relevant verification (`cargo` / `pnpm` + `git diff --check`).

## Invariants

- **Single `/api/v2` Endpoint**: JSON-RPC 2.0 + 32-byte binary frames over WebSocket; no V1 fallback.
- **Crate Boundaries**: `crates/protocol` has no HTTP/SQL/OS deps; `crates/client` never couples to `crates/daemon` internals and relays via `/proxy/{daemon_id}/api/v2` with TOFU pinning.
- **Sync & Scheduling**: `Subscribe-Buffer + Snapshot + Cursor` (`mcsl.event.replay`) and `P0` / `P1` / `P2` multi-lane outbound priority scheduling (`mcsl.file.upload.ack` bounded window).
- **State Separation**: Keep `Desired State`, `Observed Process State`, and `Service Health State` strictly separated; support `Log-only` restart degradation.
- **Scoped FS & Plugin Isolation**: Enforce path containment in `crates/core` / `crates/daemon`; run out-of-process plugins behind Capability Broker + OS sandbox boundaries.
- **Frontend Stack**: React 19 + TypeScript + Vite + HeroUI + Tailwind CSS v4 + Zustand + TanStack Query + xterm.js + Monaco Editor (no `shadcn/ui`, no `Next.js`, no `Tauri`, no `Turborepo`).

## Verification

- Rust: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
- Web: `pnpm typecheck && pnpm lint && pnpm test`
- Hygiene: `git diff --check`
