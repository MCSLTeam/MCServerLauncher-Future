# MCServerLauncher Future Execute Plan

## Current Status

- **Branch**: `feat/full-rewrite`
- **Phase 1 (Workspace Skeleton & Legacy Cleanup)**: **Completed**
  - Legacy `.NET / WPF` directories, solution files, and obsolete workflows removed while preserving full Git history.
  - Cargo Workspace (`crates/protocol`, `crates/core`, `crates/daemon`, `crates/client`, `crates/mcsl`, `crates/plugin-sdk`) and pnpm Workspace (`apps/web`, `apps/designer`, `apps/market`, `apps/registry`, `packages/protocol-ts`, `packages/locales`, `packages/ui-kit`) initialized and verified.
  - Path-isolated CI workflows (`.github/workflows/rust.yml`, `.github/workflows/web.yml`) configured.
  - `mcsl-future-protocol` aligned with SDS v2.4; non-main/non-protocol legacy repos archived on GitHub.

## Roadmap

### Phase 2: Rust Kernel & MFP v2 Loop
- [ ] `crates/protocol`: 32-byte binary frame codec, JSON-RPC 2.0 wire types, 106 built-in RPCs across 21 domains, 8 typed events, `rpc.discover` OpenRPC generator, and round-trip tests.
- [ ] `crates/core`: Domain models (`Instance`, `Process`, `Runtime`, `Operation`, `Plan`, `LeaseLock`), SeaORM entities/migrations (SQLite default / PostgreSQL optional), and Scoped FS path containment.
- [ ] `crates/daemon`: `/api/v2` Axum WebSocket server, P0/P1/P2 priority outbound scheduler, `Subscribe-Buffer + Snapshot + Cursor` (`mcsl.event.replay`), `portable-pty` supervision, process verification & `Log-only` restart degradation, and `mcsl.file.upload.ack` flow control.
- [ ] `crates/client` & `crates/mcsl`: IAM/RBAC, node registry, `/proxy/{daemon_id}/api/v2` transparent WebSocket relay with TOFU pinning, and dual-start binary (`--daemon-only` / `--client-only`).

### Phase 3: Pure WebUI Migration & Single-Binary Embedding
- [ ] Migrate pure Web frontend business logic from `MCServerLauncher-Future-Web` (stripping Tauri and Actix) into `apps/web/` using React 19, Vite, HeroUI, Tailwind CSS v4, Zustand, TanStack Query, xterm.js, and Monaco Editor.
- [ ] Align `packages/protocol-ts`, `packages/locales`, and `packages/ui-kit` with MFP v2 (`mcsl.runtime.*`, `mcsl.event.replay`, WCO borderless PWA).
- [ ] Embed `apps/web/dist` into `crates/client` via `rust-embed` and verify zero-dependency single-binary release builds.

### Phase 4: Plugin Ecosystem Convergence
- [ ] Implement v2.4 three-form extension model (declarative templates, frontend UI extensions, out-of-process backend plugins via `crates/plugin-sdk`), control-plane hooks, webhooks, and TTL lease locks.
- [ ] Migrate and adapt `apps/designer`, `apps/market`, and `apps/registry` into the monorepo.

## Verification Commands

```bash
# Rust workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# pnpm workspace
pnpm typecheck
pnpm lint
pnpm test

# Hygiene
git diff --check
```
