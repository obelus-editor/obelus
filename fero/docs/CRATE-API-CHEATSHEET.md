# Phase 0 Fero Crate API Cheatsheet

Verified versions and key APIs for the Fero Registry crates used by Obelus
(local source repos live in `E:/work/fero-crates/<crate>/` if you need full
details).

---

## 1. `rope = "0.1"` (`0.1.1`)

Copy-on-write B-tree UTF-8 rope with line-break-aligned leaf splitting by
default (normal lines fit in a single contiguous `&str` chunk).

```fero
use rope::{Rope, RopeSlice, SplitPolicy};

let mut r = Rope::from_str("hello\nworld\n");
let snap = r.clone();              // O(1) structural sharing (ideal for undo!)
r.insert(5, " fero");              // char-index insert
r.insert_char(0, 'H');
r.remove(0..1);                    // char-index range remove

let nb = r.len_bytes();
let nc = r.len_chars();
let nl = r.len_lines();            // always >= 1

let line: RopeSlice = r.line(0);
for chunk in line.chunks() { /* &str */ }
let byte_idx = r.char_to_byte(5);
let char_idx = r.byte_to_char(byte_idx);
let line_idx = r.char_to_line(char_idx);
let line_start_char = r.line_to_char(line_idx);
```

---

## 2. `syntax = "0.2"` (`0.2.0`)

Pure-Fero declarative state-machine highlighter with built-in grammars
(Fero, Rust, C/C++, Go, Python, JS/TS, HTML, CSS, JSON, TOML, YAML, Markdown,
Shell, SQL, Diff, etc.), runtime TOML grammar loading, language injection,
lexical bracket matching, and symbol outline.

```fero
use syntax::{
    DocumentHighlight, HighlightKind, Highlighter, LineSource, LineState,
    SyntaxSet, brackets_around, match_bracket,
};

// Zero-copy integration with Rope (implemented on `obelus_text::Text`):
impl LineSource for Text {
    fn line_count(&self) -> usize {
        self.rope.len_lines()
    }
    fn line_chunks<'a>(&'a self, line: usize, emit: &mut dyn FnMut(&'a str) -> bool) {
        for chunk in self.rope.line(line).chunks() {
            if !emit(chunk) {
                break;
            }
        }
    }
}

let set = SyntaxSet::builtin();
let lang = set.find_by_extension("fr").unwrap();
let hl = set.highlighter(lang);
let mut doc = DocumentHighlight::new(&hl, &text);
let tokens = doc.line_tokens(0);          // &[Token { start, end, kind }]
// After an edit:
doc.update(&hl, &text, start_line, old_end_line, new_end_line);
// Brackets & symbols:
let mate = match_bracket(&text, &doc, line, byte_col);
let enclosing = brackets_around(&text, &doc, line, byte_col);
let symbols = doc.symbols();              // Vec<Symbol>
```

*(Note: verify exact `DocumentHighlight::update` / `symbols` method signatures
in `E:/work/fero-crates/syntax/src/engine.fr` when wiring M1.2.)*

---

## 3. `unicode = "0.1"` (`0.1.0`)

Zero-dependency Unicode 16.0 display width, UAX #29 graphemes, and UAX #14 line
breaking:

```fero
use unicode::{
    grapheme::graphemes,
    linebreak::{BreakKind, linebreaks},
    width::{char_width, str_width},
};

let w = str_width("Hello, 世界!");
for g in graphemes("e\u{0301}🇨🇳") { /* &str */ }
for (byte_pos, kind) in linebreaks("foo bar\nbaz") { /* BreakKind::Allowed | Mandatory */ }
```

---

## 4. `term = "0.2"` (`0.2.0`)

Cross-platform raw mode, terminal size, ANSI control sequences, and decoded
input events:

```fero
use std::time::Duration;
use term::{
    Event, KeyCode, KeyEvent, Modifiers, MouseEvent,
    event, raw,
    ALT_SCREEN_ENTER, ALT_SCREEN_LEAVE,
    BRACKETED_PASTE_ENABLE, BRACKETED_PASTE_DISABLE,
    MOUSE_ENABLE, MOUSE_DISABLE,
    FOCUS_ENABLE, FOCUS_DISABLE,
    KITTY_KB_ENABLE, KITTY_KB_DISABLE,
    HIDE_CURSOR, SHOW_CURSOR,
};

let _raw = raw::enter_raw_mode()?;   // restores on Drop
if event::poll(Duration::from_millis(50))? {
    match event::read()? {
        Event::Key(KeyEvent { code, modifiers, .. }) => { /* ... */ }
        Event::Mouse(m) => { /* ... */ }
        Event::Paste(text) => { /* ... */ }
        Event::Resize(cols, rows) => { /* ... */ }
        Event::FocusGained | Event::FocusLost => {}
    }
}
```

