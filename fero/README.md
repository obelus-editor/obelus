# Obelus (Fero Rewrite)

Pure-Fero reimplementation of [Obelus](../README.md) — a focused code editor
with built-in agent, Git, and LSP workflows — starting with the terminal binary
`ob`.

The original Rust implementation lives right next door in `../crates/` and
serves as the behavioral reference.

## Quick Commands

```bash
# Build default binary (`ob`)
fero build

# Run `ob`
fero run -- [PATH]

# Lint-check & test all workspace crates
fero check --check -D warnings
fero test
fero fmt --check
```

## Documentation

- [AGENTS.md](./AGENTS.md) — Handoff guide, coding rules, Fero idioms, and
  testing conventions for AI agents and contributors.
- [docs/ROADMAP.md](./docs/ROADMAP.md) — Full Phase 0–4 migration plan,
  7-crate Phase 1 architecture, Rust-to-Fero crate mapping, and milestone
  checklist.
- [docs/CRATE-API-CHEATSHEET.md](./docs/CRATE-API-CHEATSHEET.md) — Verified
  APIs and integration patterns for all Phase 0 Fero Registry crates used here.
