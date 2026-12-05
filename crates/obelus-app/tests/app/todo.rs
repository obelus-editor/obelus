//! What a tree means to come back to: the file, the view, and the keys.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use obelus_app::{
    app::{App, dispatch},
    event::Event,
};
use obelus_command::Command;
use support::press;

use crate::support;

/// A tree with notes already in it.
fn tree(name: &str, notes: &str) -> support::Scratch {
    let scratch = support::Scratch::new(&format!("todo-{name}"));
    support::make_room_for_notes(scratch.path());
    std::fs::write(
        obelus_todo::path(scratch.path()).expect("a tree that is there"),
        notes,
    )
    .expect("the notes");
    scratch
}

fn open(scratch: &support::Scratch, width: u16, height: u16) -> App {
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    support::lay_out(&mut app, width, height);
    dispatch::dispatch(&mut app, Command::TodoOpen);
    app
}

fn alt(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::ALT))
}

const THREE: &str = r#"
[[todo]]
said = "wire the counts tree up to the search"
done = false

[[todo]]
said = """
this cache does not notice a theme
rows caches (width, rows), and a theme
changes the colours, not the count.
"""
done = false
at = "sample.rs"
line = 2

[[todo]]
said = "settings live in a directory now"
done = true
"#;

/// A list opened over the notes has the keys, so the note the page was on
/// is drawn and not marked.
///
/// Broken deliberately by marking the note whatever is over it: its edge
/// stayed lit beside the list's own row.
#[test]
fn the_note_under_a_list_is_not_marked() {
    let scratch = tree("under-a-list", THREE);
    let mut app = open(&scratch, 60, 24);
    let note = "wire the counts tree";
    let dump = support::render(&mut app, 60, 24);
    let lit = support::drawn_in(&dump, note);
    // Where the mark is: the cell the edge of the note is in, not its words.
    let edge = |dump: &str| {
        let row = support::text_block(dump)
            .lines()
            .find(|row| row.contains(note))
            .and_then(|row| row.split_once('|'))
            .map(|(number, _)| number.to_string())
            .expect("the note");
        let letter = support::style_block(dump)
            .lines()
            .find(|line| line.split_once('|').is_some_and(|(at, _)| at == row))
            .and_then(|line| line.split_once('|'))
            .and_then(|(_, marks)| marks.chars().next())
            .expect("its styles");
        support::legend_block(dump)
            .lines()
            .find(|line| line.starts_with(&format!("{letter} ")))
            .expect("its legend")
            .to_string()
    };
    let marked = edge(&dump);
    assert_ne!(marked, lit, "the note is not marked to begin with:\n{dump}");

    support::press_control(&mut app, 'p');
    support::type_text(&mut app, "choose-theme");
    press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "dark");
    let dump = support::render(&mut app, 60, 24);
    assert_ne!(
        edge(&dump),
        marked,
        "the note is marked under the list:\n{dump}"
    );

    press(&mut app, KeyCode::Esc);
    let dump = support::render(&mut app, 60, 24);
    assert_eq!(
        edge(&dump),
        marked,
        "the note did not take the mark back:\n{dump}"
    );
}

/// Every line of every note, always: nothing is folded away.
///
/// Broken deliberately by putting only a note's first line on the page: a
/// note of three lines read as a note of one, and the reader had to open
/// each one to find out what it said.
#[test]
fn every_line_of_every_note_is_on_the_page() {
    let scratch = tree("list", THREE);
    let mut app = open(&scratch, 76, 18);
    let dump = support::render(&mut app, 76, 18);
    let text = support::text_block(&dump);

    assert!(text.contains("wire the counts tree"), "{dump}");
    // Whichever pair is drawn -- the Nerd Font's where there is one, the
    // plain ones where there is not. What has to be true is that a note to
    // do and a note that is done are not the same box.
    //
    // The glyph in front of each note's words. This read the second column
    // of every row once, which is not where a box is: what it compared was
    // the rule over the foot, the rule over the status row and a letter of
    // the status row, and it passed. The foot going is what showed it.
    let boxes: Vec<char> = ["wire the counts", "this cache does not", "settings live in"]
        .into_iter()
        .map(|words| {
            let row = text
                .lines()
                .find(|row| row.contains(words))
                .unwrap_or_else(|| panic!("no {words:?}:\n{dump}"));
            support::glyph_before(row, words)
        })
        .collect();
    assert_eq!(boxes[0], boxes[1], "two notes to do are drawn differently");
    assert_ne!(
        boxes[0], boxes[2],
        "a note that is done is drawn like one that is not:\n{dump}"
    );
    // On a row of its own, under what the note says.
    let rows: Vec<&str> = text.lines().collect();
    let at = |needle: &str| {
        rows.iter()
            .position(|row| row.contains(needle))
            .unwrap_or_else(|| panic!("no {needle:?}:\n{dump}"))
    };
    assert_eq!(
        at("sample.rs:2"),
        at("changes the colours") + 1,
        "the place is not under the note it belongs to:\n{dump}"
    );
    assert!(
        text.contains("rows caches"),
        "a note's second line is not on the page:\n{dump}"
    );
}

/// It opens with the caret in it, and a letter is a letter.
///
/// Broken deliberately by keeping the box shut until a key opened it: every
/// change cost two keys, and the page looked like a list until the reader
/// found out otherwise.
#[test]
fn there_is_no_mode_to_get_into() {
    let scratch = tree("modeless", THREE);
    let mut app = open(&scratch, 76, 18);
    let dump = support::render(&mut app, 76, 18);
    assert!(
        support::cursor_line(&dump).contains(','),
        "it opened with no caret:\n{dump}"
    );

    support::type_text(&mut app, "!!");
    let dump = support::render(&mut app, 76, 18);
    assert!(
        support::text_block(&dump).contains("!!wire the counts"),
        "typing did not reach the note:\n{dump}"
    );

    // And escape keeps it: there is no moment the reader says "done with
    // this note", so every way out of it is one. What escape does *not* do
    // any more is close anything -- the notes are a document, and escape
    // leaves whatever is over the document being read.
    press(&mut app, KeyCode::Esc);
    assert!(
        app.notes().is_some(),
        "escape closed a document, which is not what escape is for"
    );
    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    assert!(written.contains("!!wire the counts"), "{written}");
}

/// Enter starts another note where the caret is, and `shift+enter` is a line
/// inside one -- as is `alt+enter`, which is the one that arrives where
/// `shift+enter` does not, inside tmux among others.
#[test]
fn enter_starts_another_note_and_shift_enter_a_line() {
    let scratch = tree("another", THREE);
    let mut app = open(&scratch, 76, 18);

    press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "a fresh one");
    app.handle(Event::Key(KeyEvent::new(
        KeyCode::Enter,
        KeyModifiers::SHIFT,
    )));
    support::type_text(&mut app, "and more of it");
    app.handle(alt(KeyCode::Enter));
    support::type_text(&mut app, "and the rest");

    let dump = support::render(&mut app, 76, 18);
    let rows: Vec<&str> = support::text_block(&dump).lines().collect();
    let at = |needle: &str| {
        rows.iter()
            .position(|row| row.contains(needle))
            .unwrap_or_else(|| panic!("no {needle:?}:\n{dump}"))
    };
    // Right after the note it was started from, not at the end of the list
    // -- one row further down, because a note has a blank above it.
    assert_eq!(at("a fresh one"), at("wire the counts") + 2);
    assert_eq!(at("and more of it"), at("a fresh one") + 1);
    assert_eq!(at("and the rest"), at("and more of it") + 1);

    press(&mut app, KeyCode::Esc);
    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    assert!(
        written.contains("a fresh one\nand more of it\nand the rest"),
        "the two lines are not one note: {written}"
    );
}

/// Up and down walk a note's own lines, and step to the next note when there
/// are none left.
#[test]
fn the_arrows_walk_the_lines_then_the_notes() {
    let scratch = tree("walk", THREE);
    let mut app = open(&scratch, 76, 18);
    let row = |app: &mut App| {
        let dump = support::render(app, 76, 18);
        support::cursor_line(&dump)
            .split_once(',')
            .and_then(|(_, y)| y.trim().parse::<u16>().ok())
            .unwrap_or(0)
    };
    assert_eq!(row(&mut app), 0);
    // Into the second note, down its own three lines, and then over the row
    // saying where it points -- that is a fact about the note rather than a
    // line of it, so there is nowhere on it for a caret to be. Nor on the
    // blank above each note, which is why none of these is the row after
    // the one before it.
    for expected in [2, 3, 4, 7] {
        press(&mut app, KeyCode::Down);
        assert_eq!(row(&mut app), expected, "the caret did not walk down");
    }
    press(&mut app, KeyCode::Up);
    assert_eq!(row(&mut app), 4);
}

/// A page lands on the line of a note it reaches, not on that note's
/// first line, so the last note of a list pages down to its end.
///
/// Deliberate break: put the caret back at the start of whichever note the
/// page landed on, which is what it did -- the window followed the caret
/// back to the note's first line, so a page down from the last note did
/// nothing and its tail never came on screen. And ask where the caret is
/// drawn from the note's first row rather than its own: once that row is
/// above the top of the screen the caret is drawn nowhere.
#[test]
fn paging_reaches_the_end_of_a_long_last_note() {
    let scratch = tree(
        "page-a-long-note",
        r#"
[[todo]]
said = "a short one"
done = false

[[todo]]
said = """
line 1 of the long one
line 2 of the long one
line 3 of the long one
line 4 of the long one
line 5 of the long one
line 6 of the long one
line 7 of the long one
line 8 of the long one
line 9 of the long one
line 10 of the long one
line 11 of the long one
line 12 of the long one
line 13 of the long one
line 14 of the long one
line 15 of the long one
line 16 of the long one
line 17 of the long one
line 18 of the long one
line 19 of the long one
the tail of the long one
"""
done = false
"#,
    );
    let mut app = open(&scratch, 60, 12);
    let caret_on = |app: &mut App| {
        let dump = support::render(app, 60, 12);
        let row = support::cursor_line(&dump)
            .split_once(',')
            .and_then(|(_, y)| y.trim().parse::<usize>().ok())
            .unwrap_or_else(|| panic!("the caret is not on screen:\n{dump}"));
        let text = support::text_block(&dump);
        let drawn = text
            .lines()
            .filter_map(|line| line.split_once('|'))
            .find(|(at, _)| at.trim().parse() == Ok(row))
            .map(|(_, line)| line.to_string())
            .unwrap_or_default();
        (drawn, dump)
    };
    press(&mut app, KeyCode::Down);
    let (drawn, dump) = caret_on(&mut app);
    assert!(
        drawn.contains("line 1 of"),
        "not where this test meant to start:\n{dump}"
    );
    for _ in 0..4 {
        press(&mut app, KeyCode::PageDown);
    }
    let (drawn, dump) = caret_on(&mut app);
    assert!(
        drawn.contains("the tail of the long one"),
        "paging stopped short of the end of the last note:\n{dump}"
    );
    for _ in 0..4 {
        press(&mut app, KeyCode::PageUp);
    }
    let (drawn, dump) = caret_on(&mut app);
    assert!(
        drawn.contains("a short one"),
        "paging up stopped short of the top:\n{dump}"
    );
}

/// Backspace and delete take a note with nothing in it, and walk the way
/// they name.
///
/// Not a new act: a note with nothing in it is already one Obelus does not
/// keep, and the caret leaving is what lets it go. What the keys add is
/// the leaving, in the direction they mean -- backspace to the end of the
/// note above, delete to the start of the one below -- which is what a
/// reader means by them in every outline they have used.
///
/// Deliberate break: let `says_nothing` answer `keep`'s question instead
/// and a note holding a character loses the note rather than the
/// character. Pass `false` for `end` and backspace lands at the top of the
/// note above rather than after its last word. Walk to the note by
/// position rather than by name and delete lands one note too far, because
/// letting the empty one go moves everything under it up.
#[test]
fn backspace_and_delete_take_a_note_with_nothing_in_it() {
    const FIRST: &str = "wire the counts tree up to the search";
    let scratch = tree("empty-note", THREE);
    let mut app = open(&scratch, 76, 18);
    let heads = |app: &App| {
        app.notes()
            .expect("the view")
            .rows()
            .iter()
            .filter(|row| row.head)
            .count()
    };
    let said = |app: &App| {
        app.notes()
            .expect("the view")
            .selected_note()
            .map_or(String::new(), |note| note.said.clone())
    };
    let column = |app: &mut App| {
        support::cursor_line(&support::render(app, 76, 18))
            .split_once(',')
            .and_then(|(x, _)| x.trim().parse::<usize>().ok())
            .expect("the caret")
    };
    // Where a note's words begin: the caret opens at the start of the
    // first one, so this is the column asked of the screen rather than
    // counted off the drawing again.
    let start = column(&mut app);
    assert_eq!(heads(&app), 3);

    // Backspace: the fresh note goes, and the caret lands after the last
    // word of the note above rather than in front of its first.
    press(&mut app, KeyCode::Enter);
    assert_eq!(heads(&app), 4, "enter did not start a note");
    press(&mut app, KeyCode::Backspace);
    assert_eq!(heads(&app), 3, "backspace did not take the empty note");
    assert!(
        said(&app).starts_with("wire the counts"),
        "backspace did not walk up: {}",
        said(&app)
    );
    assert_eq!(
        column(&mut app),
        start + FIRST.chars().count(),
        "backspace landed at the top of the note above, not after its words"
    );

    // Delete: the same note goes, and the caret lands at the start of the
    // note *below* -- the next one, not the one after it.
    press(&mut app, KeyCode::Enter);
    assert_eq!(heads(&app), 4, "enter did not start a second note");
    press(&mut app, KeyCode::Delete);
    assert_eq!(heads(&app), 3, "delete did not take the empty note");
    assert!(
        said(&app).starts_with("this cache"),
        "delete walked to the wrong note: {}",
        said(&app)
    );
    assert_eq!(column(&mut app), start, "delete did not land at the start");

    // And a note with a character in it loses the character. A space,
    // which is where the two questions part: `keep` would not write that
    // note down, and backspace still has something to take.
    press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, " ");
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        heads(&app),
        4,
        "backspace took the note, not the space in it"
    );
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        heads(&app),
        3,
        "backspace did not take the note once there was nothing in it"
    );
}

/// The blank between two notes is a row of the list, and nowhere to stand.
///
/// A row rather than a gap the drawing leaves, because the window, the
/// scrollbar and the keys that page all count rows and two answers to how
/// many there are is a page that overshoots by however much they disagree.
/// What that costs is this: every way the caret moves has to step over it,
/// and a press on it has to do nothing at all.
///
/// Deliberate break: let `Row::words` forget the blank and the caret stops
/// on one the first time it walks to another note. Let `todo::place_at`
/// take a press one row past the note's own rows -- `row <= rows` -- and
/// the blank under a note becomes a way to its last line.
#[test]
fn the_blank_between_two_notes_is_nowhere_to_stand() {
    let scratch = tree("nowhere-to-stand", THREE);
    let mut app = open(&scratch, 76, 18);
    let blank = |app: &App, at: usize| {
        app.notes()
            .expect("the view")
            .rows()
            .get(at)
            .is_some_and(|row| row.gap)
    };
    let on = |app: &App| app.notes().expect("the view").window().focus();
    let blanks = |app: &App| {
        app.notes()
            .expect("the view")
            .rows()
            .iter()
            .filter(|row| row.gap)
            .count()
    };
    // Three notes and two blanks: above each of them but the first, which
    // has the page's own rule above it.
    assert_eq!(blanks(&app), 2, "not one blank between each pair of notes");

    // Down the whole list and back up it, a row at a time.
    for _ in 0..12 {
        press(&mut app, KeyCode::Down);
        assert!(!blank(&app, on(&app)), "walking down stopped on a blank");
    }
    for _ in 0..12 {
        press(&mut app, KeyCode::Up);
        assert!(!blank(&app, on(&app)), "walking up stopped on a blank");
    }
    // And by the screenful, which moves the window rather than the caret
    // and puts the caret back afterwards.
    for code in [KeyCode::PageDown, KeyCode::PageUp] {
        press(&mut app, code);
        assert!(!blank(&app, on(&app)), "a page landed on a blank");
    }

    // A press on one does nothing: not the note above it, whose last line
    // it sits under, and not the note below, which it announces. Asked of
    // where the caret is on the screen rather than of which row it is on,
    // because a press carries a column too -- a blank that let one through
    // and then clamped it back to the note above would leave the row alone
    // and move the caret along it.
    let was = support::cursor_line(&support::render(&mut app, 76, 18)).to_string();
    assert_eq!(on(&app), 0, "the caret is not where this test thinks");
    assert!(blank(&app, 1), "the second row is not a blank");
    let area = app.editor_area_for_test();
    let top = obelus_ui::todo::list_region(area).y;
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: area.x + 10,
        y: top + 1,
    });
    let now = support::cursor_line(&support::render(&mut app, 76, 18)).to_string();
    assert_eq!(was, now, "a press on the blank moved the caret");
}

/// A press on the words of a note the caret is not in goes there, onto the
/// letter it landed on -- and on the line it landed on, in a note of
/// several.
///
/// Deliberate break: let `TodoView::place_at` return when the row is not
/// the note being written, which is what the pointer did before, and the
/// caret stays at the start of the first note.
#[test]
fn a_press_on_another_note_puts_the_caret_there() {
    let scratch = tree("press-elsewhere", THREE);
    let mut app = open(&scratch, 76, 18);
    let press_on = |app: &mut App, words: &str, into: u16| {
        let (y, x) = support::place_of(app, words);
        app.handle(Event::Pointer {
            kind: obelus_app::event::Pointer::Pressed,
            x: x + into,
            y,
        });
    };

    press_on(&mut app, "settings live", 9);
    assert_eq!(
        support::under_the_caret(&mut app, 76, 18, 4).as_deref(),
        Some("live"),
        "a press on the last note did not put the caret where it landed"
    );
    // The third line of the second note, which is two rows below its first.
    press_on(&mut app, "changes the colours", 12);
    assert_eq!(
        support::under_the_caret(&mut app, 76, 18, 7).as_deref(),
        Some("colours"),
        "a press on a later line of a note put the caret on another"
    );
}

/// The same press, from a note that says nothing: leaving it takes it
/// away, and every note under it moves up one.
///
/// Deliberate break: enter the note by the position the press found rather
/// than by its name, and the caret lands in the note under the one pressed
/// on.
#[test]
fn a_press_from_an_empty_note_lands_on_the_note_pressed() {
    let scratch = tree("press-from-empty", THREE);
    let mut app = open(&scratch, 76, 18);
    // A note started after the first, which goes again when the caret
    // leaves it because nothing was written in it.
    press(&mut app, KeyCode::Enter);
    let (y, x) = support::place_of(&mut app, "changes the colours");
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: x + 12,
        y,
    });
    assert_eq!(
        support::under_the_caret(&mut app, 76, 18, 7).as_deref(),
        Some("colours"),
        "the press landed in another note once the empty one had gone"
    );
}

