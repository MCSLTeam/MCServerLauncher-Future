# MCServerLauncher Future Agent Index

@AGENTS.md

## Read First

1. [PROJECT_PLAN.md](PROJECT_PLAN.md) — product direction and fixed invariants.
2. [RULES.md](RULES.md) — activation-scoped implementation rules and crate boundaries.
3. [EXECUTE_PLAN.md](EXECUTE_PLAN.md) — current rewrite phase status and roadmap.
4. [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md) — System Design Specification (SDS v2.4).
5. [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md) — Engineering & Migration Specification.
6. [AGENTS.md](AGENTS.md) — full repository operating guide.
7. [harness.md](harness.md) — official documentation verification workflow for Rust & Web tooling.

## Short Rules

- Declare touched areas before code or rule changes.
- Enforce strict Cargo crate boundaries (`protocol` has no HTTP/SQL/OS deps; `client` does not couple to `daemon` internals).
- Sole `/api/v2` WebSocket endpoint (JSON-RPC 2.0 + 32-byte binary frames); no V1 fallback.
- WebUI uses React 19 + Vite + HeroUI + Tailwind CSS v4 (no `shadcn/ui`, no `Next.js`, no `Tauri`, no `Turborepo`).
- Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (for Rust) and `pnpm typecheck && pnpm lint && pnpm test` (for Web), plus `git diff --check` before committing.
- Commit format: `type(scope): subject`.
