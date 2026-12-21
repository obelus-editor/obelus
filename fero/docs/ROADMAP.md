# Obelus Fero Migration Roadmap

This roadmap tracks the reimplementation of Obelus (`E:/work/obelus`) in Fero
inside `E:/work/obelus/fero/`.

---

## Phase 0 — Foundation Crates (Completed ✅)

All reusable ecosystem crates needed by Obelus have been built in pure Fero,
tested, benchmarked, and published to the Fero Registry
(`E:/work/fero-crates/<name>/`):

| Crate | Version | Replaces (Rust) | Role in Obelus |
| --- | --- | --- | --- |
| `dirs` | `0.1.0` | `dirs` | Config / cache / data dirs (`~/.config/obelus`, Known Folders, XDG) |
| `unicode` | `0.1.0` | `unicode-width`, `unicode-segmentation`, `unicode-linebreak` | Monospace display width, UAX #29 graphemes, UAX #14 line breaking |
| `diff` | `0.1.0` | `imara-diff` | Histogram & linear-space Myers diff, hunks, unified diff |
| `rope` | `0.1.1` | `ropey` | CoW B-tree rope (`O(1)` clone, line-break-aligned leaf splitting) |
| `fuzzy` | `0.1.0` | `nucleo-matcher` | Multi-threaded Smith-Waterman fuzzy matcher + extended query syntax |
| `notify` | `0.1.0` | `notify` | Native file watcher (`ReadDirectoryChangesW` / `inotify` / `kqueue`) + debouncer |
| `term` | `0.2.0` | `crossterm` | Raw mode, alternate screen, mouse/paste/focus/Kitty keys, ANSI control |
| `glob` | `0.1.0` | `globset` | Glob compiler & `GlobSet` matcher (LSP file watchers, `.gitignore`) |
| `tui` | `0.1.0` | `ratatui` | Cell-grid `Buffer`, `Layout`, `Terminal`, `TermBackend`, `TestBackend`, widgets |
| `ignore` | `0.1.0` | `ignore` | `.gitignore`-aware single-threaded & parallel directory walker |
| `syntax` | `0.2.0` | `tree-sitter` | Pure-Fero TOML/compile-time state-machine highlighter, language injection, brackets, symbol outline (`LineSource::line_chunks`) |
| `markdown` | `0.2.0` | `pulldown-cmark` | Markdown parsing/rendering with `syntax 0.2` code highlighting |

Also available in Registry: `cli 0.1.3`, `toml 0.1.3`, `serde 0.1.3`,
`json 0.1.4`, `regex 0.1.5`, `log 0.1.2`, `chrono 0.1.3`, `tempfile 0.1.0`,
`which 0.1.0`, `http 0.1.0`, `open 0.1.0`.

---

## Phase 1 — Terminal Editor MVP (`ob`) (Active)

Instead of porting all 42 Rust crates 1-to-1 immediately, Phase 1 consolidates
into **7 cohesive crates** with strict acyclic dependencies:

```
ob (bin)
 └── obelus-app
      ├── obelus-ui
      │    ├── obelus-buffer ──► obelus-text
      │    ├── obelus-config
      │    └── obelus-search
      ├── obelus-buffer
      ├── obelus-config
      └── obelus-search
```

### Rust → Fero Crate Consolidation Map

| Fero Crate | Rust Reference Crates (`../crates/`) |
| --- | --- |
| `obelus-text` | `obelus-text`, `obelus-encoding` |
| `obelus-buffer` | `obelus-buffer`, `obelus-editing`, `obelus-syntax`, `obelus-watch` |
| `obelus-config` | `obelus-config`, `obelus-command`, `obelus-keymap`, `obelus-theme`, `obelus-themes`, `obelus-icons` |
| `obelus-search` | `obelus-search` |
| `obelus-ui` | `obelus-ui`, `obelus-component`, `obelus-row` |
| `obelus-app` | `obelus-app`, `obelus-jobs`, `obelus-logging`, `obelus-clipboard` |
| `ob` | `obelus-cli` |

### Phase 1 Milestones

#### M1.1 — `obelus-text`: Coordinates, Text & Display Wrapping
- **Reference**: `../crates/obelus-text/src/`
- **Scope**:
  - Complete `coordinates.fr` (`ByteOffset`, `CharOffset`, `LineNumber`, `CharColumn`, `DisplayColumn`, `Utf16Column`, `Place`, `Span`, `Edit`).
  - Full `Text` API backed by `rope::Rope` and `unicode`:
    - Conversions: `byte_to_char`, `char_to_byte`, `char_to_line`, `line_to_char`, `char_to_line_col`, `line_col_to_char`, `char_col_to_display_col`, `display_col_to_char_col`, `char_col_to_utf16`, `utf16_to_char_col`.
    - Grapheme-aware stepping (`prev_grapheme_boundary`, `next_grapheme_boundary`, word boundaries).
    - Editing: `replace(span, text) -> Edit` computing exact `(start, old_end, new_end)` in one pass, plus `edit_between(old, new)` for external reloads.
    - Soft-wrap line layout helper using `unicode::linebreak` + `unicode::width`.
    - Line ending detection & preservation (`LF` / `CRLF`) + basic UTF-8 / BOM handling.
  - **Done criteria**: Comprehensive unit tests covering ASCII, CJK double-width, combining marks, ZWJ emoji, tabs, CRLF, empty doc, and `syntax::LineSource` zero-copy highlighting.