/// The same press, where the note that goes was the deepest thing on the
/// page: everything is wrapped wider once it has, and the press was
/// measured against the rows as they were drawn.
///
/// Deliberate break: ask the width after walking out of the note rather
/// than before, and the caret lands on the end of the word rather than its
/// start -- a letter on for every row above it.
#[test]
fn a_press_that_widens_the_page_lands_where_it_pointed() {
    const WIDENS: &str = r#"
[[todo]]
said = "x"
done = false
depth = 0

[[todo]]
said = "the only note a level down"
done = false
depth = 1

[[todo]]
said = "a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a whiskey"
done = false
depth = 0
"#;
    // Words of a letter each, so that every row the page gains two cells on
    // takes one more of them, and the rows above the last are all moved on.
    let scratch = tree("press-widens", WIDENS);
    let mut app = open(&scratch, 76, 18);
    // Empty, so that walking out of it takes it away and the note under it
    // comes up a level -- leaving nothing a level down.
    press(&mut app, KeyCode::Delete);
    let (y, x) = support::place_of(&mut app, "whiskey");
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x,
        y,
    });
    assert_eq!(
        support::under_the_caret(&mut app, 76, 18, 7).as_deref(),
        Some("whiskey"),
        "the press was placed against the page as it was wrapped afterwards"
    );
}

/// Two presses on the word after walking out of an empty note hold the
/// word pressed.
///
/// The first press takes the empty note away and the rows under it move
/// up; the second is on the same cell, which is now another row.
///
/// Deliberate breaks: place the caret again on the second press rather
/// than holding where the first put it, and nothing is held -- the cell is
/// the blank under the note by then. Or count a press only where it lands
/// on words, which that one does not, and the second press is a first one
/// on nothing.
#[test]
fn a_double_press_from_an_empty_note_holds_the_word_pressed() {
    let scratch = tree("double-from-empty", THREE);
    let mut app = open(&scratch, 76, 18);
    press(&mut app, KeyCode::Enter);
    let (y, x) = support::place_of(&mut app, "changes the colours");
    for _ in 0..2 {
        app.handle(Event::Pointer {
            kind: obelus_app::event::Pointer::Pressed,
            x: x + 13,
            y,
        });
    }
    assert_eq!(
        app.notes()
            .and_then(obelus_component::todo::TodoView::writing)
            .and_then(obelus_component::composer::Composer::selected)
            .as_deref(),
        Some("colours"),
        "the second press held another row"
    );
}

/// Two presses on a word of a note the caret is not in hold that word: the
/// first goes there, onto the letter, and the second holds what it is on.
///
/// Deliberate break: let the first press go into the note and leave the
/// caret at its start, and the second holds the note's first word instead.
#[test]
fn a_double_press_on_another_note_holds_the_word_pressed() {
    let scratch = tree("double-elsewhere", THREE);
    let mut app = open(&scratch, 76, 18);
    let (y, x) = support::place_of(&mut app, "settings live");
    for _ in 0..2 {
        app.handle(Event::Pointer {
            kind: obelus_app::event::Pointer::Pressed,
            // Inside the word rather than on its first letter.
            x: x + 11,
            y,
        });
    }
    assert_eq!(
        app.notes()
            .and_then(obelus_component::todo::TodoView::writing)
            .and_then(obelus_component::composer::Composer::selected)
            .as_deref(),
        Some("live"),
        "two presses on another note held something else"
    );
}

/// A drag that reaches another note stays in the one it began in: what it
/// holds is a run of one box's text, and the next note is another box.
///
/// Deliberate break: let a drag go into the note it reaches, the way a
/// press does, and the caret leaves the note the drag began in.
#[test]
fn a_drag_onto_another_note_stays_in_its_own() {
    let scratch = tree("drag-elsewhere", THREE);
    let mut app = open(&scratch, 76, 18);
    let (y, x) = support::place_of(&mut app, "wire the counts");
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x,
        y,
    });
    let (below, across) = support::place_of(&mut app, "settings live");
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Dragged,
        x: across + 4,
        y: below,
    });
    assert_eq!(
        app.notes()
            .and_then(obelus_component::todo::TodoView::writing)
            .map(obelus_component::composer::Composer::text)
            .as_deref(),
        Some("wire the counts tree up to the search"),
        "the drag took the caret into the note it reached"
    );
}

/// A press on a note whose first line is scrolled off the top leaves the
/// page where it was.
///
/// Going into a note puts the focus on its first line, and the window goes
/// wherever the focus is -- so the page jumped up to a line the reader had
/// scrolled away from, under a pointer that had pressed a line they could
/// see.
///
/// Deliberate break: leave `follow_caret` out of `TodoView::place_at`, and
/// the page scrolls back to the note's first line.
#[test]
fn a_press_on_a_note_scrolled_half_away_leaves_the_page_still() {
    // Longer than the page, or there is nowhere for it to scroll to.
    let more: String = (0..12)
        .map(|n| format!("[[todo]]\nsaid = \"after {n}\"\ndone = false\n\n"))
        .collect();
    let scratch = tree("press-scrolled", &format!("{THREE}\n{more}"));
    let mut app = open(&scratch, 76, 18);
    support::render(&mut app, 76, 18);
    let top = |app: &App| app.notes().expect("the notes").window().top();
    // The first note, the blank and the second note's first line, off the
    // top.
    app.handle(Event::Scroll { rows: 3, at: None });
    support::render(&mut app, 76, 18);
    assert_eq!(
        top(&app),
        3,
        "the notes did not scroll where this test thinks"
    );

    let (y, x) = support::place_of(&mut app, "changes the colours");
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: x + 12,
        y,
    });
    assert_eq!(
        support::under_the_caret(&mut app, 76, 18, 7).as_deref(),
        Some("colours"),
        "the press did not put the caret where it landed"
    );
    assert_eq!(top(&app), 3, "the page moved under the press");
}

/// What a drag holds in a note is marked as it is held, not on the next
/// key.
///
/// The marks are drawn from the rows, and the rows are laid out from the
/// box: a drag that moved only the box held words nobody could see were
/// held.
///
/// Deliberate break: leave `rebuild` out of `TodoView::place_at`, and the
/// word is held and drawn as though it were not.
#[test]
fn what_a_drag_holds_in_a_note_is_marked_at_once() {
    use obelus_theme::builtin::DARK;

    let scratch = tree("drag-marked", THREE);
    let mut app = open(&scratch, 76, 18);
    let (y, x) = support::place_of(&mut app, "wire the counts");
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x,
        y,
    });
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Dragged,
        x: x + 4,
        y,
    });

    let dump = support::render(&mut app, 76, 18);
    let held = format!("bg={}", support::spelled(DARK.selection_background));
    assert!(
        support::legend_for(&dump, 'w').ends_with(&held),
        "what the drag held is not marked:\n{dump}"
    );
}

/// A note emptied and left with a press is taken off the disk as well as
/// the page.
///
/// The pause typing armed has already come by the time of the press, and
/// found a box with nothing in it to write. So it is the press that has to
/// arm another, the way a key that walked out does.
///
/// Deliberate break: take the pause out of `pointer_in_notes`, and nothing
/// comes back -- the note stays in the file, for every other window and
/// every agent, until the next key.
#[test]
fn a_note_emptied_and_left_with_a_press_goes_from_the_file() {
    const SHORT: &str = r#"
[[todo]]
said = "x"
done = false

[[todo]]
said = "settings live in a directory now"
done = false
"#;
    let scratch = tree("press-out-of-empty", SHORT);
    let mut app = open(&scratch, 76, 18);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    press(&mut app, KeyCode::Delete);
    // The pause the key armed, coming back to a box that says nothing.
    app.handle(Event::NotesSettled);
    // Only now listening, so that the pause above is not the one heard.
    let (sender, events) = obelus_app::event::channel();
    app.events_for_test(sender);

    let (y, x) = support::place_of(&mut app, "settings live");
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x,
        y,
    });
    assert!(
        support::waited_for(&events, |event| matches!(event, Event::NotesSettled)),
        "nothing came back to write the notes down"
    );
    app.handle(Event::NotesSettled);
    let written = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        !written.contains("said = \"x\""),
        "the emptied note is still in the file:\n{written}"
    );
}

/// A press on a note that sits under another lands on the letter it was
/// on, not as many cells right of it as the note is indented.
///
/// Deliberate break: measure the cell from the edge of the words without
/// the note's indent, which is what this did, and the caret sits on `e
/// the` -- four cells on, two for each level down.
#[test]
fn a_press_on_an_indented_note_lands_where_it_points() {
    let scratch = tree("press-indented", NESTED);
    let mut app = open(&scratch, 76, 18);
    let (y, x) = support::place_of(&mut app, "and cache the walk");
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: x + 4,
        y,
    });
    assert_eq!(
        support::under_the_caret(&mut app, 76, 18, 5).as_deref(),
        Some("cache"),
        "the press landed beside where it pointed"
    );
}

/// What the reader has hold of is marked, and `ctrl+c` takes a copy of it.
///
/// Both in one test because they are one thing: a selection nobody can see
/// is a selection nobody makes, and one that cannot be copied out is a
/// selection with nothing to do.
#[test]
fn what_is_held_in_a_note_is_marked_and_copied() {
    use obelus_theme::builtin::DARK;

    let _turn = support::clipboard_turn();
    obelus_clipboard::use_provider_for_test(obelus_clipboard::Provider::Kept);

    let scratch = tree("held", THREE);
    let mut app = open(&scratch, 76, 18);
    // The caret opens at the start of the first note, so this takes "wire".
    for _ in 0..4 {
        support::press_shift(&mut app, KeyCode::Right);
    }

    let dump = support::render(&mut app, 76, 18);
    let held = format!("bg={}", support::spelled(DARK.selection_background));
    assert!(
        support::legend_for(&dump, 'w').ends_with(&held),
        "the first letter of what is held is not marked:\n{dump}"
    );
    // The first `t` on the page is the one in "the", a character past the
    // end of what is held.
    assert!(
        !support::legend_for(&dump, 't').ends_with(&held),
        "the mark ran past what is held:\n{dump}"
    );

    support::press_control_key(&mut app, KeyCode::Char('c'));
    assert_eq!(
        obelus_clipboard::paste().as_deref(),
        Some("wire"),
        "what was held did not reach the clipboard"
    );

    // And with nothing held, the whole note -- the way the file copies the
    // whole line rather than nothing at all.
    press(&mut app, KeyCode::Right);
    support::press_control_key(&mut app, KeyCode::Char('c'));
    assert_eq!(
        obelus_clipboard::paste().as_deref(),
        Some("wire the counts tree up to the search"),
    );
}

/// The other three keys a reader brings with them: all of it, out, and back.
#[test]
fn a_note_takes_the_clipboard_keys_too() {
    let _turn = support::clipboard_turn();
    obelus_clipboard::use_provider_for_test(obelus_clipboard::Provider::Kept);

    let scratch = tree("clipboard", THREE);
    let mut app = open(&scratch, 76, 18);

    // All of the first note, and then out of it. The note stays -- it is
    // the text that was taken, not the row -- and it says nothing.
    support::press_control_key(&mut app, KeyCode::Char('a'));
    support::press_control_key(&mut app, KeyCode::Char('x'));
    let dump = support::render(&mut app, 76, 18);
    assert!(
        !support::text_block(&dump).contains("wire the counts"),
        "what was cut is still on the page:\n{dump}"
    );
    assert_eq!(
        obelus_clipboard::paste().as_deref(),
        Some("wire the counts tree up to the search")
    );

    // And back in, where the caret was left.
    support::press_control_key(&mut app, KeyCode::Char('v'));
    let dump = support::render(&mut app, 76, 18);
    assert!(
        support::text_block(&dump).contains("wire the counts tree up to the search"),
        "the paste did not put it back:\n{dump}"
    );
}

/// `ctrl+x` with nothing held takes the whole note, the way copy takes it.
#[test]
fn cutting_with_nothing_held_takes_the_note() {
    let _turn = support::clipboard_turn();
    obelus_clipboard::use_provider_for_test(obelus_clipboard::Provider::Kept);

    let scratch = tree("cut-note", THREE);
    let mut app = open(&scratch, 76, 18);
    support::press_control_key(&mut app, KeyCode::Char('x'));

    assert_eq!(
        obelus_clipboard::paste().as_deref(),
        Some("wire the counts tree up to the search")
    );
    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    assert!(
        !written.contains("wire the counts"),
        "the cut note was not written away: {written}"
    );
}

/// What the terminal pastes lands in the note, not in the file.
///
/// Broken deliberately by sending every paste straight to the buffer: the
/// notes are a whole screen of their own, and the reader's text went into a
/// file they could not see.
///
/// The file is asked for by its place in the list rather than through
/// `current_buffer`, because the notes *are* what is being read now: a
/// document that is not a file answers `None` to everything that wants
/// one, which is the whole point of the type.
#[test]
fn what_the_terminal_pastes_lands_in_the_note() {
    let scratch = tree("bracketed", THREE);
    let mut app = open(&scratch, 76, 18);
    let file = obelus_buffer::DocumentId::new(0);
    let was = app
        .file(file)
        .expect("the file it was opened on")
        .text()
        .rope()
        .to_string();

    app.handle(Event::Paste(" and the blame".to_string()));

    let dump = support::render(&mut app, 76, 18);
    assert!(
        support::text_block(&dump).contains(" and the blamewire the counts"),
        "the paste did not reach the note:\n{dump}"
    );
    assert_eq!(
        app.file(file).expect("the file").text().rope(),
        &was,
        "the paste went into the file instead of the note"
    );
}

/// A note is what it says, without the blank line a trailing newline leaves.
///
/// Broken deliberately by laying the notes out through the text they are
/// really held in: a note written with TOML's multi-line quotes ends in a
/// break, and the page grew a row nobody had typed under it.
#[test]
fn a_note_does_not_end_in_a_blank_row() {
    let scratch = tree("blank-end", THREE);
    let mut app = open(&scratch, 76, 18);
    let dump = support::render(&mut app, 76, 18);
    let rows: Vec<&str> = support::text_block(&dump).lines().collect();
    let at = |needle: &str| {
        rows.iter()
            .position(|row| row.contains(needle))
            .unwrap_or_else(|| panic!("no {needle:?}:\n{dump}"))
    };
    assert_eq!(
        at("sample.rs:2"),
        at("changes the colours") + 1,
        "a blank row came between the note and where it points:\n{dump}"
    );
}

/// `alt+space` ticks a note, and the file says so.
#[test]
fn alt_space_ticks_a_note() {
    let scratch = tree("tick", THREE);
    let mut app = open(&scratch, 76, 18);
    app.handle(alt(KeyCode::Char(' ')));

    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    let table = written.parse::<toml::Table>().expect("it parses");
    let notes = table["todo"].as_array().expect("the notes");
    assert_eq!(notes[0]["done"].as_bool(), Some(true), "{written}");
    assert_eq!(notes[1]["done"].as_bool(), Some(false));
}

/// The palette over the notes leads with their keys, and one chosen from it
/// is pressed on the note the reader was on.
///
/// Broken deliberately by giving the notes no keys of their own in the
/// palette (`App::keys_here`): it opened on "All", and there was no "Done"
/// to choose.
#[test]
fn a_note_is_ticked_from_the_palette() {
    let scratch = tree("tick-from-the-palette", THREE);
    let mut app = open(&scratch, 76, 18);
    support::press_control(&mut app, 'p');
    let palette = app.picker().expect("the palette");
    assert_eq!(palette.tabs().first().map(String::as_str), Some("Here"));
    support::type_text(&mut app, "Done");
    press(&mut app, KeyCode::Enter);

    assert!(app.picker().is_none(), "the palette stayed up");
    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    let table = written.parse::<toml::Table>().expect("it parses");
    let notes = table["todo"].as_array().expect("the notes");
    assert_eq!(notes[0]["done"].as_bool(), Some(true), "{written}");
}

/// `alt+backspace` takes the whole note away -- backspace on its own is a
/// character here.
#[test]
fn alt_backspace_takes_a_note_away() {
    let scratch = tree("drop", THREE);
    let mut app = open(&scratch, 76, 18);
    app.handle(alt(KeyCode::Backspace));

    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    assert!(!written.contains("wire the counts tree"), "{written}");
    assert!(
        written.contains("settings live in a directory"),
        "{written}"
    );
}

/// `alt+o` goes where a note points, and the view gets out of the way.
#[test]
fn alt_o_goes_to_what_a_note_is_about() {
    let scratch = tree("go", THREE);
    std::fs::write(scratch.path().join("sample.rs"), "one\ntwo\nthree\n").expect("the file");

    let mut app = open(&scratch, 76, 18);
    press(&mut app, KeyCode::Down);
    app.handle(alt(KeyCode::Char('o')));

    assert!(app.notes().is_none(), "the view stayed over the file");
    let buffer = app.current_buffer().expect("nothing was opened");
    assert!(
        buffer.path().ends_with("sample.rs"),
        "{}",
        buffer.path().display()
    );
    assert_eq!(buffer.cursor().line.get(), 1, "not the line it is about");
}

/// The mnemonic layout's keys for the views are not keys a view keeps for
/// itself: pressed where the old ones were somebody's switch, they leave the
/// switch alone. `alt+i` was the symbols and is the file list's ignored
/// files; `alt+o` was the outline and is the notes' way to where a note
/// points.
///
/// Pressed from the table rather than spelt here, so a layout that moves
/// them back is what fails.
///
/// Broken deliberately by putting the symbols back on `alt+i`, which turned
/// the ignored files on, and the outline on `alt+o`, which left the notes
/// for the file.
#[test]
fn the_mnemonic_keys_are_not_a_views_own() {
    use crossterm::event::KeyEvent;
    let scratch = tree("mnemonic", THREE);
    std::fs::write(scratch.path().join("sample.rs"), "one\ntwo\nthree\n").expect("the file");
    let mut app = open(&scratch, 76, 18);
    app.configure(
        obelus_config::Config {
            keys_from: "mnemonic".to_string(),
            ..obelus_config::Config::default()
        },
        Vec::new(),
    );
    let key_for = |app: &App, command: Command| app.keymap().chord_for(command).expect("a key");
    // The chord as it is written, which is the only way it says which key
    // it is: `Ctrl+o`, `Alt+u`.
    let press_chord = |app: &mut App, chord: obelus_keymap::KeyChord| {
        let text = chord.label_in(false);
        let (modifiers, letter) = text.rsplit_once('+').expect("a modifier");
        let modifiers = match modifiers {
            "Ctrl" => crossterm::event::KeyModifiers::CONTROL,
            _ => crossterm::event::KeyModifiers::ALT,
        };
        let letter = letter.chars().next().expect("a letter");
        app.handle(Event::Key(KeyEvent::new(KeyCode::Char(letter), modifiers)));
    };

    // In the notes, on the note that points at a line.
    press(&mut app, KeyCode::Down);
    let outline = key_for(&app, Command::SymbolOutline);
    press_chord(&mut app, outline);
    assert!(
        app.notes().is_some()
            && app
                .current_buffer()
                .is_none_or(|buffer| !buffer.path().ends_with("sample.rs")),
        "{} went where the note points",
        outline.label_in(false)
    );

    // In the list of files, on its first tab.
    dispatch::dispatch(&mut app, Command::FileOpen);
    assert!(app.picker().is_some(), "the files did not open");
    let ignored = app.config().ignored_files;
    let symbols = key_for(&app, Command::SearchSymbols);
    press_chord(&mut app, symbols);
    assert_eq!(
        app.config().ignored_files,
        ignored,
        "{} turned the ignored files over",
        symbols.label_in(false)
    );
}

/// A note about the project has nowhere to go, and nothing is the answer.
#[test]
fn alt_o_on_a_note_about_nothing_goes_nowhere() {
    let scratch = tree("nowhere", THREE);
    let mut app = open(&scratch, 76, 18);
    app.handle(alt(KeyCode::Char('o')));
    assert!(app.notes().is_some(), "it went somewhere");
}

