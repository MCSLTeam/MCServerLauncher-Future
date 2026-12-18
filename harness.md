# MCServerLauncher-Future Agent Harness Guide

Runtime workflow requirements for any AI coding agent working in this repository.
Read [AGENTS.md](AGENTS.md) for repository structure, [RULES.md](RULES.md) for scoped rules, and [PROJECT_PLAN.md](PROJECT_PLAN.md) for fixed invariants.

## 1. Verify against official docs before writing non-trivial code

Before writing or modifying code against external Rust crates or frontend libraries whose exact API may vary across major versions, verify against official documentation (docs.rs, Tokio/Axum/SeaORM docs, React/Vite/HeroUI/TanStack docs, or `mcsl-future-protocol`).

### When this is required

- Rust crates with version-sensitive APIs: `axum` 0.8, `tokio-tungstenite`, `sea-orm`, `portable-pty`, `rustls`, `rust-embed`, `schemars`.
- Frontend stack: React 19, Vite, HeroUI, Tailwind CSS v4, `@tanstack/react-query`, `zustand`, `@xterm/xterm`.
- MFP v2 wire compatibility: cross-check [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md) and the `mcsl-future-protocol` repository.

### When this is NOT required

- Pure docs/governance edits, comments, local refactors, or formatting.

## 2. Anti-hallucination rule

- Do not invent crate features, trait methods, or HeroUI/Tailwind v4 tokens from memory when uncertain; inspect `Cargo.toml`, `package.json`, or official docs first.
- Never claim tests or builds pass unless actually run after the final edit.
