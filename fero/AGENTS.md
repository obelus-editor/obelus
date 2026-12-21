# Obelus (Fero) — AI Agent Handoff & Operating Guide

This directory (`E:/work/obelus/fero/`) is the **Fero-language reimplementation**
of Obelus. The original Rust implementation sits in the parent directory
(`../crates/`, `../AGENTS.md`, `../docs/`) as the authoritative behavioral
reference.

## 1. Current Project Status

- **Phase 0 (Foundation Crates): 100% Complete & Published in Fero Registry.**
  All 11 general-purpose crates required by Obelus (`dirs`, `unicode`, `diff`,
  `rope`, `fuzzy`, `notify`, `term`, `glob`, `tui`, `ignore`, `syntax`, plus
  `markdown`, `cli`, `toml`, `serde`, `json`, `regex`, `log`, `chrono`,
  `tempfile`, `which`) are implemented, tested, benchmarked, and published to
  the Fero Registry. Source repos live locally in `E:/work/fero-crates/<name>/`.
- **Phase 1 (Terminal Editor MVP `ob`): Ready to implement.**
  The 7-crate Fero workspace skeleton is created and compiles cleanly. See
  [docs/ROADMAP.md](./docs/ROADMAP.md) for exact milestones **M1.1–M1.7**.

## 2. Toolchain & Environment

- **Fero compiler**: `v0.9.0+` (latest dev repo at `E:/work/navi-lang`, built
  binary at `E:/work/navi-lang/target/fero.exe`, stdlib at
  `E:/work/navi-lang/lib/std`).
- **Standard commands** (run inside `E:/work/obelus/fero`):
  ```bash
  fero build                           # builds target/ob (or ob.exe)
  fero build --check -D warnings       # build + all clippy-style lints as errors
  fero test                            # run unit & integration tests
  fero test crates/obelus-text         # test a single workspace crate
  fero fmt                             # format all .fr files (default width 100)
  fero fmt --check                     # verify formatting
  fero bench                           # run #[bench] benchmarks
  ```
- **Note on `FERO_STD` / `FERO_CACHE`**:
  - Official installed `fero` automatically locates `../lib/std`.
  - When invoking the dev compiler `E:/work/navi-lang/target/fero.exe`, set
    `FERO_STD=E:/work/navi-lang/lib/std`.
  - Warm builds use `$FERO_CACHE` (default `%LOCALAPPDATA%/fero` on Windows,
    `~/.cache/fero` on Linux, `~/Library/Caches/fero` on macOS).

## 3. Core Architectural Invariants (Inherited from `../AGENTS.md`)

Read `../AGENTS.md` before implementing any subsystem. The non-negotiable
invariants that keep Obelus clean and bug-free are:

1. **All coordinate arithmetic lives in `obelus-text`.**
   Never mix `ByteOffset`, `CharOffset`, `LineNumber`, `CharColumn`,
   `DisplayColumn`, or `Utf16Column` outside `obelus-text`. Every conversion is
   a method on `Text`.
2. **One thing on screen is drawn by one piece of code.**
   Share rendering primitives in `obelus-ui` (`write_marked`, `tabs`, `status`,
   `nothing`, `rule`, `scrollbar`, `editor`, `list_window`) rather than
   duplicating drawing logic across views.
3. **Commands are actions; navigation is not a command.**
   Arrow keys, `Home`/`End`, `PageUp`/`PageDown`, and picker navigation belong
   to the component owning that state. Named `Command` variants are verb-first
   hyphenated (`open-file`, `save-file`, `find-in-project`, `command-palette`).
   The keymap table is **data on `App`**, never hardcoded in views, so rebinding
   automatically updates every hint shown on screen.