/// Where a note sits is the reader's to decide.
#[test]
fn alt_and_an_arrow_moves_a_note() {
    let scratch = tree("move", THREE);
    let mut app = open(&scratch, 76, 18);
    let heads = |app: &App| -> Vec<String> {
        app.notes()
            .expect("the view")
            .rows()
            .iter()
            .filter(|row| row.head)
            .map(|row| row.said.clone())
            .collect()
    };
    let first = heads(&app)[0].clone();

    app.handle(alt(KeyCode::Down));
    assert_eq!(heads(&app)[1], first, "it did not move down");
    app.handle(alt(KeyCode::Down));
    assert_eq!(heads(&app)[2], first, "the caret did not follow it");
    app.handle(alt(KeyCode::Up));
    assert_eq!(heads(&app)[1], first);

    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    let table = written.parse::<toml::Table>().expect("it parses");
    assert_eq!(
        table["todo"].as_array().expect("the notes")[1]["said"].as_str(),
        Some(first.as_str()),
        "the order was not written down: {written}"
    );
}

/// A note that says nothing is not a note, and leaving one is how it goes.
#[test]
fn a_note_with_nothing_in_it_is_dropped() {
    let scratch = tree("empty", THREE);
    let mut app = open(&scratch, 76, 18);
    let notes = |app: &App| {
        app.notes()
            .expect("the view")
            .rows()
            .iter()
            .filter(|row| row.head)
            .count()
    };
    let before = notes(&app);

    // Started and walked away from.
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    assert_eq!(notes(&app), before, "an empty note stayed");

    // Started, typed blanks into, and left.
    press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "   ");
    press(&mut app, KeyCode::Esc);
    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    let table = written.parse::<toml::Table>().expect("it parses");
    assert_eq!(
        table["todo"].as_array().expect("the notes").len(),
        before,
        "a note of blanks was kept: {written}"
    );
}

/// The palette says which of the notes' keys can be pressed.
///
/// Broken deliberately by offering "Go to" whatever the note
/// (`notes.can_go()` left off it in `todo::hints`).
#[test]
fn the_palette_dims_a_key_that_would_do_nothing() {
    let scratch = tree("usable", THREE);
    let mut app = open(&scratch, 76, 18);

    // The first note is about the project, so there is nowhere to go.
    let usable = support::usable_here(&mut app);
    assert!(!usable.contains(&"Go to".to_string()), "{usable:?}");
    assert!(usable.contains(&"New note".to_string()), "{usable:?}");

    press(&mut app, KeyCode::Down);
    let usable = support::usable_here(&mut app);
    assert!(
        usable.contains(&"Go to".to_string()),
        "the key that works is dim: {usable:?}"
    );
}

/// `f1` over the notes opens a file, the way it does from anywhere else.
///
/// The notes are a document -- the reader is *in* them -- and a document
/// that swallows `f1` leaves them with no way to open a file without
/// leaving first.
///
/// Broken deliberately by giving `component::todo` an `F(1)` arm again: the
/// picker never opens and this goes red.
#[test]
fn f1_over_the_notes_opens_a_file() {
    let scratch = tree("keys", THREE);
    let mut app = open(&scratch, 76, 18);
    assert!(app.picker().is_none(), "something was already open");

    support::press_function(&mut app, 1);
    assert!(
        app.picker().is_some(),
        "f1 did not open the file picker from the notes"
    );
}

/// `alt+t` from a line of code opens the notes with one started against it.
#[test]
fn a_note_made_while_reading_carries_the_line() {
    let scratch = support::Scratch::new("todo-made");
    let file = scratch.path().join("thing.rs");
    std::fs::write(&file, "one\ntwo\nthree\nfour\n").expect("the file");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&file).expect("opening it"),
    ]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    support::lay_out(&mut app, 76, 18);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);

    dispatch::dispatch(&mut app, Command::TodoAdd);
    assert!(app.notes().is_some(), "it did not open the notes");
    // Straight into it: no key between asking and typing.
    support::type_text(&mut app, "look at this again");
    press(&mut app, KeyCode::Esc);

    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    let table = written.parse::<toml::Table>().expect("it parses");
    let note = &table["todo"].as_array().expect("the notes")[0];
    assert_eq!(note["said"].as_str(), Some("look at this again"));
    assert_eq!(note["at"].as_str(), Some("thing.rs"));
    assert_eq!(note["line"].as_integer(), Some(3), "{written}");
}

/// A tree with nothing to come back to says so.
#[test]
fn a_tree_with_no_notes_says_so() {
    let scratch = support::Scratch::new("todo-none");
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    support::lay_out(&mut app, 76, 18);
    dispatch::dispatch(&mut app, Command::TodoOpen);

    let dump = support::render(&mut app, 76, 18);
    assert!(
        support::text_block(&dump).contains("Nothing to come back to"),
        "{dump}"
    );
    // And enter starts the first one.
    press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "the first");
    press(&mut app, KeyCode::Esc);
    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    assert!(written.contains("the first"), "{written}");
}

/// The caret sits on the cell the next letter goes in.
///
/// Broken deliberately by giving the drawing and the caret their own idea of
/// where a note's text starts: the caret sat one cell right of the letter it
/// was about to put down, which is a caret lying about the only thing it
/// says.
#[test]
fn the_caret_is_on_the_cell_the_letter_goes_in() {
    let scratch = tree("align", THREE);
    let mut app = open(&scratch, 76, 14);
    let column = |app: &mut App| {
        let dump = support::render(app, 76, 14);
        support::cursor_line(&dump)
            .split_once(',')
            .and_then(|(x, _)| x.trim().parse::<usize>().ok())
            .unwrap_or(0)
    };
    // Where the note's own text begins on its row.
    let dump = support::render(&mut app, 76, 14);
    let row = support::text_block(&dump)
        .lines()
        .find(|row| row.contains("wire the counts"))
        .unwrap_or_default();
    let starts = support::column_of(row, "wire the counts");

    assert_eq!(
        column(&mut app),
        starts,
        "the caret is not on the first letter"
    );
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Right);
    assert_eq!(
        column(&mut app),
        starts + 3,
        "it did not move with the caret"
    );
}

/// Taking a whole note away is in the palette: backspace on its own is a
/// letter here, so it is the one thing a reader will go looking for and not
/// find. There is nowhere else it could be said -- this view has no card.
///
/// Broken deliberately by leaving "Delete" out of `todo::hints`.
#[test]
fn dropping_a_note_is_in_the_palette() {
    let scratch = tree("drop-palette", THREE);
    let mut app = open(&scratch, 100, 14);
    let usable = support::usable_here(&mut app);
    assert!(
        usable.contains(&"Delete".to_string()),
        "the palette does not say how: {usable:?}"
    );
}

/// A note too long for the row wraps, whatever the reader's wrapping says.
///
/// That setting is about a file, where a line is code. This page is prose
/// being written, where a line running off the edge takes the caret with it
/// and leaves the rest of the note unread behind a mark.
///
/// Broken deliberately by laying the notes out at no limit where the
/// setting is off, which is what they did: the comparison with the setting
/// off fails.
#[test]
fn a_long_note_wraps_whatever_the_setting_says() {
    let long = "a note long enough that it will not sit on one row of a narrow \
                terminal, and so has to go somewhere";
    let scratch = support::Scratch::new("todo-wrap");
    support::make_room_for_notes(scratch.path());
    std::fs::write(
        obelus_todo::path(scratch.path()).expect("a tree that is there"),
        format!("[[todo]]\nsaid = \"{long}\"\ndone = false\n"),
    )
    .expect("the notes");

    let showing = |wrap: bool| {
        let mut app = App::new(vec![support::open_fixture("sample.rs")]);
        app.configure(
            obelus_config::Config {
                wrap,
                ..obelus_config::Config::default()
            },
            Vec::new(),
        );
        app.working_directory_for_test(scratch.path().to_path_buf());
        support::lay_out(&mut app, 56, 12);
        dispatch::dispatch(&mut app, Command::TodoOpen);
        support::text_block(&support::render(&mut app, 56, 12))
            .lines()
            .filter(|row| !row.is_empty())
            .take(3)
            .map(str::to_string)
            .collect::<Vec<_>>()
    };

    let wrapped = showing(true);
    assert!(
        wrapped[1].contains("narrow terminal"),
        "it did not wrap:\n{}",
        wrapped.join("\n")
    );
    // And the same rows with the reader's wrapping off.
    assert_eq!(showing(false), wrapped, "the setting reached the notes");
    // The continuation starts under the first row's words rather than under
    // the box, so a note reads as one thing.
    //
    // Measured as where each row's words begin rather than by naming a
    // word of them: which words land on the second row is a fact about how
    // wide the column is, and this is not a test about that.
    let words_at = |row: &str| {
        row.chars()
            .position(char::is_alphanumeric)
            .unwrap_or_else(|| panic!("no words on {row:?}"))
    };
    assert_eq!(
        words_at(&wrapped[1]),
        words_at(&wrapped[0]),
        "the second row is not under the first"
    );
}

/// Where a note points is a row of its own, so what it says is laid out the
/// same whether it points anywhere or not.
///
/// Broken deliberately by hanging the place off the end of the first line:
/// a note long enough was wrapped to the whole width, laid out under the
/// place, and then drawn over by it.
#[test]
fn a_place_is_a_row_of_its_own() {
    let long = "this cache does not notice a theme change, and the rows it keeps go \
                on saying what they said";
    let scratch = support::Scratch::new("todo-place");
    support::make_room_for_notes(scratch.path());
    std::fs::write(
        obelus_todo::path(scratch.path()).expect("a tree that is there"),
        format!(
            "[[todo]]\nsaid = \"{long}\"\ndone = false\nat = \"src/ui/picker.rs\"\nline = 412\n\
             \n[[todo]]\nsaid = \"{long}\"\ndone = false\n"
        ),
    )
    .expect("the notes");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(scratch.path().to_path_buf());
    support::lay_out(&mut app, 70, 14);
    dispatch::dispatch(&mut app, Command::TodoOpen);

    let dump = support::render(&mut app, 70, 14);
    let rows: Vec<&str> = support::text_block(&dump)
        .lines()
        .filter(|row| !row.is_empty())
        .collect();
    // The place is on its own, under the note, and nothing of the note is on
    // that row.
    let place = rows
        .iter()
        .position(|row| row.contains("picker.rs:412"))
        .unwrap_or_else(|| panic!("no place:\n{dump}"));
    assert!(
        !rows[place].contains("cache") && !rows[place].contains("said"),
        "the place shares a row with the note:\n{dump}"
    );

    // And the two notes say the same thing, so they take the same rows to
    // say it: one of them pointing somewhere changes nothing about how what
    // it says is laid out.
    let said_rows = |note: usize| {
        app.notes()
            .expect("the view")
            .rows()
            .iter()
            .filter(|row| row.note == note && row.words())
            .count()
    };
    assert_eq!(
        said_rows(0),
        said_rows(1),
        "the note that points somewhere was laid out differently:\n{dump}"
    );
}

/// The keys a reader learnt in a file work in a note, because a note is the
/// same thing with less attached to it.
///
/// Broken deliberately by giving the box its own stepping over its own
/// `Vec<String>`: `ctrl+left` walked a word in the file and did nothing
/// here, and every key added to one side was a key the other did not have.
#[test]
fn the_words_keys_work_in_a_note_too() {
    let scratch = tree("words", THREE);
    let mut app = open(&scratch, 60, 10);
    let ctrl = |code| Event::Key(KeyEvent::new(code, KeyModifiers::CONTROL));
    let column = |app: &mut App| {
        support::cursor_line(&support::render(app, 60, 10))
            .split_once(',')
            .and_then(|(x, _)| x.trim().parse::<usize>().ok())
            .unwrap_or(0)
    };

    // "wire the counts tree up to the search", from its first letter.
    let start = column(&mut app);
    app.handle(ctrl(KeyCode::Right));
    let word = column(&mut app);
    assert!(word > start + 1, "ctrl+right did not walk a word");
    app.handle(ctrl(KeyCode::Right));
    assert!(column(&mut app) > word, "it stopped after one");
    app.handle(ctrl(KeyCode::Left));
    assert!(
        column(&mut app) < word + 2,
        "ctrl+left did not come back a word"
    );

    // And a word at a time out, which is the pair of the same rule.
    app.handle(ctrl(KeyCode::Delete));
    let said = app.notes().expect("the view").rows()[0].said.clone();
    assert!(
        !said.contains("the counts"),
        "ctrl+delete did not take a word out: {said:?}"
    );
    assert!(
        said.starts_with("wire"),
        "it took out more than a word: {said:?}"
    );
}

/// A note somebody else added while the list was open is not written over.
///
/// Obelus writes the whole file from what it holds, so the window that
/// matters is exactly this: the list is open, another Obelus -- or the
/// reader's own editor -- writes the file, and then something here saves.
/// Without hearing about the change, the save puts the file back the way it
/// was and the other note is gone.
///
/// Driven through `Event::FileChanged`, which is what the watcher sends: a
/// real watch would take a moment to notice and a test should not be about
/// how long.
#[test]
fn a_note_added_from_outside_survives_the_next_save() {
    let scratch = tree("outside", "[[todo]]\nsaid = \"the first\"\ndone = false\n");
    let mut app = open(&scratch, 76, 24);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    // Somebody else, with the list open. Their file keeps Obelus's note --
    // they read it before writing, as Obelus would -- and adds one.
    let theirs = std::fs::read_to_string(&file).expect("the notes");
    std::fs::write(
        &file,
        format!("{theirs}\n[[todo]]\nsaid = \"theirs\"\ndone = false\n"),
    )
    .expect("their write");
    app.handle(Event::Watched(obelus_watch::Changed { path: file.clone() }));

    // And now the reader does something that saves: leaving does.
    press(&mut app, KeyCode::Esc);

    let after = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        after.contains("theirs"),
        "the note added from outside was written over:\n{after}"
    );
    assert!(after.contains("the first"), "Obelus lost its own:\n{after}");
}

/// The notes do not open on a file Obelus cannot read, and nothing is
/// written over it.
///
/// An empty page is not what a file that will not parse says -- it is what
/// Obelus can make of one -- and a page that opens is a page the reader
/// writes into. One note, and the list they had is replaced by it. So the
/// key says why and goes nowhere, which leaves them somewhere they can fix
/// it from.
///
/// Broken deliberately by reading a file that will not parse as an empty
/// one: the page opens on nothing and the first note written replaces the
/// file.
#[test]
fn the_notes_do_not_open_on_a_file_that_will_not_read() {
    let half = "[[todo]]\nid = \"0123456B\"\nsaid = \"half a no";
    let scratch = tree("half-written", half);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");
    let app = open(&scratch, 76, 24);

    assert!(
        app.notes().is_none(),
        "the notes opened on a file Obelus cannot read"
    );
    assert!(
        app.note()
            .unwrap_or_default()
            .contains("Could not read the notes file"),
        "the reader was not told why nothing happened: {:?}",
        app.note()
    );
    assert_eq!(
        std::fs::read_to_string(&file).expect("the notes"),
        half,
        "the file Obelus could not read was written over"
    );
}

/// What the reader did while the file would not read is not lost: it goes
/// in the moment the file reads again.
///
/// They broke the file in their own editor with the page open. Obelus says
/// so and writes nothing -- and what they do on the page in the meantime is
/// still the only account of itself there is, so it waits rather than going
/// with the attempt. Dropped instead, it sat on the page looking written
/// down and vanished at the next reread, some minutes after the one line
/// that said it had not been saved.
///
/// Broken deliberately by letting a change go with the write that could not
/// happen: the tick is nowhere in the file and this goes red.
#[test]
fn what_was_done_while_the_file_would_not_read_lands_when_it_reads_again() {
    let whole = "[[todo]]\nid = \"0123456C\"\nsaid = \"the first\"\ndone = false\ndepth = 0\n";
    let scratch = tree("fixed-again", whole);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");
    let mut app = open(&scratch, 76, 24);

    // Broken under a page that is already open, the way an editor in
    // another window breaks it.
    std::fs::write(&file, "[[todo]]\nsaid = \"half a no").expect("the half-written notes");
    app.handle(Event::Watched(obelus_watch::Changed { path: file.clone() }));

    // The reader ticks the note off anyway, and is told it went nowhere.
    app.handle(alt(KeyCode::Char(' ')));
    assert!(
        app.note()
            .unwrap_or_default()
            .contains("Could not read the notes file"),
        "the reader was not told: {:?}",
        app.note()
    );
    assert_eq!(
        std::fs::read_to_string(&file).expect("the notes"),
        "[[todo]]\nsaid = \"half a no",
        "the file Obelus could not read was written over"
    );

    // They fix it, and the next thing that writes takes the tick with it.
    std::fs::write(&file, whole).expect("the notes");
    app.handle(Event::Watched(obelus_watch::Changed { path: file.clone() }));
    press(&mut app, KeyCode::Esc);

    let after = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        after.contains("done = true"),
        "what the reader did while the file would not read was lost:\n{after}"
    );
    assert!(after.contains("the first"), "their own note went:\n{after}");
}

/// Two windows on one tree, and neither of them loses the other's note.
///
/// The one this is all for. `split` is not Obelus's answer to reading two
/// things at once -- a second window is -- so two Obeluses on one tree is
/// the ordinary case and not the exotic one, and what a reader does in each
/// of them has to survive the other. Nothing is told about anything here:
/// no watcher event is handed to either, which is exactly what the watcher
/// is allowed to do to them.
///
/// Broken deliberately by writing the file from the page's own copy again:
/// whichever window wrote last takes the other's note out, neither reader is
/// told, and this goes red.
#[test]
fn two_windows_on_one_tree_keep_both_their_notes() {
    let scratch = tree(
        "two-windows",
        "[[todo]]\nsaid = \"the first\"\ndone = false\n",
    );
    let mut one = open(&scratch, 76, 24);
    let mut two = open(&scratch, 76, 24);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    press(&mut one, KeyCode::Enter);
    support::type_text(&mut one, "from the first window");
    press(&mut one, KeyCode::Esc);

    press(&mut two, KeyCode::Enter);
    support::type_text(&mut two, "from the second window");
    press(&mut two, KeyCode::Esc);

    let after = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        after.contains("the first"),
        "the note they opened on went:\n{after}"
    );
    assert!(
        after.contains("from the first window"),
        "the first window's note was written over:\n{after}"
    );
    assert!(
        after.contains("from the second window"),
        "the second window's note never arrived:\n{after}"
    );
}

/// What one window writes, the other shows without being asked twice.
///
/// The whole of the two-window path in one test: one types, its own clock
/// comes back and writes the file, the watcher tells the other, and the
/// other reads it again. Every piece of that had a test except the joins
/// between them, which is where a reader's "they do not sync" lives.
#[test]
fn a_note_written_in_one_window_arrives_in_the_other() {
    let scratch = tree("two-sync", THREE);
    let mut one = open(&scratch, 76, 24);
    let mut two = open(&scratch, 76, 24);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    support::type_text(&mut one, "!!");
    one.handle(Event::NotesSettled);
    let written = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        written.contains("!!wire the counts"),
        "the first window never wrote it down:\n{written}"
    );

    // The other window's caret is where a page opens it: in the first
    // note, which is the one that changed. That is the ordinary case and
    // was the broken one.
    // What the watcher hands the other window, by the path it watched.
    two.handle(Event::Watched(obelus_watch::Changed { path: file }));
    let dump = support::render(&mut two, 76, 24);
    let shown = support::text_block(&dump);
    assert!(
        shown.contains("!!wire"),
        "the other window is still showing the old notes:\n{shown}"
    );
}