#### M1.2 — `obelus-buffer`: Buffer, Editing, Undo/Redo, Syntax & File Reload
- **Reference**: `../crates/obelus-buffer/src/`, `../crates/obelus-editing/src/`
- **Scope**:
  - `Cursor` (anchor + head selection, sticky preferred display column), `Motion` (char/word/line/page/doc/bracket), `Typing` (insert char/str, newline with auto-indent, backspace/delete, tab/dedent, delete line, copy/cut/paste).
  - `UndoJournal`: CoW `Rope` snapshot + cursor state per transaction with typing coalescing (consecutive word chars merge into one undo step; cursor jumps/newlines break groups) and clean-state tracking (`is_dirty()`).
  - `SyntaxState`: wraps `syntax::DocumentHighlight` with incremental `edit(start_line, old_end_line, new_end_line)` updates on every buffer edit, bracket pair lookup (`match_bracket`, `brackets_around`), and lexical symbol outline (`DocumentHighlight::symbols()`).
  - `Buffer`: owns `DocumentId`, `PathBuf`, `Content` (`File` | `Commit` placeholder), `Text`, `Cursor`, `UndoJournal`, `SyntaxState`, viewport scroll state `(top_line, left_col)`, version counter, disk load & atomic save (write sibling temp + rename), and external reload rule (auto-reload when clean; mark stale when dirty).
  - **Done criteria**: Unit tests for all cursor motions, selection + typing, undo/redo + coalescing + dirty flag, incremental syntax re-highlighting after edits, and atomic save/reload.

#### M1.3 — `obelus-config`: Config, Commands, Keymaps & Themes
- **Reference**: `../crates/obelus-config/src/`, `../crates/obelus-command/src/`, `../crates/obelus-keymap/src/`, `../crates/obelus-theme/src/`
- **Scope**:
  - `Command` enum with verb-first hyphenated names (`open-file`, `new-file`, `save-file`, `reload-file`, `close-file`, `list-buffers`, `find-in-file`, `find-in-project`, `command-palette`, `goto-line`, `symbol-outline`, `select-theme`, `open-settings`, `undo`, `redo`, `copy`, `cut`, `paste`, `select-all`, `quit`, etc.), descriptions, and `CommandGroup`.
  - `KeyChord` + `Keymap` as runtime data on `App`:
    - Layouts: `Obelus` (F-keys), `Mnemonic` (Ctrl/Alt), `VsCode` (`Ctrl+P` / `Ctrl+Shift+P`), `TextMate` (`Ctrl+T`), plus `why_not()` validation rule and user `[keys]` overrides.
    - Clean chord parser/formatter (`ctrl+p`, `alt+f`, `f2`, `shift+tab`, etc.) mapped to `term::event::{KeyCode, Modifiers}`.
  - `Theme` palette (`dark`, `light`, etc.) mapping `syntax::HighlightKind` + UI chrome roles (gutter, cursor line, selection, search match, active/inactive tab, status bar, borders, picker highlight) to `tui::style::Style`.
  - `Config` load/save via `dirs::config_dir()` + `toml 0.1` + `serde 0.1`, handling missing/malformed files safely (never overwrite an unreadable config file).
  - **Done criteria**: Tests verifying all layouts pass `why_not()`, zero conflicting chords per context, key chord parse/format round-trip, config load/save/malformed fallback.

#### M1.4 — `obelus-search`: File Picker & Text/Regex Search
- **Reference**: `../crates/obelus-search/src/`
- **Scope**:
  - `FileIndex`: collects project files using `ignore::WalkBuilder` (respecting `.gitignore`, hidden files option) on a background thread with cancellation.
  - `FilePicker`: ranks candidates with `fuzzy::match_list` / `fuzzy::Matcher` (`Config::path()`), returning matched paths and highlight character indices for `ui::write_marked`.
  - `Search` (`Scope::File` and `Scope::Project`) with `Looking { regex, word, case_sensitive }` (smart-case when `case_sensitive == false`):
    - In-file search over `Text` returning line/column spans + match counts.
    - Project-wide parallel search (`ignore::WalkParallel` + `regex::Regex`) with cooperative `AtomicBool` cancellation and binary-file skipping.
  - **Done criteria**: Tests with `tempfile::TempDir` verifying `.gitignore` filtering, fuzzy ranking + match indices, smart-case / whole-word / regex in-file & project search, and cancellation.

