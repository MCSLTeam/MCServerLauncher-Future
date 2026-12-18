# MCServerLauncher Future Rules

## Activation Scope

Declare touched areas before editing: `docs`, `agent-docs`, `protocol`, `core`, `daemon`, `client`, `mcsl`, `plugin-sdk`, `web`, `packages`, `ecosystem`, or `workflow`. Apply global rules plus rules for touched areas.

## Global Rules

- Follow [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md) (SDS v2.4) and [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md) as the source of truth.
- Do not reintroduce `.NET`, `WPF`, `Tauri`, `Next.js`, `Turborepo`, or `shadcn/ui`.
- Git commit messages must use concise Conventional Commits: `type(scope): subject`.
- Do not revert user or teammate changes without explicit instruction.
- Keep edits scoped to the task and update docs when architecture or protocol contracts change.
- Run `git diff --check` before every commit.

## Architecture & Crate Boundaries

- `crates/protocol` (`mcsl-protocol`): Only `serde`, `serde_json`, `uuid`, `schemars`, `thiserror`. **Never** add HTTP frameworks, SQL/ORM drivers, Tokio runtime, or OS process APIs.
- `crates/core` (`mcsl-core`): Depends on `crates/protocol`. Owns domain models, SeaORM repositories (SQLite default / PostgreSQL optional), and Scoped File I/O.
- `crates/daemon` (`mcsl-daemon`): Depends on `crates/core` and `crates/protocol`. Owns `/api/v2`, P0/P1/P2 scheduler, PTY/process supervision, `Log-only` recovery, and plugin runtime.
- `crates/client` (`mcsl-client`): Depends on `crates/protocol`. **Never** depend on `crates/daemon` or `crates/core` internal state; communicates with daemons over `/proxy/{daemon_id}/api/v2` with TOFU pinning.
- `crates/mcsl`: Binary entrypoint assembling `mcsl-client` and `mcsl-daemon` (`--daemon-only` / `--client-only`).

## Protocol & Security Rules

- `/api/v2` WebSocket (JSON-RPC 2.0 + 32-byte binary frames) is the sole transport contract. Keep `crates/protocol` aligned with `mcsl-future-protocol`.
- Maintain strict separation between `Desired State`, `Observed Process State`, and `Service Health State`.
- All user-supplied file paths must pass Scoped FS containment checks in `crates/core` / `crates/daemon`; frontend checks are never authoritative.
- Out-of-process plugins run behind Capability Broker + OS sandbox boundaries; never treat a bare OS process as a complete sandbox.

## Frontend Rules (`web/` & `packages/*`)

- Use **React 19 + TypeScript + Vite + HeroUI + Tailwind CSS v4** (no `shadcn/ui`, no `Next.js` SSR, no `Turborepo`).
- Use `TanStack Query` + `Zustand` matching the 5-layer state model, `@xterm/xterm` for PTY console, `Monaco Editor` for controlled config editing, and `@repo/locales` for i18n.
- Static build output (`web/dist`) must remain self-contained for `rust-embed` inclusion in `crates/client`.

## Verification Gates

- Rust changes (`crates/**`, `Cargo.toml`):
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
- Frontend/JS changes (`web/**`, `packages/**`, `tools/designer/**`, `apps/market/**`, `services/registry/**`):
  - `pnpm typecheck`
  - `pnpm lint`
  - `pnpm test`
- Hygiene: `git diff --check`