/// And what the reader has in the box is theirs, even when the other
/// window changed that very note.
///
/// The other half of the one above, and the half the fix to it could have
/// taken away: a box is kept because what is in it is the reader's, so the
/// question is whether they have put anything there -- not whether a box
/// exists. Untested, "keep the box" and "take the file" each pass with the
/// other broken.
#[test]
fn what_is_being_typed_beats_what_the_other_window_wrote() {
    let scratch = tree("two-typing", THREE);
    let mut one = open(&scratch, 76, 24);
    let mut two = open(&scratch, 76, 24);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    // The second window's reader is part way through the first note and has
    // not stopped long enough for it to be written down.
    support::type_text(&mut two, "??");

    // The first window changes the same note, and its own clock writes it.
    support::type_text(&mut one, "!!");
    one.handle(Event::NotesSettled);

    two.handle(Event::Watched(obelus_watch::Changed { path: file }));
    let dump = support::render(&mut two, 76, 24);
    let shown = support::text_block(&dump);
    assert!(
        shown.contains("??wire"),
        "the reader's own unwritten words were taken off the page:\n{shown}"
    );
}

/// A note taken away in one window is not put back by the other one
/// ticking it off.
///
/// What every change but "put this note of mine in" is for: it is about a
/// note by name, and a name the file no longer has is a change that does
/// not happen. The reader is told, because a key that appears to do nothing
/// is the worst way to find out.
///
/// Broken deliberately by having a change insert what it cannot find: the
/// note the other window deliberately took away comes back, and this goes
/// red.
#[test]
fn ticking_off_a_note_another_window_took_away_does_not_put_it_back() {
    let scratch = tree(
        "taken-away",
        "[[todo]]\nsaid = \"the first\"\ndone = false\n\n[[todo]]\nsaid = \"the second\"\ndone = false\n",
    );
    let mut one = open(&scratch, 76, 24);
    let mut two = open(&scratch, 76, 24);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    // The second window takes the second note away.
    press(&mut two, KeyCode::Down);
    two.handle(alt(KeyCode::Backspace));

    // The first still has it on the page, and ticks it off.
    press(&mut one, KeyCode::Down);
    one.handle(alt(KeyCode::Char(' ')));

    let after = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        !after.contains("the second"),
        "the note the other window took away came back:\n{after}"
    );
    assert!(
        after.contains("the first"),
        "the other note went too:\n{after}"
    );
    assert!(
        one.note().unwrap_or_default().contains("deleted elsewhere"),
        "the reader was not told: {:?}",
        one.note()
    );
}

/// A note the reader is typing in when another window takes it away stays
/// with them, and what they typed reaches the file.
///
/// The exception, and the only one: of the two readers, one of them has
/// their hands on this note and is here to be surprised, and the other is
/// not. Everything else the other window took away stays away -- a note the
/// caret merely walked into goes, because there is nothing in it that is
/// this reader's.
///
/// Broken deliberately by keeping every note the caret is standing in: the
/// second half of this goes red, because ticking off a note the other window
/// deleted puts it back.
#[test]
fn a_note_being_typed_in_stays_with_the_reader_who_is_typing() {
    let scratch = tree(
        "taken-under-them",
        "[[todo]]\nsaid = \"the first\"\ndone = false\n\n[[todo]]\nsaid = \"the second\"\ndone = false\n",
    );
    let mut one = open(&scratch, 76, 24);
    let mut two = open(&scratch, 76, 24);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    // The first window is typing in the second note.
    press(&mut one, KeyCode::Down);
    support::type_text(&mut one, "mine ");

    // And the second window takes that note away.
    press(&mut two, KeyCode::Down);
    two.handle(alt(KeyCode::Backspace));

    // Escape means "write this down", and it does -- once, not twice.
    press(&mut one, KeyCode::Esc);

    let after = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        after.contains("mine the second"),
        "what the reader was typing was lost:\n{after}"
    );
    assert!(
        one.note().unwrap_or_default().contains("deleted elsewhere"),
        "the reader was not told: {:?}",
        one.note()
    );
}

/// And what the reader is part-way through typing survives it too.
///
/// The re-read swaps the notes underneath them, so the two things that are
/// theirs -- the note the caret is in and the words in the box -- are put
/// back by name. Losing a half-written note to somebody else's save would
/// be a worse bug than the one the watch is here to fix.
#[test]
fn a_note_being_written_survives_someone_else_saving() {
    let scratch = tree("writing", "[[todo]]\nsaid = \"the first\"\ndone = false\n");
    let mut app = open(&scratch, 76, 24);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    // The caret opens at the very start of the first note, so this goes in
    // front of what is there. What matters is that it is still there after.
    support::type_text(&mut app, "half-written ");

    let theirs = std::fs::read_to_string(&file).expect("the notes");
    std::fs::write(
        &file,
        format!("{theirs}\n[[todo]]\nsaid = \"theirs\"\ndone = false\n"),
    )
    .expect("their write");
    app.handle(Event::Watched(obelus_watch::Changed { path: file.clone() }));

    press(&mut app, KeyCode::Esc);

    let after = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        after.contains("half-written the first"),
        "what was being typed was lost:\n{after}"
    );
    assert!(after.contains("theirs"), "their note was lost:\n{after}");
}

/// Talking about a note opens a conversation of that note's own.
///
/// Keyed by the note's name rather than its place: the list is read from
/// the file every time it opens, so a note added above would otherwise hand
/// the reader somebody else's conversation.
#[test]
fn each_note_gets_a_conversation_of_its_own() {
    let scratch = tree(
        "own",
        "[[todo]]\nsaid = \"the first\"\n\n[[todo]]\nsaid = \"the second\"\n",
    );
    let mut app = open(&scratch, 76, 24);

    support::talk_about_what_is_here(&mut app);
    let first = app.current_document_for_test().expect("a document");
    assert!(app.chat().is_some(), "no conversation about the first note");

    // Back to the list, which lands on the note this one came out of -- and
    // then on to the other note.
    support::press_control(&mut app, 't');
    assert!(app.notes().is_some(), "ctrl+t did not bring the notes back");
    support::press(&mut app, KeyCode::Down);
    support::talk_about_what_is_here(&mut app);
    let second = app.current_document_for_test().expect("a document");

    assert_ne!(
        first, second,
        "both notes were given one conversation between them"
    );

    // And asking for the first one again comes back to the first, rather
    // than starting a third.
    support::press_control(&mut app, 't');
    support::press(&mut app, KeyCode::Up);
    support::talk_about_what_is_here(&mut app);
    assert_eq!(
        app.current_document_for_test(),
        Some(first),
        "asking about a note twice made two conversations"
    );
}

/// The list of conversations says whether the note the reader is on has a
/// conversation already: the row offering it goes back to that one, and a
/// row saying it starts a new one would be saying something untrue.
///
/// Broken deliberately by labelling the row as if nothing were had.
#[test]
fn a_note_with_a_conversation_is_not_offered_a_new_one() {
    let scratch = tree("offered", "[[todo]]\nsaid = \"the first\"\n");
    let mut app = open(&scratch, 76, 24);
    support::press_function(&mut app, 4);
    let before = support::text_block(&support::render(&mut app, 76, 24)).to_string();
    assert!(
        before.contains("New conversation about the first"),
        "a note nobody has talked about is not offered a new one:\n{before}"
    );
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Enter);
    assert!(app.chat().is_some(), "no conversation about the note");

    support::press_control(&mut app, 't');
    support::press_function(&mut app, 4);
    let after = support::text_block(&support::render(&mut app, 76, 24)).to_string();
    assert!(
        after.contains("Conversation about the first") && !after.contains("New conversation about"),
        "the row offers a new conversation about a note that has one:\n{after}"
    );
}

/// A note that says nothing yet is not offered: Obelus throws an empty note
/// away as the reader leaves it, which choosing a conversation does.
///
/// Broken deliberately by offering a note by the file's copy of it, which
/// for a note being written is behind what is in the box.
#[test]
fn a_note_that_says_nothing_is_not_offered_a_conversation() {
    let scratch = tree("unsaid", THREE);
    let mut app = open(&scratch, 76, 24);
    dispatch::dispatch(&mut app, Command::TodoAdd);
    support::press_function(&mut app, 4);
    let empty = support::text_block(&support::render(&mut app, 76, 24)).to_string();
    assert!(
        !empty.contains("conversation about"),
        "a note with nothing in it is offered a conversation:\n{empty}"
    );
    support::press(&mut app, KeyCode::Esc);

    // And one being written is offered by what is in the box.
    support::type_text(&mut app, "typed, not yet kept");
    support::press_function(&mut app, 4);
    let typed = support::text_block(&support::render(&mut app, 76, 24)).to_string();
    assert!(
        typed.contains("New conversation about typed, not yet kept"),
        "a note being written is not offered by what it says:\n{typed}"
    );
}

/// Coming back to the notes from a conversation stands on its note, and
/// stays there once the page has read its file again.
///
/// The page opens with the caret in the first note, and reading again puts
/// the selection back on the note the caret is in -- so a note that was
/// only selected went back to the first the moment the watcher spoke.
///
/// Broken deliberately by standing on it with `focus` in
/// `put_the_notes_up`: after the re-read the page was on the first note.
#[test]
fn the_notes_come_back_on_the_note_a_conversation_is_about() {
    let scratch = tree(
        "return",
        "[[todo]]\nsaid = \"the first\"\n\n[[todo]]\nsaid = \"the second\"\n\n\
         [[todo]]\nsaid = \"the third\"\n",
    );
    let mut app = open(&scratch, 76, 24);
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Down);
    support::talk_about_what_is_here(&mut app);
    assert!(app.chat().is_some(), "no conversation about the third note");
    let talk = app.current_document_for_test().expect("the conversation");
    // The notes closed, so that coming back opens them again.
    support::press_control(&mut app, 't');
    app.close_current();
    app.go_to_document_for_test(talk);

    support::press_control(&mut app, 't');
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");
    app.handle(Event::Watched(obelus_watch::Changed { path: file }));
    support::lay_out(&mut app, 76, 24);
    let on = app
        .notes()
        .and_then(obelus_component::todo::TodoView::selected_note)
        .map(|note| note.said.clone());
    assert_eq!(
        on.as_deref(),
        Some("the third"),
        "not on the note the conversation is about"
    );
}

/// A conversation says how to get back to its note.
///
/// The key was added because the round trip had an outward leg and no
/// return. A return leg nothing says exists is the same gap one level up:
/// the list of conversations names the note it goes to, so the
/// conversation names the key that comes back.
#[test]
fn a_conversation_says_how_to_get_back_to_its_note() {
    let scratch = tree("way-back", "[[todo]]\nsaid = \"wire the counts tree up\"\n");
    let mut app = open(&scratch, 76, 24);
    support::talk_about_what_is_here(&mut app);

    let screen = support::text_block(&support::render(&mut app, 76, 24)).to_string();
    assert!(
        screen.contains("Note"),
        "the conversation does not say how to get back:\n{screen}"
    );
}

/// A tree of notes, already indented.
const NESTED: &str = r#"
[[todo]]
said = "the counts tree"
done = false
depth = 0

[[todo]]
said = "walk it once"
done = false
depth = 1

[[todo]]
said = "and cache the walk"
done = false
depth = 2

[[todo]]
said = "then draw it"
done = false
depth = 1

[[todo]]
said = "the settings page"
done = false
depth = 0
"#;

/// The depths of the notes as the file has them, after the view wrote back.
fn depths(scratch: &support::Scratch) -> Vec<u16> {
    obelus_todo::read(scratch.path())
        .notes()
        .expect("the notes")
        .notes
        .iter()
        .map(|note| note.depth)
        .collect()
}

/// What each note says, in the order the file has them.
fn titles(scratch: &support::Scratch) -> Vec<String> {
    obelus_todo::read(scratch.path())
        .notes()
        .expect("the notes")
        .notes
        .iter()
        .map(|note| note.title().to_string())
        .collect()
}

/// Tab takes a note one level in, and only one.
///
/// The first note has nothing above it to hang under, so it will not go in
/// at all; and a note cannot step past the one above it, however deep the
/// note happens to be that comes immediately before it on the page.
#[test]
fn tab_takes_a_note_one_level_in_and_no_further() {
    let scratch = tree("indent", NESTED);
    let mut app = open(&scratch, 76, 20);

    // The first note: nothing above it, so nothing happens.
    press(&mut app, KeyCode::Tab);
    assert_eq!(
        depths(&scratch),
        vec![0, 1, 2, 1, 0],
        "the first note moved"
    );

    // The last note, whose neighbour above is two levels deep: one level in
    // is one level, not two.
    for _ in 0..4 {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Tab);
    assert_eq!(depths(&scratch), vec![0, 1, 2, 1, 1]);
}

/// And what hangs under it comes with it, in or out.
///
/// Broken deliberately by shifting only the note the selection is on: the
/// child stayed where it was and became the child of whatever the note used
/// to hang under.
///
/// The two steps do not undo each other, and that is the right answer rather
/// than a fault in either: stepping "walk it once" out to the top puts "then
/// draw it" -- which was its sibling and is still a level deeper than it --
/// underneath it, so the second step has three notes to carry rather than
/// two. What hangs under a note is read off the list, and stepping out
/// changed the list.
#[test]
fn a_note_takes_what_hangs_under_it_in_and_out_with_it() {
    let scratch = tree("shift", NESTED);
    let mut app = open(&scratch, 76, 20);

    // Onto "walk it once", which has one note under it.
    press(&mut app, KeyCode::Down);
    app.handle(Event::Key(KeyEvent::new(
        KeyCode::BackTab,
        KeyModifiers::SHIFT,
    )));
    assert_eq!(
        depths(&scratch),
        vec![0, 0, 1, 1, 0],
        "the child stayed behind"
    );

    press(&mut app, KeyCode::Tab);
    assert_eq!(
        depths(&scratch),
        vec![0, 1, 2, 2, 0],
        "what hangs under it now did not come with it"
    );
}

/// Enter starts the next note after the whole of what hangs under this one.
///
/// At its depth, so it is the next thing at that level. Between a parent and
/// its children it would have been adopted without the reader asking.
#[test]
fn a_new_note_goes_after_the_children_and_not_among_them() {
    let scratch = tree("after", NESTED);
    let mut app = open(&scratch, 76, 20);

    // Onto "walk it once", which has "and cache the walk" under it.
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "a fresh one");
    press(&mut app, KeyCode::Esc);

    assert_eq!(
        titles(&scratch),
        vec![
            "the counts tree",
            "walk it once",
            "and cache the walk",
            "a fresh one",
            "then draw it",
            "the settings page",
        ]
    );
    assert_eq!(depths(&scratch), vec![0, 1, 2, 1, 1, 0]);
}

/// Moving one steps over the neighbour at its own level, children and all.
///
/// Broken deliberately by swapping single notes: the parent stepped over
/// its own first child and left the rest of them behind it.
#[test]
fn moving_a_note_steps_over_the_whole_of_its_neighbour() {
    let scratch = tree("move-subtree", NESTED);
    let mut app = open(&scratch, 76, 20);

    // "the counts tree" down past "the settings page": it takes three notes
    // with it, and there is one note at its level to step over.
    app.handle(alt(KeyCode::Down));
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        titles(&scratch),
        vec![
            "the settings page",
            "the counts tree",
            "walk it once",
            "and cache the walk",
            "then draw it",
        ]
    );
    assert_eq!(depths(&scratch), vec![0, 0, 1, 2, 1], "the shape changed");
}

/// The first of a parent's children has nobody above it at its own level.
#[test]
fn a_first_child_has_nowhere_up_to_go() {
    let scratch = tree("first-child", NESTED);
    let mut app = open(&scratch, 76, 20);

    press(&mut app, KeyCode::Down);
    app.handle(alt(KeyCode::Up));
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        titles(&scratch)[0],
        "the counts tree",
        "the child climbed out of its parent"
    );
}

/// Taking a note away takes what hangs under it.
///
/// The key means "take this note away", and a note and its children are one
/// thing on the screen. Left behind, they would hang under whatever was
/// above -- which is not on the screen at the moment the key is pressed.
#[test]
fn taking_a_note_away_takes_its_children() {
    let scratch = tree("drop-subtree", NESTED);
    let mut app = open(&scratch, 76, 20);

    press(&mut app, KeyCode::Down);
    app.handle(alt(KeyCode::Backspace));
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        titles(&scratch),
        vec!["the counts tree", "then draw it", "the settings page"]
    );
}

/// But emptying a note's text brings its children up rather than taking
/// them.
///
/// Two doors, because they are two different things being asked for. The key
/// says "take this note away"; emptying the text asks nothing about the
/// children at all -- the note goes because a note with nothing in it is not
/// a note.
#[test]
fn emptying_a_note_brings_its_children_up_a_level() {
    let scratch = tree("empty-parent", NESTED);
    let mut app = open(&scratch, 76, 20);

    // Onto "walk it once" and take every character of it out.
    press(&mut app, KeyCode::Down);
    app.handle(Event::Key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE)));
    for _ in 0.."walk it once".len() {
        press(&mut app, KeyCode::Backspace);
    }
    press(&mut app, KeyCode::Esc);

    assert_eq!(
        titles(&scratch),
        vec![
            "the counts tree",
            "and cache the walk",
            "then draw it",
            "the settings page",
        ]
    );
    assert_eq!(depths(&scratch), vec![0, 1, 1, 0]);
}

/// A step in or out is offered only where there is one to take.
///
/// What the card reads to decide whether to draw the key dim, so a key it
/// shows lit is a key that moves something. Asked of the view rather than
/// read off the cells: the card draws every key this page has and greys the
/// ones that would do nothing, so what is on screen says nothing about
/// which of them those are.
///
/// The four answers, on four notes of one list. Going in needs a note above
/// at this note's own depth or deeper -- a note already hard against its
/// parent has nothing between them to go under.
#[test]
fn a_step_is_offered_only_where_there_is_one() {
    let scratch = tree("steps", NESTED);
    let mut app = open(&scratch, 76, 24);
    let can = |app: &App, outwards: bool| app.notes().expect("the view").can_shift(outwards);
    let down = |app: &mut App, by: usize| {
        for _ in 0..by {
            press(app, KeyCode::Down);
        }
    };

    // "the counts tree": nothing above it to go under, and nothing to come
    // out of.
    assert!(!can(&app, false), "the first note was offered a step in");
    assert!(!can(&app, true), "a note at the top was offered a step out");

    // "walk it once", hard against the note it hangs under: there is nothing
    // between them for it to go under instead.
    down(&mut app, 1);
    assert!(
        !can(&app, false),
        "a note was offered a step it cannot take"
    );
    assert!(can(&app, true));

    // "then draw it", whose neighbour above is a level deeper: it can go
    // under that one, and it can come out.
    down(&mut app, 2);
    assert!(can(&app, false));
    assert!(can(&app, true));

    // "the settings page": in, but nowhere further out.
    down(&mut app, 1);
    assert!(can(&app, false));
    assert!(!can(&app, true), "a note at the top was offered a step out");
}