---

## 5. `tui = "0.1"` (`0.1.0`)

Ratatui-aligned cell-grid UI framework with both `TermBackend` (synchronized
ANSI updates) and `TestBackend` (deterministic snapshot testing):

```fero
use tui::{
    Frame, Terminal,
    backend::{TermBackend, TestBackend},
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Clear, List, ListItem, ListState, Paragraph, Scrollbar},
};

let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
term.draw(|frame: &mut Frame| {
    let chunks = Layout::vertical(&[Constraint::Fill(1), Constraint::Length(1)])
        .split(frame.area());
    frame.render_widget(Paragraph::new("hello"), chunks[0]);
}).unwrap();

// Snapshot assertions:
let lines = term.backend().buffer().lines();
let cell = term.backend().buffer().get(0, 0);
term.backend().assert_buffer_lines(&["hello..."]);
term.backend().assert_buffer(&expected_buf); // asserts text + colors + modifiers
```

---

## 6. `fuzzy = "0.1"` (`0.1.0`)

Multi-threaded Smith-Waterman fuzzy matcher (auto-parallelizes at 4,096+ items)
with extended query syntax (`src main !test ^prefix suffix$ 'exact`):

```fero
use fuzzy::{Config, Matcher, Pattern, match_list, match_strings_cancel};

// Single-threaded reusable matcher with match highlight indices:
let mut m = Matcher::new(Config::path());
let mut indices: Vec<usize> = Vec::new();
if let Some(score) = m.fuzzy_indices("crates/obelus-text/src/lib.fr", "textlib", &mut indices) {
    // highlight `indices` via ui::write_marked
}

// Parallel top-K ranking over large file lists:
let hits = match_list(&items, "main", Config::path(), 100);
```

---

## 7. `ignore = "0.1"` (`0.1.0`) & `glob = "0.1"` (`0.1.0`)

`.gitignore`-aware directory traversal (single-threaded and parallel):

```fero
use std::path::Path;
use ignore::{WalkBuilder, WalkState};

WalkBuilder::new(Path::new("."))
    .hidden(true)
    .git_ignore(true)
    .threads(4)
    .build_parallel()
    .visit(|result| {
        if let Ok(entry) = result {
            let _ = entry.path();
        }
        WalkState::Continue
    });
```

---

## 8. `notify = "0.1"` (`0.1.0`)

Native filesystem watcher (`ReadDirectoryChangesW` / `inotify` / `kqueue`) +
debouncer:

```fero
use std::{path::Path, sync::mpsc, time::Duration};
use notify::{Debouncer, Event, EventKind, RecursiveMode, Watcher};

let (tx, rx) = mpsc::channel();
let mut debouncer = Debouncer::new(Duration::from_millis(100), tx)?;
debouncer.watch(Path::new("."), RecursiveMode::Recursive)?;
```

---

## 9. `diff = "0.1"` (`0.1.0`)

Histogram (default) & linear-space Myers diff with hunks and unified patch:

```fero
use diff::{Algorithm, Diff, DiffOp};

let d = Diff::diff_lines(old_text, new_text);
for hunk in d.hunks() {
    // hunk.before (Range<usize>), hunk.after (Range<usize>)
}
```

---

## 10. `dirs = "0.1"`, `toml = "0.1"`, `serde = "0.1"`, `cli = "0.1"`, `regex = "0.1"`

- `dirs::config_dir()`, `dirs::cache_dir()`, `dirs::data_dir()`, `dirs::home_dir()`
- `serde::{Serialize, Deserialize}` derive macros + `toml::from_str` / `toml::to_string`
- `cli::Parser` derive macro (`#[command(...)]`, `#[arg(...)]`, supports `default_value = "..."`)
- `regex::Regex::new(pattern)` for search & capture groups
