# Contributing

## Read Order

1. [PROJECT_PLAN.md](PROJECT_PLAN.md)
2. [RULES.md](RULES.md)
3. [EXECUTE_PLAN.md](EXECUTE_PLAN.md)
4. [AGENTS.md](AGENTS.md)
5. [docs/mcsl-future-rewrite.md](docs/mcsl-future-rewrite.md) & [docs/mcsl-future-rewrite-engineering.md](docs/mcsl-future-rewrite-engineering.md)

## Conduct Summary

Use respectful, technical communication. Ground review feedback in evidence. State uncertainty directly. Do not include secrets or private data in commits. Do not revert someone else's work without explicit instruction.

## Workflow

- Declare touched areas before changing code, runnable config, or project rules.
- Keep edits scoped to the task.
- Update docs when behavior, vocabulary, or invariants change.
- Run the relevant Cargo / pnpm verification before submitting.

## Commit Messages

Use concise Conventional Commits:

```text
type(scope): subject
```

Examples:

```text
feat(protocol): implement 32-byte binary frame codec
fix(daemon): enforce scoped fs path containment
refactor(client): add TOFU fingerprint pinning on ws relay
feat(web): migrate instance console view with xterm.js
docs(workflow): update architecture invariants
```

## Terminology

- Use `mcsl-daemon` (`crates/daemon`) for the single-node authoritative runtime.
- Use `mcsl-client` (`crates/client`) for the control-plane relay, IAM, and WebUI host.
- Use `mcsl` (`crates/mcsl`) for the unified single-binary entrypoint.
- Use `RPC`, `event`, `cursor`, `meta`, and `payload` for MFP v2 protocol concepts.

## Verification

- Docs-only: inspect Markdown and run `git diff --check`.
- Rust:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
- Web / pnpm:
  - `pnpm typecheck`
  - `pnpm lint`
  - `pnpm test`