/// What hangs under a note folds away, and the arrow says it has.
///
/// The list is the reader's whole plan, and a plan is a tree: a note broken
/// into six is six rows of detail under one row of intent, and a reader
/// looking for what to do next is reading the intents. Folding is the key
/// that gives them that -- the same key and the same mark as a run of lines
/// in a file, a run of tool calls in a transcript and a commit's files in a
/// list, because it is the same act: one row standing in for several.
///
/// The caret needs nothing done to it, and this says so: what folds is
/// what hangs *under* the note it is in, so every row it could be on is a
/// row that is still there. Putting it back on the note afterwards looked
/// like care, and breaking it deliberately left this test green -- which
/// is what a claim nobody can break looks like.
///
/// Broken deliberately two ways. Leaving the hidden notes in `rebuild`
/// folds nothing. And having `toggle_fold` fold unconditionally rather
/// than toggling never brings them back.
#[test]
fn what_hangs_under_a_note_folds_away() {
    let scratch = tree("folding", NESTED);
    let mut app = open(&scratch, 76, 20);
    let showing = |app: &mut obelus_app::app::App, needle: &str| {
        support::render(app, 76, 20).contains(needle)
    };
    assert!(showing(&mut app, "walk it once"), "nothing to fold away");

    // The caret opens in the first note, which is the one the others hang
    // under and so the one the key acts on.
    assert!(
        app.offers(obelus_command::Command::Fold),
        "a note with two under it was not offered the key"
    );
    obelus_app::app::dispatch::dispatch(&mut app, obelus_command::Command::Fold);

    let dump = support::render(&mut app, 76, 20);
    assert!(
        dump.contains("the counts tree"),
        "the note itself went with what was under it:\n{dump}"
    );
    for gone in ["walk it once", "and cache the walk", "then draw it"] {
        assert!(!dump.contains(gone), "{gone:?} is still showing:\n{dump}");
    }
    // And the one that hangs under nothing is untouched.
    assert!(
        dump.contains("the settings page"),
        "a note at the top went with somebody else's children:\n{dump}"
    );
    // And the caret is still in the note it was in.
    assert_eq!(
        app.notes()
            .and_then(obelus_component::todo::TodoView::selected_note)
            .map(|note| note.said.as_str()),
        Some("the counts tree"),
        "the caret left the note the key was pressed on"
    );

    // The same key brings them back.
    obelus_app::app::dispatch::dispatch(&mut app, obelus_command::Command::Fold);
    assert!(
        showing(&mut app, "and cache the walk"),
        "the key that folded them would not unfold them"
    );
}

/// Walking down off a folded note lands on the next note that is showing.
///
/// Stepping by one note's index walked straight into what had just been
/// folded away: the caret was put in a note with no rows, nothing drew it,
/// and the reader's cursor was simply gone -- still there, still taking
/// keys, on a note they could not see.
///
/// The same rule a file's folds have, where the cursor comes out with the
/// lines because there is nowhere inside to stand. Asked in one place,
/// because every way the caret moves goes through `enter_note` and the
/// alternative is each of them remembering.
///
/// Broken deliberately by stepping to `at + 1` again: the caret goes into
/// "walk it once", which is not on the page, and `caret` answers `None`.
#[test]
fn walking_off_a_folded_note_lands_on_one_that_is_showing() {
    let scratch = tree("folding-walk", NESTED);
    let mut app = open(&scratch, 76, 20);
    let _ = support::render(&mut app, 76, 20);
    obelus_app::app::dispatch::dispatch(&mut app, obelus_command::Command::Fold);

    let on = |app: &obelus_app::app::App| {
        app.notes()
            .and_then(obelus_component::todo::TodoView::selected_note)
            .map(|note| note.said.clone())
    };
    assert_eq!(on(&app).as_deref(), Some("the counts tree"));

    support::press(&mut app, KeyCode::Down);
    assert_eq!(
        on(&app).as_deref(),
        Some("the settings page"),
        "down went into a note that is folded away"
    );
    // And there is a caret to see, which is the half the reader noticed:
    // the dump says where the terminal was told to put it.
    let dump = support::render(&mut app, 76, 20);
    assert!(
        !dump.contains("-- cursor --\nnone"),
        "the caret is nowhere on the page:\n{dump}"
    );

    // And back up again, over the same gap.
    support::press(&mut app, KeyCode::Up);
    assert_eq!(
        on(&app).as_deref(),
        Some("the counts tree"),
        "up went into a note that is folded away"
    );

    // Not only the arrows. Taking the last showing note away leaves the
    // caret at the last note there is, which is folded away -- so the one
    // place every way of moving it goes through has to know, rather than
    // each of them. Broken deliberately by dropping the `on_the_page` at
    // the top of `enter_note`: this reads "then draw it", a note that is
    // not on the page, and the caret goes out again.
    support::press(&mut app, KeyCode::Down);
    assert_eq!(on(&app).as_deref(), Some("the settings page"));
    app.handle(alt(KeyCode::Backspace));
    assert_eq!(
        on(&app).as_deref(),
        Some("the counts tree"),
        "the caret was left in a note that is folded away"
    );
    let dump = support::render(&mut app, 76, 20);
    assert!(
        !dump.contains("-- cursor --\nnone"),
        "the caret is nowhere on the page:\n{dump}"
    );
}

/// A note with nothing under it is not offered the key that folds.
///
/// The question is about the note and is answered without doing the work,
/// which is what a requirement has to be -- and a key offered on every note
/// is a key that does nothing on most of them.
///
/// Broken deliberately by having `can_fold` answer from the caret alone
/// rather than from what is under it: the key comes live on every note.
///
/// That `AFoldHere` asks the notes at all is the other test's to hold up
/// -- taking the arm out leaves the question with the file behind the
/// notes, which offers no fold at the cursor either, so this one stays
/// green while the key stops working entirely.
#[test]
fn a_note_with_nothing_under_it_does_not_offer_the_key() {
    let scratch = tree("folding-none", NESTED);
    let mut app = open(&scratch, 76, 20);
    let _ = support::render(&mut app, 76, 20);

    // Down to "and cache the walk", which is the deepest and has nothing
    // under it. By the keys, because that is how a reader gets there.
    for _ in 0..2 {
        support::press(&mut app, KeyCode::Down);
    }
    assert_eq!(
        app.notes()
            .and_then(obelus_component::todo::TodoView::selected_note)
            .map(|note| note.said.as_str()),
        Some("and cache the walk"),
        "the caret is not on the note this is about"
    );
    assert!(
        !app.offers(obelus_command::Command::Fold),
        "a note with nothing under it was offered the key"
    );
    // And the key does nothing rather than folding the note above it.
    obelus_app::app::dispatch::dispatch(&mut app, obelus_command::Command::Fold);
    let dump = support::render(&mut app, 76, 20);
    assert!(
        dump.contains("walk it once"),
        "it folded a note the caret was not on:\n{dump}"
    );
}

/// A note that hangs under another starts further in, box and all.
///
/// Broken deliberately by indenting the words and leaving the box in a
/// column down the edge: the page read as one flat list of boxes with ragged
/// words beside it, which says nothing about what is under what.
#[test]
fn a_nested_note_is_drawn_further_in_than_the_one_it_hangs_under() {
    let scratch = tree("indented", NESTED);
    let mut app = open(&scratch, 76, 20);

    let dump = support::render(&mut app, 76, 20);
    let rows: Vec<&str> = support::text_block(&dump).lines().collect();
    let at = |needle: &str| {
        rows.iter()
            .find(|row| row.contains(needle))
            .unwrap_or_else(|| panic!("no {needle:?}:\n{dump}"))
    };
    // The row, less its first cell -- which is the mark beside the note
    // the keys are on. That column is outside the list at every depth and
    // is not indentation, whatever it happens to be drawn with.
    let listed = |needle: &str| {
        let row = at(needle);
        let (_, said) = row.split_once('|').expect("the row number");
        let after_the_mark = said
            .char_indices()
            .nth(1)
            .map_or(said.len(), |(index, _)| index);
        &said[after_the_mark..]
    };
    // Where the words start, counted in cells from the row's own left
    // edge. Measured to the words rather than to the first ink on the row,
    // because what is in front of them is not the same on every row: a note
    // with something under it wears an arrow a column ahead of its box, and
    // one without wears nothing there. The words are what has to line up.
    let starts = |needle: &str| {
        let said = listed(needle);
        let at = said.find(needle).expect("the words on their own row");
        obelus_text::text_width(&said[..at])
    };

    let top = starts("the counts tree");
    assert_eq!(
        starts("walk it once"),
        top + 2,
        "one level is not two cells"
    );
    assert_eq!(starts("and cache the walk"), top + 4);
    assert_eq!(starts("then draw it"), top + 2);
    assert_eq!(starts("the settings page"), top, "a top note was indented");

    // And the box with them: the mark is the note's own, not a column down
    // the edge.
    let boxes = |needle: &str| {
        let said = listed(needle);
        let at = said.find([obelus_ui::tick(false), obelus_ui::tick(true)])?;
        Some(obelus_text::text_width(&said[..at]))
    };
    // Two cells in from the top note's box, and two cells short of its own
    // words: the box sits between the arrow and what the note says.
    assert_eq!(boxes("walk it once"), Some(starts("walk it once") - 2));
}

/// A deep note's words are wrapped to fit where they are drawn.
///
/// The room one level of nesting takes comes off the column every note wraps
/// in, and off every note's rather than off its own: one width is what the
/// rows, the caret and the wrapping all read, and three widths for three
/// depths would be three answers to disagree over. What it buys is this -- a
/// note laid out at the full width and drawn two cells in would have those
/// two cells cut off the end of every row of it.
///
/// Broken deliberately by wrapping at the full width anyway: the indented
/// note's rows ran past the edge and came back with their ends missing.
#[test]
fn a_deep_notes_words_are_wrapped_to_fit_where_they_are_drawn() {
    // Unbroken runs rather than sentences: they wrap hard against the edge,
    // every row exactly as wide as the column, which is where the cells an
    // indent takes are the difference between fitting and not. And two
    // different letters, or a row of the one note would be found on screen
    // in a row of the other and the test would prove nothing.
    let (top, under) = ("a".repeat(150), "b".repeat(150));
    let scratch = tree(
        "one-column",
        &format!(
            "[[todo]]\nsaid = \"{top}\"\ndone = false\ndepth = 0\n\n\
             [[todo]]\nsaid = \"{under}\"\ndone = false\ndepth = 1\n"
        ),
    );
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(scratch.path().to_path_buf());
    support::lay_out(&mut app, 56, 20);
    dispatch::dispatch(&mut app, Command::TodoOpen);

    let dump = support::render(&mut app, 56, 20);
    let said: Vec<String> = app
        .notes()
        .expect("the view")
        .rows()
        .iter()
        .map(|row| row.said.clone())
        .collect();
    assert!(said.len() >= 4, "the notes did not wrap:\n{dump}");

    // Every row the view laid out is on the screen whole. A row laid out
    // wider than where it is drawn comes back with its end cut off.
    let screen = support::text_block(&dump);
    for row in &said {
        assert!(
            screen.contains(row.trim_end()),
            "{row:?} was cut off at the edge:\n{dump}"
        );
    }

    // And both notes broke into rows of one width, which is the other half
    // of it: the indented one is not wrapped tighter than the note above.
    //
    // By the widest row of each rather than by every row being the same
    // width, which held only while the letters happened to divide evenly
    // into the column: the last row of a note is whatever is left over and
    // says nothing about where the note wraps.
    let widest = |letter: char| {
        said.iter()
            .filter(|row| row.starts_with(letter))
            .map(|row| row.chars().count())
            .max()
            .unwrap_or_else(|| panic!("no rows of {letter:?}:\n{dump}"))
    };
    assert_eq!(
        widest('a'),
        widest('b'),
        "the notes wrapped in different columns:\n{dump}"
    );
}

/// A note started and not yet typed into can still be put under the one
/// above it.
///
/// Starting one and stepping it in is the order a reader does it in: they
/// press enter, see where it landed, and move it. The step went through the
/// door that switches to another note, and that door puts away whatever was
/// being written -- which for a note nobody has typed into yet means taking
/// it away, because a note that says nothing is not a note. So the key
/// looked as though it did nothing, and had in fact dropped the note.
#[test]
fn a_new_note_can_be_stepped_in_before_it_says_anything() {
    let scratch = tree("new-then-tab", NESTED);
    let mut app = open(&scratch, 76, 20);

    // Onto "the settings page", the last note, and start another under it.
    for _ in 0..4 {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "and its keys");
    press(&mut app, KeyCode::Esc);

    assert_eq!(
        titles(&scratch),
        vec![
            "the counts tree",
            "walk it once",
            "and cache the walk",
            "then draw it",
            "the settings page",
            "and its keys",
        ]
    );
    assert_eq!(depths(&scratch), vec![0, 1, 2, 1, 0, 1]);
}

/// What the view writes is already a depth the file can be read back at.
///
/// A note the reader is writing that somebody else deletes is kept, at the
/// end of the list -- and the note it used to hang under is not there any
/// more, so the depth it was written down with may be deeper than the end
/// can carry. Written that way it comes back a level shallower the next time
/// the file is read, which is the note moving on its own between one open
/// and the next.
#[test]
fn a_note_that_outlives_its_parent_is_written_at_a_depth_it_reads_back_at() {
    let scratch = tree("outlives", NESTED);
    let mut app = open(&scratch, 76, 20);

    // Into "and cache the walk", two levels in, and put a hand on it.
    for _ in 0..2 {
        press(&mut app, KeyCode::Down);
    }
    support::type_text(&mut app, "!");

    // Somebody else rewrites the file without it, and with nothing it could
    // hang under.
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");
    std::fs::write(
        &file,
        "[[todo]]\nsaid = \"only this\"\ndone = false\ndepth = 0\n",
    )
    .expect("the notes");
    app.handle(Event::Watched(obelus_watch::Changed { path: file.clone() }));
    press(&mut app, KeyCode::Esc);

    let raw = std::fs::read_to_string(&file).expect("the notes");
    let written: Vec<u16> = raw
        .lines()
        .filter_map(|line| line.strip_prefix("depth = "))
        .filter_map(|depth| depth.parse().ok())
        .collect();
    assert_eq!(
        written,
        depths(&scratch),
        "what was written is not what reading it gives back:\n{raw}"
    );
    assert_eq!(written, vec![0, 1]);
}

/// The notes are laid out against the room they have now.
///
/// Read off the frame being drawn rather than the one before it. The width
/// was taken from what the last frame had and only then replaced, so every
/// frame that changed the geometry -- the view opening, a terminal resized,
/// a region growing as something over it closes -- laid the notes out at a
/// width they no longer had, and the next redraw put it right. A reader saw
/// their words go and come back.
#[test]
fn the_notes_are_wrapped_to_the_width_of_the_frame_being_drawn() {
    let long = "a note long enough that where it wraps says which width it was laid out at";
    let scratch = tree(
        "width-now",
        &format!("[[todo]]\nsaid = \"{long}\"\ndone = false\n"),
    );
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(scratch.path().to_path_buf());
    support::lay_out(&mut app, 100, 18);
    dispatch::dispatch(&mut app, Command::TodoOpen);
    support::lay_out(&mut app, 100, 18);
    let wide = app.notes().expect("the view").rows().len();

    // Narrower, and the very first frame at the new width: the same note
    // takes more rows, and taking the old width's number is the bug.
    let dump = support::render(&mut app, 40, 18);
    let narrow = app.notes().expect("the view").rows().len();
    assert!(
        narrow > wide,
        "the first frame at the new width used the old one: {wide} rows wide, {narrow} narrow\n{dump}"
    );
}

/// A word an input method has begun takes what is held in a note's box,
/// which is a composer like the message box and goes the same way.
///
/// Broken deliberately by taking the notes' arm out of `App::writing_into`:
/// the spelling goes elsewhere, and the note keeps its words.
#[test]
fn a_word_begun_in_a_note_takes_what_is_held() {
    let scratch = tree(
        "spelling",
        "[[todo]]\nsaid = \"first note\"\ndone = false\n",
    );
    let mut app = open(&scratch, 76, 18);
    press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "held words");
    app.handle(Event::Key(KeyEvent::new(
        KeyCode::Home,
        KeyModifiers::SHIFT,
    )));
    fn writing(app: &App) -> Option<&obelus_component::composer::Composer> {
        app.notes().and_then(|notes| notes.writing())
    }
    assert_eq!(
        writing(&app).and_then(|held| held.selected()).as_deref(),
        Some("held words")
    );

    app.handle(Event::Spelling("n".to_string(), None));
    assert_eq!(
        writing(&app).map(|written| written.text()).as_deref(),
        Some("n"),
        "beginning a word left what was held in the note"
    );
}

/// What is being spelled in a note's box is underlined there.
///
/// Broken deliberately by taking `.spelling(row.spelled.clone())` off the
/// note's rows in `ui::todo`: nothing is underlined.
#[test]
fn what_is_being_spelled_in_a_note_is_underlined() {
    let scratch = tree(
        "spelling-line",
        "[[todo]]\nsaid = \"first note\"\ndone = false\n",
    );
    let mut app = open(&scratch, 76, 18);
    press(&mut app, KeyCode::Enter);
    app.handle(Event::Key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE)));
    support::type_text(&mut app, " qq");
    app.handle(Event::Spelling("xyz".to_string(), None));
    let cells = support::cells_of(&mut app, 76, 18);
    let at = support::find(&cells, "qqxyz");
    assert_eq!(
        support::underlined(&cells, at, 5),
        [false, false, true, true, true]
    );
}

/// What was pasted stays on the page when the file is read again.
///
/// The notes file is watched while the page is open, so anything that
/// writes it -- another Obelus, the reader's own editor, Obelus itself --
/// comes back as a reread. A reread keeps the box the reader is typing in,
/// and a note the caret is in is laid out from that box; rebuilding the
/// rows before the box was put back laid it out from the file instead, and
/// the pasted words went off the page until the next thing rebuilt it.
///
/// Broken deliberately by putting `self.writing = writing` after the
/// `rebuild` in `TodoView::reread` again: the row goes back to the file's
/// words and this goes red.
#[test]
fn what_was_pasted_stays_on_the_page_when_the_file_is_read_again() {
    let scratch = tree(
        "pasted-stays",
        "[[todo]]\nsaid = \"first note\"\ndone = false\n",
    );
    let mut app = open(&scratch, 76, 18);
    press(&mut app, KeyCode::Enter);
    app.handle(Event::Paste("the words the reader pasted".to_string()));

    // Somebody else writes the file, and Obelus takes it again.
    let path = obelus_todo::path(scratch.path()).expect("a tree that is there");
    let written = std::fs::read_to_string(&path).expect("the notes");
    std::fs::write(
        &path,
        format!("{written}\n[[todo]]\nsaid = \"theirs\"\ndone = false\n"),
    )
    .expect("the notes");
    app.handle(Event::Watched(obelus_watch::Changed { path }));

    let dump = support::render(&mut app, 76, 18);
    assert!(
        support::text_block(&dump).contains("the words the reader pasted"),
        "reading the file again took what was pasted off the page:\n{dump}"
    );
}

/// A paste does not write the notes file over somebody else's change.
///
/// Obelus writes the file whole, from what it holds, so every save is a
/// save over whatever else has been written since -- which is why the page
/// hears about the file while it is open. A paste that saved wrote the
/// whole file on a keystroke, before the reader could have heard anything,
/// and wrote a note that did not even have the paste in it yet: the box is
/// not the note until the reader leaves it.
///
/// Broken deliberately by saving in `paste_into_notes` again: the other
/// writer's note goes and this goes red.
#[test]
fn a_paste_does_not_write_the_notes_file_over_somebody_elses_change() {
    let scratch = tree(
        "half-made",
        "[[todo]]\nsaid = \"first note\"\ndone = false\n",
    );
    let mut app = open(&scratch, 76, 18);
    let path = obelus_todo::path(scratch.path()).expect("a tree that is there");
    press(&mut app, KeyCode::Enter);

    // Another writer, and Obelus has not heard about it yet.
    let written = std::fs::read_to_string(&path).expect("the notes");
    std::fs::write(
        &path,
        format!("{written}\n[[todo]]\nsaid = \"theirs\"\ndone = false\n"),
    )
    .expect("the notes");

    app.handle(Event::Paste("the words the reader pasted".to_string()));
    let written = std::fs::read_to_string(&path).expect("the notes");
    assert!(
        written.contains("theirs"),
        "the paste wrote the file over the other writer's note: {written}"
    );

    // And leaving does write the paste down.
    press(&mut app, KeyCode::Esc);
    let written = std::fs::read_to_string(&path).expect("the notes");
    assert!(
        written.contains("the words the reader pasted"),
        "leaving did not write the pasted words down: {written}"
    );
}