#### M1.5 — `obelus-ui`: Shared Primitives & Editor Views
- **Reference**: `../crates/obelus-ui/src/`, `../crates/obelus-component/src/`
- **Scope**:
  - Shared primitives:
    - `write_marked`: renders text clipped to viewport with base style + syntax spans + fuzzy/search match highlight spans.
    - `ListWindow`: scroll-on-leave-only viewport tracking + `Move` keys (Up/Down/PgUp/PgDn/Home/End).
    - `tabs`, `status_bar`, `rule`, `scrollbar`, `empty_notice`, `footer_hints` (reads live `Keymap`!).
  - Views:
    - `EditorView`: line-number gutter, syntax-highlighted visible lines (`DocumentHighlight::line_tokens`), current-line highlight, selection highlight, matching bracket highlight, search match highlight, scrollbar, horizontal scrolling.
    - `PickerModal`: unified UI for `open-file`, `list-buffers`, `command-palette`, `symbol-outline`, `select-theme`.
    - `SearchModal`: unified `File` / `Project` scope tabs, query input, `regex`/`word`/`case` toggles, result list + live code preview pane.
    - `WelcomeView`: shown when started with no file (recent/project hint + active layout key hints).
  - **Done criteria**: Deterministic `tui::backend::TestBackend` snapshot tests checking both characters and cell styles/colors for every view.

#### M1.6 — `obelus-app`: Application State Machine & Event Loop
- **Reference**: `../crates/obelus-app/src/`
- **Scope**:
  - `App` holding open buffers (`Vec<Option<Buffer>>`), active `DocumentId`, MRU order, `Config`, `Keymap`, `Theme`, active modal/overlay state, status notice, background job receiver (`mpsc::Receiver<AppEvent>`), and `notify::Debouncer` file watcher.
  - Complete input routing: Escape cancels nearest overlay → modal input → keymap command dispatch → editor cursor/typing.
  - Clipboard support (OSC 52 + OS clipboard fallback).
  - Non-polling event loop multiplexing terminal input (`term::event::poll`/`read`) and background worker / watcher events.
  - **Done criteria**: End-to-end headless `App` + `TestBackend` tests exercising open file → edit → syntax highlight → search → jump → undo/redo → save → external file change reload → quit.

#### M1.7 — `ob`: Terminal Binary & Interactive Polish
- **Reference**: `../crates/obelus-cli/src/`
- **Scope**:
  - CLI parsing (`cli::Parser`): `ob [PATH]`, `--version`, `--help`, `+LINE` / `file:line:col` opening.
  - Terminal lifecycle guard: enter raw mode + alt screen + bracketed paste + mouse + focus + Kitty keyboard protocol, and **always** restore terminal cleanly on exit or panic.
  - Smooth resize handling, synchronized output framing (`SYNC_UPDATE_BEGIN` / `SYNC_UPDATE_END` via `tui::backend::TermBackend`).
  - **Done criteria**: Real interactive editing session on Windows & Unix terminals, opening `E:/work/navi-lang` or `E:/work/obelus` cleanly with instant file picker and syntax highlighting.

---

## Phase 2 — Git & LSP Integration (Core Obelus Differentiator)

Add two focused crates to the workspace:
- `crates/obelus-git`:
  - Git status, changed files picker (`FileChanged`), branch/HEAD detection, file at commit (`Content::Commit`), line-level gutter diff markers (`+`/`~`/`-`) computed via `diff 0.1` (Histogram) against `HEAD`, inline diff hunk preview/revert, blame view, commit history.
- `crates/obelus-lsp`:
  - JSON-RPC 2.0 transport over stdio (`json 0.1`, `serde 0.1`), server lifecycle (`initialize`/`didOpen`/`didChange`/`didSave`/`didClose`), `glob 0.1` watched-file registration.
  - Features: diagnostics (gutter + underline + `SymbolTroubles` list), hover, go-to-definition / type-definition / implementation / references, rename, code actions, completion, document & workspace symbols (`Scope::Symbols`).
- **Git + LSP Fusion**:
  - Jump to definition from inside a diff view; symbol-level git history (`git log -L` / outline-aware blame).

---

## Phase 3 — Built-in Agent, Markdown Preview & Multi-Worktree

- `crates/obelus-agent`: built-in agent session UI, conversation transcript page (`component::page` with width-keyed cached layout), permission approval UI, undoable agent file edits through `Buffer`, live command output view with cancellation.
- `crates/obelus-mcp`: MCP server exposing open buffers/diagnostics/git context to agents.
- `crates/obelus-markdown`: rendered markdown preview (`markdown 0.2` + `syntax 0.2`).
- Multi-worktree switcher, claim locks, i18n, and settings editor view.

---

## Phase 4 — Optional Native Window (`obg`) & Remote Wire

- `crates/obelus-wire`: compact binary protocol separating frontend from project host.
- `crates/obelus-gui` (`obg`): native GPU/window renderer sharing the exact same `tui::buffer::Buffer` cell grid and `obelus-app` core.