4. **Pure-Fero declarative syntax highlighting (NO tree-sitter / NO C / NO WASM).**
   Use `syntax 0.2` (`SyntaxSet::builtin()`, `DocumentHighlight`, `LineSource`,
   `match_bracket`, `brackets_around`) directly over `obelus_text::Text` (which
   implements `syntax::LineSource` with zero-copy single-chunk fast paths via
   `rope 0.1.1`'s line-break-aligned leaf splitting).
5. **No per-frame polling & no wasted work on idle frames.**
   Never re-read files or re-run expensive layouts on every frame; use `notify`
   events and dirty flags / cached layouts keyed by viewport width.
6. **Atomic config & file writes.**
   Write to a sibling temp file and `rename` over the target so concurrent
   `ob` processes never observe a half-written or empty file. Preserve unknown
   TOML keys/comments where practical and never overwrite an unreadable user
   config file.
7. **Frontend-agnostic cell-grid UI & snapshot tests.**
   Every view renders onto `tui::buffer::Buffer` / `tui::Frame`. Test rendering
   and keystroke interactions deterministically via `tui::backend::TestBackend`,
   asserting both text **and** cell styles/colors. Verify every test fails when
   the feature under test is deliberately broken.
8. **Focused scope.**
   Obelus intentionally omits multiple cursors and editor macros. Prioritize
   fast reading, editing, navigation, diff/Git review, LSP, and agent
   integration.

## 4. Key Differences & Idioms in Fero (vs Rust)

- File extension is `.fr` (manifest `fero.toml`, lockfile `fero.lock`).
- Ownership, borrowing, traits, generics, `async`/`await`, `Option`/`Result`,
  and `std::*` closely mirror Rust, with zero runtime/GC.
- Prefer idiomatic `std` combinators (`unwrap_or`, `map_or`, `is_some_and`,
  `copy_from_slice` / `try_into` instead of manual loops) — `fero check` /
  `fero build --check -D warnings` enforces Clippy-style lints including
  `manual_memcpy`, `redundant_pattern_matching`, `unwrap_or_default`, etc.
- `std::build::package_version()` gives the package version from `fero.toml`.
- Keep all crates cleanly formatted with `fero fmt` (100-column unified width).
- Do **not** depend on Rust crates or C libraries; use Fero `std` and Fero
  Registry crates listed in [docs/CRATE-API-CHEATSHEET.md](./docs/CRATE-API-CHEATSHEET.md).

## 5. Workspace Layout

```
E:/work/obelus/fero/
├── fero.toml                  # Workspace manifest (default-members = ["crates/ob"])
├── AGENTS.md                  # This handoff guide
├── README.md
├── docs/
│   ├── ROADMAP.md             # Phase 0–4 roadmap & Phase 1 milestones M1.1–M1.7
│   └── CRATE-API-CHEATSHEET.md# Exact Phase 0 crate versions & API examples
└── crates/
    ├── obelus-text/           # Coordinates, Rope-backed Text, LineSource, wrapping
    ├── obelus-buffer/         # Buffer, Cursor, Editing, Undo/Redo, SyntaxState, Reload
    ├── obelus-config/         # Config, Command, Keymap layouts, Theme
    ├── obelus-search/         # File picker (ignore+fuzzy), file & project search
    ├── obelus-ui/             # Shared TUI primitives, Editor view, Pickers, Status
    ├── obelus-app/            # App state machine, dispatch, event loop, TestBackend tests
    └── ob/                    # Terminal binary entry point (`ob`)
```

## 6. How to Pick Up Next

1. Read [docs/ROADMAP.md](./docs/ROADMAP.md) and
   [docs/CRATE-API-CHEATSHEET.md](./docs/CRATE-API-CHEATSHEET.md).
2. Run `fero test` in `E:/work/obelus/fero` to verify your toolchain works.
3. Implement Phase 1 milestones **in order (`M1.1` → `M1.7`)**, consulting the
   corresponding Rust crate in `../crates/` for exact edge-case behavior and
   UX details.
4. Keep every milestone green under `fero build --check -D warnings`,
   `fero test`, and `fero fmt --check`.