/// Starting a note does not put a blank one in the file.
///
/// Enter keeps the note being typed and starts an empty one. The keep is
/// typing, written down when the reader leaves; the empty note is not a
/// note at all, and it was reaching the file on the keystroke -- where an
/// agent asking for the list found a blank entry. `alt+t` starts one the
/// same way and has never saved.
///
/// Broken deliberately by saying `TodoOutcome::Changed` for bare enter
/// again: the blank note reaches the file and this goes red.
#[test]
fn starting_a_note_does_not_put_a_blank_one_in_the_file() {
    let scratch = tree("blank", "[[todo]]\nsaid = \"first note\"\ndone = false\n");
    let mut app = open(&scratch, 76, 18);
    let path = obelus_todo::path(scratch.path()).expect("a tree that is there");
    press(&mut app, KeyCode::Enter);

    let written = std::fs::read_to_string(&path).expect("the notes");
    assert!(
        !written.contains("said = \"\""),
        "a note with nothing in it was written down: {written}"
    );

    // And what was being typed is not lost by not saving here: it reaches
    // the file when the reader leaves, along with the note they went on to.
    press(&mut app, KeyCode::Char('a'));
    press(&mut app, KeyCode::Char('b'));
    press(&mut app, KeyCode::Esc);
    let written = std::fs::read_to_string(&path).expect("the notes");
    assert!(
        written.contains("first note") && written.contains("ab"),
        "leaving did not write both notes down: {written}"
    );
}

/// What Obelus writes down is what the reader has on the page.
///
/// The words are in the box until the reader leaves the note, so every
/// save that asked the view for its notes wrote the note as it *stood* --
/// without them. Anything that saves while a note is open therefore wrote
/// the file a keystroke behind the page, and another Obelus or an agent
/// reading it at that moment was handed the older words.
///
/// Broken deliberately by asking for `todo().clone()` instead of
/// `as_written()` in the `Changed` arm: the words are not in the file and
/// this goes red.
#[test]
fn what_is_written_down_is_what_the_reader_has_on_the_page() {
    let scratch = tree(
        "as-written",
        "[[todo]]\nsaid = \"first note\"\ndone = false\n",
    );
    let mut app = open(&scratch, 76, 18);
    let path = obelus_todo::path(scratch.path()).expect("a tree that is there");

    // A second note, typed into, and then a key that saves: tab, which
    // puts it one level in under the first.
    press(&mut app, KeyCode::Enter);
    for letter in "under it".chars() {
        press(&mut app, KeyCode::Char(letter));
    }
    press(&mut app, KeyCode::Tab);

    let written = std::fs::read_to_string(&path).expect("the notes");
    assert!(
        written.contains("under it"),
        "the save wrote the note without what was being typed into it: {written}"
    );
}

/// A note that says nothing is not written down.
///
/// The page has to have somewhere to type before there is anything to
/// type, so a note with no words in it is a real row -- the one just
/// started, and the one whose words the reader has just taken away. It is
/// nothing at all in a file: an agent asking for the list would be handed
/// a blank entry, and a reader coming back would find a note that says
/// nothing about anything.
///
/// Broken deliberately by writing every note in `Todo::to_toml` again: the
/// blank one reaches the file and this goes red.
#[test]
fn a_note_that_says_nothing_is_not_written_down() {
    let _turn = support::clipboard_turn();
    obelus_clipboard::use_provider_for_test(obelus_clipboard::Provider::Kept);

    let scratch = tree(
        "says-nothing",
        "[[todo]]\nsaid = \"first note\"\ndone = false\n",
    );
    let mut app = open(&scratch, 76, 18);
    let path = obelus_todo::path(scratch.path()).expect("a tree that is there");

    // All of it out of the note, which leaves the row with nothing in it
    // and saves -- a cut is a change to the page.
    support::press_control_key(&mut app, KeyCode::Char('a'));
    support::press_control_key(&mut app, KeyCode::Char('x'));

    let written = std::fs::read_to_string(&path).expect("the notes");
    assert!(
        !written.contains("said = \"\""),
        "a note with nothing in it was written down: {written}"
    );
}

/// A note being typed into stays where the reader has it when the file is
/// read again.
///
/// A note that says nothing is not in anybody's file, because Obelus does
/// not write one -- so its absence from a reread is not somebody having
/// taken it away. Treated as a deletion it was put back at the end, and a
/// note just started walked to the bottom of the list the moment anything
/// else wrote the file.
///
/// Broken deliberately by taking the empty-note arm out of
/// `TodoView::reread`: the note lands last and this goes red.
#[test]
fn a_note_being_started_stays_where_it_is_when_the_file_is_read_again() {
    let scratch = tree("stays-put", THREE);
    let mut app = open(&scratch, 76, 18);
    let path = obelus_todo::path(scratch.path()).expect("a tree that is there");

    // Started on the first of three, so it is the second row.
    press(&mut app, KeyCode::Enter);
    // Somebody else writes the file, and Obelus takes it again.
    let written = std::fs::read_to_string(&path).expect("the notes");
    std::fs::write(
        &path,
        format!("{written}\n[[todo]]\nsaid = \"theirs\"\ndone = false\n"),
    )
    .expect("the notes");
    app.handle(Event::Watched(obelus_watch::Changed { path }));

    for letter in "mine".chars() {
        press(&mut app, KeyCode::Char(letter));
    }
    let rows: Vec<&str> = app
        .notes()
        .expect("the view")
        .rows()
        .iter()
        .map(|row| row.said.as_str())
        .collect();
    assert_eq!(
        rows.first().copied(),
        Some("wire the counts tree up to the search")
    );
    // Two along: a note has a blank above it, and that blank is a row.
    assert_eq!(
        rows.get(2).copied(),
        Some("mine"),
        "reading the file again moved the note being started: {rows:?}"
    );
}

/// The note the keys are on is marked down its edge, not by its ground.
///
/// Every other list in Obelus says "the keys are here" with a background,
/// and this is the one list whose rows the reader also selects text
/// *inside*. Two grounds on the same cells is the reader unable to see
/// where what they are holding begins or ends, which is the only thing a
/// selection has to say. So the mark is a stroke in the column outside the
/// words, beside every row of the note -- a note is one thing on this page,
/// and a mark on one row of it would claim the reader was holding a line.
///
/// In the selection's own colour, because the page has one idea of what is
/// picked out: a mark beside the words and a ground under them cannot be
/// taken for each other, and a third colour would be a third thing to
/// learn. Read off the cell's ink, which is what a window draws the
/// mark's stroke in: the mark was once the page's colour masking half a
/// ground of the selection's, and a window took that ground for something
/// the reader was holding.
///
/// Broken deliberately by filling the row with `selected_row_background`
/// again, or by marking only `at == window.focus()`: the first leaves a
/// ground for the selection to argue with, the second leaves the note's
/// other lines unmarked.
#[test]
fn the_note_the_keys_are_on_is_marked_down_its_edge() {
    let _turn = support::clipboard_turn();
    obelus_clipboard::use_provider_for_test(obelus_clipboard::Provider::Kept);

    let scratch = tree("edge", THREE);
    let mut app = open(&scratch, 60, 14);
    // Onto the note of several lines, with a run of it held: both marks
    // are on the page at once, which is where they used to collide.
    press(&mut app, KeyCode::Down);
    support::press_control_key(&mut app, KeyCode::Char('a'));
    let dump = support::render(&mut app, 60, 14);

    // Nothing in the list wears the ground a selected row wears, so the
    // one coloured ground among the notes is what the reader is holding.
    //
    // The *list*, and not the whole page: the foot draws each key in a cap,
    // and a cap's ground is the same colour as a selected row in the themes
    // Obelus ships. Under a rule and among keys it is not something the
    // selection argues with.
    let ground = support::spelled(app.theme().selected_row_background);
    let letters: Vec<char> = support::legend_block(&dump)
        .lines()
        .filter(|entry| entry.contains(&format!("bg={ground}")))
        .filter_map(|entry| entry.chars().next())
        .collect();
    let styles: Vec<&str> = support::style_block(&dump).lines().collect();
    let list = &styles[..styles.len().saturating_sub(3)];
    assert!(
        !list
            .iter()
            .any(|row| row.chars().any(|cell| letters.contains(&cell))),
        "the list is drawing a ground the selection has to argue with:\n{dump}"
    );
    let held = support::spelled(app.theme().selection_background);
    assert!(
        support::legend_block(&dump).contains(&format!("bg={held}")),
        "nothing on the page is marked as held:\n{dump}"
    );

    // And the mark runs down the edge of the whole note -- its three lines
    // and the place it points at -- and beside no row of any other. Read
    // off the edge column of every row, against the text beside it.
    let words: Vec<&str> = support::text_block(&dump).lines().collect();
    let edges: Vec<&str> = support::style_block(&dump).lines().collect();
    let marked: Vec<&str> = edges
        .iter()
        .zip(&words)
        .filter(|(style, _)| {
            style
                .split_once('|')
                .and_then(|(_, cells)| cells.chars().next())
                .is_some_and(|letter| {
                    support::legend_of(&dump, letter).contains(&format!(" fg={held} "))
                })
        })
        .map(|(_, row)| *row)
        .collect();
    let beside = |what: &str| marked.iter().any(|row| row.contains(what));
    assert!(
        beside("this cache does not notice a theme")
            && beside("rows caches")
            && beside("changes the colours")
            && beside("sample.rs:2"),
        "the mark is not down the edge of the whole note the keys are on:\n{dump}"
    );
    assert_eq!(
        marked.len(),
        4,
        "the mark is beside rows that are not the note the keys are on:\n{dump}"
    );
}

/// An arrow with nowhere to go still lets go of what was held.
///
/// A motion drops the anchor before it moves, so a key that could not move
/// the caret -- left at the start of a note, right at its end -- has
/// already let go by the time it answers "nothing happened". The view read
/// that answer as "not my key" and did not draw itself again, so the run
/// stayed coloured on a note that was no longer holding it, until the next
/// thing rebuilt the page.
///
/// Broken deliberately by answering `self.move_to(..)` alone in
/// `Holding::handle_key`: the run stays on the page and this goes red.
#[test]
fn an_arrow_with_nowhere_to_go_still_lets_go_of_what_is_held() {
    let scratch = tree("let-go", THREE);
    let mut app = open(&scratch, 60, 14);
    let holding = |app: &App| {
        app.notes()
            .expect("the view")
            .rows()
            .iter()
            .any(|row| row.held.is_some())
    };

    // Held back to the very start of the note, and then left again.
    press(&mut app, KeyCode::Right);
    support::press_shift(&mut app, KeyCode::Left);
    assert!(holding(&app), "shift+left took hold of nothing");
    press(&mut app, KeyCode::Left);
    assert!(
        !holding(&app),
        "left at the start of a note left the run coloured:\n{}",
        support::render(&mut app, 60, 14)
    );

    // And the whole of it held, caret at its end, and then right again.
    support::press_control_key(&mut app, KeyCode::Char('a'));
    assert!(holding(&app), "the whole note was not taken hold of");
    press(&mut app, KeyCode::Right);
    assert!(
        !holding(&app),
        "right at the end of a note left the run coloured:\n{}",
        support::render(&mut app, 60, 14)
    );
}

/// Up and down let go before they leave the note.
///
/// They are how a reader walks the list, so a press made with something
/// held used to do two things at once -- drop the selection and land on
/// another note -- and only the second was visible. Letting go is what the
/// key was asked for; leaving is what the next press is for.
///
/// Broken deliberately by answering `move_to` alone in `Composer::up` and
/// `Composer::down`, or by following the caret without rebuilding: the
/// first press lands on the next note, or leaves the run coloured.
#[test]
fn down_lets_go_of_what_is_held_before_it_leaves_the_note() {
    let scratch = tree("let-go-down", THREE);
    let mut app = open(&scratch, 60, 14);
    let held = |app: &App| {
        app.notes()
            .expect("the view")
            .rows()
            .iter()
            .any(|row| row.held.is_some())
    };
    let on = |app: &App| app.notes().expect("the view").window().focus();

    support::press_shift(&mut app, KeyCode::Right);
    support::press_shift(&mut app, KeyCode::Right);
    assert!(held(&app), "shift+right took hold of nothing");

    // The first press lets go, and stays.
    press(&mut app, KeyCode::Down);
    assert!(
        !held(&app),
        "the run is still coloured on a note the box has let go of:\n{}",
        support::render(&mut app, 60, 14)
    );
    assert_eq!(on(&app), 0, "the first press left the note as well");

    // The second walks the list, the way it always has -- over the blank
    // between the two notes, which is nowhere to stand.
    press(&mut app, KeyCode::Down);
    assert_eq!(
        on(&app),
        2,
        "the second press did not step to the next note"
    );
}

/// Typing is written down once the reader stops, not on every key.
///
/// Every other way the notes change is one act and is written the moment it
/// happens. Typing is not one act, and it used to be written when the
/// reader left the page -- there is no leaving a document, so the pause is
/// the moment instead.
#[test]
fn typing_is_written_down_once_the_reader_stops() {
    let scratch = tree("settles", THREE);
    let mut app = open(&scratch, 76, 18);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    support::type_text(&mut app, "!!");
    let at_once = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        !at_once.contains("!!wire the counts"),
        "every keystroke wrote the file:\n{at_once}"
    );

    app.handle(Event::NotesSettled);
    let after = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        after.contains("!!wire the counts"),
        "the pause did not write the notes:\n{after}"
    );
}

/// And the pause is the notes' own, not the animation's.
///
/// It used to be `Event::Tick` that came back for them, which meant the
/// notes were written down only where there was something to animate:
/// `Ticker::start` answered `None` over a network, so a reader on ssh typed
/// a note and nothing wrote it until they walked out of it. Both halves
/// here -- the tick does not write them, and the notes do not keep the
/// animation awake -- because either one alone passes with the other
/// broken.
#[test]
fn the_notes_do_not_wait_on_the_animation() {
    let scratch = tree("unticked", THREE);
    let mut app = open(&scratch, 76, 18);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    support::type_text(&mut app, "%%");

    // The tick is not what comes back for them, so however many arrive the
    // words stay off the disk until the notes' own clock does.
    app.handle(Event::Tick);
    let ticked = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        !ticked.contains("%%wire the counts"),
        "the animation's clock is still writing the notes:\n{ticked}"
    );

    // And nothing is being woken twelve times a second to ask. Asked after
    // a frame, because that is where the question is answered.
    support::lay_out(&mut app, 76, 18);
    assert!(
        !app.is_waking(),
        "the notes are still keeping the animation awake"
    );

    app.handle(Event::NotesSettled);
    let after = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        after.contains("%%wire the counts"),
        "the notes' own pause did not write them:\n{after}"
    );
}

/// And it arrives on its own, from the loop's channel.
///
/// The two tests above hand `Event::NotesSettled` over by name, which says
/// what Obelus does with one and nothing about whether one ever comes. This
/// is the half that was broken: a pause that is never started is a note
/// that is never written.
#[test]
fn the_pause_comes_back_by_itself() {
    let scratch = tree("arrives", THREE);
    let mut app = open(&scratch, 76, 18);
    let (sender, events) = obelus_app::event::channel();
    app.events_for_test(sender);

    support::type_text(&mut app, "&&");

    assert!(
        support::waited_for(&events, |event| matches!(event, Event::NotesSettled)),
        "nothing came back to write the notes down"
    );
}

/// And closing the document writes what the pause has not yet.
///
/// A second between typing and `ctrl+w` is the one moment the pause has not
/// come. A note lives nowhere but the file.
#[test]
fn closing_the_notes_writes_what_was_typed() {
    let scratch = tree("closes", THREE);
    let mut app = open(&scratch, 76, 18);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    support::type_text(&mut app, "??");
    dispatch::dispatch(&mut app, Command::DocumentClose);

    assert!(app.notes().is_none(), "the notes did not close");
    let written = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        written.contains("??wire the counts"),
        "closing lost what was typed:\n{written}"
    );
}

/// And so does leaving Obelus, for the same reason and without asking.
///
/// An unwritten buffer is a decision -- the reader's change, or the file on
/// disk -- and there is no such decision here.
#[test]
fn leaving_obelus_writes_what_was_typed() {
    let scratch = tree("leaves", THREE);
    let mut app = open(&scratch, 76, 18);
    let file = obelus_todo::path(scratch.path()).expect("a tree that is there");

    support::type_text(&mut app, "~~");
    app.request_quit();

    let written = std::fs::read_to_string(&file).expect("the notes");
    assert!(
        written.contains("~~wire the counts"),
        "leaving lost what was typed:\n{written}"
    );
}

/// The status row says which document this is, and how much is left in it.
///
/// A conversation carries no name on this row -- its identity is a header
/// inside the region -- and the notes cannot do that: there is one of them
/// and a header would be a row of the reader's screen spent on a constant.
/// So the mark goes where a file's path goes, which is what tells it from a
/// file at a glance, and the one number about it that changes goes where a
/// file's cursor position goes.
#[test]
fn the_status_row_says_it_is_the_notes_and_what_is_left() {
    let scratch = tree("status", THREE);
    let mut app = open(&scratch, 76, 18);
    let dump = support::render(&mut app, 76, 18);
    let rows = support::text_block(&dump);
    let status = rows.lines().last().unwrap_or_default();

    assert!(
        status.contains("Notes"),
        "the row does not say which document this is:\n{dump}"
    );
    assert!(
        status.contains("to come back to"),
        "the row does not say how much is left:\n{dump}"
    );
}

/// A note an agent writes while the reader is talking to it is not put back.
///
/// The notes are a document, and a document can be open without being the
/// one on screen. An agent writes notes at exactly that moment: the reader
/// is in the conversation, so the notes are one of the other documents.
///
/// A note lives nowhere but the file, and the page writes the whole file
/// from the copy it holds -- on the reader's next keystroke in it, on its
/// being closed, on Obelus leaving. So a page that never heard about the
/// write held the file as it was before, and put it back. The agent ticked
/// a note off, said so, and was telling the truth; by the time the reader
/// went to look, Obelus had undone it.
///
/// Obelus watches the file and re-reads it when anybody writes it, its own
/// writes included, and that was not the half that was broken: the
/// re-reading asked for "the notes" and got the notes *on screen*, so with
/// the conversation in front it returned at once. The watch was alive and
/// its answer was to do nothing.
///
/// Going back to the notes is what makes this bite rather than a second
/// reading saving it: asking for them again goes back to the page as the
/// reader left it, on purpose, because reading the file again would lose
/// their place in the list.
///
/// Broken deliberately by re-reading only the page on screen, which is what
/// it did: the file is written correctly and then put back the way it was.
#[test]
fn a_note_an_agent_writes_behind_the_conversation_is_not_put_back() {
    let scratch = support::Scratch::new("todo-agent-behind");
    support::make_room_for_notes(scratch.path());
    std::fs::write(
        obelus_todo::path(scratch.path()).expect("a tree that is there"),
        "[[todo]]\nid = \"0123456W\"\nsaid = \"a note\"\ndone = false\ndepth = 0\n",
    )
    .expect("the notes");

    // A file open, the notes opened over it, and then the file in front
    // again -- which is the shape a reader talking to an agent is in.
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    dispatch::dispatch(&mut app, Command::TodoOpen);
    let _ = support::render(&mut app, 76, 18);
    dispatch::dispatch(&mut app, Command::DocumentList);
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Enter);
    let _ = support::render(&mut app, 76, 18);
    assert!(
        app.notes().is_none(),
        "the notes are still the page on screen, so this proves nothing"
    );

    // And the agent ticks the note off, the way its tools do.
    let id = obelus_todo::NoteId::read("0123456W").expect("a name");
    let (answer, mut said) = futures::channel::oneshot::channel();
    app.handle(obelus_app::event::Event::Tools(obelus_mcp::Asked {
        root: app.working_directory().to_path_buf(),
        wanted: obelus_mcp::Wanted::Notes(obelus_todo::Doing::Finish(id)),
        answer,
    }));
    assert_eq!(
        said.try_recv().ok().flatten().as_deref(),
        Some("ticked off"),
        "the tool did not tick it off"
    );
    assert!(
        obelus_todo::read(scratch.path())
            .notes()
            .expect("the notes")
            .notes[0]
            .done,
        "the file does not say the note is done"
    );

    // Then the reader goes back to their notes -- which goes back to the
    // page, not to the file -- and it is written down, the way closing it
    // and leaving Obelus both write it down.
    dispatch::dispatch(&mut app, Command::TodoOpen);
    let _ = support::render(&mut app, 76, 18);
    assert!(app.notes().is_some(), "the notes are not back on screen");
    dispatch::dispatch(&mut app, Command::DocumentClose);
    assert!(
        obelus_todo::read(scratch.path())
            .notes()
            .expect("the notes")
            .notes[0]
            .done,
        "the page put the note back the way it was before the agent touched it"
    );
}

/// Escape writes the note down and leaves the caret in it.
///
/// Escape everywhere in Obelus leaves whatever is *over* what is being
/// read, and nothing is over this: the notes are a document rather than a
/// thing on top of one. So what it does here is the writing down -- which
/// is what leaving a note used to be the only moment for.
///
/// It went through the same call that leaving a note goes through, and that
/// one takes the box away, because leaving a note is what finishes it.
/// Nothing put the box back. The only thing that opens one is walking to
/// another note, so with one note in the list there was nothing to walk to:
/// the caret went out on escape and no key could bring it back. Not an
/// arrow, not a letter.
///
/// A note with nothing in it is still thrown away -- Obelus does not write
/// one down -- and then the caret goes to the nearest note there still is,
/// because a list with notes in it and the caret nowhere is a list no key
/// can reach.
///
/// Broken deliberately two ways: by writing the note down the way leaving
/// it does, which takes the box and strands the reader; and by dropping the
/// empty note without landing anywhere, which strands them on the one path
/// where the box really does have to move.
#[test]
fn escape_writes_the_note_down_and_leaves_the_caret_in_it() {
    let scratch = tree(
        "esc-stays",
        "[[todo]]\nid = \"0123456X\"\nsaid = \"a note\"\ndone = false\ndepth = 0\n",
    );
    let mut app = open(&scratch, 76, 18);
    let caret = |app: &mut App| {
        let dump = support::render(app, 76, 18);
        dump.split("-- cursor --")
            .nth(1)
            .unwrap_or("?")
            .trim()
            .to_string()
    };

    // Something typed at the end of it -- the caret opens at the start --
    // and then escape.
    press(&mut app, KeyCode::End);
    for said in " and more".chars() {
        press(&mut app, KeyCode::Char(said));
    }
    let before = caret(&mut app);
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        caret(&mut app),
        before,
        "escape took the caret out of the note"
    );
    // And what was typed is in the file, which is the whole of what escape
    // is for here.
    assert_eq!(
        obelus_todo::read(scratch.path())
            .notes()
            .expect("the notes")
            .notes[0]
            .said,
        "a note and more",
        "escape did not write the note down"
    );
    // The keys still reach it: a letter is a letter.
    press(&mut app, KeyCode::Char('!'));
    assert_ne!(caret(&mut app), before, "the caret is stuck after escape");

    // And a note with nothing in it goes, with the caret landing on the
    // one that is left rather than nowhere.
    dispatch::dispatch(&mut app, Command::TodoAdd);
    let _ = support::render(&mut app, 76, 18);
    press(&mut app, KeyCode::Esc);
    let after = caret(&mut app);
    assert_ne!(
        after, "none",
        "the caret went nowhere when the empty note did"
    );
    assert_eq!(
        obelus_todo::read(scratch.path())
            .notes()
            .expect("the notes")
            .notes
            .len(),
        1,
        "the note with nothing in it was written down"
    );
}

/// A conversation about a note names the key back to it, and the key it
/// names is the one the table has: the row wrote `alt+t` in so many words,
/// and went on writing it when the key moved to `ctrl+t`.
///
/// Broken deliberately by writing `alt+t` on the row again.
#[test]
fn a_conversation_names_the_key_back_to_its_note() {
    let scratch = tree("key-back", THREE);
    let mut app = open(&scratch, 120, 18);
    support::talk_about_what_is_here(&mut app);
    assert!(app.chat().is_some(), "f4 did not open the conversation");
    let dump = support::render(&mut app, 120, 18);
    let row = support::text_block(&dump)
        .lines()
        .find(|row| row.contains("Note"))
        .map(str::to_string)
        .unwrap_or_else(|| panic!("nothing says how to get back:\n{dump}"));
    assert!(row.contains("Ctrl+t"), "{row}");
    assert!(!row.contains("Alt+t"), "{row}");
}

/// Leaving the notes for somewhere and coming back leaves the caret in
/// them.
///
/// Two keys go somewhere from a note: one opens the conversation about it,
/// one goes to the place it is about. Neither closes the page. Both say so
/// -- the notes stay open, because a document they came from is a document
/// they come back to -- and the key that comes back goes to this view as
/// the reader left it, on purpose, because reading the file again would
/// lose their place in the list.
///
/// So both wrote the note down the way *leaving a note* writes it down,
/// which takes the box away because leaving a note is what finishes it.
/// Coming back, there was no box: the caret was gone, and no key in the box
/// could bring it back -- not home, not end, not an arrow, because those
/// are the box's own keys and there was no box for them to move in. Only
/// walking to another note opened one, which is the reader arriving at
/// their notes and being sent to a different one to get a caret at all.
///
/// Broken deliberately by writing the note down the way leaving it does, at
/// either of the two keys: the route out is fine and the route back has no
/// caret in it.
#[test]
fn leaving_the_notes_and_coming_back_leaves_the_caret_in_them() {
    let scratch = tree("come-back", THREE);
    let caret = |app: &mut App| {
        let dump = support::render(app, 76, 18);
        dump.split("-- cursor --")
            .nth(1)
            .unwrap_or("?")
            .trim()
            .to_string()
    };

    // Away to the conversation about the note, and back by the key the
    // conversation names.
    let mut app = open(&scratch, 76, 18);
    let in_a_note = caret(&mut app);
    assert_ne!(in_a_note, "none", "the notes opened with no caret");
    support::talk_about_what_is_here(&mut app);
    assert!(app.chat().is_some(), "f4 did not open the conversation");
    support::press_control(&mut app, 't');
    assert!(
        app.notes().is_some(),
        "ctrl+t did not come back to the notes"
    );
    assert_eq!(
        caret(&mut app),
        in_a_note,
        "coming back from the conversation left the notes with no caret"
    );
    // Which is to say the box is there: its own keys move in it.
    press(&mut app, KeyCode::End);
    assert_ne!(caret(&mut app), "none", "there is no box to move in");

    // And away to the place a note is about, which is the other way out.
    // The note that points somewhere is the second, and it has to point at
    // a file that is there.
    std::fs::write(scratch.path().join("sample.rs"), "one\ntwo\nthree\n").expect("the file");
    let mut app = open(&scratch, 76, 18);
    press(&mut app, KeyCode::Down);
    let in_a_note = caret(&mut app);
    app.handle(alt(KeyCode::Char('o')));
    assert!(app.notes().is_none(), "alt+o did not go to the file");
    dispatch::dispatch(&mut app, Command::TodoOpen);
    assert!(app.notes().is_some(), "the notes did not come back");
    assert_eq!(
        caret(&mut app),
        in_a_note,
        "coming back from the file left the notes with no caret"
    );
}

/// A press on a note's box ticks it off, and a press on its mark opens the
/// conversation about it.
///
/// A row of the notes draws two things beside the words that the reader can
/// *do* something to: the box saying whether the note is done, and the
/// marks saying somebody has talked about it. Both are one key away and both
/// are a picture of that key -- and a press on either did nothing, because the
/// only thing the pointer reached in this page was the note being written.
///
/// A press goes to the note first, because both keys ask about the note the
/// caret is in, and then down the key's own path: not a second way to tick
/// a note off and not a second way to open its conversation.
///
/// Broken deliberately by letting a press on either mark fall through to
/// the words, which puts the caret in the note and leaves it as it was.
#[test]
fn a_press_on_a_notes_box_ticks_it_and_on_its_mark_opens_the_conversation() {
    let scratch = tree(
        "note-marks",
        "[[todo]]\nid = \"0123456B\"\nsaid = \"the first\"\ndone = false\ndepth = 0\n\n[[todo]]\nid = \"0123456C\"\nsaid = \"the second\"\ndone = false\ndepth = 0\n",
    );
    let mut app = open(&scratch, 76, 18);
    let _ = support::render(&mut app, 76, 18);

    // The second note's row, which is the third of the list: a note has a
    // blank above it. So the press has to move the caret to reach it, the
    // caret having opened in the first.
    let rows = app.notes().expect("the notes").rows().len();
    assert!(rows >= 2, "there is only one row, so this proves nothing");
    let area = app.editor_area_for_test();
    let top = obelus_ui::todo::list_region(area).y;
    let press = |app: &mut obelus_app::app::App, row: u16, x: u16| {
        app.handle(obelus_app::event::Event::Pointer {
            kind: obelus_app::event::Pointer::Pressed,
            x,
            y: top + row,
        });
    };

    // The box, which is the sixth column: one clear of the edge, the two
    // that say what the conversation is doing, the two that say there is
    // one, and the one a note's arrow goes in -- kept on a note with
    // nothing under it, because a column that comes and goes moves every
    // note beside it.
    press(&mut app, 2, area.x + 6);
    let written = obelus_todo::read(scratch.path())
        .notes()
        .expect("the notes");
    assert!(
        written.notes[1].done,
        "the press on the box did not tick the note off"
    );
    assert!(
        !written.notes[0].done,
        "it ticked off a note the press was not on"
    );

    // And the mark, which opens the conversation about that note. There is
    // no agent here, so what is asserted is that Obelus went to a
    // conversation rather than staying in the notes.
    press(&mut app, 2, area.x + 1);
    assert!(
        app.chat().is_some(),
        "the press on the mark did not open the conversation"
    );
}

/// A press on a page over the notes stays on the page.
///
/// The notes took the pointer before anything was asked about what covers
/// them, so a press on the counts, the settings or the page saying the
/// project has gone landed on the note under it: moving the caret into a
/// note nobody could see, or ticking it off.
///
/// Broken deliberately by asking about the notes before what covers them
/// again, and every page fails.
#[test]
fn a_press_on_a_page_over_the_notes_stays_on_the_page() {
    let notes = "[[todo]]\nid = \"0123456B\"\nsaid = \"the first\"\ndone = false\ndepth = 0\n\n[[todo]]\nid = \"0123456C\"\nsaid = \"the second\"\ndone = false\ndepth = 0\n";
    for page in ["counts", "settings", "gone"] {
        let scratch = tree(&format!("pressed-through-{page}"), notes);
        let mut app = open(&scratch, 76, 18);
        let _ = support::render(&mut app, 76, 18);
        let on = |app: &App| {
            app.notes()
                .and_then(|notes| notes.selected_note())
                .map(|note| note.id.clone())
        };
        let before = on(&app);
        assert!(before.is_some(), "{page}: no note to stay on");
        match page {
            "counts" => dispatch::dispatch(&mut app, Command::CountLines),
            "settings" => dispatch::dispatch(&mut app, Command::ConfigOpen),
            _ => {
                std::fs::remove_dir_all(scratch.path()).expect("the tree going");
                app.handle(Event::Watched(obelus_watch::Changed {
                    path: scratch.path().join("anything"),
                }));
            }
        }
        assert!(app.layers().covering(), "{page}: nothing over the notes");

        // The second note's box, as the test above finds it.
        let area = app.editor_area_for_test();
        let top = obelus_ui::todo::list_region(area).y;
        app.handle(Event::Pointer {
            kind: obelus_app::event::Pointer::Pressed,
            x: area.x + 6,
            y: top + 2,
        });
        assert_eq!(
            on(&app),
            before,
            "{page}: the press reached the notes under it"
        );
    }
}

/// A list of notes longer than the screen scrolls under the caret.
///
/// The window over the rows was told how wide a note's words are and never
/// how many rows the reader could see, so its top sat at zero for the life
/// of the view. The selection walked off the bottom and the page stayed
/// where it was: a reader pressing down went on typing into a note that was
/// no longer drawn, with no caret anywhere on screen to say where they
/// were. The scrollbar beside it was drawn the whole time, promising a view
/// that moved.
///
/// It makes three claims and was broken deliberately three times. Leaving
/// the window unsettled keeps the top at zero and walks the selection off
/// the bottom. Settling it against the whole region rather than the list
/// puts the last rows under the foot. And settling only on the way down
/// leaves a reader who walks back up looking at the middle of the list with
/// their caret above it.
#[test]
fn a_list_of_notes_taller_than_the_screen_scrolls_under_the_caret() {
    let many: String = (0..40)
        .map(|n| format!("[[todo]]\nsaid = \"note number {n}\"\ndone = false\ndepth = 0\n\n"))
        .collect();
    let scratch = tree("scrolling", &many);
    let mut app = open(&scratch, 76, 18);
    let _ = support::render(&mut app, 76, 18);
    let area = app.editor_area_for_test();
    let rows = obelus_ui::todo::list_region(area).height;
    assert!(
        usize::from(rows) < app.notes().expect("the notes").rows().len(),
        "the list fits on the screen, so this proves nothing"
    );

    // Down, well past the last row the screen can hold.
    for _ in 0..20 {
        press(&mut app, KeyCode::Down);
    }
    let down = support::render(&mut app, 76, 18);
    let window = app.notes().expect("the notes").window();
    assert!(
        window.top() > 0,
        "the page did not move under a selection that walked off it:\n{down}"
    );
    assert!(
        window.focus() >= window.top() && window.focus() < window.top() + usize::from(rows),
        "the row the keys are on is not one of the rows drawn:\n{down}"
    );
    assert!(
        obelus_ui::todo::caret(area, app.notes().expect("the notes")).is_some(),
        "the reader is typing into a note with no caret on the page:\n{down}"
    );

    // And back up to the top, which is the half a window that only ever
    // scrolls one way fails.
    for _ in 0..20 {
        press(&mut app, KeyCode::Up);
    }
    let up = support::render(&mut app, 76, 18);
    let window = app.notes().expect("the notes").window();
    assert_eq!(
        (window.top(), window.focus()),
        (0, 0),
        "walking back up left the page where it was:\n{up}"
    );
}

/// The input method is on in a note being written, and off in one somebody
/// else is talking about -- which is read here and not changed, so what is
/// typed at it goes nowhere.
///
/// Deliberate break: answering the notes with `true` in `App::takes_text`,
/// and the locked note goes red; with `false`, and the note being written
/// does.
#[test]
fn the_input_method_is_on_in_a_note_and_off_in_one_somebody_else_has() {
    let scratch = tree(
        "typing",
        "[[todo]]\nid = \"0123456W\"\nsaid = \"mine\"\ndone = false\ndepth = 0\n\
         \n[[todo]]\nid = \"0123456X\"\nsaid = \"theirs\"\ndone = false\ndepth = 0\n",
    );
    let theirs = obelus_todo::NoteId::read("0123456X").expect("a name");
    let _held =
        obelus_agent::chats::claim(scratch.path(), &obelus_agent::chats::ChatId::Note(theirs))
            .expect("their claim");

    let mut app = open(&scratch, 76, 18);
    support::render(&mut app, 76, 18);
    assert!(app.takes_text(), "the note being written takes nothing");

    press(&mut app, KeyCode::Down);
    let dump = support::render(&mut app, 76, 18);
    assert_eq!(
        app.notes()
            .and_then(obelus_component::todo::TodoView::selected_note)
            .map(|note| note.said.as_str()),
        Some("theirs"),
        "not on the locked note:\n{dump}"
    );
    assert!(
        app.notes()
            .is_some_and(obelus_component::todo::TodoView::selected_is_elsewhere),
        "the note is not somebody else's, so this proves nothing:\n{dump}"
    );
    assert!(!app.takes_text(), "a note somebody else has takes text");
    support::type_text(&mut app, "x");
    assert!(
        support::render(&mut app, 76, 18).contains("theirs"),
        "the locked note was typed into"
    );
    assert!(
        !support::render(&mut app, 76, 18).contains("xtheirs"),
        "the locked note was typed into"
    );
}

/// A notch scrolls the notes and leaves the caret in the note it was in,
/// and a key brings the page back to that note before it does anything.
///
/// Deliberate breaks: the notes left out of `App::scroll`, as they were
/// (the first assertion: a notch moved nothing); and `follow_caret` not
/// putting the focus back on the caret's row (the last: a letter went into
/// a note that stayed off the screen).
#[test]
fn the_wheel_scrolls_the_notes_and_a_key_comes_back() {
    let notes: String = (0..20)
        .map(|n| format!("[[todo]]\nsaid = \"note {n}\"\ndone = false\n\n"))
        .collect();
    let scratch = tree("wheel", &notes);
    let mut app = open(&scratch, 60, 12);
    support::render(&mut app, 60, 12);
    let top = |app: &App| app.notes().expect("the notes").window().top();
    let focus = |app: &App| app.notes().expect("the notes").window().focus();
    let chosen = focus(&app);

    app.handle(Event::Scroll { rows: 3, at: None });
    let dump = support::render(&mut app, 60, 12);
    assert_eq!(top(&app), 3, "a notch did not scroll the notes:\n{dump}");
    assert_eq!(focus(&app), chosen, "a notch moved the caret's note");
    for _ in 0..3 {
        app.handle(Event::Scroll { rows: 3, at: None });
    }
    support::render(&mut app, 60, 12);
    assert!(
        top(&app) > chosen,
        "the caret's note is still on the screen"
    );

    press(&mut app, KeyCode::Char('x'));
    support::render(&mut app, 60, 12);
    assert!(
        top(&app) <= focus(&app),
        "a letter went into a note that stayed off the screen"
    );
}

fn control(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::CONTROL))
}

/// The first line of each note in the file, and whether it is done.
fn in_the_file(scratch: &support::Scratch) -> Vec<(String, bool)> {
    let written =
        std::fs::read_to_string(obelus_todo::path(scratch.path()).expect("a tree that is there"))
            .expect("the notes");
    let table = written.parse::<toml::Table>().expect("it parses");
    table["todo"]
        .as_array()
        .expect("the notes")
        .iter()
        .map(|note| {
            (
                note["said"]
                    .as_str()
                    .and_then(|said| said.lines().next())
                    .unwrap_or_default()
                    .to_string(),
                note["done"].as_bool().unwrap_or_default(),
            )
        })
        .collect()
}

fn heads(app: &App) -> Vec<String> {
    app.notes()
        .expect("the view")
        .rows()
        .iter()
        .filter(|row| row.head)
        .map(|row| row.said.clone())
        .collect()
}

/// Inside a note, undo takes back what was typed a run at a time, and redo
/// puts it back.
///
/// Broken deliberately by having the application's undo not ask the notes,
/// which is what it was: the page took `ctrl+z` as nothing, the key table's
/// undo was about a file that was not open, and the letters stayed.
#[test]
fn undo_in_a_note_takes_back_what_was_typed() {
    let scratch = tree("undo-typing", THREE);
    let mut app = open(&scratch, 76, 18);
    let first = heads(&app)[0].clone();

    support::type_text(&mut app, "ab");
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(heads(&app)[0], first);

    app.handle(control(KeyCode::Char('z')));
    assert_eq!(
        heads(&app)[0],
        format!("ab{first}"),
        "the deleting was not one step"
    );
    app.handle(control(KeyCode::Char('z')));
    assert_eq!(heads(&app)[0], first, "the typing was not one step");
    app.handle(control(KeyCode::Char('y')));
    assert_eq!(
        heads(&app)[0],
        format!("ab{first}"),
        "redo did not put it back"
    );
}

/// A tick is taken back, in the file as well as on the page, and done again.
///
/// Broken deliberately by keeping no step for `alt+space`: the tick stayed.
#[test]
fn undo_takes_back_a_tick() {
    let scratch = tree("undo-tick", THREE);
    let mut app = open(&scratch, 76, 18);
    app.handle(alt(KeyCode::Char(' ')));
    assert!(in_the_file(&scratch)[0].1);

    app.handle(control(KeyCode::Char('z')));
    assert!(!in_the_file(&scratch)[0].1, "the tick was not taken back");
    app.handle(control(KeyCode::Char('y')));
    assert!(in_the_file(&scratch)[0].1, "the tick was not done again");
}

/// A note taken away comes back where it was, with the caret in it.
///
/// Broken deliberately by keeping no step for taking a note away: it
/// stayed gone.
#[test]
fn undo_brings_back_a_note_taken_away() {
    let scratch = tree("undo-drop", THREE);
    let mut app = open(&scratch, 76, 18);
    let first = heads(&app)[0].clone();
    app.handle(alt(KeyCode::Backspace));
    assert_eq!(in_the_file(&scratch).len(), 2);

    app.handle(control(KeyCode::Char('z')));
    let file = in_the_file(&scratch);
    assert_eq!(file.len(), 3, "it did not come back: {file:?}");
    assert_eq!(file[0].0, first, "it came back somewhere else: {file:?}");
    assert_eq!(
        app.notes()
            .and_then(obelus_component::todo::TodoView::selected_note)
            .map(|note| note.said.clone()),
        Some(first),
        "the caret is not in it"
    );
}

/// A move is taken back.
///
/// Broken deliberately by keeping only the moved note's own run as the
/// step, not its neighbour's: undo had nothing to say about the order.
#[test]
fn undo_takes_back_a_move() {
    let scratch = tree("undo-move", THREE);
    let mut app = open(&scratch, 76, 18);
    let before = heads(&app);
    app.handle(alt(KeyCode::Down));
    assert_ne!(heads(&app), before);

    app.handle(control(KeyCode::Char('z')));
    assert_eq!(heads(&app), before, "the page was not put back");
    let file: Vec<String> = in_the_file(&scratch)
        .into_iter()
        .map(|(said, _)| said)
        .collect();
    assert_eq!(file, before, "the file was not put back");
}

/// Once the caret has left a note, what was written in it is one step:
/// undo from the next note puts the words back as they were.
///
/// Broken deliberately by measuring the step from the page's copy of the
/// note rather than from the words it had when the caret went in: after a
/// pause had written the box down, undo had nothing to take back.
#[test]
fn undo_after_leaving_a_note_takes_back_its_words() {
    let scratch = tree("undo-words", THREE);
    let mut app = open(&scratch, 76, 18);
    let first = heads(&app)[0].clone();
    support::type_text(&mut app, "now ");
    // The pause, which writes what is in the box into the note.
    app.handle(Event::NotesSettled);
    assert_eq!(in_the_file(&scratch)[0].0, format!("now {first}"));
    press(&mut app, KeyCode::Down);

    app.handle(control(KeyCode::Char('z')));
    assert_eq!(in_the_file(&scratch)[0].0, first, "the words stayed");
    assert_eq!(heads(&app)[0], first);
}

/// A note somebody else is talking about is not this window's to undo,
/// any more than to type in: not what was done to it on the page, and not
/// the letters in its box.
///
/// Deliberate breaks: `TodoView::is_ours` answering `true` (the tick was
/// taken back from under the other window); and the box's answer in
/// `TodoView::can_undo` and `walk` not asking whether the note is
/// somebody else's (the letters went).
#[test]
fn a_note_somebody_else_has_is_not_undone() {
    let scratch = tree(
        "undo-locked",
        "[[todo]]\nid = \"0123456W\"\nsaid = \"mine\"\ndone = false\ndepth = 0\n\
         \n[[todo]]\nid = \"0123456X\"\nsaid = \"theirs\"\ndone = false\ndepth = 0\n",
    );
    let theirs = obelus_todo::NoteId::read("0123456X").expect("a name");
    let which = obelus_agent::chats::ChatId::Note(theirs);
    let mut app = open(&scratch, 76, 18);

    // Done to it before anybody had it: ticked, and typed in.
    press(&mut app, KeyCode::Down);
    app.handle(alt(KeyCode::Char(' ')));
    support::type_text(&mut app, "x");
    assert!(in_the_file(&scratch)[1].1);

    // And now somebody has it.
    let _held = obelus_agent::chats::claim(scratch.path(), &which).expect("their claim");
    let claim = obelus_agent::chats::directory(scratch.path())
        .expect("a project")
        .join(which.file_name());
    app.handle(Event::Watched(obelus_watch::Changed { path: claim }));
    // The page hears which notes are somebody else's from the frame.
    support::render(&mut app, 76, 18);
    assert!(
        app.notes()
            .is_some_and(obelus_component::todo::TodoView::selected_is_elsewhere),
        "the note is not somebody else's, so this proves nothing"
    );

    // The letters in its box.
    assert!(!app.offers(Command::Undo), "undo is offered on their note");
    app.handle(control(KeyCode::Char('z')));
    assert_eq!(heads(&app)[1], "xtheirs", "the letters were taken back");

    // And the tick, from the note beside it.
    press(&mut app, KeyCode::Up);
    assert!(!app.offers(Command::Undo), "undo is offered on their note");
    app.handle(control(KeyCode::Char('z')));
    assert!(in_the_file(&scratch)[1].1, "the tick was taken back");
}

/// A note started here comes out of the file on undo and goes back where it
/// was on redo -- the one path where a note only this page has, its words
/// on their way to the file, and taking it back all meet.
///
/// Deliberate break: `TodoView::remember` taking the neighbours from the
/// run as it was before the act even where that was nothing (redo put the
/// note back at the top).
#[test]
fn a_new_note_is_taken_back_and_put_back() {
    let scratch = tree("undo-new", THREE);
    let mut app = open(&scratch, 76, 18);
    press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "fresh");
    press(&mut app, KeyCode::Down);
    // Leaving the note is written down at the pause.
    app.handle(Event::NotesSettled);
    let file = in_the_file(&scratch);
    assert_eq!(file.len(), 4, "{file:?}");
    assert_eq!(file[1].0, "fresh");

    app.handle(control(KeyCode::Char('z')));
    let file = in_the_file(&scratch);
    assert_eq!(file.len(), 3, "it was not taken out: {file:?}");
    assert!(!heads(&app).contains(&"fresh".to_string()));

    app.handle(control(KeyCode::Char('y')));
    let file = in_the_file(&scratch);
    assert_eq!(file.len(), 4, "it was not put back: {file:?}");
    assert_eq!(file[1].0, "fresh", "it came back somewhere else: {file:?}");
}

/// Undo takes things back in the order they were done: what was typed in a
/// note before it was ticked comes back after the tick does.
///
/// Deliberate break: `recorded` not making the box a step before the act
/// (the first undo took the letters, and the tick stayed).
#[test]
fn undo_takes_back_the_latest_thing_first() {
    let scratch = tree("undo-order", THREE);
    let mut app = open(&scratch, 76, 18);
    let first = heads(&app)[0].clone();
    support::type_text(&mut app, "now ");
    app.handle(alt(KeyCode::Char(' ')));

    app.handle(control(KeyCode::Char('z')));
    assert_eq!(
        in_the_file(&scratch)[0],
        (format!("now {first}"), false),
        "the tick was not what came back first"
    );
    app.handle(control(KeyCode::Char('z')));
    assert_eq!(in_the_file(&scratch)[0], (first, false));
}

/// A move past a note somebody else is talking about is taken back like
/// any other: the move was allowed, because it changed nothing of theirs,
/// and so is taking it back.
///
/// Deliberate break: the move's step locked on both runs rather than the
/// note that moved (undo was dim, and the order stayed).
#[test]
fn a_move_past_a_note_somebody_else_has_is_undone() {
    let scratch = tree(
        "undo-move-past",
        "[[todo]]\nid = \"0123456W\"\nsaid = \"mine\"\ndone = false\ndepth = 0\n\
         \n[[todo]]\nid = \"0123456X\"\nsaid = \"theirs\"\ndone = false\ndepth = 0\n",
    );
    let theirs = obelus_todo::NoteId::read("0123456X").expect("a name");
    let _held =
        obelus_agent::chats::claim(scratch.path(), &obelus_agent::chats::ChatId::Note(theirs))
            .expect("their claim");
    let mut app = open(&scratch, 76, 18);
    support::render(&mut app, 76, 18);

    app.handle(alt(KeyCode::Down));
    assert_eq!(heads(&app), ["theirs", "mine"], "it did not move");
    assert!(
        app.offers(Command::Undo),
        "taking the move back is not offered"
    );
    app.handle(control(KeyCode::Char('z')));
    assert_eq!(heads(&app), ["mine", "theirs"]);
}

/// Letters the box took back are not lost by undo going on past them to
/// the page: redo does the page's step again, and then the letters.
///
/// Deliberate break: `walk` not putting what the box could do again onto
/// redo's side (the last redo did nothing, and the letters were gone).
#[test]
fn letters_taken_back_come_back_after_the_page_does() {
    let scratch = tree("redo-box-past", THREE);
    let mut app = open(&scratch, 76, 18);
    let first = heads(&app)[0].clone();
    support::type_text(&mut app, "ab");
    app.handle(alt(KeyCode::Char(' ')));
    support::type_text(&mut app, "cd");

    app.handle(control(KeyCode::Char('z')));
    assert_eq!(heads(&app)[0], format!("ab{first}"));
    app.handle(control(KeyCode::Char('z')));
    assert!(!in_the_file(&scratch)[0].1, "the tick was not taken back");

    app.handle(control(KeyCode::Char('y')));
    assert!(in_the_file(&scratch)[0].1, "the tick was not done again");
    app.handle(control(KeyCode::Char('y')));
    assert_eq!(
        heads(&app)[0],
        format!("abcd{first}"),
        "the letters are gone"
    );
    assert_eq!(in_the_file(&scratch)[0].0, format!("abcd{first}"));
}

/// Undo in a note just started takes that note away and stops: what was
/// written in the note before it is not taken back with it, the way undo
/// after a line break takes back the line break.
///
/// Deliberate break: `walk` with no answer of its own for a note just
/// started (the empty note went, and the words before it with it).
#[test]
fn undo_in_a_note_just_started_takes_only_it() {
    let scratch = tree("undo-just-started", THREE);
    let mut app = open(&scratch, 76, 18);
    let first = heads(&app)[0].clone();
    support::type_text(&mut app, "now ");
    press(&mut app, KeyCode::Enter);
    assert_eq!(heads(&app).len(), 4);

    app.handle(control(KeyCode::Char('z')));
    assert_eq!(heads(&app).len(), 3, "the note just started stayed");
    assert_eq!(heads(&app)[0], format!("now {first}"), "the words went too");
    assert_eq!(
        app.notes()
            .and_then(obelus_component::todo::TodoView::selected_note)
            .map(|note| note.id.clone()),
        app.notes().map(|notes| notes.todo().notes[0].id.clone()),
        "the caret is not back in the note it was started from"
    );
}

/// The notes are searched by their words, and choosing a row puts the
/// caret in the note, on the match -- in its third line here, past the
/// two the box wraps above it.
///
/// Broken deliberately by standing on the note without walking along its
/// words (`TodoView::stand_in`): the caret was at the note's start.
#[test]
fn the_notes_are_searched_and_a_match_is_gone_to() {
    let scratch = tree("search", THREE);
    let mut app = open(&scratch, 76, 18);
    support::lay_out(&mut app, 76, 18);

    support::press_function(&mut app, 5);
    support::type_text(&mut app, "the colours");
    let rows: Vec<String> = app
        .picker()
        .expect("the search")
        .matches()
        .map(|item| item.label.clone())
        .collect();
    assert_eq!(
        rows,
        vec!["changes the colours, not the count.".to_string()]
    );
    press(&mut app, KeyCode::Enter);
    assert!(app.picker().is_none(), "the search is still open");
    assert_eq!(
        support::under_the_caret(&mut app, 76, 18, 11).as_deref(),
        Some("the colours"),
        "the caret is not on the match:\n{}",
        support::render(&mut app, 76, 18)
    );
}

/// The search of the notes sits on the status bar, and the notes above it
/// are its preview: what was found is marked in the note's words, on the
/// row of them it is on, and the mark goes with the list.
///
/// Broken deliberately two ways. Leaving the found run off the rows in
/// `TodoView::rebuild`: nothing was marked. And not taking the mark away as
/// the list goes (`forget_the_find` out of `leave`): it stayed on the note.
#[test]
fn the_notes_under_their_search_mark_what_it_found() {
    let scratch = tree("search-marked", THREE);
    let mut app = open(&scratch, 76, 24);
    support::lay_out(&mut app, 76, 24);

    support::press_function(&mut app, 5);
    support::type_text(&mut app, "the colours");
    let dump = support::render(&mut app, 76, 24);
    assert_eq!(
        support::found_on_screen(&dump, "changes the colours"),
        "the colours",
        "the match is not marked on the note:\n{dump}"
    );

    press(&mut app, KeyCode::Esc);
    let back = support::render(&mut app, 76, 24);
    assert_eq!(
        support::found_on_screen(&back, "changes the colours"),
        "",
        "the mark outlived the search:\n{back}"
    );
}

/// The mark a search left on the notes comes off them as the list goes,
/// even where something else has been put in front of the reader while it
/// was up -- an agent opening a file, say -- so the notes do not still
/// wear it when the reader comes back to them.
///
/// Broken deliberately by taking the mark off only the document in front
/// (`forget_the_find` asking `searched_here` again): the notes kept it.
#[test]
fn a_search_s_mark_comes_off_the_notes_whatever_is_in_front() {
    let scratch = tree("search-elsewhere", THREE);
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    support::lay_out(&mut app, 76, 24);
    let file = app.current_document_for_test().expect("the file");
    dispatch::dispatch(&mut app, Command::TodoOpen);
    let notes = app.current_document_for_test().expect("the notes");
    support::lay_out(&mut app, 76, 24);
    support::press_function(&mut app, 5);
    support::type_text(&mut app, "the colours");
    let dump = support::render(&mut app, 76, 24);
    assert_eq!(
        support::found_on_screen(&dump, "changes the colours"),
        "the colours",
        "{dump}"
    );

    app.go_to_document_for_test(file);
    press(&mut app, KeyCode::Esc);
    support::lay_out(&mut app, 76, 24);
    app.go_to_document_for_test(notes);
    let back = support::render(&mut app, 76, 24);
    assert!(
        back.contains("changes the colours"),
        "not the notes:\n{back}"
    );
    assert_eq!(
        support::found_on_screen(&back, "changes the colours"),
        "",
        "the mark outlived the search:\n{back}"
    );
}

/// A list put up in the search's place puts the search away: its mark comes
/// off the notes. Seen once that list is chosen from, which is the way out
/// of a list that does not put a search away -- escape does, whatever the
/// list is.
///
/// What does it is `show_list` leaving the list it replaces, through the
/// door escape goes through. Broken deliberately by taking the
/// `make_room` out of `show_list`: the notes still wore the mark once the
/// other list had gone.
#[test]
fn a_list_in_the_search_s_place_takes_its_mark_off_the_notes() {
    let scratch = tree("search-replaced", THREE);
    let mut app = open(&scratch, 76, 24);
    support::lay_out(&mut app, 76, 24);
    support::press_function(&mut app, 5);
    support::type_text(&mut app, "the colours");
    let dump = support::render(&mut app, 76, 24);
    assert_eq!(
        support::found_on_screen(&dump, "changes the colours"),
        "the colours",
        "{dump}"
    );

    let nothing = obelus_component::picker::PickerItem {
        prose: false,
        marker: None,
        icon: None,
        label: "Nothing".to_string(),
        version: None,
        detail: None,
        trailing: None,
        changed: None,
        value: obelus_component::picker::PickerValue::Nothing,
        enabled: true,
        colours: None,
        status: None,
        depth: 0,
        opens: None,
        kind: None,
        tab: None,
        section: None,
    };
    app.open_picker_for_test(
        vec![nothing],
        obelus_component::picker::PickerLayout::Compact { rows: 3 },
    );
    support::lay_out(&mut app, 76, 24);
    press(&mut app, KeyCode::Enter);
    let after = support::render(&mut app, 76, 24);
    assert!(app.picker().is_none(), "the other list is still up");
    assert_eq!(
        support::found_on_screen(&after, "changes the colours"),
        "",
        "the mark outlived the search:\n{after}"
    );
}

/// The notes under a search of them say how much of them is out of sight,
/// in the rows the reader can see: the bar stops above the list, as the
/// file's does, and its thumb is where the page is -- here at the end.
///
/// Broken deliberately by measuring the bar against the whole region (the
/// `the_reader_has` in `ui::frame` left off): the thumb for the end of the
/// notes was at the foot of the region, under the list, and none of it was
/// where the reader could see it.
#[test]
fn the_notes_under_a_search_say_where_they_are() {
    let lines: String = (0..30).map(|at| format!("line {at} has an a\n")).collect();
    let notes = format!("[[todo]]\nsaid = \"\"\"\n{lines}\"\"\"\ndone = false\n");
    let scratch = tree("search-bar", &notes);
    let mut app = open(&scratch, 60, 20);
    support::lay_out(&mut app, 60, 20);
    support::press_function(&mut app, 5);
    // Every line, so the list is as tall as it gets and the notes have only
    // the few rows above it -- and to the last of them, the foot of a page
    // longer than those rows.
    support::type_text(&mut app, "has an a");
    support::lay_out(&mut app, 60, 20);
    for _ in 0..29 {
        press(&mut app, KeyCode::Down);
    }
    support::lay_out(&mut app, 60, 20);
    let dump = support::render(&mut app, 60, 20);
    let text = support::text_block(&dump);
    let above: Vec<&str> = text
        .lines()
        .take_while(|row| !row.contains('\u{2500}'))
        .collect();
    assert!(
        above.iter().any(|row| row.contains("line 29")),
        "the notes were not scrolled to the match:\n{dump}"
    );
    assert!(
        above.iter().any(|row| row.ends_with('\u{2588}')),
        "no bar where the reader can see it:\n{dump}"
    );
    assert!(
        above.last().is_some_and(|row| row.ends_with('\u{2588}')),
        "the thumb is not at the foot of what can be seen:\n{dump}"
    );
}
