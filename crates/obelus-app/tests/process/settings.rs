//! The settings view: tabs, a filter, and a control per row.
//!
//! Not in the application's binary because applying a setting lays the glyph
//! switch and the tab width for the whole process, and a test beside these
//! drawing a screen would draw it with whatever the last one turned on.

use crossterm::event::{KeyCode, KeyModifiers};
use obelus_app::{
    app::{App, dispatch},
    event::Event,
};
use obelus_command::Command;
use obelus_component::settings::Shown;

use crate::support;

/// A settings file of its own for one test.
///
/// The guard is returned rather than just the path, and has to be held: it
/// is what takes the directory away again when the test passes.
fn temporary(name: &str) -> support::Scratch {
    support::Scratch::new(&format!("settings-{name}"))
}

/// Where that test's settings file goes.
fn settings_file(scratch: &support::Scratch) -> std::path::PathBuf {
    scratch.join("config.toml")
}

/// A project of its own for one test, with settings in it.
fn project(name: &str, contents: &str) -> support::Scratch {
    let scratch = support::Scratch::new(&format!("project-{name}"));
    std::fs::create_dir_all(scratch.path().join(".obelus")).expect("the directory");
    std::fs::write(scratch.path().join(".obelus").join("config.toml"), contents).expect("the file");
    scratch
}

fn open(file: &std::path::Path) -> App {
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.to_path_buf());
    support::lay_out(&mut app, 66, 12);
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    app
}

/// How many settings this Obelus puts on the page.
///
/// Not every setting there is: `font_size` means nothing in a terminal and
/// is not offered in one, the same way the glyph switch is not offered in a
/// window. Nor the layout the keys start from, which is on the keys page.
fn shown() -> usize {
    obelus_config::ALL
        .iter()
        .filter(|setting| setting.shown() && setting.group != obelus_config::Group::Keys)
        .count()
}

/// A list opened over the settings has the keys, so the row the page was
/// on is drawn and not marked: only what is nearest the reader says where
/// the keys are.
///
/// Broken deliberately by marking the page's row whatever is over it: the
/// row stayed lit beside the list's own. And the tab the same way, by
/// handing `ui::tabs` true.
#[test]
fn the_row_under_a_list_is_not_marked() {
    let _turn = crate::turn();
    let scratch = temporary("under-a-list");
    let mut app = open(&settings_file(&scratch));
    let dump = support::render(&mut app, 66, 12);
    // With the space, which the tab of themes has not got after its word.
    let lit = support::drawn_in(&dump, "Theme ");
    // And the tab, which is the same mark across a row: the page's own name
    // is the first word on the screen.
    let tab = support::drawn_in(&dump, "Settings");

    // The theme's choices, narrowed so the row is not behind them -- and to
    // the theme in force, which the list previews: another theme's colours
    // would make every row differ from what it was.
    support::press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "dark");
    let dump = support::render(&mut app, 66, 12);
    assert!(app.picker().is_some(), "the choices did not open:\n{dump}");
    assert_ne!(
        support::drawn_in(&dump, "Theme "),
        lit,
        "the page's row is lit under the list:\n{dump}"
    );
    assert_ne!(
        support::drawn_in(&dump, "Settings"),
        tab,
        "the page's tab is lit under the list:\n{dump}"
    );

    support::press(&mut app, KeyCode::Esc);
    let dump = support::render(&mut app, 66, 12);
    assert_eq!(
        support::drawn_in(&dump, "Theme "),
        lit,
        "the row did not take the mark back:\n{dump}"
    );
    assert_eq!(
        support::drawn_in(&dump, "Settings"),
        tab,
        "the tab did not take the mark back:\n{dump}"
    );
}

/// The settings are a dialog: nothing of Obelus's own opens over them.
///
/// `ctrl+q` used to be among the keys pressed here, and it is not any more:
/// what this rule is about is a key *opening* something over the page, and
/// leaving opens nothing. It keeps the key on purpose now, which
/// `leaving_closes_the_settings_and_asks` is about. Nor is `ctrl+p`: the
/// palette goes in the page's place rather than over it (`app/switching`),
/// and so does another project on `ctrl+o` -- so it is the box for a line,
/// and two control keys nothing is bound to.
///
/// Broken deliberately by leaving the settings out of
/// `App::is_showing_dialog`: the box for a line opens over the page.
#[test]
fn nothing_of_obeluss_own_opens_over_the_settings() {
    let _taken = crate::turn();
    let scratch = temporary("modal");
    let mut app = open(&settings_file(&scratch));
    let page = support::render(&mut app, 66, 12);
    for key in ['k', 'e', 'l'] {
        support::press_control(&mut app, key);
    }
    assert!(app.picker().is_none(), "a list opened over the settings");
    assert_eq!(
        support::text_block(&page),
        support::text_block(&support::render(&mut app, 66, 12)),
        "something opened over the settings"
    );
}

/// And the one key that does not open anything leaves, from in here too.
///
/// With nothing unwritten there is nothing to ask about, so it goes at
/// once -- and the page it was showing is not something to put back,
/// because Obelus is leaving.
#[test]
fn leaving_closes_the_settings_and_asks() {
    let _taken = crate::turn();
    let scratch = temporary("modal-quit");
    let mut app = open(&settings_file(&scratch));
    support::render(&mut app, 66, 12);
    assert!(!app.should_quit());

    support::press_control(&mut app, 'q');
    assert!(app.should_quit(), "ctrl+q did nothing from the settings");
}

/// A switch changes the setting, the running program, and the file -- in
/// that order and all at once. A setting that took effect on restart would
/// be a setting nobody can tell they have changed.
#[test]
fn a_switch_takes_effect_and_is_written_down() {
    let _turn = crate::turn();
    let scratch = temporary("switch");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    // Down onto the second row of the appearance tab, which is the glyphs.
    support::press(&mut app, KeyCode::Down);
    assert!(!obelus_icons::enabled(), "the glyphs start off");
    support::press(&mut app, KeyCode::Enter);

    assert!(obelus_icons::enabled(), "the glyphs are still off");
    assert!(app.config().icons, "the setting did not change");
    let written = std::fs::read_to_string(&file).expect("the file was written");
    assert!(
        obelus_config::from_toml(&written).icons,
        "the file does not say so: {written:?}"
    );

    // And again the other way.
    support::press(&mut app, KeyCode::Enter);
    assert!(!obelus_icons::enabled(), "enter did not toggle it back");

    // Space is a character, not a second way to flip it: these pages
    // filter by typing, and "Agent 1" is a name a reader will type.
    support::press(&mut app, KeyCode::Char(' '));
    assert!(!obelus_icons::enabled(), "space flipped the switch");
    assert_eq!(app.settings().expect("the settings").query(), " ");

    // Put the glyphs back for whatever runs next: this is process-wide
    // state, which is the price of a switch the drawing code can read.
    obelus_icons::use_glyphs(false);
}

/// A setting with choices opens the ordinary compact list over the view:
/// the same list the symbol menu is, so it filters by typing and scrolls
/// and marks its selection the way every other list does.
#[test]
fn a_choice_opens_the_list_every_other_choice_uses() {
    let _turn = crate::turn();
    let scratch = temporary("droplist");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    // The theme is the first row.
    support::press(&mut app, KeyCode::Enter);
    let picker = app.picker().expect("the choices");
    assert_eq!(
        picker
            .matches()
            .map(|item| item.label.clone())
            .collect::<Vec<_>>(),
        obelus_theme::builtin::ALL
            .iter()
            .map(|(name, _)| (*name).to_string())
            // And the row that goes for more of them, at the foot.
            .chain(std::iter::once("More themes".to_string()))
            .collect::<Vec<_>>(),
        "not the theme's choices"
    );
    // Opened on the one in force, so the list starts by saying which.
    assert_eq!(
        picker.selected_item().map(|item| item.label.clone()),
        Some("dark".to_string())
    );
    // And the settings are still there, underneath. Twenty rows rather than
    // twelve: the list is allowed ten of them and there are eleven themes to
    // put in it, so on a screen that short there is nothing left for what it
    // is over -- which is the screen being small, not the list being wrong.
    assert!(app.settings().is_some(), "the view went away");
    let dump = support::render(&mut app, 66, 20);
    assert!(
        support::text_block(&dump).contains("Appearance"),
        "the settings are not behind the list:\n{dump}"
    );

    // It filters by typing, which is the whole reason it is this list.
    let all = app.picker().expect("the choices").match_count();
    support::type_text(&mut app, "light");
    let picker = app.picker().expect("the choices");
    assert!(picker.match_count() < all, "the query narrowed nothing");
    // Narrowed, and not down to one: three of the themes have `light` in
    // their names. What the reader typed is the whole of this one's, which
    // is what puts it at the top -- and asserting a count here instead
    // would be a test that has to be edited every time a theme is added,
    // which is a test about the shelf rather than about the list.
    assert_eq!(
        picker.selected_item().map(|item| item.label.clone()),
        Some("light".to_string()),
        "the closest match is not the one typed"
    );
    support::press(&mut app, KeyCode::Enter);

    assert!(app.picker().is_none(), "the list stayed open");
    assert_eq!(app.theme_name(), "light", "the theme did not change");
    assert_eq!(
        obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file")).theme,
        "light"
    );

    // Escape closes the list and leaves the setting alone -- and leaves the
    // settings view open, because that is what is behind it.
    support::press(&mut app, KeyCode::Enter);
    support::press(&mut app, KeyCode::Esc);
    assert!(app.picker().is_none(), "escape left the list open");
    assert_eq!(app.theme_name(), "light", "escape chose something");
    assert!(app.settings().is_some(), "escape closed the view as well");
}

/// And walking that list wears each theme as it goes, the same as the theme
/// list does. The colours *are* the choice: a list of two words a reader has
/// to pick between blind says nothing that the two words did not.
#[test]
fn walking_the_theme_list_wears_each_one() {
    let _turn = crate::turn();
    let scratch = temporary("theme-droplist");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    // The page as it stands, to come back to.
    let closed = support::render(&mut app, 66, 12);

    // The theme is the first row, and its list opens on the one in force.
    support::press(&mut app, KeyCode::Enter);
    let dark = support::render(&mut app, 66, 12);
    assert_eq!(
        app.theme_name(),
        "dark",
        "the list did not open on this one"
    );

    // The next row is the other theme, and the screen is wearing it before
    // anything has been chosen.
    support::press(&mut app, KeyCode::Down);
    let light = support::render(&mut app, 66, 12);
    assert_eq!(
        app.theme_name(),
        "light",
        "the row moved and nothing changed"
    );
    assert_ne!(
        support::style_block(&light),
        support::style_block(&dark),
        "the screen is wearing the same colours:\n{light}"
    );

    // And walking away puts back the one that was on. Nothing was chosen,
    // so nothing was decided.
    support::press(&mut app, KeyCode::Esc);
    let after = support::render(&mut app, 66, 12);
    assert_eq!(app.theme_name(), "dark", "the preview stuck");
    assert!(
        !file.exists(),
        "a theme nobody chose was written to the settings file"
    );
    assert_eq!(
        support::style_block(&after),
        support::style_block(&closed),
        "the colours did not come back:\n{after}"
    );

    // And a theme that *was* chosen stays chosen: what the list put back is
    // the theme nobody picked, and the next escape anywhere in Obelus has
    // nothing to do with it.
    support::press(&mut app, KeyCode::Enter);
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(app.theme_name(), "light", "the choice did not take");
    support::press(&mut app, KeyCode::Esc);
    support::press_function(&mut app, 1);
    support::press(&mut app, KeyCode::Esc);
    assert_eq!(
        app.theme_name(),
        "light",
        "escaping a later list put back a theme the reader had chosen"
    );
}

/// A switch is a box, and enter marks it. The arrows are not it -- they
/// walk the tabs, as they do in every other view with tabs on it.
#[test]
fn a_switch_is_a_box_that_enter_marks() {
    let _turn = crate::turn();
    let scratch = temporary("switch-box");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Down);

    // The box on the row, marked or not. It was a slider, and this looked
    // for where its knob had slid to. Read off the row rather than asked of
    // `ui::tick`: what matters is that the two states differ.
    let box_of = |app: &mut App| {
        let dump = support::render(app, 66, 12);
        support::text_block(&dump)
            .lines()
            .find(|row| row.contains("Nerd Font"))
            .map(|row| support::glyph_after(row, "Nerd Font icons"))
            .expect("the row")
    };

    assert!(!app.config().icons, "the glyphs start off");
    let off = box_of(&mut app);
    support::press(&mut app, KeyCode::Enter);
    assert!(app.config().icons, "enter did not flip it");
    assert_ne!(
        box_of(&mut app),
        off,
        "the box reads the same whichever way it is set"
    );

    // The arrows do not touch it: they are the tabs'.
    support::press(&mut app, KeyCode::Right);
    assert!(app.config().icons, "an arrow flipped the switch");
    support::press(&mut app, KeyCode::Left);
    assert!(app.config().icons, "an arrow flipped the switch");

    obelus_icons::use_glyphs(false);
}

/// The tabs are the groups, the arrows walk them -- only the arrows, the way
/// they do in every other view with tabs on it -- and the focus comes back
/// One page of settings, with a heading where one group of them ends and
/// the next begins -- and the tabs are the three shapes of page.
///
/// Broken deliberately by giving each group a tab of its own: a reader
/// looking for "the one about wrapping" had to guess which of four pages
/// somebody had filed it under, and the last of those pages had one row on
/// it.
#[test]
fn every_setting_is_on_one_page_under_a_heading() {
    let _turn = crate::turn();
    let scratch = temporary("tabs");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    let rows = |app: &App| {
        app.settings()
            .expect("the settings")
            .rows(&app.agent_offerings())
            .iter()
            .filter_map(|shown| Some(shown.setting()?.name().to_string()))
            .collect::<Vec<_>>()
    };
    // Every setting this Obelus shows, in the order the groups are written
    // in. Shown rather than every setting there is: a terminal does not
    // offer how big the text is, because its font is its own.
    assert_eq!(rows(&app).len(), shown());
    assert_eq!(rows(&app)[0], "Theme");
    assert_eq!(
        rows(&app).last().map(String::as_str),
        Some("Conversation history")
    );

    // A heading on the first of each group and on nothing else, so the
    // focus never has a row to step over.
    let opens: Vec<Option<&'static str>> = app
        .settings()
        .expect("the settings")
        .rows(&app.agent_offerings())
        .iter()
        .map(|shown| match shown {
            Shown::Obelus { opens, .. } => opens.map(obelus_config::Group::label),
            Shown::Agent { .. }
            | Shown::Silent { .. }
            | Shown::Bot { .. }
            | Shown::Arguments { .. }
            | Shown::Variable { .. }
            | Shown::AddVariable { .. } => None,
        })
        .collect();
    assert_eq!(opens[0], Some("Appearance"));
    assert_eq!(opens[1], None, "a second heading inside one group");
    assert_eq!(
        opens.iter().filter(|opens| opens.is_some()).count(),
        obelus_config::Group::ALL.len(),
        "not one heading per group: {opens:?}"
    );

    // And the tabs are the pages: the settings, the keys, the chat this
    // machine can be reached from, the themes, the agents -- the agents
    // last, so that shift and tab from the settings is still the way to
    // them.
    assert_eq!(
        app.settings().expect("the settings").tabs(),
        ["Settings", "Keys", "Chat", "Themes", "Agents"]
    );
    support::press(&mut app, KeyCode::Tab);
    assert!(app.settings().expect("the settings").on_keys());
    support::press(&mut app, KeyCode::Tab);
    assert!(app.settings().expect("the settings").on_bot());
    support::press(&mut app, KeyCode::Tab);
    assert!(app.settings().expect("the settings").on_themes());
    assert!(
        rows(&app).is_empty(),
        "the themes page has settings rows on it"
    );
    support::press(&mut app, KeyCode::Tab);
    assert!(app.settings().expect("the settings").on_agents());
    assert!(
        rows(&app).is_empty(),
        "the agents page has settings rows on it"
    );
    support::press(&mut app, KeyCode::BackTab);
    assert!(app.settings().expect("the settings").on_themes());
    support::press(&mut app, KeyCode::BackTab);
    assert!(app.settings().expect("the settings").on_bot());
    support::press(&mut app, KeyCode::BackTab);
    assert!(app.settings().expect("the settings").on_keys());

    // And the arrows are not one of the keys that walks them any more:
    // the filter is a line with a caret in it, and that is where a caret
    // goes. One way to do it, the way every other tabbed view here works.
    support::press(&mut app, KeyCode::Right);
    assert!(app.settings().expect("the settings").on_keys());
    support::press(&mut app, KeyCode::Left);
    assert!(app.settings().expect("the settings").on_keys());
}

/// A setting whose name is the whole of it keeps the blank under it.
///
/// The blank is what makes an entry an entry -- so that the next name is
/// not read as part of this one -- and a setting with no gloss has nothing
/// else between the two. It is also the one shape where the walk that lays
/// the page out and `Settings::setting_rows`, which the window is settled
/// by, disagreed: the window counted a row the walk never left room for,
/// which is a reader stepping onto an entry nobody drew.
///
/// Deliberate break: `y += tall + u16::from(!row.body.is_empty())` in
/// `placed`, which is what it was while every setting had a gloss.
/// `Nerd Font glyphs` is then drawn hard against `Theme`.
#[test]
fn a_setting_with_no_gloss_keeps_the_blank_under_it() {
    let _turn = crate::turn();
    let scratch = temporary("no-gloss");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    let dump = support::render(&mut app, 66, 12);
    let rows: Vec<&str> = support::text_block(&dump)
        .lines()
        .filter_map(|row| row.split_once('|'))
        .map(|(_, said)| said)
        .collect();
    let at = rows
        .iter()
        .position(|row| row.contains("Theme"))
        .expect("the row the theme is on");
    assert!(
        at + 1 < rows.len(),
        "the theme is the last row of the page:\n{dump}"
    );
    // Nothing on it but the bar's own column, which is every row's.
    assert!(
        !rows[at + 1].chars().any(char::is_alphanumeric),
        "the next setting is hard against the theme:\n{dump}"
    );
}

/// A setting's choices open as a compact list over the settings, and the
/// file behind the settings stays where it is: the list is over the page,
/// not over the file, so there is no caret to keep clear of it. The page
/// itself still has only the rows above the list, which is how a setting
/// low on it keeps its row in sight while its choices are open.
///
/// Deliberate breaks: the file scrolled into view whatever covers it (its
/// top line moves while a theme is chosen), and `editor_room` handing the
/// whole region over whenever a page is open, which was the first fix for
/// that (the page then has no room kept above the list).
#[test]
fn a_list_over_the_settings_leaves_the_file_where_it_is() {
    let _turn = crate::turn();
    let scratch = temporary("room-behind");
    let mut app = App::new(vec![support::open_fixture("many_lines.rs")]);
    app.config_file_for_test(settings_file(&scratch));
    let screen = ratatui::layout::Rect::new(0, 0, 66, 12);
    support::lay_out(&mut app, screen.width, screen.height);
    // Low on the screen, where a list's room would have to scroll it.
    for _ in 0..8 {
        support::press(&mut app, KeyCode::Down);
    }
    let _ = support::render(&mut app, screen.width, screen.height);
    let top = app.current_buffer().expect("the file").viewport().top;

    dispatch::dispatch(&mut app, Command::ConfigOpen);
    // The theme is the first row, and enter opens its choices.
    support::press(&mut app, KeyCode::Enter);
    let _ = support::render(&mut app, screen.width, screen.height);
    assert!(
        app.picker()
            .is_some_and(|list| list.layout() != obelus_component::picker::PickerLayout::FullArea),
        "the theme's choices are not a compact list"
    );
    assert_eq!(
        app.current_buffer().expect("the file").viewport().top,
        top,
        "the file behind the settings scrolled for a list over the settings"
    );
    assert!(
        obelus_ui::editor_room(screen, &app).height < obelus_ui::regions(screen).editor.height,
        "the settings page lost the room above its own list"
    );
}

/// Typing narrows the rows, and the count on the status bar says how many
/// are left. Plainly by substring, because a reader typing "the" means the
/// word.
#[test]
fn typing_narrows_the_settings() {
    let _turn = crate::turn();
    let scratch = temporary("filter");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    support::type_text(&mut app, "theme");
    let dump = support::render(&mut app, 66, 12);
    assert_eq!(
        app.settings()
            .expect("the settings")
            .rows(&app.agent_offerings())
            .len(),
        1,
        "the query narrowed nothing:\n{dump}"
    );
    assert!(
        support::text_block(&dump).contains("Theme"),
        "not the row that matched:\n{dump}"
    );
    assert!(
        !support::text_block(&dump).contains("Nerd Font"),
        "a row that did not match is still there:\n{dump}"
    );

    // And the characters that matched carry the background every other list
    // marks a match with: a row in a narrowed list has to say why it is in
    // it. Only those characters -- the rest of the row is not a match.
    let styles: Vec<&str> = support::style_block(&dump)
        .lines()
        .filter(|row| !row.is_empty())
        .collect();
    let row = support::text_block(&dump)
        .lines()
        .filter(|row| !row.is_empty())
        // With the space, which the tab of themes has not got.
        .position(|row| row.contains("Theme "))
        .expect("the row that matched");
    // The "T" of "Theme" is the first cell of the name: past the
    // `NN|` the dump writes down its side, past the row's own left-hand
    // padding, and past the indent that puts a setting under its group.
    let name_at = 3 + 1 + usize::from(obelus_component::settings::GROUP_INDENT);
    let letters: Vec<char> = styles[row].chars().skip(name_at).take(12).collect();
    let marked: std::collections::HashSet<char> = letters.iter().copied().collect();
    assert!(
        marked.len() > 1,
        "the whole name is one colour, so nothing was marked:\n{dump}"
    );
    // "theme" is the last five characters of the name, so the run is at its
    // end and its first character is not in it.
    assert_ne!(
        letters[0], letters[11],
        "the marked run covers the whole name:\n{dump}"
    );
    assert_eq!(
        letters[7], letters[11],
        "the run is not the five characters that matched:\n{dump}"
    );

    // Nothing matches: the view says so rather than showing an empty screen.
    support::type_text(&mut app, "zzz");
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("No setting matches"),
        "an empty screen with no reason:\n{dump}"
    );

    // Backspace brings them back.
    for _ in 0..3 {
        support::press(&mut app, KeyCode::Backspace);
    }
    assert_eq!(
        app.settings()
            .expect("the settings")
            .rows(&app.agent_offerings())
            .len(),
        1
    );
}

/// Escape closes the view, and the settings are read from the file the next
/// time it opens: what is on the screen is what is in the file.
#[test]
fn the_view_closes_and_the_file_is_what_it_shows() {
    let _turn = crate::turn();
    let scratch = temporary("closes");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Esc);
    assert!(app.settings().is_none(), "the view stayed open");

    // A file written by someone else -- an editor, another Obelus -- is what
    // a fresh application reads.
    std::fs::write(
        &file,
        "theme = \"light\"\nicons = false\nblame_margin = false\n",
    )
    .expect("writing the file");
    let mut second = App::new(vec![support::open_fixture("sample.rs")]);
    second.config_file_for_test(file.clone());
    assert_eq!(second.theme_name(), "light");
    assert!(!second.config().blame_margin);
    obelus_icons::use_glyphs(false);
}

/// Settings arriving from another machine are noticed, link and all.
///
/// Which is how anybody keeps settings in git: the file lives in a dotfiles
/// repository and the place Obelus looks is a link to it. What a `git pull`
/// rewrites is the file at the far end, so that is the path the change
/// arrives on -- not the one Obelus was told about.
///
/// Broken deliberately by comparing the event's path only against the
/// configured one: the change arrived on the file the link points at,
/// matched nothing, and the window went on showing the theme the reader had
/// already moved on from.
#[cfg(unix)]
#[test]
fn a_change_to_the_file_a_link_points_at_is_a_change_to_the_settings() {
    let _turn = crate::turn();

    let scratch = support::Scratch::new("linked");
    let directory = scratch.path().to_path_buf();
    let repository = directory.join("dotfiles");
    let config_home = directory.join("config");
    std::fs::create_dir_all(&repository).expect("a directory");
    std::fs::create_dir_all(&config_home).expect("a directory");

    let real = repository.join("config.toml");
    std::fs::write(&real, "theme = \"dark\"\n").expect("the file");
    // Spelled the way the disk spells it, which is the way a watcher
    // reports it: on a mac the temporary directory is itself behind a
    // link, `/var` to `/private/var`, and no watcher says `/var`.
    let real = real.canonicalize().expect("the file");
    let linked = config_home.join("config.toml");
    std::os::unix::fs::symlink(&real, &linked).expect("a link");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(linked);
    assert_eq!(app.theme_name(), "dark", "it did not read through the link");

    // What another machine's change looks like once git has put it there:
    // the repository's own file, rewritten, and the watcher reporting that
    // path rather than the link's.
    std::fs::write(&real, "theme = \"light\"\n").expect("the file");
    app.handle(Event::Watched(obelus_watch::Changed { path: real }));
    assert_eq!(
        app.theme_name(),
        "light",
        "a setting that arrived through the link was not picked up"
    );
}

/// What a setting does goes under its name, indented, and carries onto
/// another row rather than being cut.
///
/// Beside the name the two were competing for one row, and the one that lost
/// was the description -- cut off with an ellipsis on exactly the rows that
/// had most to explain, and cut off further still on a row the project had
/// pinned, where the file's name takes the space as well.
///
/// Broken deliberately by clipping the description to one row instead of
/// wrapping it: the tail of the sentence was nowhere on screen and the last
/// assertion failed.
#[test]
fn what_a_setting_does_goes_under_it_and_wraps() {
    let _turn = crate::turn();
    let scratch = temporary("under");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    let dump = support::render(&mut app, 44, 14);
    let rows: Vec<&str> = support::text_block(&dump).lines().collect();
    let name = rows
        .iter()
        .position(|row| row.contains("Nerd Font icons"))
        .expect("the row");

    // Under it, and indented from it.
    let at = |row: &str, needle: &str| row.find(needle).map(|byte| row[..byte].chars().count());
    assert!(
        at(rows[name + 1], "Your terminal").is_some(),
        "what it does is not under its name:\n{dump}"
    );
    assert!(
        at(rows[name + 1], "Your terminal") > at(rows[name], "Nerd Font"),
        "it is not indented under the name:\n{dump}"
    );

    // And the whole sentence is there, carried onto as many rows as it
    // takes rather than cut off with an ellipsis.
    let said: String = rows[name + 1..name + 4].concat();
    assert!(
        said.contains("each icon is a box"),
        "the end of the sentence is nowhere:\n{dump}"
    );
    assert!(
        !said.contains('\u{2026}'),
        "it was cut rather than wrapped:\n{dump}"
    );
}

/// Walking to the last setting brings it on screen, however tall the
/// entries are.
///
/// The window is settled by *height* here, like the page of cards: an entry
/// is a name, the rows its description takes and a blank, so a page that
/// counted them as a row each would think four of them fit in four rows --
/// and the reader walking to the last one would be standing on something
/// that is not drawn.
///
/// Broken deliberately by settling with a height of one per entry: the
/// fourth name was nowhere on the screen it is focused on.
#[test]
fn the_last_setting_can_be_walked_to_on_a_short_screen() {
    let _turn = crate::turn();
    let scratch = temporary("short");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    // A region of three rows, which is shorter than the first entry is
    // tall: walking to the second has to move the window or the reader is
    // standing on something nobody drew.
    support::lay_out(&mut app, 66, 7);
    support::press(&mut app, KeyCode::Down);
    let dump = support::render(&mut app, 66, 7);
    let focused = app.settings().expect("the settings").focus();
    let offerings = app.agent_offerings();
    let rows = app.settings().expect("the settings").rows(&offerings);
    let name = rows[focused.min(rows.len() - 1)].label();
    assert!(
        support::text_block(&dump).contains(name),
        "the entry the keys are on is not on screen: {name}\n{dump}"
    );
}

/// A project can carry settings of its own, and they win where they say
/// anything.
///
/// Which is what a project is for: everybody reading this repository gets
/// its wrapped lines, whatever they have set for themselves elsewhere.
///
/// Broken deliberately by reading the project's table into a fresh config
/// instead of over the reader's: the theme the reader had chosen came back
/// as the default, and the last assertion failed.
#[test]
fn a_tree_lays_its_own_settings_over_the_readers() {
    let _turn = crate::turn();
    let scratch = project("over", "wrap = true\n");
    let root = scratch.path().to_path_buf();

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    // The reader's own, as they would have come from their file.
    app.configure(
        obelus_config::Config {
            theme: "light".to_string(),
            wrap: false,
            ..obelus_config::Config::default()
        },
        Vec::new(),
    );
    app.working_directory_for_test(root.clone());

    assert!(app.config().wrap, "the project's setting did not take");
    assert_eq!(
        app.theme_name(),
        "light",
        "the project took away a setting it never named"
    );
}

/// A project may not choose the agent, or rebind a key.
///
/// A project is written by whoever wrote the project. Most of these settings
/// are harmless to hand over; starting a program is not, and neither is moving
/// the keys under somebody's fingers.
///
/// Broken deliberately by giving `agent` and `keys` `Reach::Anywhere`: both
/// arrived from the project and both assertions failed.
#[test]
fn a_tree_may_not_start_an_agent_or_move_a_key() {
    let _turn = crate::turn();
    let scratch = project(
        "reach",
        "agent = \"claude-acp\"\n[keys]\nquit = \"ctrl+x\"\n",
    );
    let root = scratch.path().to_path_buf();

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.clone());

    assert!(app.config().agent.is_empty(), "a project started an agent");
    assert!(
        app.config().keys.is_empty(),
        "a project moved a key: {:?}",
        app.config().keys
    );
}

/// A setting the project has is not the reader's to change, and the row says
/// which file has it.
///
/// Broken deliberately by letting `change_setting` write anyway: the switch
/// moved, the file the reader's own settings live in got a line the project
/// overrides, and the first assertion failed.
#[test]
fn a_setting_the_tree_has_cannot_be_changed_here() {
    let _turn = crate::turn();
    let scratch = project("pinned", "wrap = true\n");
    let root = scratch.path().to_path_buf();

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.clone());
    support::lay_out(&mut app, 76, 12);
    dispatch::dispatch(&mut app, Command::ConfigOpen);

    // Onto the wrapped-lines row and try to turn it off.
    support::type_text(&mut app, "wrap");
    support::press(&mut app, KeyCode::Enter);
    assert!(
        app.config().wrap,
        "a setting the project has was changed from the settings page"
    );

    // And the row says where it comes from.
    let dump = support::render(&mut app, 76, 12);
    assert!(
        support::text_block(&dump).contains(&support::as_shown(".obelus/config.toml")),
        "the row does not say which file has it:\n{dump}"
    );
}

/// The project's own page writes to the project's file, and leaves alone what
/// it did not come for.
///
/// The file is written by hand and committed, so it has comments in it and
/// an order somebody chose. Obelus's own file it writes whole; this one it
/// edits.
///
/// Broken deliberately by writing the file from a `toml::Table`: the
/// comments were gone on the first switch, and the last assertion failed.
#[test]
fn the_trees_page_edits_the_trees_file() {
    let _turn = crate::turn();
    let root = project(
        "write",
        "# what this project needs\n\nwrap = true\n# the margin is noisy here\nblame_margin = false\n",
    );

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.path().to_path_buf());
    support::lay_out(&mut app, 76, 16);
    dispatch::dispatch(&mut app, Command::ConfigProject);
    // Onto `blame_margin` by narrowing to it, which is one row, and turn it
    // on.
    support::type_text(&mut app, "blame");
    support::press(&mut app, KeyCode::Enter);

    let written =
        std::fs::read_to_string(root.join(".obelus").join("config.toml")).expect("the file");
    assert!(
        written.contains("blame_margin = true"),
        "not written: {written:?}"
    );
    assert!(
        written.contains("# what this project needs"),
        "the file's own heading is gone: {written:?}"
    );
    assert!(
        written.contains("# the margin is noisy here"),
        "a comment about a setting is gone: {written:?}"
    );
    // And it took, which is the whole point of writing it.
    assert!(app.config().blame_margin, "the setting did not take");
}

/// Delete takes a setting out of the project's file, and the file keeps its
/// own heading.
///
/// `delete` means on this page what it means on the keys page: take this
/// one out. What was written above the key goes with it -- a comment
/// touching a key is about that key -- but whatever is an empty line away
/// is the file's own and stays.
///
/// Broken deliberately by removing the key without carrying its prefix on:
/// the heading went with the first key and the file lost it.
#[test]
fn delete_takes_a_setting_out_and_leaves_the_heading() {
    let _turn = crate::turn();
    let root = project(
        "Unset",
        "# what this project needs\n\nwrap = true\nblame_margin = true\n",
    );

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.path().to_path_buf());
    support::lay_out(&mut app, 76, 16);
    dispatch::dispatch(&mut app, Command::ConfigProject);
    support::type_text(&mut app, "wrap");
    support::press(&mut app, KeyCode::Delete);

    let written =
        std::fs::read_to_string(root.join(".obelus").join("config.toml")).expect("the file");
    assert!(!written.contains("wrap"), "still there: {written:?}");
    assert!(
        written.contains("blame_margin = true"),
        "took the wrong one: {written:?}"
    );
    assert!(
        written.contains("# what this project needs"),
        "the heading went with the key: {written:?}"
    );
    // And the reader's own answer is what is in force again.
    assert!(!app.config().wrap, "the project still has it");
}

/// Delete is the filter's while the filter has something for it, and the
/// row's after.
///
/// The filter shares the key with the row it is over: on the project's page
/// delete takes a setting out of its file. While the caret could only sit
/// at the end of what was typed there was nothing for it to take in the
/// filter, so the row could have it outright -- but the caret walks the
/// filter now, and a delete pressed to take a letter out took a setting
/// out instead.
///
/// On a Mac the foot asks about the key with `delete` written on it, which
/// is backspace and still the filter's at the end of a word; a forward
/// delete there is the row's all the same. And a delete held down is never
/// the row's, which would be a setting gone per repeat.
///
/// Deliberate breaks: the `takes_a_delete` guard taken off the project's
/// arm, and the first delete takes `wrap` out of the file; `rows_delete`
/// taken off the foot's `Unset`, and it is offered over the filter; the
/// `Repeat` taken out of `Field::leaves_to_the_row`, and the held delete
/// takes `wrap` out.
#[test]
fn delete_takes_a_letter_out_of_the_filter_before_a_setting_out_of_the_file() {
    let _turn = crate::turn();
    let root = project("delete-filter", "wrap = true\nblame_margin = true\n");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.path().to_path_buf());
    support::lay_out(&mut app, 76, 16);
    dispatch::dispatch(&mut app, Command::ConfigProject);
    support::type_text(&mut app, "wrap");
    let written =
        || std::fs::read_to_string(root.join(".obelus").join("config.toml")).expect("the file");

    // And the palette says so: what delete does to the row is not offered
    // while delete is the filter's.
    support::press(&mut app, KeyCode::Home);
    assert!(
        !offers(&mut app, "Unset"),
        "the palette offers to unset while delete is the filter's"
    );
    support::press(&mut app, KeyCode::Delete);
    assert_eq!(app.settings().expect("the settings").query(), "rap");
    assert!(written().contains("wrap = true"), "a letter cost a setting");

    // With nothing in front of the caret, it is the row's again -- the
    // forward delete, and on a Mac not yet the key the palette names.
    support::press(&mut app, KeyCode::End);
    assert_eq!(
        offers(&mut app, "Unset"),
        !cfg!(target_os = "macos"),
        "the palette offers to unset where its key would not"
    );
    let mut held = crossterm::event::KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE);
    held.kind = crossterm::event::KeyEventKind::Repeat;
    app.handle(Event::Key(held));
    assert!(
        written().contains("wrap = true"),
        "a held delete cost a setting"
    );
    support::press(&mut app, KeyCode::Delete);
    assert!(!written().contains("wrap"), "still there: {:?}", written());
}

/// A project that has no settings file gets one the moment something is set.
///
/// Broken deliberately by refusing to write when the file is not there:
/// nothing happened and there was no file, which is a page that cannot be
/// used until somebody makes a file by hand.
#[test]
fn a_tree_with_no_settings_gets_a_file_when_one_is_set() {
    let _turn = crate::turn();
    let root = support::Scratch::new("project-new");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.path().to_path_buf());
    support::lay_out(&mut app, 76, 16);
    dispatch::dispatch(&mut app, Command::ConfigProject);
    support::type_text(&mut app, "wrap");
    support::press(&mut app, KeyCode::Enter);

    let written = std::fs::read_to_string(root.join(".obelus").join("config.toml"))
        .expect("no file was made");
    assert!(written.contains("wrap = true"), "{written:?}");
}

/// On the project's page, a setting the project has not got says whose value is
/// showing -- and the two tabs a project may not have say so.
///
/// Broken deliberately by leaving `inherited` `None` for every row: the
/// rows the project does not set looked exactly like the one it does, and a
/// reader could not tell what this project had actually decided.
#[test]
fn the_trees_page_says_which_settings_are_not_its_own() {
    let _turn = crate::turn();
    let root = project("whose", "wrap = true\n");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    // The theme they chose, and the margin's names written down at exactly
    // what Obelus would have done anyway: a reader who agrees has still
    // been here, and the column has to say so.
    app.configure(
        obelus_config::Config {
            theme: "light".to_string(),
            blame_margin: obelus_config::Config::default().blame_margin,
            ..obelus_config::Config::default()
        },
        vec!["theme", "blame_margin"],
    );
    app.working_directory_for_test(root.path().to_path_buf());
    // Tall enough for the whole page: every setting is on one now, and this
    // reads two of them against each other.
    support::lay_out(&mut app, 76, 32);
    dispatch::dispatch(&mut app, Command::ConfigProject);

    // The theme is the reader's; the glyphs are nobody's.
    let dump = support::render(&mut app, 76, 32);
    let text = support::text_block(&dump);
    assert!(text.contains("Global"), "{dump}");
    assert!(text.contains("Default"), "{dump}");
    // And the file it would be writing is named on the tab row.
    assert!(
        text.contains(&support::as_shown(".obelus/config.toml")),
        "{dump}"
    );

    // And the setting the project does have says so, in the same column: a
    // column where two of the three layers have a word and the third is
    // blank asks the reader to read an absence.
    let dump = support::render(&mut app, 76, 32);
    let wrap = support::text_block(&dump)
        .lines()
        .find(|row| row.contains("Word wrap"))
        .expect("the row");
    assert!(
        wrap.contains("Project"),
        "a setting the project has does not say so: {wrap:?}"
    );
    // And beside it, one the reader wrote down and the project says nothing
    // about -- written at exactly what Obelus would have done anyway. The
    // column asks whether their file speaks about it, not whether it
    // disagrees: a reader who wrote a line and happened to agree was being
    // told they had never been here.
    let blame = support::text_block(&dump)
        .lines()
        .find(|row| row.contains("Blame"))
        .expect("the row")
        .to_string();
    assert!(
        blame.contains("Global"),
        "a setting written down at its default is not the reader's: {blame:?}"
    );

    // The two tabs a project may not have are not on it at all, which is
    // `the_projects_page_has_one_tab`'s subject: here it is only that
    // walking the tabs stays on this page.
    support::press(&mut app, KeyCode::Tab);
    assert!(
        !app.settings().expect("the settings").on_keys(),
        "a tab walk left the only page the project has"
    );
}

/// A project that acquires settings while Obelus is looking at it is heard.
///
/// Several Obelus processes on one project is the ordinary way to work, and
/// the ordinary project has no settings of its own until somebody gives it
/// some -- from the window next door, or in a pull. Watching only the file
/// that was there at startup is the "read once at startup" mistake with a
/// longer fuse: it looks right until the file is created.
///
/// Broken deliberately by comparing the change against the file the project
/// *has* rather than the one it would have: the event matched nothing, the
/// setting never arrived, and this failed.
#[test]
fn a_tree_that_gains_settings_while_obelus_is_open_is_heard() {
    let _turn = crate::turn();
    let root = support::Scratch::new("project-later");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.path().to_path_buf());
    assert!(!app.config().wrap, "the project had settings already");

    // Somebody else writes the project's first settings, and the watcher
    // says so.
    let path = root.join(".obelus").join("config.toml");
    std::fs::create_dir_all(root.join(".obelus")).expect("the directory");
    std::fs::write(&path, "wrap = true\n").expect("the file");
    app.handle(Event::Watched(obelus_watch::Changed { path }));

    assert!(
        app.config().wrap,
        "a project that gained settings was not heard"
    );
}

/// Dim means "not yours to use here", so the two pages use it the opposite
/// way round.
///
/// On the reader's page a setting the project has taken is unusable, and the
/// whole row says so. On the project's page a setting the project has *not* got
/// is the one thing a reader can do something to -- pressing it is how a
/// setting becomes the project's -- so the row is ordinary there, and only
/// the word saying where the value comes from is dim. Drawn the other way,
/// a fresh project was a page of grey with nothing on it to look at.
///
/// Broken deliberately by dimming a row with an inherited value: the name
/// came out the same colour as the word beside it, and the first assertion
/// failed.
#[test]
fn the_trees_page_does_not_grey_out_what_can_be_set() {
    let _turn = crate::turn();
    let root = project("grey", "wrap = true\n");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.path().to_path_buf());
    support::lay_out(&mut app, 76, 16);

    // The style letter of the first character of a run, on the row holding
    // it: two runs in one colour share a letter and two in different
    // colours cannot.
    let letter = |dump: &str, row_with: &str, needle: &str| -> char {
        let rows: Vec<&str> = support::text_block(dump).lines().collect();
        let styles: Vec<&str> = support::style_block(dump).lines().collect();
        let at = rows
            .iter()
            .position(|row| row.contains(row_with))
            .unwrap_or_else(|| panic!("{row_with:?} is not on screen:\n{dump}"));
        let column = rows[at]
            .find(needle)
            .map(|byte| rows[at][..byte].chars().count())
            .unwrap_or_else(|| panic!("{needle:?} is not on that row:\n{dump}"));
        styles[at].chars().nth(column).expect("a style")
    };

    // The project's page: the name is ordinary ink, the word beside it is not.
    dispatch::dispatch(&mut app, Command::ConfigProject);
    // Short of the whole name, so there is a letter of it the query did not
    // match: what a match wears is a background of its own, and a letter
    // carrying that says nothing about the ink this is asking after.
    support::type_text(&mut app, "bla");
    let dump = support::render(&mut app, 76, 16);
    assert_ne!(
        letter(&dump, "Blame", "me"),
        letter(&dump, "Blame", "Default"),
        "the name is as dim as the word saying the value is not the project's:\n{dump}"
    );

    // The reader's page: a setting the project has taken is dim throughout,
    // name and all, because there it really cannot be used.
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    support::type_text(&mut app, "wrap");
    let dump = support::render(&mut app, 76, 16);
    assert_eq!(
        letter(&dump, "Word wrap", "ord"),
        letter(
            &dump,
            "Word wrap",
            &support::as_shown(".obelus/config.toml")
        ),
        "a row the reader cannot use is not dim throughout:\n{dump}"
    );
}

/// The file the project's page writes to is named on the tab row, and only
/// where the tabs have left room for it.
///
/// Broken deliberately by asking whether the name *fits on the row* rather
/// than whether it starts after the tabs end: on a narrow screen it was
/// written over them, and `appearance  r.obelus/config.tomls` is what the
/// reader got.
#[test]
fn the_file_on_the_tab_row_does_not_write_over_the_tabs() {
    let _turn = crate::turn();
    let root = support::Scratch::new("corner");
    // The longer of the two forms, which is the one that will not fit.
    root.write(".obelus/config.toml", "wrap = true\n");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.configure(obelus_config::Config::default(), Vec::new());
    app.working_directory_for_test(root.path().to_path_buf());
    support::lay_out(&mut app, 76, 10);
    dispatch::dispatch(&mut app, Command::ConfigProject);

    // The first row, which is the tabs': "Appearance" is a heading down the
    // page now and would find that instead.
    let tabs = |app: &mut App, width: u16| -> String {
        let dump = support::render(app, width, 10);
        support::text_block(&dump)
            .lines()
            .find(|row| !row.trim().is_empty())
            .expect("the tab row")
            .to_string()
    };

    // Wide: the name is there, after the tabs.
    let wide = tabs(&mut app, 76);
    assert!(
        wide.contains(&support::as_shown(".obelus/config.toml")),
        "{wide:?}"
    );
    assert!(
        wide.find("Settings") < wide.find(".obelus"),
        "the name is not after the tabs: {wide:?}"
    );

    // Narrow: the tab is whole, and the name is simply not there. Wide
    // enough for the tab the project's page has and not for the name after
    // it, which is the corner this is about.
    let narrow = tabs(&mut app, 30);
    assert!(
        narrow.contains("Settings"),
        "the tabs were written over: {narrow:?}"
    );
    assert!(
        !narrow.contains(".obelus"),
        "the name was squeezed in anyway: {narrow:?}"
    );
}

/// An application that was never told where its settings live does not write
/// any: every test is one of those, and the reader's own file is not
/// something a test may touch.
#[test]
fn nothing_is_written_without_being_told_where() {
    let _turn = crate::turn();
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    support::lay_out(&mut app, 66, 12);
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Enter);
    // It still took effect, and there was nowhere to write it.
    assert!(app.config().icons);
    assert_eq!(app.note(), None, "it complained about not saving");
    obelus_icons::use_glyphs(false);
}

/// Choosing a theme from the theme picker is kept too: a reader who picks
/// one and finds the old one back tomorrow was given a preview rather than
/// a choice.
#[test]
fn the_theme_picker_writes_its_choice_down() {
    let _turn = crate::turn();
    let scratch = temporary("theme-picker");
    let file = settings_file(&scratch);
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 60, 12);

    dispatch::dispatch(&mut app, Command::ThemeSelect);
    // The list opens on the theme in force, so the next one is the other.
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Enter);

    let chosen = app.theme_name().to_string();
    assert_eq!(
        obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file")).theme,
        chosen,
        "the file does not say which theme was chosen"
    );
}

/// The keys that reach the ends of a document reach the ends of a settings
/// page too, and paging moves by what the page shows. A key should not mean
/// one thing in one view and nothing in the next.
#[test]
fn the_ends_and_the_pages_are_reachable() {
    let _turn = crate::turn();
    let scratch = temporary("ends");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let focus = |app: &App| app.settings().expect("the settings").focus();

    // Every setting on one page: control and end reach the last, control
    // and home the first, and neither wraps past its end. Bare, the two
    // are the filter's caret's, as they are in a list's query.
    let last = shown() - 1;
    support::press_control_key(&mut app, KeyCode::End);
    assert_eq!(focus(&app), last, "End did not reach the last row");
    support::press_control_key(&mut app, KeyCode::End);
    assert_eq!(focus(&app), last, "End walked past the end");
    support::press_control_key(&mut app, KeyCode::Home);
    assert_eq!(focus(&app), 0);

    // A page is what the page shows, and paging is clamped rather than
    // wrapped: a page that wrapped past the end would overshoot what the
    // reader was reaching for.
    support::press(&mut app, KeyCode::PageDown);
    let paged = focus(&app);
    assert!(paged > 0, "PageDown did not move");
    support::press(&mut app, KeyCode::PageDown);
    assert!(focus(&app) >= paged, "PageDown wrapped");
    for _ in 0..3 {
        support::press(&mut app, KeyCode::PageUp);
    }
    assert_eq!(focus(&app), 0, "PageUp did not come back");
}

/// A notch over the settings scrolls the page and leaves its focus where it
/// was, and the file behind stays where it was: the page is what is in
/// front, and the wheel moves the view while the keys move the choice.
///
/// Deliberate break: `Layer::Settings` answering `false` in `scroll_layer`
/// again, which is what it did -- the page stayed put and the file
/// underneath scrolled, and with the first two assertions taken out the
/// third still fails on its own. And `Settings::scroll` stepping the focus
/// instead of scrolling the window, or scrolling it by items rather than
/// by rows (`window.scroll(rows)`), which goes three settings down.
#[test]
fn the_wheel_scrolls_the_settings_and_not_the_file_behind() {
    let _turn = crate::turn();
    let scratch = temporary("wheel");
    // A file longer than the screen behind it, so a notch that reached it
    // would show: `open`'s is four lines, which no notch can scroll.
    let mut app = App::new(vec![support::open_fixture("many_lines.rs")]);
    app.config_file_for_test(settings_file(&scratch));
    support::lay_out(&mut app, 66, 12);
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    support::render(&mut app, 66, 12);
    let page = |app: &App| app.settings().expect("the settings").window().top();
    let focus = |app: &App| app.settings().expect("the settings").focus();
    let behind = |app: &App| {
        app.current_buffer()
            .expect("the file behind")
            .viewport()
            .top
            .get()
    };
    let top = behind(&app);

    app.handle(Event::Scroll { rows: 3, at: None });
    support::render(&mut app, 66, 12);
    // One entry: the first is a heading, a name, what it does and a
    // blank, which is more than the three rows a notch is.
    assert_eq!(page(&app), 1, "a notch did not scroll the settings a row");
    assert_eq!(focus(&app), 0, "a notch moved the focus");
    assert_eq!(behind(&app), top, "a notch scrolled the file behind");

    for _ in 0..3 {
        app.handle(Event::Scroll { rows: -3, at: None });
    }
    support::render(&mut app, 66, 12);
    assert_eq!(page(&app), 0, "the wheel did not come back to the top");
    assert_eq!(behind(&app), top, "a notch scrolled the file behind");
}

/// Enter on a setting the wheel took off the screen brings it back, and
/// does nothing to it: a change made where the reader cannot see it is not
/// one they saw themselves make. The next enter acts.
///
/// Deliberate break: the `reach_for_the_focus` check taken out of
/// `Settings::handle_key`. The first enter opened the theme's list, over
/// a page that showed no theme.
#[test]
fn enter_on_a_setting_scrolled_away_shows_it_first() {
    let _turn = crate::turn();
    let scratch = temporary("enter-off-screen");
    let mut app = open(&settings_file(&scratch));
    support::render(&mut app, 66, 12);
    let page = |app: &App| app.settings().expect("the settings").window().top();
    for _ in 0..4 {
        app.handle(Event::Scroll { rows: 3, at: None });
    }
    support::render(&mut app, 66, 12);
    assert!(
        page(&app) > 1,
        "the wheel did not take the first setting away"
    );

    support::press(&mut app, KeyCode::Enter);
    support::render(&mut app, 66, 12);
    assert!(
        app.picker().is_none(),
        "enter acted on a setting off the screen"
    );
    assert_eq!(page(&app), 0, "enter did not bring the setting back");

    support::press(&mut app, KeyCode::Enter);
    assert!(
        app.picker().is_some(),
        "enter on the setting brought back did nothing"
    );
}

/// The row the focus is on is a row that is drawn.
///
/// The page is drawn into what the tabs and their rule leave off the top
/// and the foot and its rule leave off the bottom -- four rows fewer than
/// the editor -- and the window was settled against two of those four. So
/// the focus could walk two rows past the last one on screen before the
/// page moved under it, and for those two the reader was standing on a row
/// that was nowhere.
///
/// The keys page, because its rows are one row each under the layout's
/// entry: there "the row the focus is on" and "a row of the page" are
/// nearly the same count, so a step is a row and the arithmetic has
/// nowhere to hide.
///
/// Deliberate break: `room.1.saturating_sub(2)` back in `settle_rows`, or
/// `settings_room` handing back the editor's own size -- or `settle_rows`
/// counting the layout's entry as one row, as tall as a command.
#[test]
fn the_row_the_focus_is_on_is_a_row_that_is_drawn() {
    let _turn = crate::turn();
    let scratch = temporary("focus-drawn");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    assert!(app.settings().expect("the settings").on_keys());

    // Past the foot of the first screenful and well into the second, which
    // is where a window settled against the wrong height leaves the focus
    // behind.
    for step in 0..16 {
        let dump = support::render(&mut app, 76, 14);
        let settings = app.settings().expect("the settings");
        let rows = settings.key_rows();
        let focused = rows[settings.focus().min(rows.len() - 1)].name();
        assert!(
            support::text_block(&dump).contains(focused),
            "step {step}: the focus is on {focused:?}, which is not on screen:\n{dump}"
        );
        support::press(&mut app, KeyCode::Down);
    }
}

/// The agents page is cards, and the same keys walk them: forty of them
/// scroll, the ends are reachable, and a page moves by the cards that fit
/// rather than by a number of rows.
#[test]
fn the_agents_page_is_a_list_of_cards() {
    let _turn = crate::turn();
    let scratch = temporary("cards");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    // Onto the agents tab, which is the last one.
    support::press(&mut app, KeyCode::BackTab);
    assert!(app.settings().expect("the settings").on_agents());

    let agents: Vec<obelus_agent::Agent> = (0..12)
        .map(|index| obelus_agent::Agent {
            id: format!("agent-{index}"),
            name: format!("Agent {index}"),
            version: "1.0.0".to_string(),
            description: "One of several".to_string(),
            authors: vec!["Somebody".to_string()],
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: format!("agent-{index}@1.0.0"),
                arguments: Vec::new(),
            },
        })
        .collect();
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents,
        failure: None,
    }));

    let dump = support::render(&mut app, 76, 16);
    let text = support::text_block(&dump);
    assert!(
        text.contains("Agent 0") && text.contains("One of several"),
        "not a card:\n{dump}"
    );
    // Not all twelve: the page scrolls, and a card is several rows.
    assert!(
        !text.contains("Agent 11"),
        "twelve cards fitted a sixteen-row screen:\n{dump}"
    );

    // End reaches the last card, and it is on screen.
    support::press_control_key(&mut app, KeyCode::End);
    let dump = support::render(&mut app, 76, 16);
    assert!(
        support::text_block(&dump).contains("Agent 11"),
        "End did not bring the last card on screen:\n{dump}"
    );
    assert_eq!(app.settings().expect("the settings").focus(), 11);

    // And the filter is the name, not the description: every one of these
    // has the same description, and only one has this name.
    support::type_text(&mut app, "Agent 1");
    let showing = app
        .settings()
        .expect("the settings")
        .agents(&app.listed_agents())
        .len();
    assert_eq!(showing, 3, "not the names that match: Agent 1, 10, 11");
    support::type_text(&mut app, "0");
    assert_eq!(
        app.settings()
            .expect("the settings")
            .agents(&app.listed_agents())
            .len(),
        1
    );
    support::type_text(&mut app, " of several");
    assert_eq!(
        app.settings()
            .expect("the settings")
            .agents(&app.listed_agents())
            .len(),
        0,
        "the description was searched"
    );
}

/// And the cards have the bar every other list in Obelus has.
///
/// The page of settings drew one and the page of cards did not, so the one
/// page in Obelus whose rows are tallest and whose list is longest was the
/// one with nothing saying how much of it there was.
///
/// Both halves, because each passes with the other broken: a page with
/// more cards than screen has a bar down every row of it, and one with a
/// single card has none -- a track with no thumb on it is a control that
/// does not work.
///
/// Deliberate break: take the `scrollbar` call out, or drop the `total >
/// height` around it, or hand the cards the region's own width: a card
/// fills the row it is on, so it blanks the block the bar wrote there and
/// the page comes out with a hole in its bar.
///
/// What this asks of the bar is where it *starts* and that it has no hole
/// in it, rather than how long it is, because how long the page is is not
/// settled: the window is told the editor's height while the page is drawn
/// into what the tabs and the foot leave of it, two rows fewer -- so the
/// last card on screen is drawn a row or two past the rule over the foot,
/// and the page's body is not the bar's own extent. One question, and it
/// is not this one.
#[test]
fn the_cards_have_a_bar_where_there_is_somewhere_to_scroll() {
    let _turn = crate::turn();
    let scratch = temporary("card-bar");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::BackTab);
    assert!(app.settings().expect("the settings").on_agents());

    let listed = |count: usize| -> Vec<obelus_agent::Agent> {
        (0..count)
            .map(|index| obelus_agent::Agent {
                id: format!("agent-{index}"),
                name: format!("Agent {index}"),
                version: "1.0.0".to_string(),
                description: "One of several".to_string(),
                authors: vec!["Somebody".to_string()],
                license: "MIT".to_string(),
                website: None,
                icon: None,
                distribution: obelus_agent::Distribution::Node {
                    package: format!("agent-{index}@1.0.0"),
                    arguments: Vec::new(),
                },
            })
            .collect()
    };

    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: listed(12),
        failure: None,
    }));
    // Which rows of the page the bar is on.
    let barred = |dump: &str| -> Vec<bool> {
        body_of(dump)
            .iter()
            .map(|row| row.ends_with('\u{2588}'))
            .collect()
    };

    let dump = support::render(&mut app, 76, 16);
    let column = barred(&dump);
    assert!(column[0], "no bar at the top of the page:\n{dump}");
    let bar = column.iter().take_while(|on| **on).count();
    assert!(
        column[bar..].iter().all(|on| !on),
        "a hole in the bar:\n{dump}"
    );

    // And one card fits, so there is nothing to say.
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: listed(1),
        failure: None,
    }));
    let dump = support::render(&mut app, 76, 16);
    assert!(
        barred(&dump).iter().all(|on| !on),
        "a bar with nowhere to go:\n{dump}"
    );
}

/// The list is read on a thread -- both the cached copy and the fetched
/// one -- so opening the settings does no file reading and no waiting. A
/// fetch that fails says so on the page and lets the next visit try again:
/// a session that started with no network may have one later.
#[test]
fn a_failed_fetch_says_so_and_is_tried_again() {
    let _turn = crate::turn();
    let scratch = temporary("registry");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::BackTab);
    assert!(app.settings().expect("the settings").on_agents());

    // Nothing has arrived yet: the page says what it is doing.
    let dump = support::render(&mut app, 70, 12);
    assert!(
        support::text_block(&dump).contains("Fetching the list of agents"),
        "not the waiting page:\n{dump}"
    );
    assert_eq!(app.registry_failure(), None);

    // It failed, and there was nothing cached: the page says that instead,
    // because "fetching" would be a lie by now.
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: Vec::new(),
        failure: Some("dns error: no such host".to_string()),
    }));
    let dump = support::render(&mut app, 70, 12);
    assert!(
        support::text_block(&dump).contains("Could not fetch"),
        "the page still says it is fetching:\n{dump}"
    );
    assert_eq!(app.registry_failure(), Some("dns error: no such host"));

    // Reopening the page tries again, which shows as the reason going
    // away: a session that started with no network may have one by now.
    support::press(&mut app, KeyCode::Esc);
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    assert_eq!(
        app.registry_failure(),
        None,
        "reopening the page did not try again"
    );
    support::press(&mut app, KeyCode::BackTab);

    // An empty answer with nothing wrong leaves whatever list there is:
    // the cached one arriving after the fetched one must not wipe it.
    let one = obelus_agent::Agent {
        id: "one".to_string(),
        name: "The One".to_string(),
        version: "1.0.0".to_string(),
        description: "An agent".to_string(),
        authors: vec!["Someone".to_string()],
        license: "MIT".to_string(),
        website: None,
        icon: None,
        distribution: obelus_agent::Distribution::Node {
            package: "one@1.0.0".to_string(),
            arguments: Vec::new(),
        },
    };
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: vec![one.clone()],
        failure: None,
    }));
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: Vec::new(),
        failure: None,
    }));
    let dump = support::render(&mut app, 70, 12);
    assert!(
        support::text_block(&dump).contains("The One"),
        "an empty answer wiped the list:\n{dump}"
    );

    // And the list arriving later clears it, whichever visit fetched it.
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: vec![one],
        failure: None,
    }));
    assert_eq!(app.registry_failure(), None);
    let dump = support::render(&mut app, 70, 12);
    assert!(
        support::text_block(&dump).contains("The One"),
        "the list did not replace the reason:\n{dump}"
    );
}

/// The window of cards moves only when the focus leaves it.
///
/// Worked out from the focus each frame instead, the focused card sits as
/// low on the screen as it will go -- so every step up scrolls, and the
/// page slides under a reader who is nowhere near its edge.
#[test]
fn the_cards_scroll_only_at_an_edge() {
    let _turn = crate::turn();
    let scratch = temporary("window");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::BackTab);

    let agents: Vec<obelus_agent::Agent> = (0..12)
        .map(|index| obelus_agent::Agent {
            id: format!("agent-{index}"),
            name: format!("Agent {index}"),
            version: "1.0.0".to_string(),
            description: "One of several".to_string(),
            authors: vec!["Somebody".to_string()],
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: format!("agent-{index}@1.0.0"),
                arguments: Vec::new(),
            },
        })
        .collect();
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents,
        failure: None,
    }));

    // A step, then the frame it produces: the window is settled against the
    // room the page has, which only a frame knows.
    let step = |app: &mut obelus_app::app::App, key: KeyCode| {
        support::press(app, key);
        let dump = support::render(app, 76, 17);
        (app.settings().expect("the settings").top(), dump)
    };

    // Every card is four rows, so three whole ones fit the thirteen this
    // screen leaves the page -- the tabs and their rule off the top, the
    // filter and the rule over it off the bottom -- counted by their last row,
    // because the fourth card's name is drawn in the row left over.
    // Asserted rather than assumed: the whole point is where the fourth
    // step lands.
    let dump = support::render(&mut app, 76, 17);
    let whole = support::text_block(&dump)
        .matches("1.0.0 \u{b7} Somebody \u{b7} MIT")
        .count();
    assert_eq!(whole, 3, "not three whole cards:\n{dump}");

    // Down within the window moves nothing.
    for expected in 1..3 {
        let (top, dump) = step(&mut app, KeyCode::Down);
        assert_eq!(top, 0, "the page scrolled at card {expected}:\n{dump}");
        assert!(support::text_block(&dump).contains("Agent 0"));
    }

    // The fourth card is off the window, so the window moves -- by one
    // card, not by a screenful.
    let (top, dump) = step(&mut app, KeyCode::Down);
    assert_eq!(top, 1, "the page did not scroll:\n{dump}");
    let text = support::text_block(&dump);
    assert!(!text.contains("Agent 0"), "it scrolled by less:\n{dump}");
    assert!(text.contains("Agent 3"), "the focused card is off:\n{dump}");

    // Back up. The focused card is inside the window, so the window stays
    // where it is: this is the one a window derived from the focus got
    // wrong, by putting the focused card at the bottom every time.
    for _ in 0..2 {
        let (top, dump) = step(&mut app, KeyCode::Up);
        assert_eq!(top, 1, "going up scrolled from the middle:\n{dump}");
        // On the screen and not only in the number: a view that works the
        // window out from the focus keeps a correct `top` and draws
        // something else.
        let text = support::text_block(&dump);
        assert!(!text.contains("Agent 0"), "going up scrolled:\n{dump}");
        assert!(text.contains("Agent 3"), "going up scrolled:\n{dump}");
    }

    // Now the focus is the window's first card, and one more step moves it.
    let (top, dump) = step(&mut app, KeyCode::Up);
    assert_eq!(top, 0, "the window did not follow the focus up:\n{dump}");
    assert!(support::text_block(&dump).contains("Agent 0"));
}

/// The first agent to install is the one Obelus talks to, and the next one
/// does not take its place.
///
/// The reader pressed the button on a machine with nothing active, so what
/// they want is that agent; a second install is not a request to be
/// switched over, and only one can be active at a time.
///
/// Driven by the event the installing thread sends rather than by pressing
/// the button, because pressing it runs `npm`.
#[test]
fn the_first_agent_installed_is_the_one_in_use() {
    let _turn = crate::turn();
    let scratch = temporary("installed");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let root = file.with_file_name("agents");
    app.agents_root_for_test(root.clone());

    let agents: Vec<obelus_agent::Agent> = (0..2)
        .map(|index| obelus_agent::Agent {
            id: format!("agent-{index}"),
            name: format!("Agent {index}"),
            version: "1.0.0".to_string(),
            description: "One of two".to_string(),
            authors: vec!["Somebody".to_string()],
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: format!("agent-{index}@1.0.0"),
                arguments: Vec::new(),
            },
        })
        .collect();
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents,
        failure: None,
    }));
    assert!(
        app.config().agent.is_empty(),
        "one was active before any install"
    );

    // An install that failed activates nothing. There is nothing to talk
    // to, and a card that says both "Failed" and "active" says nothing.
    app.handle(Event::Agent(obelus_agent::Event::Installed {
        id: "agent-0".to_string(),
        failure: Some("npm is not on the path".to_string()),
    }));
    assert!(
        app.config().agent.is_empty(),
        "a failed install was activated"
    );

    // Nor does one that says it worked and left no record behind. The
    // record is the proof, and this is the state a reader was stuck in
    // once: the settings named an agent, the card said "active", and
    // nothing could be started.
    app.handle(Event::Agent(obelus_agent::Event::Installed {
        id: "agent-0".to_string(),
        failure: None,
    }));
    assert!(
        app.config().agent.is_empty(),
        "an agent with nothing installed under its name was activated"
    );

    // The first one that works becomes active, and the file says so
    // -- a choice that is gone tomorrow was a preview rather than a choice.
    installed(&root, "agent-0", "1.0.0");
    app.handle(Event::Agent(obelus_agent::Event::Installed {
        id: "agent-0".to_string(),
        failure: None,
    }));
    assert_eq!(app.config().agent, vec!["agent-0"]);
    assert_eq!(
        obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file")).agent,
        vec!["agent-0"],
    );

    // And the next one does not auto-activate once one is active.
    installed(&root, "agent-1", "1.0.0");
    app.handle(Event::Agent(obelus_agent::Event::Installed {
        id: "agent-1".to_string(),
        failure: None,
    }));
    assert_eq!(
        app.config().agent,
        vec!["agent-0"],
        "the second install took over"
    );
}

/// What a finished install leaves behind: something to run, and the record
/// that says so.
fn installed(root: &std::path::Path, id: &str, version: &str) {
    let home = obelus_agent::home(id, root).expect("a directory for it");
    std::fs::create_dir_all(&home).expect("a directory");
    let program = home.join("run-me");
    std::fs::write(&program, "").expect("a program");
    obelus_agent::remember(id, &program, &[], version, root).expect("the record");
}

/// An agent the settings name and the machine does not have is not active,
/// whatever the settings say: the card offers to install it.
///
/// The state a reader was stuck in. Obelus decided an agent was installed by
/// looking at what `npm` had left lying about, and npm builds its project in an
/// order of its own -- so a run that was killed halfway left a directory
/// that looked finished. The card then read "active" over an agent nothing
/// could start, and the only button on it was the one that turned it off.
#[test]
fn an_agent_that_is_not_installed_is_not_in_use() {
    let _turn = crate::turn();
    let scratch = temporary("stuck");
    let file = settings_file(&scratch);
    // The settings say an agent is in use, from some earlier session.
    std::fs::write(&file, "agent = \"agent-0\"\n").expect("the file");
    let mut app = open(&file);
    let root = file.with_file_name("agents");
    app.agents_root_for_test(root.clone());
    assert_eq!(app.config().agent, vec!["agent-0"]);

    // And npm's project is all there, exactly as an interrupted install leaves
    // it -- a manifest, and the link to the program.
    let home = obelus_agent::home("agent-0", &root).expect("a directory for it");
    let package = home.join("node_modules").join("agent-0");
    std::fs::create_dir_all(&package).expect("a directory");
    std::fs::write(
        package.join("package.json"),
        "{\"version\":\"1.0.0\",\"bin\":\"agent.js\"}",
    )
    .expect("a manifest");
    let binaries = home.join("node_modules").join(".bin");
    std::fs::create_dir_all(&binaries).expect("a directory");
    std::fs::write(binaries.join("agent-0"), "").expect("a program");

    support::press(&mut app, KeyCode::BackTab);
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: vec![obelus_agent::Agent {
            id: "agent-0".to_string(),
            name: "Agent 0".to_string(),
            version: "1.0.0".to_string(),
            description: "The one that got away".to_string(),
            authors: Vec::new(),
            license: String::new(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: "agent-0@1.0.0".to_string(),
                arguments: Vec::new(),
            },
        }],
        failure: None,
    }));

    let dump = support::render(&mut app, 76, 16);
    let text = support::text_block(&dump);
    assert!(
        text.contains("Install"),
        "the card does not offer to install it:\n{dump}"
    );
    assert!(
        !text.contains("Active"),
        "the card says it is in use:\n{dump}"
    );

    // And once the record is there, it is what it always said it was.
    installed(&root, "agent-0", "1.0.0");
    let dump = support::render(&mut app, 76, 16);
    assert!(
        support::text_block(&dump).contains("Active"),
        "a finished install is not in use:\n{dump}"
    );
}

/// A command's key is moved on the keys page, and the table it changes is
/// the one Obelus is running on.
#[test]
fn a_command_can_be_put_on_another_key() {
    use crossterm::event::KeyModifiers;
    use obelus_command::Command;
    use obelus_keymap::KeyChord;

    let _taken = crate::turn();
    let scratch = temporary("bind");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    // The keys tab, which is one across: settings, keys, agents.
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "choose-theme");
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("choose-theme"),
        "the keys page does not list the commands:\n{dump}"
    );
    // It has no key at all, which is what makes it worth binding -- and
    // adding one is `ctrl+enter`, there being nothing for enter to change.
    assert_eq!(app.keymap().chord_for(Command::ThemeSelect), None);

    support::press_control_key(&mut app, KeyCode::Enter);
    let asking = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&asking).contains("Press a key"),
        "the row does not say what it is waiting for:\n{asking}"
    );

    support::press_alt_key(&mut app, KeyCode::Char('j'));
    assert_eq!(
        app.keymap().chord_for(Command::ThemeSelect),
        Some(KeyChord::new(KeyCode::Char('j'), KeyModifiers::ALT)),
        "the command is not on the key that was pressed"
    );
    // Written down, so it is still bound tomorrow.
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(
        // In the spelling the screen shows, which is the only one there
        // is: a file and a screen that wrote a name two ways would be two
        // names.
        written.contains("choose-theme") && written.contains("Alt+j"),
        "the binding is not in the file:\n{written}"
    );
    // And the row says so where it said "press a key".
    let bound = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&bound).contains("Color theme"),
        "the row did not go back to saying what the command does:\n{bound}"
    );

    // Live, not merely stored: the key runs the command now.
    support::press(&mut app, KeyCode::Esc);
    support::press_alt_key(&mut app, KeyCode::Char('j'));
    assert!(
        app.picker()
            .is_some_and(|picker| picker.matches().any(|item| item.label.contains("dark"))),
        "the new key did not run the command"
    );
}

/// A key that already means something keeps meaning it, and the row says
/// what has it.
#[test]
fn a_key_that_is_taken_says_so_on_the_row() {
    use crossterm::event::KeyModifiers;
    use obelus_command::Command;

    let _taken = crate::turn();
    let scratch = temporary("taken");
    let mut app = open(&settings_file(&scratch));
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "choose-theme");
    // It has no key, so one is added: `ctrl+enter`.
    support::press_control_key(&mut app, KeyCode::Enter);

    // `ctrl+p` is the palette's, and it stays the palette's.
    support::press_control(&mut app, 'p');
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("run-command"),
        "the row does not say what has the key:\n{dump}"
    );
    assert_eq!(app.keymap().chord_for(Command::ThemeSelect), None);
    assert_eq!(
        app.keymap().chord_for(Command::CommandPalette),
        Some(obelus_keymap::KeyChord::new(
            KeyCode::Char('p'),
            KeyModifiers::CONTROL
        )),
        "the key was taken from the command that had it"
    );
    // Still waiting, so the reader can press another one.
    assert!(
        app.settings()
            .is_some_and(|settings| settings.binding() == Some(Command::ThemeSelect)),
        "the row gave up on the reader"
    );

    // Escape gives up on the row and not on the page: the nearest thing
    // first, like everywhere else.
    support::press(&mut app, KeyCode::Esc);
    assert!(
        app.settings()
            .is_some_and(|settings| settings.binding().is_none()),
        "escape did not leave the row"
    );
    assert!(app.settings().is_some(), "escape closed the whole page");
}

/// A key that could never fire is refused on the row, and the row goes on
/// waiting.
///
/// Every one of these would leave the reader with a binding that does
/// nothing anywhere: the arrows never reach the key table at all -- the
/// editor takes them -- tab is every list's own, and a bare letter is what
/// typing will mean. What only some terminal cannot send, `ctrl+i` among
/// them, is the reader's to know, and binds.
#[test]
fn a_key_that_could_never_fire_is_refused() {
    use crossterm::event::{KeyEvent, KeyModifiers};
    use obelus_app::event::Event;
    use obelus_command::Command;

    let _taken = crate::turn();
    let scratch = temporary("never");
    let mut app = open(&settings_file(&scratch));
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "choose-theme");
    // It has no key, so one is added: `ctrl+enter`.
    support::press_control_key(&mut app, KeyCode::Enter);

    for (code, modifiers, why) in [
        (KeyCode::Up, KeyModifiers::NONE, "reserved for moving"),
        (KeyCode::PageDown, KeyModifiers::NONE, "reserved for moving"),
        (KeyCode::Char('z'), KeyModifiers::NONE, "for typing"),
        // The front of the reason, which is what a row this narrow has
        // room for once the key is spelled out rather than drawn.
        (KeyCode::Tab, KeyModifiers::NONE, "reserved for lists"),
    ] {
        app.handle(Event::Key(KeyEvent::new(code, modifiers)));
        let dump = support::render(&mut app, 66, 12);
        let said = support::text_block(&dump).to_lowercase();
        assert!(
            said.contains(&why.to_lowercase()),
            "the row does not say why {code:?} will not do:\n{dump}"
        );
        assert_eq!(
            app.keymap().chord_for(Command::ThemeSelect),
            None,
            "{code:?} was bound, and it could never fire"
        );
        assert!(
            app.settings()
                .is_some_and(|settings| settings.binding() == Some(Command::ThemeSelect)),
            "the row gave up on the reader after {code:?}"
        );
    }

    // And a key from one of the families is taken, from the same row: the
    // refusals did not leave it in a state where nothing works. `alt+z`,
    // because it only has to be a chord nothing has spoken for -- a test
    // that borrows an interesting key has to be rewritten the day that key
    // is earned, which is what `f12` did here.
    support::press_alt(&mut app, 'z');
    assert!(
        app.keymap().chord_for(Command::ThemeSelect).is_some(),
        "the row would not take a key it should"
    );
}

/// `alt+backspace` takes a command's key away, which is a decision like
/// any other.
#[test]
fn alt_backspace_takes_a_key_away() {
    use obelus_command::Command;

    let _taken = crate::turn();
    let scratch = temporary("unbind");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "close-document");
    support::press(&mut app, KeyCode::Enter);
    support::press_alt_key(&mut app, KeyCode::Backspace);

    assert_eq!(app.keymap().chord_for(Command::DocumentClose), None);
    // Both of its bindings: the same command in the list of open files
    // closes the file on the row, and a reader who took its key away meant
    // both.
    assert!(
        !app.keymap()
            .bindings()
            .iter()
            .any(|binding| binding.command == Command::DocumentClose),
        "one of the command's keys survived"
    );
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(
        written.contains("close-document"),
        "the key taken away is not in the file:\n{written}"
    );
}

/// Every key a command is on is a row of its own, ending against the
/// column's right edge, and only the first carries the command's name --
/// and the command after it starts on the row after that.
///
/// Among other commands, because a row with no name was once counted as no
/// row at all, and the next command was drawn over the second key: with
/// the one command on the page there was nothing to draw over it.
///
/// Broken deliberately three ways: by listing one row a command, as the
/// page did (`Alt+Shift+p` was nowhere on it); by writing the key from the
/// column's left edge again (the two keys did not end in a line); and by
/// counting a nameless row as no rows (the next command covered it).
#[test]
fn every_key_of_a_command_is_a_row_of_its_own() {
    use obelus_component::settings::KeyRow;

    let _taken = crate::turn();
    let scratch = temporary("several-rows");
    let file = settings_file(&scratch);
    std::fs::write(&file, "keys_from = \"vscode\"\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    // Every command has a hyphen, so the page is all of them.
    support::type_text(&mut app, "-");
    // Onto the command after `run-command`'s last row, so the window
    // has both of its rows and the one that follows them.
    let rows = app.settings().expect("the settings").key_rows();
    let after = rows
        .iter()
        .rposition(|row| {
            matches!(
                row,
                KeyRow::Key {
                    command: Command::CommandPalette,
                    ..
                }
            )
        })
        .expect("the command's rows")
        + 1;
    while app.settings().expect("the settings").focus() < after {
        support::press(&mut app, KeyCode::Down);
    }
    let dump = support::render(&mut app, 80, 16);
    let rows: Vec<&str> = support::text_block(&dump)
        .lines()
        .map(|row| row.split_once('|').map_or(row, |(_, cells)| cells))
        .collect();
    let first = rows
        .iter()
        .position(|row| row.contains("run-command"))
        .unwrap_or_else(|| panic!("no row for the command:\n{dump}"));
    let second = rows[first + 1];
    assert!(rows[first].contains("Ctrl+Shift+p"), "{dump}");
    assert!(second.contains("Alt+Shift+p"), "{dump}");
    assert!(
        !second.contains("run-command"),
        "the name is said twice:\n{dump}"
    );
    let end = |row: &str, key: &str| row.find(key).map(|at| at + key.len());
    assert_eq!(
        end(rows[first], "Ctrl+Shift+p"),
        end(second, "Alt+Shift+p"),
        "the keys do not end in a line:\n{dump}"
    );
    // And the next command on the row after, its name in the first column.
    assert!(
        rows.get(first + 2)
            .and_then(|row| row.chars().nth(1))
            .is_some_and(|character| character.is_ascii_lowercase()),
        "the next command is not on the row after:\n{dump}"
    );
}

/// Enter on a key changes that key: the one pressed takes its place, and
/// the command's other keys stay.
///
/// And while it waits the row says the one key that does something
/// else there, taking the key away, and not escape, which backs out here
/// as everywhere: the palette cannot say it, because a row waiting for its
/// key takes the palette's key too.
///
/// Broken deliberately by adding the key pressed rather than putting it in
/// the row's place, as the page did: `ctrl+y` stayed. And apart, by naming
/// escape on the row: `Back` was there.
#[test]
fn enter_on_a_key_changes_it() {
    use obelus_command::Command;
    use obelus_keymap::KeyChord;

    let _taken = crate::turn();
    let scratch = temporary("change-a-key");
    let file = settings_file(&scratch);
    std::fs::write(&file, "[keys]\nredo = [\"ctrl+y\", \"alt+y\"]\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "redo");
    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, 100, 12);
    let row = support::text_block(&dump)
        .lines()
        .find(|row| row.contains("Press the new key"))
        .unwrap_or_else(|| panic!("the row does not say it is waiting:\n{dump}"))
        .to_string();
    let remove = KeyChord::new(KeyCode::Backspace, KeyModifiers::ALT).label();
    assert!(row.contains(&remove), "{row}");
    assert!(!row.contains("Esc"), "{row}");
    support::press_alt(&mut app, 'z');

    let chord = |key: &str| KeyChord::parse(key).expect("a key");
    assert_eq!(
        app.keymap().chords_for(Command::Redo),
        [chord("alt+z"), chord("alt+y")]
    );
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(
        written.contains("redo = [\"Alt+z\", \"Alt+y\"]"),
        "the file does not say the keys:\n{written}"
    );
}

/// `ctrl+enter` on a command's row puts it on one more key, after the ones
/// it has, and the foot says so; enter changes a key and control adds one,
/// so `alt+enter` is not a second way to add.
///
/// Broken deliberately three ways: by taking `alt+enter` as adding too (the
/// row waited after it), by leaving `Ctrl+Enter` off a command with no key
/// (the foot did not offer it there), and by offering enter there anyway
/// (the foot said `Change` over nothing to change).
#[test]
fn control_and_enter_adds_a_key() {
    use crossterm::event::{KeyEvent, KeyModifiers};
    use obelus_app::event::Event;
    use obelus_keymap::KeyChord;

    let _taken = crate::turn();
    let scratch = temporary("add-a-key");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "redo");
    let enter_with = |app: &mut App, modifiers| {
        app.handle(Event::Key(KeyEvent::new(KeyCode::Enter, modifiers)));
    };
    enter_with(&mut app, KeyModifiers::CONTROL);
    support::press_alt(&mut app, 'z');
    let chord = |key: &str| KeyChord::parse(key).expect("a key");
    assert_eq!(
        app.keymap().chords_for(Command::Redo),
        [chord("ctrl+y"), chord("alt+z")]
    );
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(
        written.contains("redo = [\"Ctrl+y\", \"Alt+z\"]"),
        "the file does not say both keys:\n{written}"
    );

    enter_with(&mut app, KeyModifiers::ALT);
    assert!(
        app.settings()
            .is_some_and(|settings| settings.binding().is_none()),
        "alt+enter added a key as well"
    );

    // And on a command with no key, where enter would put one too.
    support::press(&mut app, KeyCode::Esc);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "new-file");
    let usable = support::usable_here(&mut app);
    assert!(usable.contains(&"Add key".to_string()), "{usable:?}");
    // And not enter, which has nothing to change there.
    assert!(!usable.contains(&"Change".to_string()), "{usable:?}");
}

/// The keys page has two enters, so the filter's row says them -- both on
/// a command with a key, and only adding on one without, where enter has
/// nothing to change.
///
/// Broken deliberately by not handing the page's keys to the filter's row
/// (`render_filter` given none): neither word is anywhere on the page.
#[test]
fn a_command_s_row_says_its_two_enters() {
    let _taken = crate::turn();
    let scratch = temporary("two-enters-on-a-key");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "redo");
    let screen = support::render(&mut app, 120, 24);
    let row = screen
        .lines()
        .find(|line| line.contains("Add key"))
        .unwrap_or_else(|| panic!("no row says what ctrl+enter does:\n{screen}"));
    assert!(row.contains("Change"), "{row:?}");

    support::press(&mut app, KeyCode::Esc);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "new-file");
    let screen = support::render(&mut app, 120, 24);
    let row = screen
        .lines()
        .find(|line| line.contains("Add key"))
        .unwrap_or_else(|| panic!("no row says what ctrl+enter does:\n{screen}"));
    assert!(!row.contains("Change"), "{row:?}");
}

/// `alt+backspace` takes away the key on the row the reader is on, and only
/// that one; on a command with no key, enter does nothing -- there is
/// nothing to change -- and a row waiting to add a key has nothing to take
/// away, and goes on waiting.
///
/// Broken deliberately three ways: by taking every key away, as the page
/// did (`Ctrl+Shift+p` went too); by letting enter wait on a row with no
/// key (the row was waiting); and by giving up on a row adding a key at
/// an `alt+backspace` (the row stopped waiting).
#[test]
fn alt_backspace_takes_away_the_key_on_its_row() {
    use obelus_command::Command;
    use obelus_keymap::KeyChord;

    let _taken = crate::turn();
    let scratch = temporary("remove-a-key");
    let file = settings_file(&scratch);
    std::fs::write(&file, "keys_from = \"vscode\"\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "run-command");
    // The layout's row first, then the command's two.
    let rows = app.settings().expect("the settings").key_rows();
    let second = rows
        .iter()
        .position(|row| {
            matches!(
                row,
                obelus_component::settings::KeyRow::Key {
                    command: Command::CommandPalette,
                    slot: 1
                }
            )
        })
        .expect("the second key's row");
    while app.settings().expect("the settings").focus() < second {
        support::press(&mut app, KeyCode::Down);
    }
    support::press(&mut app, KeyCode::Enter);
    support::press_alt_key(&mut app, KeyCode::Backspace);
    assert_eq!(
        app.keymap().chords_for(Command::CommandPalette),
        [KeyChord::parse("ctrl+shift+p").expect("a key")]
    );

    // A command on no key: delete has nothing to take.
    support::press(&mut app, KeyCode::Esc);
    let _ = std::fs::write(&file, "keys_from = \"vscode\"\n");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "new-file");
    support::press(&mut app, KeyCode::Enter);
    assert!(
        app.settings()
            .is_some_and(|settings| settings.binding().is_none()),
        "enter waited on a command with no key to change"
    );
    app.handle(obelus_app::event::Event::Key(
        crossterm::event::KeyEvent::new(KeyCode::Enter, crossterm::event::KeyModifiers::CONTROL),
    ));
    support::press_alt_key(&mut app, KeyCode::Backspace);
    assert!(
        app.settings()
            .is_some_and(|settings| settings.binding() == Some(Command::FileNew)),
        "the row gave up waiting"
    );
}

/// A key bound on the page goes into the reader's own file, and nothing of
/// the project's goes with it.
///
/// Broken deliberately by saving the layered settings rather than the
/// reader's, as the page did: the project's `wrap = true` was written into
/// the reader's file.
#[test]
fn a_key_bound_writes_the_readers_file_and_nothing_of_the_projects() {
    let _taken = crate::turn();
    let scratch = project("keys-layers", "wrap = true\n");
    let mine = temporary("keys-layers-mine");
    let file = settings_file(&mine);
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 66, 12);
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "redo");
    support::press(&mut app, KeyCode::Enter);
    support::press_alt(&mut app, 'z');
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(
        !written.contains("wrap = true"),
        "the project's setting was written: {written}"
    );
    assert!(written.contains("redo = \"Alt+z\""), "{written}");
}

/// A key bound on the page is still bound after another setting changes,
/// because the table is built again from the reader's layer.
///
/// Broken deliberately by putting the key into the layered settings rather
/// than the reader's own: flipping the blame margin built the table again
/// from the reader's, and redo went back to `ctrl+y`.
#[test]
fn a_key_bound_outlives_the_next_setting() {
    use obelus_keymap::KeyChord;

    let _taken = crate::turn();
    let scratch = temporary("keys-outlive");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "redo");
    support::press(&mut app, KeyCode::Enter);
    support::press_alt(&mut app, 'z');
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    support::type_text(&mut app, "blame");
    let before = app.config().blame_margin;
    support::press(&mut app, KeyCode::Enter);
    assert_ne!(app.config().blame_margin, before, "no setting was changed");
    assert_eq!(
        app.keymap().chords_for(Command::Redo),
        [KeyChord::parse("alt+z").expect("a key")]
    );
}

/// A file that will not read is not written over by a key bound on the
/// page, and the page says the key was not kept.
///
/// Broken deliberately by taking the `readable` guard out of `rebind`: the
/// file became nothing but the new key.
#[test]
fn a_key_bound_does_not_write_over_a_file_that_will_not_read() {
    let _taken = crate::turn();
    let scratch = temporary("keys-unreadable");
    let file = settings_file(&scratch);
    let before = "theme = \"light\"\nwrap = [\n";
    std::fs::write(&file, before).expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "redo");
    support::press(&mut app, KeyCode::Enter);
    support::press_alt(&mut app, 'z');
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), before);
    assert!(
        app.note().is_some_and(|note| note.starts_with("Not saved")),
        "nothing said the key was not kept: {:?}",
        app.note()
    );
}

/// A command whose keys were all taken away, then given one, has it in
/// every context the layout had the command in -- a terminal's palette
/// included.
///
/// Broken deliberately by patching the table as the page did: the key the
/// palette got back was the file's alone, and in a terminal it did nothing.
#[test]
fn a_key_given_back_is_in_every_context_the_command_was() {
    use crossterm::event::{KeyEvent, KeyModifiers};
    use obelus_keymap::Context;

    let _taken = crate::turn();
    let scratch = temporary("given-back");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "run-command");
    support::press(&mut app, KeyCode::Enter);
    support::press_alt_key(&mut app, KeyCode::Backspace);
    assert!(app.keymap().chords_for(Command::CommandPalette).is_empty());
    support::press_control_key(&mut app, KeyCode::Enter);
    support::press_alt(&mut app, 'z');
    let alt_z = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::ALT);
    for context in [Context::Normal, Context::Terminal] {
        assert_eq!(
            app.keymap().lookup(&alt_z, context),
            Some(Command::CommandPalette),
            "{context:?}"
        );
    }
}

/// A key of a line that will not do is said about that key, and the line's
/// other keys bind: the mark does not say nothing was bound when something
/// was.
///
/// Broken deliberately by saying it of the line, as the marks did --
/// "Nothing is bound to `redo`" over a line that had put redo on `alt+y`.
#[test]
fn a_bad_key_on_a_line_is_said_of_the_key() {
    use obelus_keymap::KeyChord;

    let _taken = crate::turn();
    let scratch = temporary("bad-key-of-several");
    let file = settings_file(&scratch);
    std::fs::write(&file, "[keys]\nredo = [\"nope\", \"alt+y\"]\n").expect("the file");
    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&file).expect("opening the settings file"),
    ]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 72, 24);
    let said: Vec<String> = app
        .problems()
        .map(|problem| problem.message.clone())
        .collect();
    assert_eq!(said, ["No key is called `nope`"]);
    assert_eq!(
        app.keymap().chords_for(Command::Redo),
        [KeyChord::parse("alt+y").expect("a key")]
    );
}

/// Taking a command's last key away leaves the focus on that command, on
/// the row that is left, rather than on the next command.
///
/// Broken deliberately by keeping the focus's index as it was when the rows
/// change, as the page did: it landed on the command after.
#[test]
fn taking_a_key_away_leaves_the_focus_on_its_command() {
    use obelus_component::settings::KeyRow;

    let _taken = crate::turn();
    let scratch = temporary("focus-stays");
    let file = settings_file(&scratch);
    std::fs::write(&file, "keys_from = \"vscode\"\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "-");
    let rows = app.settings().expect("the settings").key_rows();
    let second = rows
        .iter()
        .position(|row| {
            matches!(
                row,
                KeyRow::Key {
                    command: Command::CommandPalette,
                    slot: 1
                }
            )
        })
        .expect("the second key's row");
    while app.settings().expect("the settings").focus() < second {
        support::press(&mut app, KeyCode::Down);
    }
    support::press(&mut app, KeyCode::Enter);
    support::press_alt_key(&mut app, KeyCode::Backspace);
    let settings = app.settings().expect("the settings");
    assert!(
        matches!(
            settings.key_rows().get(settings.focus()),
            Some(KeyRow::Key {
                command: Command::CommandPalette,
                slot: 0
            })
        ),
        "the focus left the command: {:?}",
        settings.key_rows().get(settings.focus())
    );
}

/// A press on a tab while a row waits for its key does nothing: it is not
/// the tab key taken for the row, and the page stays on the keys.
///
/// Broken deliberately by letting presses through while a row waits: the
/// press was refused on the row as `Tab`.
#[test]
fn a_press_on_a_tab_while_a_row_waits_does_nothing() {
    use obelus_app::event::{Event, Pointer};

    let _taken = crate::turn();
    let scratch = temporary("press-tab-waits");
    let mut app = open(&settings_file(&scratch));
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "redo");
    support::press(&mut app, KeyCode::Enter);
    let area = app.editor_area_for_test();
    // The first tab, on the page's first row.
    app.handle(Event::Pointer {
        kind: Pointer::Pressed,
        x: area.x + 3,
        y: area.y,
    });
    let settings = app.settings().expect("the settings");
    assert!(settings.on_keys(), "a press moved the page off the keys");
    assert_eq!(
        settings.binding(),
        Some(Command::Redo),
        "the row stopped waiting"
    );
    assert!(settings.refused().is_none(), "a press was taken as a key");
}

/// A command whose keys are not its layout's says so beside its name,
/// and one whose line says what the layout says anyway does not.
///
/// Broken deliberately twice: by marking nothing (redo was not marked), and
/// by marking every command that has a key rather than asking the layout
/// (run-command, whose line is VS Code's own keys, was marked).
#[test]
fn a_command_off_its_layout_is_marked_changed() {
    let _taken = crate::turn();
    let scratch = temporary("marked-changed");
    let file = settings_file(&scratch);
    std::fs::write(
        &file,
        "keys_from = \"vscode\"\n\n[keys]\nredo = \"alt+z\"\n\
         run-command = [\"ctrl+shift+p\", \"alt+shift+p\"]\n",
    )
    .expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    let row_of = |app: &mut App, name: &str| {
        let dump = support::render(app, 80, 16);
        support::text_block(&dump)
            .lines()
            .find(|row| row.contains(name))
            .unwrap_or_default()
            .to_string()
    };
    support::type_text(&mut app, "redo");
    assert!(
        row_of(&mut app, "redo").contains("Changed"),
        "{}",
        row_of(&mut app, "redo")
    );
    for _ in 0.."redo".len() {
        support::press(&mut app, KeyCode::Backspace);
    }
    support::type_text(&mut app, "run-command");
    let row = row_of(&mut app, "run-command");
    assert!(!row.contains("Changed"), "{row}");
}

/// `alt+backspace` takes away the key on the row the reader is on at once,
/// with no enter first.
///
/// Broken deliberately by taking it only while a row waits, as the page
/// did: the key stayed.
#[test]
fn alt_backspace_takes_a_key_away_at_once() {
    use obelus_component::settings::KeyRow;
    use obelus_keymap::KeyChord;

    let _taken = crate::turn();
    let scratch = temporary("delete-at-once");
    let file = settings_file(&scratch);
    std::fs::write(&file, "keys_from = \"vscode\"\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "run-command");
    let rows = app.settings().expect("the settings").key_rows();
    let second = rows
        .iter()
        .position(|row| {
            matches!(
                row,
                KeyRow::Key {
                    command: Command::CommandPalette,
                    slot: 1
                }
            )
        })
        .expect("the second key's row");
    while app.settings().expect("the settings").focus() < second {
        support::press(&mut app, KeyCode::Down);
    }
    support::press_alt_key(&mut app, KeyCode::Backspace);
    assert_eq!(
        app.keymap().chords_for(Command::CommandPalette),
        [KeyChord::parse("ctrl+shift+p").expect("a key")]
    );
}

/// `alt+r` puts the command the reader is on back on its layout's keys,
/// taking its line out of the file; and the foot offers it only on a
/// command that is off them.
///
/// Broken deliberately twice: by doing nothing with it (redo stayed on
/// `alt+z`), and by offering it on every command (the foot said `Reset`
/// over undo, which is its layout's).
#[test]
fn alt_r_puts_a_command_back() {
    use obelus_keymap::{Keymap, Layout};

    let _taken = crate::turn();
    let scratch = temporary("reset-one");
    let file = settings_file(&scratch);
    std::fs::write(&file, "[keys]\nredo = \"alt+z\"\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "undo");
    // Undo is its layout's; redo, under it in this filter, is not -- so
    // the palette offers every key back but not this one.
    let said = support::usable_here(&mut app);
    assert!(!said.contains(&"Reset".to_string()), "{said:?}");
    assert!(said.contains(&"Reset all".to_string()), "{said:?}");
    for _ in 0.."undo".len() {
        support::press(&mut app, KeyCode::Backspace);
    }
    support::type_text(&mut app, "redo");
    let said = support::usable_here(&mut app);
    assert!(said.contains(&"Reset".to_string()), "{said:?}");
    support::press_alt(&mut app, 'r');
    assert_eq!(
        app.keymap().chords_for(Command::Redo),
        Keymap::laid_out(Layout::Obelus).chords_for(Command::Redo)
    );
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(!written.contains("redo"), "the line stayed: {written}");
}

/// `alt+backspace` on a key the wheel took off the screen brings it back
/// and takes nothing, as enter does: the next press takes it.
///
/// Broken deliberately by acting on the focus wherever it is, as the alt
/// keys did: the first press took a key nobody could see.
#[test]
fn alt_backspace_on_a_row_scrolled_away_shows_it_first() {
    use obelus_component::settings::KeyRow;
    use obelus_keymap::KeyChord;

    let _taken = crate::turn();
    let scratch = temporary("alt-off-screen");
    let file = settings_file(&scratch);
    std::fs::write(&file, "keys_from = \"vscode\"\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "-");
    let rows = app.settings().expect("the settings").key_rows();
    let second = rows
        .iter()
        .position(|row| {
            matches!(
                row,
                KeyRow::Key {
                    command: Command::CommandPalette,
                    slot: 1
                }
            )
        })
        .expect("the second key's row");
    while app.settings().expect("the settings").focus() < second {
        support::press(&mut app, KeyCode::Down);
    }
    support::render(&mut app, 66, 12);
    for _ in 0..6 {
        app.handle(Event::Scroll { rows: 3, at: None });
    }
    support::render(&mut app, 66, 12);
    let both = [
        KeyChord::parse("ctrl+shift+p").expect("a key"),
        KeyChord::parse("alt+shift+p").expect("a key"),
    ];

    support::press_alt_key(&mut app, KeyCode::Backspace);
    assert_eq!(
        app.keymap().chords_for(Command::CommandPalette),
        both,
        "a key went from a row off the screen"
    );
    support::render(&mut app, 66, 12);
    support::press_alt_key(&mut app, KeyCode::Backspace);
    assert_eq!(app.keymap().chords_for(Command::CommandPalette), both[..1]);
}

/// The question about putting every key back waits for its answer: a key
/// that names another view does not swap it away.
///
/// Broken deliberately by letting it give way: `f1` put the files up in
/// its place. And by letting the palette's key past that question -- bound
/// in the dialogs' table and opened before `gives_way_to_a_view` is asked
/// -- when `ctrl+p` let go of it for the palette.
#[test]
fn the_question_about_every_key_does_not_give_way() {
    use crossterm::event::{KeyEvent, KeyModifiers};

    let _taken = crate::turn();
    let scratch = temporary("reset-all-stays");
    let file = settings_file(&scratch);
    std::fs::write(&file, "[keys]\nredo = \"alt+z\"\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    app.handle(Event::Key(KeyEvent::new(
        KeyCode::Char('R'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    )));
    support::press_function(&mut app, 1);
    let still_asked = |app: &App| {
        app.picker()
            .and_then(|picker| picker.question())
            .is_some_and(|question| question.starts_with("Reset every key"))
    };
    assert!(still_asked(&app), "the question gave way");
    // Nor to the palette, which lets go of any other list on the status
    // bar before it opens.
    support::press_control(&mut app, 'p');
    assert!(still_asked(&app), "the question gave way to the palette");
    assert!(app.palette().is_none(), "the palette opened over it");
}

/// A command another's line took a key from is changed, but has no line
/// of its own to take out: `alt+r` is not offered there, and does nothing.
///
/// Broken deliberately by offering it wherever a command is changed: the
/// foot said `Alt+r  Reset` over `open-file`, and pressing it changed
/// nothing.
#[test]
fn alt_r_is_offered_only_where_a_line_can_be_taken_out() {
    let _taken = crate::turn();
    let scratch = temporary("reset-no-line");
    let file = settings_file(&scratch);
    let before = "keys_from = \"mnemonic\"\n\n[keys]\nchoose-theme = \"ctrl+o\"\n";
    std::fs::write(&file, before).expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::type_text(&mut app, "open-file");
    let dump = support::render(&mut app, 100, 16);
    let said = support::text_block(&dump);
    assert!(
        said.contains("Changed"),
        "open-file lost its key and is not marked:\n{said}"
    );
    assert!(!said.contains("Alt+r  Reset"), "{said}");
}

/// `alt+shift+r` asks before it puts every command back: escape
/// keeps the keys, and the first row puts them all back and empties the
/// file of them.
///
/// Broken deliberately twice: by putting them back without asking (the
/// keys had gone before the question was answered), and by doing nothing
/// with the answer (redo stayed on `alt+z`).
#[test]
fn alt_shift_r_asks_and_puts_every_key_back() {
    use crossterm::event::{KeyEvent, KeyModifiers};
    use obelus_app::event::Event;
    use obelus_keymap::{KeyChord, Keymap, Layout};

    let _taken = crate::turn();
    let scratch = temporary("reset-all");
    let file = settings_file(&scratch);
    std::fs::write(&file, "[keys]\nredo = \"alt+z\"\nundo = \"alt+u\"\n").expect("the file");
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    let all = |app: &mut App| {
        app.handle(Event::Key(KeyEvent::new(
            KeyCode::Char('R'),
            KeyModifiers::ALT | KeyModifiers::SHIFT,
        )));
    };
    let alt_z = KeyChord::parse("alt+z").expect("a key");

    all(&mut app);
    assert!(
        app.picker()
            .and_then(|picker| picker.question())
            .is_some_and(|question| question.starts_with("Reset every key")),
        "it did not ask"
    );
    assert_eq!(
        app.keymap().chords_for(Command::Redo),
        [alt_z],
        "it did not wait for the answer"
    );
    support::press(&mut app, KeyCode::Esc);
    assert_eq!(
        app.keymap().chords_for(Command::Redo),
        [alt_z],
        "escape put them back"
    );

    all(&mut app);
    support::press(&mut app, KeyCode::Enter);
    let laid_out = Keymap::laid_out(Layout::Obelus);
    for command in [Command::Redo, Command::Undo] {
        assert_eq!(
            app.keymap().chords_for(command),
            laid_out.chords_for(command)
        );
    }
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(!written.contains("[keys]"), "the keys stayed: {written}");
    assert!(app.settings().is_some(), "the page went with the question");
}

/// The settings file opens as a file, and is written first if it is not
/// there yet.
///
/// A reader sent to a path that does not exist has been told nothing. The
/// file Obelus would write is the answer to "what are the settings", and it
/// is what they need in front of them to change one by hand.
#[test]
fn the_settings_file_itself_can_be_read() {
    let _taken = crate::turn();
    let scratch = temporary("file");
    let file = settings_file(&scratch);
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 66, 12);
    assert!(!file.exists(), "the file is there before anything asked");

    dispatch::dispatch(&mut app, Command::ConfigFile);
    assert!(file.exists(), "nothing was written to open");
    assert_eq!(
        app.current_buffer()
            .map(|buffer| buffer.path().to_path_buf()),
        Some(file.clone()),
        "the file being read is not the settings file"
    );
    // And what is on screen is the file, settings and all.
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("theme"),
        "the settings are not on screen:\n{dump}"
    );
}

/// A setting changed in another Obelus is a setting changed here.
///
/// The terminal splits the window; Obelus does not. So several of them on
/// one project is the ordinary way to work, and a settings file read once at
/// startup would leave every other window holding what the reader has
/// already moved on from. The watcher says the file changed, and what is in
/// it is what Obelus is set to -- whichever process wrote it.
#[test]
fn a_setting_changed_by_another_obelus_arrives_here() {
    let _turn = crate::turn();
    let scratch = temporary("shared");
    let file = settings_file(&scratch);
    std::fs::write(&file, "theme = \"light\"\n").expect("a settings file");
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 66, 12);
    assert_eq!(app.theme_name(), "light", "the file was not read");

    // Another Obelus writes the file. Nothing else says so: the watcher
    // hands over a path, and everything about what changed is in the file.
    std::fs::write(&file, "theme = \"dark\"\n").expect("the other window");
    app.handle(Event::Watched(obelus_watch::Changed { path: file }));
    assert_eq!(
        app.theme_name(),
        "dark",
        "the change in the other window never arrived"
    );
}

/// A settings file Obelus cannot read is one it will not write over.
///
/// What is in it is the reader's. A file caught mid-write by another Obelus,
/// or hand-edited into something that will not parse, used to read as "no
/// settings at all" -- and the next change in this window wrote the defaults
/// over everything that was in it.
#[test]
fn a_settings_file_that_will_not_read_is_not_written_over() {
    let _turn = crate::turn();
    let scratch = temporary("broken");
    let file = settings_file(&scratch);
    let kept = "theme = \"light\"\nthis file is half written";
    std::fs::write(&file, kept).expect("a settings file");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 66, 12);
    app.handle(Event::Watched(obelus_watch::Changed { path: file.clone() }));

    // A change made here is not saved, and the reader is told why rather
    // than finding out later that their settings went.
    dispatch::dispatch(&mut app, Command::ThemeSelect);
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        std::fs::read_to_string(&file).expect("the file"),
        kept,
        "Obelus wrote over a file it could not read"
    );
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("Not saved"),
        "nothing said the change was not kept:\n{dump}"
    );

    // Fixed in the other window, it reads again and saves again. Another
    // theme, so the save has something to change: the one already in the
    // file saves as the file it already is.
    std::fs::write(&file, "theme = \"light\"\n").expect("the other window");
    app.handle(Event::Watched(obelus_watch::Changed { path: file.clone() }));
    dispatch::dispatch(&mut app, Command::ThemeSelect);
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Enter);
    assert_ne!(
        std::fs::read_to_string(&file).expect("the file"),
        "theme = \"light\"\n",
        "it is still refusing to save a file it can read"
    );
}

#[test]
fn writing_the_settings_keeps_what_obelus_does_not_recognise() {
    let _turn = crate::turn();
    let scratch = support::Scratch::new("settings-unknown");
    let file = scratch.path().join("config.toml");
    // A line from a newer Obelus, a setting that has been renamed since, and
    // a comment somebody wrote for themselves. None of it is Obelus's to
    // throw away on the next switch a reader flips.
    std::fs::write(
        &file,
        "# mine, do not eat\nfuture_setting = 3\nblame = false\nwrap = true\n",
    )
    .expect("writing the file");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 76, 16);
    // Any change at all: the file is written whole, and whole used to mean
    // only what Obelus knew about. Onto the reading tab and flip the first
    // switch on it.
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    support::type_text(&mut app, "wrap");
    support::press(&mut app, KeyCode::Enter);

    let written = std::fs::read_to_string(&file).expect("reading it back");
    assert!(
        written.contains("future_setting = 3"),
        "a setting Obelus has never heard of was deleted:\n{written}"
    );
    assert!(
        written.contains("blame = false"),
        "a setting under a name Obelus has stopped using was deleted:\n{written}"
    );
    assert!(
        written.contains("# mine, do not eat"),
        "somebody's comment was deleted:\n{written}"
    );
    // Flipped back to the default, which is written down by taking the
    // line out: the file says what the reader has chosen, not what Obelus
    // would have chosen anyway.
    assert!(
        !obelus_config::from_toml(&written).wrap && !written.contains("wrap"),
        "the switch that was flipped was not written:\n{written}"
    );
}

/// The settings say what their keys do, because one of them cannot be
/// guessed: that a setting the project has set can be taken out again.
///
/// Typing is not one of them. It answers to every letter, so it has no cap
/// to draw -- and the row it goes into already says what it narrows,
/// before anything has been typed there.
///
/// Nor is escape, which means the same thing in every view Obelus has; nor
/// enter where it changes the row it is on, which is what it does in every
/// list.
///
/// Deliberate breaks: put a "To filter" hint back on the foot, and it
/// carries a cap nobody presses; let `what_is_filtered` say nothing, and
/// the page no longer says anywhere that it can be typed at; put a
/// `Leave` on escape back at the end of the foot, and it is said here;
/// and say enter's `Change` on every page again.
#[test]
fn the_settings_say_what_their_keys_do() {
    let _turn = crate::turn();
    let scratch = project("foot", "wrap = true\n");
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    support::lay_out(&mut app, 76, 16);
    dispatch::dispatch(&mut app, Command::ConfigProject);

    let usable = support::usable_here(&mut app);
    assert!(
        usable.contains(&"Unset".to_string()),
        "\"Unset\" is not in the palette: {usable:?}"
    );
    assert!(
        !usable.contains(&"Change".to_string()),
        "the palette is spending itself on a list's enter: {usable:?}"
    );
    assert!(
        !usable.contains(&"Leave".to_string()),
        "the palette is spending itself on escape: {usable:?}"
    );
    assert!(
        !usable.contains(&"To filter".to_string()),
        "typing is a row of the palette: {usable:?}"
    );
    let text = support::text_block(&support::render(&mut app, 76, 16)).to_string();
    assert!(
        text.contains("Filter settings"),
        "the row typing goes into does not say what it narrows:\n{text}"
    );
}

/// `unset` is on the project's page and nowhere else, because the reader's own
/// settings have no "Unset" -- one they have not changed is the default.
#[test]
fn the_palette_offers_unset_only_where_it_means_something() {
    let _turn = crate::turn();
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    support::lay_out(&mut app, 76, 16);
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    assert!(
        !offers(&mut app, "Unset"),
        "the reader's own page offered to unset something"
    );
}

/// A key chosen from the palette over the settings is pressed on the row
/// the page was standing on.
///
/// On the keys page, where enter -- changing the key of the row the page
/// is on, which `open-file` has -- is said, because control and enter adds
/// one. Not `Unset` on the
/// project's page, reached through the filter: on a Mac the key the foot
/// calls delete is backspace, which the filter keeps while anything is in
/// it (`Settings::delete_is_the_filters`), so the row's `Unset` was dim
/// there and enter on it did nothing -- on a Mac alone.
///
/// Broken deliberately by doing nothing with a chosen key
/// (`PickerValue::Key` in `palette_key`): no key was waited for.
#[test]
fn a_key_chosen_from_the_palette_is_pressed_on_the_page() {
    let _turn = crate::turn();
    let scratch = temporary("palette-presses");
    let mut app = open(&settings_file(&scratch));
    support::press(&mut app, KeyCode::Tab);
    assert!(app.settings().expect("the settings").on_keys());
    support::type_text(&mut app, "open-file");
    support::press_control(&mut app, 'p');
    support::type_text(&mut app, "Change");
    support::press(&mut app, KeyCode::Enter);
    assert!(app.palette().is_none(), "the palette stayed up");
    assert!(
        app.settings()
            .is_some_and(|settings| settings.binding() == Some(Command::FileOpen)),
        "the row's key is not being waited for"
    );
}

/// Whether the palette over the page offers a key by that word, now.
fn offers(app: &mut App, word: &str) -> bool {
    support::usable_here(app).iter().any(|said| said == word)
}

/// The rest that asks a question is a time, turned fifty milliseconds a
/// step -- with zero at the bottom, because "never" is one of the answers
/// people want and a switch beside the dial would be a second way to say
/// the slowest one.
///
/// Broken deliberately by giving the dial a step of one: the first turn
/// came to 401.
#[test]
fn the_time_a_rest_takes_is_the_readers() {
    let _turn = crate::turn();
    let scratch = temporary("dwell");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    // Typed for by name, which is how a reader reaches a setting on a
    // page of them -- and a check that it is on the page at all.
    support::type_text(&mut app, "hover");
    let settings = app.settings().expect("the view");
    assert_eq!(
        settings
            .rows(&[])
            .iter()
            .filter_map(|row| Some(row.setting()?.key))
            .collect::<Vec<_>>(),
        ["hover_delay"],
        "the setting is not on the page, or not the only one that word finds"
    );

    support::press(&mut app, KeyCode::Enter);
    support::press(&mut app, KeyCode::Right);
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(app.config().hover_delay, 450, "not a step of fifty");

    // What the box opens with is held, so the digits typed take its place.
    support::press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "800");
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file")).hover_delay,
        800,
        "the file does not say what was chosen"
    );
    assert_eq!(app.config().hover_delay, 800, "Obelus is not using it");
}

/// A press on a switch flips it, and a press on the row it is on does not.
///
/// The settings are drawn over the file being read, and until now a press
/// anywhere in them did nothing at all: one line turned the pointer away
/// before every view drawn over a file. The wheel always reached them, which
/// is the shape of the omission.
///
/// Nothing on this page folds, so there is no arrow. What a press reaches
/// is the switch -- a box with a tick in it or without, which is the one
/// thing here that says by its shape that pressing it changes it. A press
/// on the name beside it moves the selection and no more: a setting is not
/// something to change by aiming badly.
///
/// Broken deliberately by handing the press back to nothing, which leaves
/// the switch as it was; or by flipping on a press anywhere in the row,
/// which changes a setting the reader only meant to read.
#[test]
fn a_press_on_a_switch_flips_it() {
    let _turn = crate::turn();
    let scratch = temporary("switch-press");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let _ = support::render(&mut app, 66, 12);

    // The row the switch is on, found by the words beside it. Every row of
    // the dump says which of the screen's rows it is, which is the number
    // this wants: the block has a line of its own in front of them.
    let dump = support::render(&mut app, 66, 12);
    let y: u16 = support::text_block(&dump)
        .lines()
        .find(|row| row.contains("Nerd Font"))
        .and_then(|row| row.split_once('|'))
        .and_then(|(at, _)| at.trim().parse().ok())
        .expect("the row with the switch on it");
    let area = app.editor_area_for_test();
    assert!(
        y >= area.y && y < area.bottom(),
        "the switch is not in the region the settings are drawn in"
    );

    // A press on the name moves the selection there and leaves the setting
    // alone.
    let was = app.config().icons;
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: area.x + 4,
        y,
    });
    assert_eq!(
        app.config().icons,
        was,
        "a press on the name flipped the switch"
    );

    // And a press on the switch itself flips it.
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: area.right() - 4,
        y,
    });
    assert_ne!(
        app.config().icons,
        was,
        "a press on the switch did not flip it"
    );

    obelus_icons::use_glyphs(false);
}

/// A press on a tab goes to it.
///
/// Every view with tabs draws them with one function, and none of them took
/// a press: the rows of a list start below the tabs, so a press on one fell
/// outside everything the pointer knew about. A tab is the most press-shaped
/// thing on a screen and it is the only thing a tab is for -- there is
/// nothing else a press there could have meant.
///
/// Walked rather than jumped, by the shorter way round. What a tab *costs*
/// is the application's -- a scope asks the search again, a radius walks
/// the history again -- so the press goes down the key's own path; and the
/// tabs wrap, so the short way is at most one step for every list Obelus
/// has, which is what keeps a tab in between from being asked its question
/// on the way past.
///
/// Broken deliberately by letting the press fall through, which leaves the
/// page on the tab it was on.
#[test]
fn a_press_on_a_tab_goes_to_it() {
    let _turn = crate::turn();
    let scratch = temporary("tab-press");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let dump = support::render(&mut app, 66, 12);

    // The tabs are the page's first row, and the third of them is two away
    // -- and three the other way, because they wrap.
    let names = app.settings().expect("the page").tabs();
    assert_eq!(names.len(), 5, "the page does not have the five tabs");
    assert_eq!(app.settings().expect("the page").tab(), 0);
    let row = support::text_block(&dump)
        .lines()
        .find(|row| row.contains(names[2]))
        .and_then(|row| row.split_once('|'))
        .and_then(|(at, _)| at.trim().parse::<u16>().ok())
        .expect("the tab row");
    let x = support::column_of(
        support::text_block(&dump)
            .lines()
            .find(|row| row.contains(names[2]))
            .expect("the tab row"),
        names[2],
    );

    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: u16::try_from(x).expect("a column"),
        y: row,
    });
    assert_eq!(
        app.settings().expect("the page").tab(),
        2,
        "the press did not go to the tab"
    );

    obelus_icons::use_glyphs(false);
}

/// One of the agent's settings, as an agent sends it.
fn offered(id: &str, name: &str, values: &[(&str, &str)]) -> obelus_agent::acp::Setting {
    obelus_agent::acp::Setting {
        id: id.to_string(),
        name: name.to_string(),
        about: Some(format!("What {name} does")),
        values: values
            .iter()
            .map(|(id, name)| obelus_agent::acp::Value {
                id: (*id).to_string(),
                name: (*name).to_string(),
                about: None,
            })
            .collect(),
        current: values
            .first()
            .map(|(id, _)| (*id).to_string())
            .unwrap_or_default(),
        kind: obelus_agent::acp::Kind::Select,
        category: obelus_agent::acp::Category::Other,
        legacy: false,
    }
}

/// An application whose settings name an agent, on the settings page, as it
/// is once the agent has said what it offers.
fn with_an_agent(name: &str, offers: &[obelus_agent::acp::Setting]) -> (support::Scratch, App) {
    with_an_agent_set(name, offers, "")
}

/// The same, with more in the settings file than the agent's name.
///
/// Nothing is installed, so opening the page asks nobody: what the agent
/// offers is handed over the way its answer would be.
fn with_an_agent_set(
    name: &str,
    offers: &[obelus_agent::acp::Setting],
    set: &str,
) -> (support::Scratch, App) {
    let scratch = temporary(name);
    let file = settings_file(&scratch);
    std::fs::write(&file, format!("agent = \"an-agent\"\n{set}")).expect("the settings");
    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.agents_root_for_test(scratch.path().join("agents"));
    // Which reads it: `load_config` would go looking at the reader's own
    // real path, which is not this test's to read.
    app.config_file_for_test(file);
    support::lay_out(&mut app, 66, 12);
    dispatch::dispatch(&mut app, Command::ConfigOpen);
    if !offers.is_empty() {
        app.agent_offers_for_test("an-agent", offers.to_vec());
    }
    (scratch, app)
}

/// The active agent's settings are a group on the settings page, under a
/// heading saying when what is in it takes effect.
///
/// A group and not a tab of its own: they are the same shape as Obelus's
/// own -- a name, a line about it, one control -- and a reader looking for
/// the one about thinking should not have to guess which page it is filed
/// under. The heading carries the one thing that is true of this group and
/// no other: these are about the next conversation rather than the one on
/// screen.
///
/// Broken deliberately by returning before the agent's rows are added in
/// `Settings::rows`: the page had the heading nowhere and the filter found
/// nothing.
#[test]
fn the_active_agents_settings_are_a_group_on_the_page() {
    let _turn = crate::turn();
    let (_scratch, mut app) = with_an_agent(
        "agent-group",
        &[offered(
            "way",
            "Way of working",
            &[("ask", "Ask first"), ("code", "Write code")],
        )],
    );

    // Narrowed to it, because the agent's group is last and Obelus's own
    // settings are a page and a half on a twelve-row screen.
    support::type_text(&mut app, "way");
    let dump = support::render(&mut app, 66, 12);
    let text = support::text_block(&dump);
    assert!(
        text.contains("an-agent"),
        "no heading for the agent:\n{dump}"
    );
    assert!(
        text.contains("These apply to new conversations"),
        "the heading does not say when it takes effect:\n{dump}"
    );
    assert!(text.contains("Way of working"), "no row for it:\n{dump}");
    // Nothing chosen yet, which is a state of its own and not a blank.
    assert!(
        text.contains("Agent's own"),
        "the control does not say the agent decides:\n{dump}"
    );
}

/// An agent that has not said what it can be set to says so.
///
/// Not answered is not the same as nothing to answer: a group that was
/// simply not drawn would say the agent has nothing to be set, which is a
/// claim about the agent, and false. The other silence -- still asking --
/// is the agent tests', which have an agent to ask.
///
/// Broken deliberately by giving `agent_offering` no `silence` and letting
/// the group disappear: the page said nothing at all, and an agent with
/// settings looked exactly like one without.
#[test]
fn an_agent_that_has_not_said_what_it_offers_says_so_rather_than_nothing() {
    let _turn = crate::turn();
    let (_scratch, mut app) = with_an_agent("agent-silence", &[]);

    // The group is last but for what the agent is started with, which has
    // its arguments and a row adding a variable: so the end and two up.
    support::press_control_key(&mut app, KeyCode::End);
    support::press(&mut app, KeyCode::Up);
    support::press(&mut app, KeyCode::Up);
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("No answer from"),
        "an agent that has said nothing says nothing:\n{dump}"
    );
}

/// What the active agent is started with is a group of its own, after its
/// settings, under a heading saying when it arrives.
///
/// Not among the agent's settings: those are said to each conversation as
/// it opens, and these reach the process once, when it starts. A variable
/// drawn as one more of them would be read as taking effect at their
/// moment, which it does not.
///
/// Broken deliberately by giving the first variable no heading of its own
/// (`opens: None` in `Settings::rows`): the variables ran on under the
/// agent's settings, and the page said nothing about when they arrive.
#[test]
fn what_an_agent_is_started_with_is_a_group_of_its_own() {
    let _turn = crate::turn();
    let (_scratch, mut app) = with_an_agent_set(
        "agent-environment",
        &[offered(
            "way",
            "Way of working",
            &[("ask", "Ask first"), ("code", "Write code")],
        )],
        "[environment.an-agent]\nHTTPS_PROXY = \"http://127.0.0.1:7890\"\n",
    );

    support::press_control_key(&mut app, KeyCode::End);
    let dump = support::render(&mut app, 66, 24);
    let text = support::text_block(&dump);
    let heading = text
        .find("an-agent \u{b7} Startup")
        .unwrap_or_else(|| panic!("no heading for what it is started with:\n{dump}"));
    assert!(
        text.contains("These apply the next time the agent starts"),
        "the heading does not say when it arrives:\n{dump}"
    );
    let way = text
        .find("Way of working")
        .unwrap_or_else(|| panic!("the agent's own setting is not on the page:\n{dump}"));
    assert!(
        way < heading,
        "the variables are not after the agent's settings:\n{dump}"
    );
    let variable = text
        .find("HTTPS_PROXY")
        .unwrap_or_else(|| panic!("no row for the variable:\n{dump}"));
    assert!(
        heading < variable,
        "the variable is not under its heading:\n{dump}"
    );
    assert!(
        text.contains("http://127.0.0.1:7890"),
        "the row does not say what it holds:\n{dump}"
    );
    assert!(
        text.contains("Add a variable"),
        "no row to add one:\n{dump}"
    );
}

/// A variable is added by its name and then what it holds, and goes in the
/// reader's file under the agent.
///
/// Broken deliberately by having the answer to the name ask nothing next
/// (`name_a_variable` returning at once): the second question never came
/// and the file had nothing in it.
#[test]
fn a_variable_is_added_by_its_name_and_then_what_it_holds() {
    let _turn = crate::turn();
    let (scratch, mut app) = with_an_agent("agent-adding", &[]);

    support::press_control_key(&mut app, KeyCode::End);
    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("New variable:"),
        "enter on the last row asked for nothing:\n{dump}"
    );
    support::type_text(&mut app, "HTTPS_PROXY");
    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("HTTPS_PROXY:"),
        "the name was not followed by a question about its value:\n{dump}"
    );
    support::type_text(&mut app, "http://127.0.0.1:7890");
    support::press(&mut app, KeyCode::Enter);

    let written = std::fs::read_to_string(settings_file(&scratch)).expect("the file was written");
    let read = obelus_config::from_toml(&written);
    assert_eq!(
        read.agent_environment("an-agent")
            .get("HTTPS_PROXY")
            .map(String::as_str),
        Some("http://127.0.0.1:7890"),
        "{written}"
    );
}

/// A name a shell would not take is refused where it is typed, and one that
/// starts with a digit is asked for again, saying why in the question.
///
/// In the question because the status row is the question's while it is
/// open: a note would never be seen there.
///
/// Broken deliberately twice: letting `name_a_variable` take a name that
/// starts with a digit (the value was asked for, under a name no agent can
/// read), and asking again with `again: false` (the same question came back
/// with nothing to say what was wrong).
#[test]
fn a_variable_is_named_the_way_a_shell_names_one() {
    let _turn = crate::turn();
    let (_scratch, mut app) = with_an_agent("agent-naming", &[]);

    support::press_control_key(&mut app, KeyCode::End);
    support::press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "1 X-Y");
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("New variable: 1XY"),
        "a character no name can have was taken:\n{dump}"
    );
    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("A name cannot start with a digit: 1XY"),
        "a name starting with a digit was taken, or refused without a word:\n{dump}"
    );
}

/// A value goes to the agent it was asked for, even where another Obelus
/// changes which agent is active while the question is open.
///
/// Broken deliberately by having the answer look the agent up again rather
/// than take the one the question carries: the token landed under the
/// agent chosen in the meantime.
#[test]
fn a_variable_goes_to_the_agent_it_was_asked_for() {
    let _turn = crate::turn();
    let (scratch, mut app) = with_an_agent("agent-pinned", &[]);

    support::press_control_key(&mut app, KeyCode::End);
    support::press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "TOKEN");
    support::press(&mut app, KeyCode::Enter);

    // Another Obelus chooses another agent, and this one hears the file.
    let file = settings_file(&scratch);
    std::fs::write(&file, "agent = \"another-agent\"\n").expect("the settings");
    app.config_file_for_test(file.clone());
    assert_eq!(app.config().agent, vec!["another-agent"]);

    support::type_text(&mut app, "secret");
    support::press(&mut app, KeyCode::Enter);
    let read = obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file"));
    assert_eq!(
        read.agent_environment("an-agent")
            .get("TOKEN")
            .map(String::as_str),
        Some("secret"),
        "the value did not go to the agent it was asked for"
    );
    assert!(
        read.agent_environment("another-agent").is_empty(),
        "the value went to the agent chosen in the meantime"
    );
}

/// Enter on a variable asks for what it holds, starting from what it holds
/// now; delete takes it away.
///
/// Broken deliberately twice: `EditVariable` asking from nothing (the
/// question came empty), and `RemoveVariable` doing nothing (the file kept
/// the variable).
#[test]
fn a_variable_is_changed_with_enter_and_taken_away_with_delete() {
    let _turn = crate::turn();
    let (scratch, mut app) = with_an_agent_set(
        "agent-removing",
        &[],
        "[environment.an-agent]\nHTTPS_PROXY = \"http://127.0.0.1:7890\"\n",
    );

    support::press_control_key(&mut app, KeyCode::End);
    support::press(&mut app, KeyCode::Up);
    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("HTTPS_PROXY: http://127.0.0.1:7890"),
        "the question did not start from what it holds:\n{dump}"
    );
    support::press(&mut app, KeyCode::Esc);

    support::press(&mut app, KeyCode::Delete);
    let written = std::fs::read_to_string(settings_file(&scratch)).expect("the file was written");
    assert!(
        obelus_config::from_toml(&written)
            .agent_environment("an-agent")
            .is_empty(),
        "the variable is still in the file:\n{written}"
    );
}

/// The arguments an agent is started with are a row of their own, first
/// under the heading of what it is started with, saying the line or that
/// there is none; enter asks for the line starting from what it is, and
/// delete takes it away.
///
/// Broken deliberately three ways: leaving the row out of `Settings::rows`
/// (no row said the arguments), asking from nothing in `EditArguments` (the
/// question came empty), and `ClearArguments` doing nothing (the file kept
/// the line).
#[test]
fn the_arguments_an_agent_is_started_with_are_a_row_of_their_own() {
    let _turn = crate::turn();
    let (scratch, mut app) = with_an_agent_set(
        "agent-arguments",
        &[],
        "[arguments]\nan-agent = ['--model', 'opus', '--name=a b']\n",
    );

    support::press_control_key(&mut app, KeyCode::End);
    let dump = support::render(&mut app, 66, 24);
    let text = support::text_block(&dump);
    let heading = text
        .find("an-agent \u{b7} Startup")
        .unwrap_or_else(|| panic!("no heading for what it is started with:\n{dump}"));
    let row = text
        .find("Arguments")
        .unwrap_or_else(|| panic!("no row for the arguments:\n{dump}"));
    let line = text
        .find("--model opus \"--name=a b\"")
        .unwrap_or_else(|| panic!("the row does not say the line:\n{dump}"));
    let adding = text.find("Add a variable").expect("the row that adds one");
    assert!(
        heading < row && row < line && line < adding,
        "not the heading, the arguments and then the variables:\n{dump}"
    );

    support::press(&mut app, KeyCode::Up);
    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("Arguments: --model opus \"--name=a b\""),
        "the question did not start from the line they are:\n{dump}"
    );
    support::press(&mut app, KeyCode::End);
    support::type_text(&mut app, " --verbose");
    support::press(&mut app, KeyCode::Enter);
    let read = obelus_config::from_toml(
        &std::fs::read_to_string(settings_file(&scratch)).expect("the file was written"),
    );
    assert_eq!(
        read.agent_arguments("an-agent"),
        ["--model", "opus", "--name=a b", "--verbose"]
    );

    support::press(&mut app, KeyCode::Delete);
    let written = std::fs::read_to_string(settings_file(&scratch)).expect("the file");
    assert!(
        obelus_config::from_toml(&written)
            .agent_arguments("an-agent")
            .is_empty(),
        "the arguments are still in the file:\n{written}"
    );
    let dump = support::render(&mut app, 66, 24);
    assert!(
        support::text_block(&dump).contains("None beyond what it was installed with"),
        "the row does not say there are none:\n{dump}"
    );
}

/// A line that leaves a quote open is asked for again, with what was typed
/// and why, rather than half kept.
///
/// Broken deliberately by keeping whatever `arguments_in` made of it in
/// `hear_arguments` (`unwrap_or_default`): the question went away, and the
/// file lost the arguments it had.
#[test]
fn a_line_of_arguments_with_a_quote_open_is_asked_for_again() {
    let _turn = crate::turn();
    let (scratch, mut app) = with_an_agent_set(
        "agent-arguments-open",
        &[],
        "[arguments]\nan-agent = ['--model', 'opus']\n",
    );

    support::press_control_key(&mut app, KeyCode::End);
    support::press(&mut app, KeyCode::Up);
    support::press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, " \"half");
    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("A quote is not closed: --model opus \"half"),
        "a line with a quote open was taken, or refused without a word:\n{dump}"
    );
    let read = obelus_config::from_toml(
        &std::fs::read_to_string(settings_file(&scratch)).unwrap_or_default(),
    );
    assert_eq!(
        read.agent_arguments("an-agent"),
        ["--model", "opus"],
        "what the file had was changed by a line nobody finished"
    );
}

/// A choice the agent no longer offers says so on its row, in words and in
/// the colour of something that will not work -- and takes the rows it
/// needs, so the next entry is not drawn over it.
///
/// Deliberate break: answer `None` from `Shown::warning` for an agent's row
/// and the words are gone. Leave the warning out of `own_rows` in the
/// drawing, and the next entry is laid out over it. Leaving it out of
/// `Settings::setting_rows` instead is the next test's.
#[test]
fn a_choice_the_agent_no_longer_offers_says_so_on_its_row() {
    let _turn = crate::turn();
    let (_scratch, mut app) = with_an_agent_set(
        "agent-gone",
        &[
            offered(
                "way",
                "Way of working",
                &[("ask", "Ask first"), ("code", "Write code")],
            ),
            offered("thinking", "Way of thinking", &[("fast", "Fast")]),
        ],
        "[agents.an-agent]\nway = \"gone\"\n",
    );

    // Narrowed to the two, so that both are on a page this short.
    support::type_text(&mut app, "way of");
    let cells = support::cells_of(&mut app, 66, 16);
    let screen: Vec<String> = (0..16)
        .map(|y| (0..66).map(|x| cells[(x, y)].symbol()).collect::<String>())
        .collect();
    let dump = screen.join("\n");
    let at = |needle: &str| {
        screen
            .iter()
            .position(|row| row.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is not on screen:\n{dump}"))
    };
    // Wrapped to the room there is, so the first of its rows.
    let warned = at("No longer offered by an-agent, so a new conversation");
    // Its own rows, all of them, below what the setting does and above the
    // next name.
    let ends = at("starts on its own");
    let next = screen
        .iter()
        .position(|row| row.contains("Way of thinking") && !row.contains("What"))
        .unwrap_or_else(|| panic!("the next setting is not on screen:\n{dump}"));
    assert!(
        at("What Way of working does") < warned && warned < ends && ends < next,
        "the warning is not between what it does and the next setting:\n{dump}"
    );
    // And in the colour a value that will not work is drawn in.
    let column = screen[warned]
        .find("No longer")
        .map(|byte| screen[warned][..byte].chars().count())
        .expect("the words");
    let row = u16::try_from(warned).expect("a row");
    let column = u16::try_from(column).expect("a column");
    assert_eq!(
        cells[(column, row)].fg,
        app.theme().change_removed,
        "the warning is not in the colour of something that will not work:\n{dump}"
    );
}

/// A warning is counted where the page decides what is on screen, and not
/// only where it is drawn.
///
/// Two walks that must agree: the window settles which entries are showing
/// by `Settings::setting_rows`, and the drawing lays them out by the rows
/// it made. Four choices the agent no longer offers are four entries two
/// rows taller than they look without their warnings -- so on a page this
/// short, one of the walks counting them and the other not is the last of
/// them pushed off the bottom while the reader is standing on it.
///
/// Deliberate break: leave the warning out of `Settings::setting_rows`.
/// The window thinks the last entry fits where it does not, and its name
/// is not on screen.
#[test]
fn a_warning_is_counted_where_the_page_decides_what_is_on_it() {
    let _turn = crate::turn();
    let ways = ["one", "two", "three", "four"];
    let offers: Vec<_> = ways
        .iter()
        .map(|way| offered(way, &format!("Way {way}"), &[("ask", "Ask first")]))
        .collect();
    let set: String = ways
        .iter()
        .map(|way| format!("{way} = \"gone\"\n"))
        .collect();
    let (_scratch, mut app) = with_an_agent_set(
        "agent-gone-counted",
        &offers,
        &format!("[agents.an-agent]\n{set}"),
    );

    support::type_text(&mut app, "way ");
    support::press_control_key(&mut app, KeyCode::End);
    let dump = support::render(&mut app, 66, 16);
    assert!(
        support::text_block(&dump).contains("Way four"),
        "the entry the reader is on is not on screen:\n{dump}"
    );
}

/// Choosing what a conversation starts on writes it in the reader's own
/// file, and `delete` puts it back in the agent's hands.
///
/// The third state is the point: a row nobody has touched is not a row set
/// to the first of its values, and the way back to it has to exist or the
/// reader cannot undo what they said.
///
/// Broken deliberately by making `UnsetForAgent` write the value instead of
/// removing it: the row went on naming a value and the file kept it.
#[test]
fn choosing_what_a_conversation_starts_on_is_written_down_and_can_be_undone() {
    let _turn = crate::turn();
    let (scratch, mut app) = with_an_agent(
        "agent-choose",
        &[offered(
            "way",
            "Way of working",
            &[("ask", "Ask first"), ("code", "Write code")],
        )],
    );
    let file = settings_file(&scratch);

    support::type_text(&mut app, "way");
    support::press(&mut app, KeyCode::Enter);
    let picker = app.picker().expect("the choices");
    assert_eq!(
        picker
            .matches()
            .map(|item| item.label.clone())
            .collect::<Vec<_>>(),
        ["Agent's own", "Ask first", "Write code"],
        "the agent's own answer is not one of the choices"
    );
    assert_eq!(
        picker.selected_item().map(|item| item.label.clone()),
        Some("Agent's own".to_string()),
        "the list did not open on what the row is on"
    );

    support::type_text(&mut app, "Write");
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file"))
            .agent_default("an-agent", "way"),
        Some("code"),
        "the choice did not reach the file"
    );
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("Write code"),
        "the row does not say what was chosen:\n{dump}"
    );

    // And back again.
    support::press(&mut app, KeyCode::Delete);
    assert_eq!(
        obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file"))
            .agent_default("an-agent", "way"),
        None,
        "delete left the setting in the file"
    );
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("Agent's own"),
        "the row did not go back to the agent:\n{dump}"
    );
}

/// Opening an agent default's choices lands on the chosen id even when
/// another choice shares its display name.
///
/// Broken deliberately by matching the chosen value's display name through
/// `Picker::prefer` in `open_agent_default`: opening the list when `fast-2`
/// is chosen lands on `fast-1` instead.
#[test]
fn opening_an_agent_default_selects_by_id_not_label() {
    use obelus_component::picker::PickerValue;

    let _turn = crate::turn();
    let (_scratch, mut app) = with_an_agent(
        "agent-choose-same-label",
        &[offered(
            "way",
            "Way of working",
            &[("fast-1", "Fast"), ("fast-2", "Fast")],
        )],
    );

    support::type_text(&mut app, "way");
    support::press(&mut app, KeyCode::Enter);
    // Row 0 is "Agent's own", row 1 is `fast-1`, row 2 is `fast-2`.
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Enter);

    // Open the choices again: it must land on `fast-2`, not `fast-1`.
    support::press(&mut app, KeyCode::Enter);
    let selected = app
        .picker()
        .and_then(|picker| picker.selected_item())
        .map(|item| &item.value);
    assert!(
        matches!(
            selected,
            Some(PickerValue::AgentDefault { value: Some(id), .. }) if id == "fast-2"
        ),
        "the choices opened on the wrong id: {selected:?}"
    );
}

/// The project's page has no group for the agent.
///
/// What an agent starts on is the reader's alone, for the reason the agent
/// itself is: a downloaded project that could write it could say that the
/// agent it starts may edit files without being asked. So the group is not
/// there to be pressed -- rather than there and refusing, which is a page
/// that has to be tried before it can be understood.
///
/// Broken deliberately by dropping the `on_project` filter in
/// `Settings::rows`: the group appeared on the project's page, where every
/// other row writes the project's file and this one would have written the
/// reader's.
#[test]
fn the_trees_page_has_no_group_for_the_agent() {
    let _turn = crate::turn();
    let (_scratch, mut app) = with_an_agent(
        "agent-project",
        &[offered(
            "way",
            "Way of working",
            &[("ask", "Ask first"), ("code", "Write code")],
        )],
    );
    // It is on the reader's page, so this test is about the other one.
    support::type_text(&mut app, "way");
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("Way of working"),
        "the group is not on the reader's page either:\n{dump}"
    );

    dispatch::dispatch(&mut app, Command::ConfigProject);
    assert!(app.settings().expect("the settings").on_project());
    support::type_text(&mut app, "way");
    let dump = support::render(&mut app, 66, 12);
    assert!(
        !support::text_block(&dump).contains("Way of working"),
        "the agent's settings are on the project's page:\n{dump}"
    );
}

/// The project's page has one tab, because the other two go nowhere.
///
/// Which keys a reader is on and which agent Obelus talks to are the
/// reader's alone -- a downloaded project that could set either would be
/// starting programs and moving `quit` under somebody's fingers. So on this
/// page those two were tabs that said, when reached, that a project may not
/// set them.
///
/// And the rows behind that sentence were still there. The agents page drew
/// its cards over the sentence -- the branch that draws them came first and
/// returned -- so the project's page showed every agent in the registry with
/// a button on each; and on the keys page the focus walked a list nobody
/// could see. Enter on either wrote the reader's own file from the page
/// that is about the project's.
///
/// A tab is for somewhere else to go, and one that goes nowhere is a tab
/// that lies. The foot of every view in Obelus already follows this rule:
/// it lists the keys that do something here and keeps the rest for `F1`.
///
/// Broken deliberately by giving `Page::of` every page whoever is asking:
/// the tabs came back, `tab` walked onto the agents page, and enter there
/// activated whichever agent the invisible focus was on.
#[test]
fn the_projects_page_has_one_tab() {
    let _turn = crate::turn();
    let (_scratch, mut app) = with_an_agent("project-tabs", &[]);
    // Something for an invisible focus to land on, if there were one.
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: vec![obelus_agent::Agent {
            id: "another-agent".to_string(),
            name: "Another".to_string(),
            version: "1.0.0".to_string(),
            description: "Not the one in use".to_string(),
            authors: Vec::new(),
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: "another@1.0.0".to_string(),
                arguments: Vec::new(),
            },
        }],
        failure: None,
    }));

    // The reader's own page has five.
    assert_eq!(
        app.settings().expect("the settings").tabs(),
        ["Settings", "Keys", "Chat", "Themes", "Agents"]
    );

    dispatch::dispatch(&mut app, Command::ConfigProject);
    assert_eq!(
        app.settings().expect("the settings").tabs(),
        ["Settings"],
        "the project's page offers somewhere it cannot go"
    );
    let dump = support::render(&mut app, 76, 12);
    let tabs = support::text_block(&dump)
        .lines()
        .nth(1)
        .unwrap_or_default()
        .to_string();
    assert!(
        !tabs.contains("Keys") && !tabs.contains("Agents"),
        "the tab row still offers them:\n{dump}"
    );

    // And the keys that walked the tabs stay on the one page there is,
    // so nothing can be reached from it.
    for _ in 0..3 {
        support::press(&mut app, KeyCode::BackTab);
        support::press(&mut app, KeyCode::Tab);
    }
    let settings = app.settings().expect("the settings");
    assert!(
        !settings.on_keys() && !settings.on_agents(),
        "a tab walk reached a page the project has not got"
    );

    // Which is what keeps the reader's own file out of this page's reach:
    // installing an agent, choosing one and moving a key all write it.
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.config().agent,
        vec!["an-agent"],
        "the project's page changed which agent Obelus talks to"
    );
}

/// Walking the cards rewrites marks, and a frame that changed nothing
/// does not.
///
/// Two different reasons for the first, and both count: a scroll puts
/// every mark on a new row, and a step that scrolls nothing still rewrites
/// two of them, because a mark is drawn onto the background it will sit on
/// and the focused card's background is not the others'.
///
/// This is what decides whether the frame is written with the caret put
/// out. Getting it wrong is visible either way: a frame that hides and
/// shows the caret without needing to is a caret that blinks, and a frame
/// that writes a sixel without hiding it draws the picture under a caret
/// the reader can see.
#[test]
fn walking_the_cards_rewrites_marks_and_a_still_frame_does_not() {
    let _turn = crate::turn();
    let scratch = temporary("marks-move");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::BackTab);
    assert!(app.settings().expect("the settings").on_agents());

    let agents: Vec<obelus_agent::Agent> = (0..12)
        .map(|index| obelus_agent::Agent {
            id: format!("agent-{index}"),
            name: format!("Agent {index}"),
            version: "1.0.0".to_string(),
            description: "One of several".to_string(),
            authors: vec!["Somebody".to_string()],
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: format!("agent-{index}@1.0.0"),
                arguments: Vec::new(),
            },
        })
        .collect();
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents,
        failure: None,
    }));

    let screen = ratatui::layout::Rect::new(0, 0, 76, 16);
    support::render(&mut app, screen.width, screen.height);
    let editor = obelus_ui::editor_room(screen, &app);

    // The page arriving is a page to write, whatever it holds.
    assert!(
        app.picture_moved_for_test(editor),
        "the first page of cards was not a page to write"
    );
    // And asked again with nothing touched, it says so -- which is the
    // half that keeps the caret from blinking on every frame that is not
    // about the cards.
    assert!(
        !app.picture_moved_for_test(editor),
        "a frame that changed nothing still wanted the caret put out"
    );

    // A step inside the window. Nothing scrolls, and two marks are still
    // rewritten: the card the focus left and the card it reached, each on
    // the background it now sits on.
    support::press(&mut app, KeyCode::Down);
    let before = app.settings().expect("the settings").top();
    assert!(
        app.picture_moved_for_test(editor),
        "the focus stepped onto a card without that card's mark being redrawn"
    );
    assert_eq!(
        app.settings().expect("the settings").top(),
        before,
        "this step was meant to be one the window does not follow"
    );
    // And asked again with the focus where it was left, it is still.
    assert!(
        !app.picture_moved_for_test(editor),
        "a frame after the step still wanted the caret put out"
    );

    // And the end of the list, which the window has to follow: every mark
    // on the page lands on a new row.
    support::press_control_key(&mut app, KeyCode::End);
    assert!(
        app.picture_moved_for_test(editor),
        "the window scrolled to the last card without moving a mark"
    );
    assert_ne!(
        app.settings().expect("the settings").top(),
        before,
        "End was meant to scroll the window"
    );
}

/// An install reports progress several times a second and moves no mark,
/// so none of those frames is written with the caret put out.
#[test]
fn install_progress_moves_no_mark() {
    let _turn = crate::turn();
    let scratch = temporary("marks-installing");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::BackTab);

    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents: vec![obelus_agent::Agent {
            id: "agent-0".to_string(),
            name: "Agent 0".to_string(),
            version: "1.0.0".to_string(),
            description: "The only one".to_string(),
            authors: vec!["Somebody".to_string()],
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: "agent-0@1.0.0".to_string(),
                arguments: Vec::new(),
            },
        }],
        failure: None,
    }));

    let screen = ratatui::layout::Rect::new(0, 0, 76, 16);
    support::render(&mut app, screen.width, screen.height);
    let editor = obelus_ui::editor_room(screen, &app);
    assert!(app.picture_moved_for_test(editor), "no first page");

    for done in 1..4 {
        app.handle(Event::Agent(obelus_agent::Event::Installing {
            id: "agent-0".to_string(),
            progress: obelus_agent::install::Progress {
                done,
                total: Some(4),
                elapsed: std::time::Duration::from_secs(done),
            },
        }));
        assert!(
            !app.picture_moved_for_test(editor),
            "install progress asked for the caret to be put out"
        );
    }
}

/// An install that has said nothing yet turns a mark on its card, and the
/// screen is woken to turn it for exactly as long as the install runs.
///
/// `npm` says nothing until it is done, so a card with no progress is the
/// one this is for: a mark standing still there reads as an install that
/// stopped. Checked by dropping the clause from `wants_animating` (the
/// first `is_waking` fails), by drawing the words without the mark (the
/// mark is not in front of them), and by handing the view a phase of 0
/// rather than the app's (the mark does not move with the clock).
#[test]
fn an_install_turns_its_mark() {
    let _turn = crate::turn();
    let scratch = temporary("install-turns");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::BackTab);

    app.handle(one_agent());
    support::render(&mut app, 76, 16);
    assert!(!app.is_waking(), "something was already waking the screen");

    app.handle(Event::Agent(obelus_agent::Event::Installing {
        id: "agent-0".to_string(),
        progress: obelus_agent::install::Progress {
            done: 0,
            total: None,
            elapsed: std::time::Duration::ZERO,
        },
    }));
    let first = support::render(&mut app, 76, 16);
    assert!(
        app.is_waking(),
        "the mark turns and nothing is waking the screen to turn it"
    );
    let row = first
        .lines()
        .find(|row| row.contains("Installing"))
        .expect("the card says it is installing");
    assert_eq!(
        support::glyph_before(row, "Installing"),
        obelus_ui::spinning(0),
        "no turning mark in front of the words: {row}"
    );

    app.phase_for_test(1);
    let next = support::render(&mut app, 76, 16);
    let row = next
        .lines()
        .find(|row| row.contains("Installing"))
        .expect("the card says it is installing");
    assert_eq!(
        support::glyph_before(row, "Installing"),
        obelus_ui::spinning(1),
        "the mark did not move with the clock: {row}"
    );

    app.handle(Event::Agent(obelus_agent::Event::Installed {
        id: "agent-0".to_string(),
        failure: Some("npm went away".to_string()),
    }));
    support::render(&mut app, 76, 16);
    assert!(
        !app.is_waking(),
        "the screen is still being woken with nothing moving on it"
    );
}

/// An update is an install over an older version, turns the same mark, and
/// says it is an update while it runs.
///
/// The card offered `Update` and the facts said which two versions, so a
/// card that said `Installing` the moment it was pressed would read as an
/// agent that had never been there. Checked by putting `Outdated` before
/// `Installing` where an agent's status is decided (the card goes on
/// offering the button and nothing turns), by leaving `replacing` empty
/// there (the card says `Installing`), and by taking `Installing` out of
/// the arm that writes the two versions (they go).
#[test]
fn an_update_turns_its_mark() {
    let _turn = crate::turn();
    let scratch = temporary("update-turns");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let root = file.with_file_name("agents");
    app.agents_root_for_test(root.clone());
    installed(&root, "agent-0", "0.9.0");
    support::press(&mut app, KeyCode::BackTab);

    app.handle(one_agent());
    let before = support::render(&mut app, 76, 16);
    assert!(
        before.contains("Update \u{25b8}"),
        "the card was not offering an update:\n{before}"
    );

    app.handle(Event::Agent(obelus_agent::Event::Installing {
        id: "agent-0".to_string(),
        progress: obelus_agent::install::Progress {
            done: 0,
            total: None,
            elapsed: std::time::Duration::ZERO,
        },
    }));
    let during = support::render(&mut app, 76, 16);
    assert!(
        app.is_waking(),
        "the mark turns and nothing is waking the screen to turn it"
    );
    let row = during
        .lines()
        .find(|row| row.contains("Updating"))
        .unwrap_or_else(|| panic!("the card does not say it is updating:\n{during}"));
    assert_eq!(
        support::glyph_before(row, "Updating"),
        obelus_ui::spinning(0),
        "no turning mark in front of the words: {row}"
    );
    assert!(
        during.contains("0.9.0 \u{2192} 1.0.0"),
        "the card forgot which two versions the update is between:\n{during}"
    );
}

/// An installed agent with an available update can still be activated and
/// deactivated with `Enter`, keeps its `● Active` mark beside `Update ▸`,
/// and offers `Alt+u` to update on the foot.
///
/// Broken deliberately by sending `Status::Outdated` to `Install` on `Enter`
/// and hiding `● Active` under `Status::Outdated`: pressing `Enter` did not
/// activate `agent-0` and the card did not show `● Active`.
#[test]
fn an_outdated_agent_activates_on_enter_and_shows_update_hint() {
    let _turn = crate::turn();
    let scratch = temporary("outdated-activate");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let root = file.with_file_name("agents");
    app.agents_root_for_test(root.clone());
    installed(&root, "agent-0", "0.9.0");
    support::press(&mut app, KeyCode::BackTab);

    app.handle(one_agent());
    let before = support::render(&mut app, 88, 16);
    assert!(
        before.contains("Activate") && before.contains("Alt+u") && before.contains("Update"),
        "the foot did not offer both Activate and Alt+u Update:\n{before}"
    );

    // Pressing Enter activates the installed version instead of updating it.
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.config().agent,
        vec!["agent-0"],
        "enter on an outdated installed agent did not activate it"
    );
    assert!(
        !app.is_waking(),
        "enter started an update instead of activating the installed agent"
    );
    let active = support::render(&mut app, 88, 16);
    assert!(
        active.contains("\u{25cf} Active") && active.contains("Update \u{25b8}"),
        "an active outdated card should show both Active and Update:\n{active}"
    );
    assert!(
        active.contains("Deactivate"),
        "the foot did not switch to Deactivate once active:\n{active}"
    );

    // Pressing Enter again deactivates it.
    support::press(&mut app, KeyCode::Enter);
    assert!(
        app.config().agent.is_empty(),
        "second enter did not deactivate the outdated agent"
    );
}

/// Clicking `Update ▸` on an outdated agent card starts updating it, while
/// clicking elsewhere on the card only focuses it (without starting an update).
///
/// Broken deliberately by always returning `update: false` in
/// `SettingsView::agent_card_at`: clicking `Update ▸` did not start the update.
#[test]
fn clicking_update_on_an_outdated_agent_card_starts_updating() {
    let _turn = crate::turn();
    let scratch = temporary("outdated-click-update");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let root = file.with_file_name("agents");
    app.agents_root_for_test(root.clone());
    installed(&root, "agent-0", "0.9.0");
    support::press(&mut app, KeyCode::BackTab);

    app.handle(one_agent());
    // Activate it first so the card renders `● Active · Update ▸`, proving the
    // hit test finds `Update ▸` even when `● Active` sits beside it.
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(app.config().agent, vec!["agent-0"]);

    let frame = support::render(&mut app, 88, 16);
    let (card_y, update_x) = support::text_block(&frame)
        .lines()
        .find_map(|line| {
            let (row, text) = line.split_once('|')?;
            let byte = text.find("Update \u{25b8}")?;
            Some((
                row.trim().parse::<u16>().ok()?,
                u16::try_from(obelus_text::text_width(&text[..byte])).ok()?,
            ))
        })
        .unwrap_or_else(|| panic!("could not find `Update ▸` on the card:\n{frame}"));

    // Clicking on the card's name (away from `Update ▸`) does not start an
    // update.
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: 4,
        y: card_y,
    });
    assert!(
        !app.is_waking(),
        "clicking on the card title unexpectedly started an update"
    );

    // Clicking directly on `Update ▸` starts the update.
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: update_x,
        y: card_y,
    });
    let after = support::render(&mut app, 88, 16);
    assert!(
        app.is_waking() && after.contains("Updating"),
        "clicking `Update ▸` did not start updating the agent:\n{after}"
    );
}

/// A registry of one agent, which installs with `npm`.
fn one_agent() -> Event {
    Event::Agent(obelus_agent::Event::Registry {
        agents: vec![obelus_agent::Agent {
            id: "agent-0".to_string(),
            name: "Agent 0".to_string(),
            version: "1.0.0".to_string(),
            description: "The only one".to_string(),
            authors: vec!["Somebody".to_string()],
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: "agent-0@1.0.0".to_string(),
                arguments: Vec::new(),
            },
        }],
        failure: None,
    })
}

/// The marks arrive one at a time, an event each, and the frame one lands
/// on writes a picture into cells that had a glyph in them.
///
/// Nothing else about the page has moved on that frame -- same cards, same
/// window, same room -- so a layout that watched only where the cards were
/// would let that picture be written under a visible caret.
#[test]
fn a_mark_arriving_is_a_picture_to_write() {
    let _turn = crate::turn();
    let scratch = temporary("marks-arriving");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::BackTab);

    let agents: Vec<obelus_agent::Agent> = (0..3)
        .map(|index| obelus_agent::Agent {
            id: format!("agent-{index}"),
            name: format!("Agent {index}"),
            version: "1.0.0".to_string(),
            description: "One of several".to_string(),
            authors: vec!["Somebody".to_string()],
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: format!("agent-{index}@1.0.0"),
                arguments: Vec::new(),
            },
        })
        .collect();
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents,
        failure: None,
    }));

    let screen = ratatui::layout::Rect::new(0, 0, 76, 16);
    support::render(&mut app, screen.width, screen.height);
    let editor = obelus_ui::editor_room(screen, &app);
    assert!(app.picture_moved_for_test(editor), "no first page");
    assert!(
        !app.picture_moved_for_test(editor),
        "a page that changed nothing still wanted the caret put out"
    );

    // Each mark in turn, and every one of them is a frame to write --
    // including the second and the third, which is where a page that
    // watched only its cards stopped noticing.
    for index in 0..3 {
        app.handle(Event::Agent(obelus_agent::Event::Icon {
            id: format!("agent-{index}"),
            svg: "<svg viewBox=\"0 0 16 16\"><rect width=\"16\" height=\"16\"/></svg>".to_string(),
        }));
        assert!(
            app.picture_moved_for_test(editor),
            "the mark for agent-{index} arrived without a picture to write"
        );
    }
}

/// A filter nobody has typed into has no caret, and one that has been
/// typed into does.
///
/// Two marks for one fact is the reason -- the row the reader is on says
/// where the keys are going -- and the agents page is what makes it matter
/// beyond the look of it: a terminal is handed a picture by writing it at
/// the caret, so a caret sat in an empty box has to be put out and brought
/// back every time a scrolled row moves the marks.
#[test]
fn an_empty_filter_has_no_caret() {
    let _turn = crate::turn();
    let scratch = temporary("empty-filter");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    let screen = ratatui::layout::Rect::new(0, 0, 76, 16);
    support::render(&mut app, screen.width, screen.height);
    assert!(
        obelus_ui::cursor_position(screen, &app).is_none(),
        "the settings opened with a caret in a filter nobody had typed into"
    );

    // And the agents tab, which is the one that draws pictures.
    support::press(&mut app, KeyCode::BackTab);
    support::render(&mut app, screen.width, screen.height);
    assert!(
        app.settings().expect("the settings").on_agents(),
        "not on the agents tab"
    );
    assert!(
        obelus_ui::cursor_position(screen, &app).is_none(),
        "the agents page put a caret in an empty filter"
    );

    // Typing is what asks for one, and it lands after what was typed.
    support::type_text(&mut app, "ag");
    support::render(&mut app, screen.width, screen.height);
    let caret = obelus_ui::cursor_position(screen, &app).expect("no caret to type at");
    assert_eq!(
        caret.y,
        screen.height - 1,
        "the filter's caret left the status row"
    );

    // And taking it back out takes the caret with it.
    support::press(&mut app, KeyCode::Backspace);
    support::press(&mut app, KeyCode::Backspace);
    assert!(
        app.settings().expect("the settings").query().is_empty(),
        "the filter still has something in it"
    );
    support::render(&mut app, screen.width, screen.height);
    assert!(
        obelus_ui::cursor_position(screen, &app).is_none(),
        "the caret stayed behind in an emptied filter"
    );
}

/// What a front end is told, kept for a test to look at.
#[derive(Debug, Default)]
struct Told {
    /// Every size it was told, in order.
    sizes: std::sync::Mutex<Vec<usize>>,
    /// And every ground.
    grounds: std::sync::Mutex<Vec<ratatui::style::Color>>,
    /// And every pair of colours a hold is drawn in.
    holds: std::sync::Mutex<Vec<(ratatui::style::Color, ratatui::style::Color)>>,
    /// And every colour the caret is drawn in.
    carets: std::sync::Mutex<Vec<ratatui::style::Color>>,
}

impl obelus_app::app::Drawing for Told {
    fn text_size(&self, points: usize) {
        self.sizes.lock().expect("what was said").push(points);
    }

    fn drawn_on(&self, ground: ratatui::style::Color) {
        self.grounds.lock().expect("what was said").push(ground);
    }

    fn holding(&self, held: ratatui::style::Color, row: ratatui::style::Color) {
        self.holds.lock().expect("what was said").push((held, row));
    }

    fn caret_in(&self, colour: ratatui::style::Color) {
        self.carets.lock().expect("what was said").push(colour);
    }

    /// Nothing: what this is a test of is the size, and the shape of the
    /// caret is said on every frame -- which is a test of its own, in the
    /// crate that draws one.
    fn animates(&self, _: bool) {}

    fn bar_tabs(&self, _: bool) {}

    fn caret_is(
        &self,
        _: obelus_app::app::Caret,
        _: Option<obelus_component::layers::Layer>,
        _: bool,
    ) {
    }

    /// Nor this: which faces a window draws with is its own business, and
    /// what is under test here is the size.
    fn use_fonts(&self, _: &[String]) {}

    /// Nor this, which has a test of its own in `themes`.
    fn hang(&self, _: Option<&obelus_theme::Wallpaper>) {}
}

impl Told {
    /// The last size it was told, or nothing if it was never told.
    ///
    /// The last rather than the whole list: reading the settings applies
    /// them more than once -- the reader's answers, then the project's laid
    /// over them -- and how many times is not something this is about.
    fn last(&self) -> Option<usize> {
        self.sizes.lock().expect("what was said").last().copied()
    }

    /// And the last ground, for the same reason.
    fn ground(&self) -> Option<ratatui::style::Color> {
        self.grounds.lock().expect("what was said").last().copied()
    }

    /// How many times a ground was said at all.
    fn grounds_said(&self) -> usize {
        self.grounds.lock().expect("what was said").len()
    }

    /// And the last pair a hold is drawn in.
    fn holds(&self) -> Option<(ratatui::style::Color, ratatui::style::Color)> {
        self.holds.lock().expect("what was said").last().copied()
    }

    /// And the last colour the caret is drawn in.
    fn caret(&self) -> Option<ratatui::style::Color> {
        self.carets.lock().expect("what was said").last().copied()
    }
}

/// The one setting the application cannot act on reaches the thing that
/// can, both when it says who it is and every time the settings change.
///
/// Both halves, because each passes with the other broken: a front end
/// told only at startup draws at the old size for the rest of the session,
/// and one told only on a change starts at whatever it guessed.
///
/// Deliberate break: taking the call out of `apply_config` leaves the
/// second assertion at one entry, and taking it out of `drawn_by` leaves
/// the first empty.
#[test]
fn the_size_of_the_text_reaches_whatever_is_drawing() {
    let _taken = crate::turn();
    let scratch = temporary("sizing");
    let file = settings_file(&scratch);
    std::fs::write(&file, "font_size = 20\n").expect("the settings");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    let told = std::sync::Arc::new(Told::default());
    app.drawn_by(told.clone());
    assert_eq!(told.last(), Some(20), "the size it starts at");

    // And the reader changes it -- or another Obelus does, which arrives
    // the same way: the file is read again and what it says is applied.
    std::fs::write(&file, "font_size = 24\n").expect("the settings");
    app.config_file_for_test(file);
    assert_eq!(told.last(), Some(24), "the size it was changed to");
}

/// And so does what the page is drawn on, which a window wants for the
/// margin round the grid: a window is not a whole number of cells, and
/// the strip left over is the one part of it no cell says the colour of.
///
/// Both moments again, and for the same reason each half fails on its
/// own: a front end told only at startup paints last week's theme round
/// this week's page, and one told only on a change has no colour at all
/// until the reader touches a setting.
///
/// Deliberate break: take the call out of `set_theme` and the second
/// assertion still holds the light theme's ground; take it out of
/// `drawn_by` and the first has nothing to compare.
#[test]
fn what_the_page_is_drawn_on_reaches_whatever_is_drawing() {
    let _taken = crate::turn();
    let scratch = temporary("grounding");
    let file = settings_file(&scratch);
    std::fs::write(&file, "theme = \"light\"\n").expect("the settings");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    let told = std::sync::Arc::new(Told::default());
    app.drawn_by(told.clone());
    let light = app.theme().background;
    assert_eq!(told.ground(), Some(light), "the ground it starts on");

    std::fs::write(&file, "theme = \"dark\"\n").expect("the settings");
    app.config_file_for_test(file);
    let dark = app.theme().background;
    assert_ne!(light, dark, "the two themes are drawn on the same colour");
    assert_eq!(told.ground(), Some(dark), "the ground it was changed to");
}

/// And a theme being previewed is what the window is drawn on, and so is
/// the one put back when the reader escapes.
///
/// Neither is a change to the settings -- nobody has chosen anything -- so
/// a ground said only where the settings are applied never heard of
/// either: the cells were in the theme under the selection and the
/// margin and the title bar round them in the one before it.
///
/// Deliberate break: take the call back out of `set_theme` and put it in
/// `apply_config`, where it was. The first assertion then holds the dark
/// theme's ground while the page is in the light one. And take away the
/// `moved` in `set_theme`, and the count goes up by one a frame.
#[test]
fn a_theme_being_previewed_is_what_the_window_is_drawn_on() {
    let _taken = crate::turn();
    let scratch = temporary("previewing");
    let file = settings_file(&scratch);
    // Dark, because it is the first of the two: moving down from it walks
    // to light, and moving down from light walks nowhere.
    std::fs::write(&file, "theme = \"dark\"\n").expect("the settings");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file);
    let told = std::sync::Arc::new(Told::default());
    app.drawn_by(told.clone());
    let chosen = app.theme().background;

    support::press_control(&mut app, 'p');
    support::type_text(&mut app, "choose-theme");
    support::press(&mut app, KeyCode::Enter);
    // A frame on either side of the arrow: the list's window is settled
    // by one, so before it there are no rows for the arrow to walk, and
    // the preview is worn by one, so before it the page is in the old
    // theme still.
    support::render(&mut app, 60, 12);
    support::press(&mut app, KeyCode::Down);
    support::render(&mut app, 60, 12);
    let previewing = app.theme().background;
    assert_ne!(
        previewing, chosen,
        "the next theme is drawn on the same colour"
    );
    assert_eq!(told.ground(), Some(previewing), "the theme being previewed");
    // And said once. The preview is worn again on every frame the list is
    // open, and a window told something wakes to draw it: saying it every
    // time is a frame asking for the next one for as long as the list is
    // up.
    let said = told.grounds_said();
    support::render(&mut app, 60, 12);
    support::render(&mut app, 60, 12);
    assert_eq!(
        told.grounds_said(),
        said,
        "a frame said the same ground again"
    );

    support::press(&mut app, KeyCode::Esc);
    assert_eq!(told.ground(), Some(chosen), "the theme put back");
}

/// And so do the two colours a hold is drawn in, which a window wants
/// because it finds the hold in the cells rather than being told where it
/// is.
///
/// Which is the whole reason they go this way. A shape would be a claim
/// about a region of one frame, and every view with a list in it would
/// have to remember to make it -- a table of arms, and the next list
/// added is the one that forgets. These are a fact about the theme, so
/// they are said the way the ground is and at the same two moments, and a
/// view is drawn like every other view because it paints the row that
/// colour, which it must do anyway for the terminal.
///
/// Deliberate break: take the call out of `set_theme` and the second
/// assertion still holds the light theme's pair; take it out of
/// `drawn_by` and the first has nothing to compare.
#[test]
fn the_colours_a_hold_is_drawn_in_reach_whatever_is_drawing() {
    let _taken = crate::turn();
    let scratch = temporary("holding");
    let file = settings_file(&scratch);
    std::fs::write(&file, "theme = \"light\"\n").expect("the settings");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    let told = std::sync::Arc::new(Told::default());
    app.drawn_by(told.clone());
    let light = (
        app.theme().selection_background,
        app.theme().selected_row_background,
    );
    assert_eq!(told.holds(), Some(light), "the pair it starts on");

    std::fs::write(&file, "theme = \"dark\"\n").expect("the settings");
    app.config_file_for_test(file);
    let dark = (
        app.theme().selection_background,
        app.theme().selected_row_background,
    );
    assert_ne!(light, dark, "the two themes hold in the same colours");
    assert_eq!(told.holds(), Some(dark), "the pair it was changed to");
}

/// And so does the colour the caret is drawn in, which only a window draws
/// a caret in at all.
///
/// The theme's caret, which is not its ink: catppuccin's is rosewater.
///
/// Deliberate breaks: the call taken out of `say_the_colours` (nothing is
/// said), and `Theme::caret` answering the ink (the second is catppuccin's
/// ink, not its rosewater).
#[test]
fn the_colour_the_caret_is_drawn_in_reaches_whatever_is_drawing() {
    let _taken = crate::turn();
    let scratch = temporary("caret");
    let file = settings_file(&scratch);
    std::fs::write(
        &file,
        "theme = \"dark\"
",
    )
    .expect("the settings");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    let told = std::sync::Arc::new(Told::default());
    app.drawn_by(told.clone());
    assert_eq!(
        told.caret(),
        Some(app.theme().foreground),
        "dark leaves the caret to its ink"
    );

    std::fs::write(
        &file,
        "theme = \"catppuccin-mocha\"
",
    )
    .expect("the settings");
    app.config_file_for_test(file);
    assert_eq!(
        told.caret(),
        Some(ratatui::style::Color::Rgb(245, 224, 220)),
        "catppuccin's caret is its rosewater"
    );
}

/// A settings file that will not read is a problem marked on that file.
///
/// Which is the point of marking it there rather than only saying so: the
/// reader who opens the file to fix it is shown the line, and the count on
/// the status row, the keys that walk problems and the list they are in are
/// the ones they already have -- nothing here is a second kind of mark.
///
/// Deliberate break: `settings_unreadable` saying its piece and stopping,
/// which is what it did before Obelus said anything about its own files.
#[test]
fn a_settings_file_that_will_not_read_is_marked_on_that_file() {
    let _taken = crate::turn();
    let scratch = temporary("unreadable");
    let file = settings_file(&scratch);
    std::fs::write(&file, "theme = \"dark\"\nfont_size 15\n").expect("writing a settings file");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&file).expect("opening the settings file"),
    ]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 72, 24);

    let problems: Vec<_> = app.problems().collect();
    assert_eq!(problems.len(), 1, "{problems:?}");
    let problem = problems[0];
    assert_eq!(
        problem.severity,
        obelus_lsp::trouble::Severity::Error,
        "a file none of whose settings took is not a remark"
    );
    // Obelus's own name, which is what says who noticed -- and what tells
    // this one from a server's when one of them is taken away.
    assert_eq!(problem.source.as_deref(), Some("Obelus"));
    // The second line, counted from zero, and over characters rather than
    // over nothing: the parser stops between two of them.
    assert_eq!(problem.span.line.get(), 1, "{:?}", problem.span);
    assert!(
        problem.span.end_column.get() > problem.span.column.get(),
        "{:?}",
        problem.span
    );
}

/// And fixing the file takes the mark away.
///
/// A mark that outlived what it was about would be the one thing a mark
/// must not be, which is wrong -- and the settings file is watched, so the
/// moment somebody fixes it Obelus reads it again.
///
/// Deliberate break: `nothing_wrong_with` never called where the file
/// reads, which leaves the old mark beside the new reading.
#[test]
fn fixing_the_settings_file_takes_the_mark_away() {
    let _taken = crate::turn();
    let scratch = temporary("fixed");
    let file = settings_file(&scratch);
    std::fs::write(&file, "theme = \"dark\"\nfont_size 15\n").expect("writing a settings file");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&file).expect("opening the settings file"),
    ]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 72, 24);
    assert_eq!(app.problems().count(), 1, "the broken file was not marked");

    std::fs::write(&file, "theme = \"dark\"\nfont_size = 15\n").expect("fixing the file");
    // The same road the watcher sends Obelus down when somebody else
    // writes that file.
    app.config_file_for_test(file.clone());
    assert_eq!(app.problems().count(), 0, "the mark outlived the mistake");
}

/// A line of a settings file that did nothing is a warning on that line.
///
/// Which is the whole of what a reader gets told about it otherwise:
/// nothing. The file read, so every other line took -- a warning and not an
/// error -- and from the outside a setting Obelus has never heard of looks
/// exactly like one that was obeyed.
///
/// Deliberate break: `apply` going on logging and reporting nothing, which
/// leaves the count at zero.
#[test]
fn a_line_that_did_nothing_is_a_warning_on_that_line() {
    let _taken = crate::turn();
    let scratch = temporary("ignored");
    let file = settings_file(&scratch);
    std::fs::write(
        &file,
        "theme = \"dark\"\nshrift = 15\n\n[agents]\ncopilot = \"gpt-5\"\n",
    )
    .expect("writing a settings file");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&file).expect("opening the settings file"),
    ]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 72, 24);

    let problems: Vec<_> = app.problems().collect();
    assert_eq!(problems.len(), 2, "{problems:?}");
    for problem in &problems {
        assert_eq!(
            problem.severity,
            obelus_lsp::trouble::Severity::Warning,
            "a line that did nothing in a file that read is not an error"
        );
        assert_eq!(problem.source.as_deref(), Some("Obelus"));
    }
    let said: Vec<(usize, &str)> = problems
        .iter()
        .map(|problem| (problem.span.line.get(), problem.message.as_str()))
        .collect();
    assert!(
        said.contains(&(1, "No setting is called `shrift`")),
        "{said:?}"
    );
    // Under the table it is in, which is the only way to say which of an
    // agent's lines is the one that is wrong.
    assert!(
        said.contains(&(4, "The value of `agents.copilot` must be a table")),
        "{said:?}"
    );
}

/// And what a project's file may not set is marked on the project's file.
///
/// On that one and not the reader's: two files can name the same setting,
/// and a mark on the wrong one sends the reader to a line that is right.
///
/// Deliberate break: `apply_project` reporting against `settled.path`,
/// which is the reader's own file.
#[test]
fn what_a_project_may_not_set_is_marked_on_the_projects_file() {
    let _taken = crate::turn();
    let scratch = project("not-allowed", "wrap = true\nagent = \"copilot\"\n");
    let theirs = scratch.path().join(".obelus").join("config.toml");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&theirs).expect("opening the project's settings"),
    ]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    let mine = temporary("not-allowed-mine");
    app.config_file_for_test(settings_file(&mine));
    support::lay_out(&mut app, 72, 24);

    let problems: Vec<_> = app.problems().collect();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].message, "A project may not set `agent`");
    // The second line of the project's file, where `agent` is written.
    assert_eq!(problems[0].span.line.get(), 1);
}

/// The list a workflow is chosen from says what each one does, whole: a
/// name like `feature-branch` says nothing to a reader who does not know
/// the term, and the list is where the choosing is done.
///
/// Asked of the last words as well as the first, because the list keeps a
/// detail to two rows unless it is told otherwise, and those are Obelus's
/// own words cut off half-way.
///
/// Broken deliberately five ways: the choices with no detail, which
/// leaves neither on screen; the list not wrapping, which leaves one row of
/// each; the list without `details_whole`, which loses the last words;
/// the list at the ordinary height, which leaves `Feature branch` off it;
/// and at twice that, which leaves `No workflow` off the top.
#[test]
fn each_workflow_says_what_it_does_where_it_is_chosen() {
    let _turn = crate::turn();
    let scratch = temporary("workflows");
    let mut app = open(&settings_file(&scratch));
    support::type_text(&mut app, "workflow");
    support::press(&mut app, KeyCode::Enter);
    assert!(app.picker().is_some(), "the workflows did not open");
    // Sixty columns, where the three together are taller than an ordinary
    // compact list: it draws a choice whole or not at all, so one of them
    // would be a blank.
    let dump = support::render(&mut app, 60, 36);
    // The rows joined, because at this width a sentence breaks wherever
    // the wrapping puts it.
    let text = support::text_block(&dump)
        .lines()
        .filter_map(|row| row.split_once('|').map(|(_, cells)| cells.trim()))
        .collect::<Vec<_>>()
        .join(" ");
    for said in [
        "Obelus asks nothing of the agent",
        "straight in the checkout you are reading.",
        "The agent works on a branch",
        "removed only when you say so.",
        "The agent changes the checkout you are reading",
        "until you say so.",
        "No workflow",
        "In place",
        "Feature branch",
    ] {
        assert!(text.contains(said), "{said:?} is not on the list:\n{dump}");
    }
}

/// A role is chosen from a list that says who the agent is in each, and
/// the one chosen is what the row says and what the file keeps.
///
/// Broken deliberately three ways: the choices with no detail, which
/// leaves `calls itself Obelus` and `few words` off the list; `called` not
/// naming a role, which leaves `soldier` on the row where `Soldier and
/// commander` should be; and the list at the ordinary height, which draws only
/// the choices around the one in force and leaves `Soldier and commander` off
/// it.
#[test]
fn a_role_is_chosen_from_a_list_that_says_who_the_agent_is() {
    let _turn = crate::turn();
    let scratch = temporary("roles");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::type_text(&mut app, "role");
    support::press(&mut app, KeyCode::Enter);
    assert!(app.picker().is_some(), "the roles did not open");
    let dump = support::render(&mut app, 100, 40);
    let text = support::text_block(&dump)
        .lines()
        .filter_map(|row| row.split_once('|').map(|(_, cells)| cells.trim()))
        .collect::<Vec<_>>()
        .join(" ");
    // Words of the list's own rather than `Obelus`, which the row behind
    // it says as well.
    for said in [
        "calls itself Obelus",
        "Soldier and commander",
        "the outcome first, in few words",
        "Eunuch and emperor",
    ] {
        assert!(text.contains(said), "{said:?} is not on the list:\n{dump}");
    }
    support::type_text(&mut app, "soldier");
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(app.config().role, "soldier");
    let written = std::fs::read_to_string(&file).expect("the file was written");
    assert_eq!(
        obelus_config::from_toml(&written).role,
        "soldier",
        "the file does not say so: {written:?}"
    );
    let dump = support::render(&mut app, 100, 24);
    assert!(
        support::text_block(&dump).contains("Soldier and commander"),
        "the row does not say what was chosen:\n{dump}"
    );
}

/// A workflow is called by its title wherever it is drawn, and written
/// down by its name.
///
/// The name is the setting's word, and a word like `feature-branch` is a
/// name and not copy: the row says the title, the list says it too and
/// opens on the title of the one in force, and what is chosen is written
/// by its name.
///
/// The feature branch is the default, so it is the row before anything is
/// chosen, and what is chosen and written is `none` -- a default is not
/// written at all.
///
/// Broken deliberately five ways: the list's label back to the name,
/// which leaves no `Feature branch` on the list; the settings row's
/// `value_of` handing back the word, which leaves `feature-branch` on the
/// page; `prefer` given the word, which opens the list on the first row
/// rather than on the one in force; `CONTROL_WIDTH` at 14, which puts
/// the arrow against the title and the title against the edge -- on a
/// page narrow enough that the column is the least it may be; and the
/// file given the title, which writes `No workflow`.
#[test]
fn a_workflow_is_called_by_its_title_and_written_by_its_name() {
    let _turn = crate::turn();
    let scratch = temporary("workflow-titles");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::type_text(&mut app, "workflow");

    // Narrow enough that the column is the least it may be, which is the
    // width this is about: a wider page gives the title room to spare.
    let dump = support::render(&mut app, 40, 24);
    let text = support::text_block(&dump);
    assert!(
        text.contains("Feature branch"),
        "the row does not say the title:\n{dump}"
    );
    assert!(
        !text.contains("feature-branch"),
        "the row says the name:\n{dump}"
    );
    // Room before the arrow and after it: a title as wide as the column
    // put the arrow against the word and the word against the edge.
    assert!(
        text.lines()
            .any(|row| row.contains("Feature branch \u{25b8} ")),
        "the row has no room round its arrow:\n{dump}"
    );

    support::press(&mut app, KeyCode::Enter);
    let picker = app.picker().expect("the workflows did not open");
    let labels: Vec<String> = picker.matches().map(|item| item.label.clone()).collect();
    assert_eq!(labels, ["No workflow", "In place", "Feature branch"]);
    assert_eq!(
        picker.selected_item().map(|item| item.label.as_str()),
        Some("Feature branch"),
        "the list did not open on the one in force"
    );

    support::press(&mut app, KeyCode::Up);
    support::press(&mut app, KeyCode::Up);
    support::press(&mut app, KeyCode::Enter);
    assert!(app.picker().is_none(), "choosing did not close the list");
    assert_eq!(app.config().workflow, "none");
    let written = std::fs::read_to_string(&file).expect("the file was written");
    assert!(
        written.contains("workflow = \"none\""),
        "the file does not say so by name: {written:?}"
    );
}

/// How long a conversation is kept is said as a length of time wherever it
/// is drawn -- turned as well as standing -- and written down as a number of
/// days.
///
/// `30` on its own does not say thirty of what.
///
/// Broken deliberately three ways: `App::called` without its arm for this
/// setting, which leaves `30` on the row; the settings row's `value_of`
/// handing back the number, which leaves `30 ▸` on the page; and the dial
/// saying what the arrows came to by its number rather than its title
/// (`dial_said` without the title), which turned `A month` into `◂ 29 ▸`.
#[test]
fn how_long_a_conversation_is_kept_is_said_as_a_length_of_time() {
    let _turn = crate::turn();
    let scratch = temporary("conversation-days");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::type_text(&mut app, "conversation history");

    let dump = support::render(&mut app, 100, 24);
    let text = support::text_block(&dump);
    assert!(
        text.contains("A month \u{25b8}"),
        "the row does not say a month:\n{dump}"
    );

    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, 100, 24);
    assert!(
        support::text_block(&dump).contains("\u{25c2} A month \u{25b8}"),
        "the dial does not say a month:\n{dump}"
    );
    support::press(&mut app, KeyCode::Left);
    let dump = support::render(&mut app, 100, 24);
    assert!(
        support::text_block(&dump).contains("\u{25c2} 29 days \u{25b8}"),
        "a turn is not said as days:\n{dump}"
    );

    support::press(&mut app, KeyCode::Backspace);
    support::press(&mut app, KeyCode::Backspace);
    support::type_text(&mut app, "7");
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(app.config().conversation_days, 7);
    let written = std::fs::read_to_string(&file).expect("the file was written");
    assert!(
        written.contains("conversation_days = 7"),
        "the file does not say so in days: {written:?}"
    );
}

/// A number of days the list does not offer, written into the file by hand,
/// is said as days rather than as a bare number.
///
/// Broken deliberately twice: `App::called` answering only the offered
/// numbers, which leaves `14 ▸` on the row; and the settings view asking
/// only about the offered words and not the one in force, which does the
/// same.
#[test]
fn a_number_of_days_the_list_does_not_offer_is_said_as_days() {
    let _turn = crate::turn();
    let scratch = temporary("conversation-days-by-hand");
    let file = settings_file(&scratch);
    std::fs::write(&file, "conversation_days = 14\n").expect("the settings");
    let mut app = open(&file);
    assert_eq!(
        app.config().conversation_days,
        14,
        "the file was not read, so this proves nothing"
    );
    support::type_text(&mut app, "conversation history");

    let dump = support::render(&mut app, 100, 24);
    assert!(
        support::text_block(&dump).contains("14 days \u{25b8}"),
        "the row does not say days:\n{dump}"
    );
}

/// A workflow nothing answers to is marked on the line that names it.
///
/// On a project's file, because that is where a workflow is most often
/// chosen. The word was taken as no workflow at all, so the line read as
/// obeyed while the agent was told nothing -- which from the outside is a
/// setting that silently does not work.
///
/// Deliberate break: `apply` taking any word, as it did, which leaves no
/// problem at all.
#[test]
fn a_workflow_nothing_answers_to_is_marked() {
    let _taken = crate::turn();
    let scratch = project("no-workflow", "workflow = \"feature_branch\"\n");
    let theirs = scratch.path().join(".obelus").join("config.toml");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&theirs).expect("opening the project's settings"),
    ]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    let mine = temporary("no-workflow-mine");
    app.config_file_for_test(settings_file(&mine));
    support::lay_out(&mut app, 72, 24);

    let problems: Vec<_> = app.problems().collect();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(
        problems[0].message,
        "Not one of the choices: `feature_branch`"
    );
    assert_eq!(problems[0].span.line.get(), 0);
    assert_eq!(
        app.config().workflow,
        obelus_config::Config::default().workflow,
        "the word was taken anyway"
    );
}

/// And it is said over the welcome screen, because a reader who has just
/// started Obelus has opened no settings file to see the mark on.
///
/// Broken deliberately the same way as the one above: `apply` taking any
/// word leaves the start with nothing to say.
#[test]
fn a_workflow_nothing_answers_to_is_said_on_the_welcome_screen() {
    let _taken = crate::turn();
    let scratch = project("no-workflow-welcome", "workflow = \"feature_branch\"\n");
    let mut app = App::new(Vec::new());
    app.working_directory_for_test(scratch.path().to_path_buf());
    let mine = temporary("no-workflow-welcome-mine");
    app.config_file_for_test(settings_file(&mine));
    // Started, the way `main` does: what went wrong is put up then.
    let (sender, _events) = std::sync::mpsc::channel();
    app.start(sender);
    support::lay_out(&mut app, 100, 30);
    let dump = support::render(&mut app, 100, 30);
    assert!(
        support::text_block(&dump).contains("Not one of the choices: `feature_branch`"),
        "the welcome screen does not say so:\n{dump}"
    );
}

/// A line of the key table that bound nothing is a warning on that line.
///
/// The three ways it can happen, each with a different thing left to say:
/// a command that has been renamed, a chord Obelus cannot read at all, and
/// a chord it can read and may not be given. A key that silently never
/// fires is the thing the whole `why_not` judgement exists to prevent, and
/// until now the file was the one place it could still happen.
///
/// And `ctrl+shift` on a letter is not one of them: it binds, as the
/// editors' layouts do, and a terminal that cannot send it sends `ctrl` and
/// the letter -- which is said nowhere, by the reader's choice.
///
/// Deliberate break: `Keymap::with` skipping quietly, which is what it did
/// -- the count drops to zero. And `keys_that_bound_nothing` looking the
/// span up under the bare name rather than under `keys.`, which leaves
/// three problems with nowhere to be. And refusing control with a capital
/// in `why_not` again: `ctrl+shift+u` was a fourth.
#[test]
fn a_key_that_bound_nothing_is_a_warning_on_that_line() {
    let _taken = crate::turn();
    let scratch = temporary("unbound");
    let file = settings_file(&scratch);
    std::fs::write(
        &file,
        "theme = \"dark\"\n\n[keys]\nopen-file = \"f1\"\nopen-fiel = \"f2\"\n\
         save-file = \"ctrl+shiftier+s\"\nclose-document = \"ctrl+enter\"\n\
         redo = \"ctrl+shift+u\"\n",
    )
    .expect("writing a settings file");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&file).expect("opening the settings file"),
    ]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 72, 24);

    let said: Vec<(usize, String)> = app
        .problems()
        .map(|problem| (problem.span.line.get(), problem.message.clone()))
        .collect();
    assert_eq!(said.len(), 3, "{said:?}");
    // The lines that bind are not among them.
    assert!(
        !said.iter().any(|(line, _)| *line == 3 || *line == 7),
        "{said:?}"
    );
    assert_eq!(said[0], (4, "No command is called `open-fiel`".to_string()));
    assert_eq!(
        said[1],
        (5, "No key is called `ctrl+shiftier+s`".to_string())
    );
    // The reason the page that binds keys gives, in its own words, because
    // it is the same judgement.
    assert!(
        said[2].1.starts_with("No command can be on `ctrl+enter`: "),
        "{said:?}"
    );
    assert_eq!(said[2].0, 6);
}

/// A theme nothing answers to is a warning on the line that names it.
///
/// The colours on screen stay as they are, which is the other half of the
/// same judgement: a reader who cannot read the screen cannot fix the file.
/// So the only way they find out is the mark, and it goes on the line they
/// wrote rather than on a file that does not exist.
///
/// Deliberate break: `apply_config` going back to `if let Some(theme)`,
/// which leaves nothing written down.
#[test]
fn a_theme_nothing_answers_to_is_a_warning_on_its_line() {
    let _taken = crate::turn();
    let scratch = temporary("no-theme");
    let file = settings_file(&scratch);
    std::fs::write(&file, "icons = true\ntheme = \"moonlight\"\n").expect("writing the settings");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&file).expect("opening the settings file"),
    ]);
    app.config_file_for_test(file.clone());
    support::lay_out(&mut app, 72, 24);

    let problems: Vec<_> = app.problems().collect();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].message, "No theme is called `moonlight`");
    assert_eq!(
        problems[0].severity,
        obelus_lsp::trouble::Severity::Warning,
        "a theme that is not there leaves the colours alone"
    );
    // The second line, where the name is written.
    assert_eq!(problems[0].span.line.get(), 1);
}

/// And a theme file that will not parse is an error on that file.
///
/// On the theme's own file and not on the line that names it: the name is
/// right, and the line that is wrong is in the other file.
///
/// Deliberate break: `read_where` handing back no span, which leaves the
/// mark with nowhere to be and the count at zero.
#[test]
fn a_theme_file_that_will_not_read_is_an_error_on_that_file() {
    let _taken = crate::turn();
    let scratch = temporary("bad-theme");
    let themes = scratch.path().join("themes");
    std::fs::create_dir_all(&themes).expect("a themes directory");
    let theme = themes.join("moonlight.toml");
    std::fs::write(&theme, "base = \"dark\"\n\n[syntax]\nkeyword \"#ff0000\"\n")
        .expect("writing a theme");

    let file = settings_file(&scratch);
    std::fs::write(&file, "theme = \"moonlight\"\n").expect("writing the settings");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&theme).expect("opening the theme"),
    ]);
    app.config_file_for_test(file);
    support::lay_out(&mut app, 72, 24);

    let problems: Vec<_> = app.problems().collect();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].message.starts_with("Could not read this theme"),
        "{problems:?}"
    );
    assert_eq!(problems[0].severity, obelus_lsp::trouble::Severity::Error);
    // The fourth line, where the equals is missing.
    assert_eq!(problems[0].span.line.get(), 3);
}

/// And notes that will not read are an error on the notes' own file.
///
/// A file a reader opens: they write notes into it from the page and edit
/// it by hand, so being told the whole list will not read without being
/// told which line is a reader reading it all themselves. Nothing is shown
/// and nothing is written while it is like that -- an empty page is not
/// what the file says, it is what Obelus can make of it.
///
/// Deliberate break: `the_notes_now` saying its piece and stopping, which
/// is what it did.
#[test]
fn notes_that_will_not_read_are_an_error_on_the_notes_file() {
    let _taken = crate::turn();
    let scratch = support::Scratch::new("notes-unreadable");
    support::make_room_for_notes(scratch.path());
    let notes = obelus_todo::path(scratch.path()).expect("a tree that is there");
    std::fs::write(&notes, "[[todo]]\nid = \"ABCDEFGH\"\nsaid \"a note\"\n").expect("the notes");

    let mut app = App::new(vec![
        obelus_buffer::Buffer::open(&notes).expect("opening the notes"),
    ]);
    app.working_directory_for_test(scratch.path().to_path_buf());
    let mine = temporary("notes-unreadable-settings");
    app.config_file_for_test(settings_file(&mine));
    support::lay_out(&mut app, 72, 24);
    dispatch::dispatch(&mut app, Command::TodoOpen);

    let problems: Vec<_> = app.problems().collect();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0]
            .message
            .starts_with("Could not read the notes file"),
        "{problems:?}"
    );
    assert_eq!(problems[0].severity, obelus_lsp::trouble::Severity::Error);
    // The third line, where the equals is missing.
    assert_eq!(problems[0].span.line.get(), 2);
}

/// Nothing on the page writes in the column its bar is in.
///
/// Two writers reached into it, and both are covered here because each
/// passes with the other broken: a group's heading, which filled the whole
/// region rather than the room left beside the bar, and a value as wide as
/// its own column, which put the arrow that follows it in the column along.
/// The bar came out with a gap at every group and at every long value --
/// and in a window, where those blocks are the bar *saying where it is* and
/// the shape is drawn from them, a bar with a hole in it stopped being a
/// bar at all and came out as a column of squares.
///
/// The track is blank now, so what a writer leaves there is anything but
/// a blank -- and the mark, on the page's first row, which is a heading.
///
/// Deliberate break: `..region` in place of `width: room` where the heading
/// is drawn, or `after + 1` in place of `arrow_at` beside a value.
#[test]
fn nothing_on_the_page_writes_in_the_column_the_bar_is_in() {
    let _taken = crate::turn();
    let scratch = temporary("bar-column");
    let file = settings_file(&scratch);
    // A theme whose name is wider than the column a value is given, so the
    // arrow beside it has nowhere of its own left to go.
    std::fs::write(&file, "theme = \"catppuccin-mocha-with-a-longer-name\"\n")
        .expect("the settings");
    let mut app = open(&file);

    let dump = support::render(&mut app, 66, 12);
    let body = body_of(&dump);
    assert!(
        body[0].ends_with('\u{2588}'),
        "the mark is not on the heading's row: {:?}\n{dump}",
        body[0]
    );
    for (at, row) in body.iter().enumerate() {
        assert!(
            row.ends_with(['\u{2588}', ' ']),
            "row {at} of the body is not the bar's: {row:?}\n{dump}"
        );
    }
}

/// The rows of a settings page's body: what is between the rule under the
/// tabs and the rule over the foot, without the dump's own row numbers.
///
/// The whole body, because the first row and the last are where a heading
/// and a foot reach into the bar's column -- and a test that looked only
/// at the run between the first block and the last would see neither.
fn body_of(dump: &str) -> Vec<&str> {
    let rows: Vec<&str> = support::text_block(dump)
        .lines()
        .filter_map(|row| row.split_once('|'))
        .map(|(_, said)| said)
        .collect();
    let rule = |row: &&str| !row.is_empty() && row.chars().all(|cell| cell == '\u{2500}');
    let top = rows.iter().position(rule).expect("a rule under the tabs");
    let foot = rows
        .iter()
        .skip(top + 1)
        .position(rule)
        .expect("a rule over the foot")
        + top
        + 1;
    assert!(foot > top + 1, "the page has a body: {rows:?}");
    rows[top + 1..foot].to_vec()
}

/// A group's name is bold, which is what tells a heading from a setting.
///
/// The word and nothing else stands for a group -- no rule across the page
/// and no second colour -- so the weight is what is left, and it is on the
/// word itself rather than on a row of its own. The same answer a heading
/// gets when Obelus is reading somebody's markdown.
///
/// The cells rather than the dump, because what says a character is bold is
/// a modifier and the dump names a style by its colours.
///
/// Deliberate break: drop the `add_modifier` in `SettingsView::heading`. A
/// group's name is then a setting's name with nothing on it, on a page
/// whose whole shape is names under names.
#[test]
fn a_groups_name_is_bold() {
    let _turn = crate::turn();
    let scratch = temporary("heading-bold");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    let dump = support::render(&mut app, 76, 16);
    let rows: Vec<&str> = support::text_block(&dump)
        .lines()
        .filter(|row| row.contains('|'))
        .collect();
    // The first group's heading, and the first setting under it.
    let heading = rows
        .iter()
        .position(|row| row.contains("Appearance"))
        .unwrap_or_else(|| panic!("no heading:\n{dump}"));
    let setting = rows
        .iter()
        .position(|row| row.contains("Theme"))
        .unwrap_or_else(|| panic!("no setting:\n{dump}"));

    let cells = support::cells_of(&mut app, 76, 16);
    let bold = |row: usize, word: &str| {
        let at = support::column_of(rows[row], word);
        cells
            .cell((
                u16::try_from(at).expect("a column"),
                u16::try_from(row).expect("a row"),
            ))
            .expect("a cell")
            .modifier
            .contains(ratatui::style::Modifier::BOLD)
    };
    assert!(
        bold(heading, "Appearance"),
        "the heading is not bold:\n{dump}"
    );
    assert!(
        !bold(setting, "Theme"),
        "a setting is bold as well, so the weight says nothing:\n{dump}"
    );
}

/// Which rows of the last column are a bar's: the nearest one there a
/// press could take hold of.
///
/// Asked of the bars the frame left rather than of the cells, which say
/// where the mark is and leave the track blank.
fn bar_rows(app: &mut App, width: u16, height: u16) -> Vec<u16> {
    support::render(app, width, height);
    app.bars()
        .iter()
        .rev()
        .find(|drawn| drawn.bar.area.x == width - 1)
        .map(|drawn| (drawn.bar.area.top()..drawn.bar.area.bottom()).collect())
        .unwrap_or_default()
}

/// Drags the bar in the last column from its first row to its last.
fn drag_the_bar_down(app: &mut App, width: u16, height: u16) {
    let rows = bar_rows(app, width, height);
    let (first, last) = (rows[0], *rows.last().expect("a bar"));
    for (kind, y) in [
        (obelus_app::event::Pointer::Pressed, first),
        (obelus_app::event::Pointer::Dragged, last),
        (obelus_app::event::Pointer::Released, last),
    ] {
        app.handle(Event::Pointer {
            kind,
            x: width - 1,
            y,
        });
        support::lay_out(app, width, height);
    }
}

/// The page of settings goes where its bar is dragged, and the focus stays
/// on the setting it was on.
///
/// Deliberate break: draw from `window.top().min(window.focus())` in
/// `placed` again. The bar's mark goes down and every row stays where it
/// was.
#[test]
fn the_settings_go_where_their_bar_is_dragged() {
    let _turn = crate::turn();
    let scratch = temporary("dragged");
    let mut app = open(&settings_file(&scratch));
    let before = support::render(&mut app, 66, 12);

    drag_the_bar_down(&mut app, 66, 12);
    let after = support::render(&mut app, 66, 12);
    let rows = |dump: &str| -> Vec<String> {
        // The page's own rows, without the bar's column.
        support::text_block(dump)
            .lines()
            .skip(1)
            .take(9)
            .map(|row| row.chars().take(60).collect())
            .collect()
    };
    assert_ne!(rows(&before), rows(&after), "the rows stayed put:\n{after}");
    assert_eq!(app.settings().expect("the settings").focus(), 0);
}

/// A press half way down the page's bar goes half way down the page, in
/// entries -- not to the end.
///
/// The bar is measured in rows and the window moves by the entry, and an
/// entry is several rows: a row half way down the bar, taken for an entry,
/// is an entry past the last, and the page went to its end wherever the
/// bar was pressed. The drag to the foot, which is the other test here,
/// cannot tell: the foot is the end either way.
///
/// Deliberate break: take `bars::in_items` out of `SettingsView::column`.
/// The press half way down shows the last screenful.
#[test]
fn a_press_half_way_down_the_settings_bar_goes_half_way() {
    let _turn = crate::turn();
    let scratch = temporary("pressed-half-way");
    let mut app = open(&settings_file(&scratch));
    let rows = bar_rows(&mut app, 66, 12);
    let middle = rows[rows.len() / 2];
    for kind in [
        obelus_app::event::Pointer::Pressed,
        obelus_app::event::Pointer::Released,
    ] {
        app.handle(Event::Pointer {
            kind,
            x: 65,
            y: middle,
        });
        support::lay_out(&mut app, 66, 12);
    }
    let half_way = app.settings().expect("the settings").top();

    drag_the_bar_down(&mut app, 66, 12);
    let end = app.settings().expect("the settings").top();
    assert!(
        half_way > 0 && half_way < end,
        "half way down the bar is entry {half_way}, and the end is {end}"
    );
}

/// And the agents page, whose cards are as tall as they need: dragged to
/// the foot it shows the last of them, and the focus stays on the first.
///
/// Deliberate break: draw from `top().min(focus)` in `SettingsView::agents`
/// again. The bar's mark goes down and the first card stays at the top.
#[test]
fn the_agents_go_where_their_bar_is_dragged() {
    let _turn = crate::turn();
    let scratch = temporary("cards-dragged");
    let mut app = open(&settings_file(&scratch));
    support::press(&mut app, KeyCode::BackTab);
    let agents: Vec<obelus_agent::Agent> = (0..12)
        .map(|index| obelus_agent::Agent {
            id: format!("agent-{index}"),
            name: format!("Agent {index}"),
            version: "1.0.0".to_string(),
            description: "One of several".to_string(),
            authors: vec!["Somebody".to_string()],
            license: "MIT".to_string(),
            website: None,
            icon: None,
            distribution: obelus_agent::Distribution::Node {
                package: format!("agent-{index}@1.0.0"),
                arguments: Vec::new(),
            },
        })
        .collect();
    app.handle(Event::Agent(obelus_agent::Event::Registry {
        agents,
        failure: None,
    }));
    support::lay_out(&mut app, 76, 16);

    drag_the_bar_down(&mut app, 76, 16);
    let dump = support::render(&mut app, 76, 16);
    let text = support::text_block(&dump);
    assert!(!text.contains("Agent 0 "), "the first card stayed:\n{dump}");
    assert!(
        text.contains("Agent 11"),
        "the foot is not the last card:\n{dump}"
    );
    assert_eq!(app.settings().expect("the settings").focus(), 0);
}

/// The keys page starts with where the keys start from, and choosing
/// `mnemonic` there moves what the function keys open onto letters -- in
/// the table a key is looked up in, on the page, and in the file.
///
/// It is an entry the way a setting on the settings page is -- its gloss
/// under it and a blank after -- and not one more row of the table under
/// it, where it read as a command called `Layout`.
///
/// Broken deliberately five ways: `key_rows` without the setting, which
/// leaves `Layout` off the top of the page; its row drawn with `entry`
/// false, which puts `open-file` straight under the gloss; the list of
/// layouts without `details_whole`, which loses what a terminal does;
/// `apply_config` building the obelus table whatever the setting says,
/// which leaves `ctrl+o` on nothing; and `lay` not writing `keys_from`,
/// which leaves the file without it.
#[test]
fn the_keys_page_chooses_where_the_keys_start() {
    use crossterm::event::{KeyEvent, KeyModifiers};
    use obelus_keymap::Context;
    let _turn = crate::turn();
    let scratch = temporary("keys-from");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    assert!(app.settings().expect("the settings").on_keys());
    let dump = support::render(&mut app, 76, 14);
    let rows: Vec<String> = support::text_block(&dump)
        .lines()
        .map(|row| {
            row.split_once('|')
                .map_or(row, |(_, cells)| cells)
                .to_string()
        })
        .collect();
    let at = rows
        .iter()
        .position(|row| row.contains("Keymap"))
        .unwrap_or_else(|| panic!("the layout is not on the page:\n{dump}"));
    assert!(rows[at].contains("Obelus"), "{dump}");
    // What it does under it, then the blank, then the table.
    assert!(
        rows[at + 1].contains("The key bindings your own are laid over"),
        "{dump}"
    );
    let blank = rows.iter().skip(at + 2).position(|row| {
        row.trim_matches(|cell: char| cell == ' ' || cell == '\u{2588}')
            .is_empty()
    });
    let table = rows.iter().position(|row| row.contains("open-file"));
    assert!(
        matches!((blank, table), (Some(blank), Some(table)) if at + 2 + blank + 1 == table),
        "no blank between the layout and the commands:\n{dump}"
    );

    support::press(&mut app, KeyCode::Enter);
    assert!(app.picker().is_some(), "the layouts did not open");
    // What each is, whole -- the last words of the second are that a
    // terminal keeps them, which is the one way it is not the first.
    let dump = support::render(&mut app, 60, 24);
    let said = support::text_block(&dump)
        .lines()
        .filter_map(|row| row.split_once('|').map(|(_, cells)| cells.trim()))
        .collect::<Vec<_>>()
        .join(" ");
    for words in [
        "Function keys, in banks of four",
        "Ctrl and Alt with the word's first letter",
        "terminal they go to the shell",
    ] {
        assert!(
            said.contains(words),
            "{words:?} is not on the list:\n{dump}"
        );
    }
    // The list opens on the one in force, so the next one is the other.
    support::press(&mut app, KeyCode::Down);
    support::press(&mut app, KeyCode::Enter);

    let control_o = KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL);
    let f1 = KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE);
    assert_eq!(
        app.keymap().lookup(&control_o, Context::Normal),
        Some(Command::FileOpen)
    );
    assert_eq!(app.keymap().lookup(&f1, Context::Normal), None);
    let dump = support::render(&mut app, 76, 14);
    assert!(
        support::text_block(&dump).contains("Mnemonic"),
        "the page does not say which layout:\n{dump}"
    );
    assert_eq!(
        obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file")).keys_from,
        "mnemonic",
        "the file does not say which layout was chosen"
    );
}

/// Every layout the settings offer is one the key table can lay out, and
/// each a different one: a word with no table behind it would be a choice
/// that silently starts from the default keys.
///
/// Broken deliberately by adding a fifth word to `KEY_LAYOUTS`.
#[test]
fn every_layout_offered_is_a_table() {
    let _turn = crate::turn();
    let named: Vec<_> = obelus_config::KEY_LAYOUTS
        .iter()
        .map(|word| obelus_keymap::Layout::named(word))
        .collect();
    let all: Vec<_> = obelus_keymap::Layout::ALL.into_iter().map(Some).collect();
    assert_eq!(named, all, "{:?}", obelus_config::KEY_LAYOUTS);
}

/// A layout nothing answers to starts the keys from the default, and the
/// line stays in the file when something else on the page is saved: a
/// misspelling is the reader's to fix, and a word an older Obelus does not
/// know is a newer one's.
///
/// Broken deliberately by dropping a word `KEY_LAYOUTS` does not have in
/// `apply`, which took the line out of the file at the first save, and by
/// `apply_config` falling back to the mnemonic layout, which took `f1`
/// away.
#[test]
fn a_layout_nothing_answers_to_stays_in_the_file() {
    use crossterm::event::{KeyEvent, KeyModifiers};
    use obelus_keymap::Context;
    let _turn = crate::turn();
    let scratch = temporary("keys-from-misspelt");
    let file = settings_file(&scratch);
    std::fs::write(&file, "keys_from = \"mnemnic\"\n").expect("the file");
    let mut app = open(&file);
    assert_eq!(
        app.keymap().lookup(
            &KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE),
            Context::Normal
        ),
        Some(Command::FileOpen),
        "the keys did not start from the default"
    );

    // Something else changed and written down.
    support::type_text(&mut app, "word wrap");
    support::press(&mut app, KeyCode::Enter);
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(
        written.contains("wrap = true"),
        "nothing was saved: {written:?}"
    );
    assert!(
        written.contains("keys_from = \"mnemnic\""),
        "the line went: {written:?}"
    );
}

/// Every layout is offered under a name of its own and with what it is:
/// a name the reader can say, and a line that says which keys it means.
///
/// Broken deliberately by giving a fifth word to `KEY_LAYOUTS`, which has
/// neither, and by taking `mnemonic` out of `KEY_LAYOUT_CHOICES`, which
/// both `called` and the list read.
#[test]
fn every_layout_is_offered_with_a_name_and_what_it_is() {
    let _turn = crate::turn();
    let scratch = temporary("layout-words");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    support::press(&mut app, KeyCode::Tab);
    support::press(&mut app, KeyCode::Enter);
    let picker = app.picker().expect("the layouts");
    for word in obelus_config::KEY_LAYOUTS {
        let name = app
            .called("keys_from", word)
            .unwrap_or_else(|| panic!("{word} has no name"));
        let item = picker
            .matches()
            .find(|item| item.label == name)
            .unwrap_or_else(|| panic!("{name} is not on the list"));
        assert!(item.detail.is_some(), "{name} does not say what it is");
    }
}

/// A second press on a setting's name does what enter does on it.
///
/// One press there only moves the selection, so that reading a setting
/// does not change it; two in the same cell are the reader asking.
///
/// Broken deliberately by dropping `|| twice` from `press_in_settings`:
/// the switch stays as it was.
#[test]
fn a_double_click_on_a_settings_name_is_enter() {
    let _turn = crate::turn();
    let scratch = temporary("switch-double-click");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let dump = support::render(&mut app, 66, 12);
    let y: u16 = support::text_block(&dump)
        .lines()
        .find(|row| row.contains("Nerd Font"))
        .and_then(|row| row.split_once('|'))
        .and_then(|(at, _)| at.trim().parse().ok())
        .expect("the row with the switch on it");
    let area = app.editor_area_for_test();
    let press_on_the_name = |app: &mut App| {
        app.handle(Event::Pointer {
            kind: obelus_app::event::Pointer::Pressed,
            x: area.x + 4,
            y,
        });
    };

    let was = app.config().icons;
    press_on_the_name(&mut app);
    assert_eq!(app.config().icons, was, "one press flipped the switch");
    press_on_the_name(&mut app);
    assert_ne!(
        app.config().icons,
        was,
        "the second press did not flip the switch"
    );

    obelus_icons::use_glyphs(false);
}

/// What the reader's file says about the tab width, where it says anything.
fn written_tab_width(file: &std::path::Path) -> Option<i64> {
    let text = std::fs::read_to_string(file).ok()?;
    text.parse::<toml::Table>()
        .ok()?
        .get("tab_width")?
        .as_integer()
}

/// A number is turned where it stands: enter on its row makes the value a
/// box, the arrows turn what is in it, and nothing is in force or written
/// down until enter.
///
/// Broken deliberately by putting each turn in force as it was made (the
/// arrows answering `Changed`): the tab width was five after the first
/// press, and the assertion that nothing has changed yet failed. And by
/// drawing the row's value in place of the box (`Aside::Control` for every
/// row): the row said `4 ▸` while the box held five. And by putting the
/// number after the arrow at the value's column, which moved it two cells
/// on enter; and by leaving the two keys unsaid (`said(false)`), which left
/// the foot saying only the filter.
#[test]
fn a_number_is_turned_where_it_stands_and_kept_with_enter() {
    let _turn = crate::turn();
    let scratch = temporary("dial");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    support::type_text(&mut app, "tab size");
    let row_of = |dump: &str| {
        support::text_block(dump)
            .lines()
            .find(|row| row.contains("Tab size"))
            .map(str::to_string)
            .expect("the row")
    };
    let before = row_of(&support::render(&mut app, 66, 12));
    support::press(&mut app, KeyCode::Enter);
    assert!(
        app.settings().expect("the settings").dialling().is_some(),
        "enter did not open the box"
    );
    // The number stays where it was and the arrow comes in front of it.
    // Measured in cells after the dump's own `NN|`, whose row number would
    // otherwise be the first digit found -- and in cells rather than bytes,
    // because the arrow is three bytes and one cell.
    let dump = support::render(&mut app, 66, 12);
    let after = row_of(&dump);
    let column = |row: &str| {
        let row = row.split_once('|').map_or(row, |(_, drawn)| drawn);
        row.find(" 4 ")
            .map(|at| obelus_text::text_width(&row[..at]))
    };
    assert!(column(&before).is_some(), "no number on the row:\n{before}");
    assert_eq!(
        column(&before),
        column(&after),
        "the number moved when enter was pressed on it:\n{before}\n{after}"
    );
    // And the row at the foot says the two ways out of the box.
    let foot = support::text_block(&dump)
        .lines()
        .last()
        .map(str::to_string)
        .unwrap_or_default();
    assert!(
        foot.contains("Keep") && foot.contains("Cancel"),
        "the foot does not say what enter and escape do:\n{dump}"
    );

    support::press(&mut app, KeyCode::Right);
    assert_eq!(app.config().tab_width, 4, "a turn is in force before enter");
    assert_eq!(obelus_text::tab_width(), 4, "the tabs moved before enter");
    assert_eq!(written_tab_width(&file), None, "a turn was written down");
    let dump = support::render(&mut app, 66, 12);
    assert!(
        support::text_block(&dump).contains("\u{25c2} 5 \u{25b8}"),
        "the row does not say what is in its box:\n{dump}"
    );

    support::press(&mut app, KeyCode::Right);
    support::press(&mut app, KeyCode::Enter);
    assert!(
        app.settings().expect("the settings").dialling().is_none(),
        "enter did not close the box"
    );
    assert_eq!(app.config().tab_width, 6, "what was kept is not in force");
    assert_eq!(obelus_text::tab_width(), 6);
    assert_eq!(
        written_tab_width(&file),
        Some(6),
        "what was kept is not written"
    );

    obelus_text::lay_tabs_at(obelus_text::TAB_WIDTH);
}

/// Escape gives the box up and changes nothing: a turn is something the
/// reader looked at, not something they chose.
///
/// Broken deliberately by letting escape keep what was in the box (`Esc`
/// answered as enter is): the tab width was six.
#[test]
fn escape_gives_up_a_number_being_turned() {
    let _turn = crate::turn();
    let scratch = temporary("dial-escape");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    support::type_text(&mut app, "tab size");
    support::press(&mut app, KeyCode::Enter);
    support::press(&mut app, KeyCode::Right);
    support::press(&mut app, KeyCode::Right);

    support::press(&mut app, KeyCode::Esc);
    assert_eq!(app.config().tab_width, 4, "escape kept the turn");
    assert_eq!(written_tab_width(&file), None, "escape wrote something");
    assert!(
        app.settings().expect("the settings").dialling().is_none(),
        "escape left the box up"
    );
    // Escape gave up on the nearest thing, which was the box and not the
    // page.
    assert!(app.settings().is_some(), "escape closed the page as well");

    obelus_text::lay_tabs_at(obelus_text::TAB_WIDTH);
}

/// The digits type a number into the box, over what it opened with, and
/// enter brings one past the end back inside.
///
/// Broken deliberately twice: keeping what was typed as it was, which wrote
/// ninety-nine, a tab no dial on the page could reach; and putting the
/// first digit on the end of what the box opened with, which made `48`
/// out of an `8`.
#[test]
fn a_number_can_be_typed_and_is_kept_inside_its_ends() {
    let _turn = crate::turn();
    let scratch = temporary("dial-typed");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    support::type_text(&mut app, "tab size");
    support::press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "8");
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        written_tab_width(&file),
        Some(8),
        "the digit did not take the box"
    );
    assert_eq!(app.config().tab_width, 8);

    // Past the most a tab may be: enter keeps the most there is.
    support::press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "99");
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        written_tab_width(&file),
        Some(16),
        "not brought inside its ends"
    );

    // And the arrows turn from what is typed rather than from what the box
    // opened with.
    support::press(&mut app, KeyCode::Enter);
    support::type_text(&mut app, "3");
    support::press(&mut app, KeyCode::Left);
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.config().tab_width,
        2,
        "the arrow did not turn from what was typed"
    );

    obelus_text::lay_tabs_at(obelus_text::TAB_WIDTH);
}

/// A number being turned keeps the keys it uses and hands the rest on, the
/// way the names being built do: the palette opens, letting go of the box
/// and keeping nothing it had come to. And the foot says which number it is
/// and how far it turns, not the filter, which is not where typing goes.
///
/// Broken deliberately by swallowing every key in the box (`Consumed` for a
/// chord): the palette did not open. By opening the palette without letting
/// go of the box: the box was still up under it. By leaving the foot to
/// the filter: it said `Filter settings`. And by leaving the arrows unsaid
/// on the row: the foot said `More`, for a palette that lets go of the box.
#[test]
fn the_palette_lets_go_of_a_number_being_turned() {
    let _turn = crate::turn();
    let scratch = temporary("dial-palette");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    support::type_text(&mut app, "tab size");
    support::press(&mut app, KeyCode::Enter);
    support::press(&mut app, KeyCode::Right);
    let dump = support::render(&mut app, 66, 12);
    let foot = support::text_block(&dump)
        .lines()
        .last()
        .map(str::to_string)
        .unwrap_or_default();
    assert!(
        foot.contains("Tab size") && foot.contains("1\u{2013}16"),
        "the foot does not say which number and how far:\n{dump}"
    );
    assert!(
        !foot.contains("Filter"),
        "the foot still offers the filter:\n{dump}"
    );
    // And every key the box has is said there, so the foot points at no
    // palette that would let go of the box before it could say more.
    assert!(
        foot.contains("Adjust"),
        "the foot does not say the arrows:\n{dump}"
    );
    assert!(
        !foot.contains("More"),
        "the foot points at the palette:\n{dump}"
    );

    support::press_control(&mut app, 'p');
    assert!(app.palette().is_some(), "the palette did not open");
    assert!(
        app.settings().expect("the settings").dialling().is_none(),
        "the box is still up under the palette"
    );
    assert_eq!(app.config().tab_width, 4, "what was in the box was kept");
    assert_eq!(
        written_tab_width(&file),
        None,
        "what was in the box was written"
    );
}

/// Nothing written while a number is being turned goes into the filter,
/// which is not on the screen then: a paste goes nowhere, an input method is
/// not offered the page, and the number's row stays where it is.
///
/// Broken deliberately by letting the paste into the filter as before
/// (`writing_into` without its arm for the box): the filter said
/// `zzz` and the row being turned was filtered off the page. And by leaving
/// `takes_text` asking only about a key being bound: it said yes.
#[test]
fn nothing_pasted_while_a_number_is_turned_goes_into_the_filter() {
    let _turn = crate::turn();
    let scratch = temporary("dial-paste");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    support::type_text(&mut app, "tab size");
    support::press(&mut app, KeyCode::Enter);
    assert!(
        !app.takes_text(),
        "an input method would spell into the filter"
    );
    app.handle(Event::Paste("zzz".to_string()));
    let settings = app.settings().expect("the settings");
    assert_eq!(
        settings.query(),
        "tab size",
        "the paste went into the filter"
    );
    assert_eq!(
        settings.rows(&[]).len(),
        1,
        "the row being turned was filtered away"
    );
    assert!(settings.dialling().is_some(), "the paste let go of the box");
}

/// A number written by hand past the dial's ends is left as it was by enter
/// pressed twice on it: nothing was turned, so nothing is written.
///
/// Broken deliberately by keeping what the box came to however it got
/// there (`kept == was` alone): the file's forty became the dial's sixteen.
#[test]
fn enter_twice_on_a_number_past_its_ends_writes_nothing() {
    let _turn = crate::turn();
    let scratch = temporary("dial-past-the-ends");
    let file = settings_file(&scratch);
    std::fs::write(&file, "tab_width = 40\n").expect("the settings");
    let mut app = open(&file);

    support::type_text(&mut app, "tab size");
    support::press(&mut app, KeyCode::Enter);
    support::press(&mut app, KeyCode::Enter);
    assert_eq!(
        written_tab_width(&file),
        Some(40),
        "a number nobody turned was written"
    );

    obelus_text::lay_tabs_at(obelus_text::TAB_WIDTH);
}

/// A number being turned is measured against what is set now, which another
/// Obelus may have changed while the box was up: a box nobody touched shows
/// the new number, and typing back the old one is a change to write.
///
/// Broken deliberately by not hearing the settings in the box
/// (`hear_config` returning at once): the box still said four, and enter on
/// a typed four wrote nothing over the other window's eight.
#[test]
fn a_number_being_turned_hears_another_obelus() {
    let _turn = crate::turn();
    let scratch = temporary("dial-shared");
    let file = settings_file(&scratch);
    let mut app = open(&file);

    support::type_text(&mut app, "tab size");
    support::press(&mut app, KeyCode::Enter);
    std::fs::write(&file, "tab_width = 8\n").expect("the other window");
    app.handle(Event::Watched(obelus_watch::Changed { path: file.clone() }));
    let dialling = app
        .settings()
        .and_then(|settings| settings.dialling())
        .expect("the box went");
    assert_eq!(
        dialling.typed, "8",
        "the untouched box does not say what is set now"
    );

    support::type_text(&mut app, "4");
    support::press(&mut app, KeyCode::Enter);
    // Four is the default, so what is written is the eight taken out.
    assert_eq!(
        obelus_config::from_toml(&std::fs::read_to_string(&file).expect("the file")).tab_width,
        4,
        "the old number was taken for no change"
    );
    assert_eq!(app.config().tab_width, 4);

    obelus_text::lay_tabs_at(obelus_text::TAB_WIDTH);
}

/// The caret of a number being turned sits after what its box says, on its
/// own row; and while the box is up a press on the page or a notch of the
/// wheel leaves it alone, the way they leave a row waiting for its key.
///
/// Broken deliberately three ways: the caret counted from where the arrow
/// used to put the number (`aside + DIAL_OPENS`), which put it two cells
/// past the digit; the pointer let through to the page (the guard in
/// `press_in_settings` asking only about a binding), which took a press on
/// the value for enter and kept the turn; and the wheel let through
/// (`Settings::scroll` asking only about a binding), which moved the page.
#[test]
fn a_number_being_turned_has_its_caret_and_keeps_the_pointer_off() {
    let _turn = crate::turn();
    let scratch = temporary("dial-caret");
    let file = settings_file(&scratch);
    let mut app = open(&file);
    let screen = ratatui::layout::Rect::new(0, 0, 66, 12);

    support::type_text(&mut app, "tab size");
    support::press(&mut app, KeyCode::Enter);
    let dump = support::render(&mut app, screen.width, screen.height);
    let text = support::text_block(&dump);
    // The screen's row is the number the dump writes in front of it.
    let (y, drawn) = text
        .lines()
        .find(|row| row.contains("Tab size"))
        .and_then(|row| row.split_once('|'))
        .map(|(y, drawn)| (y.trim().parse::<usize>().expect("a row number"), drawn))
        .expect("the row");
    let digit = drawn
        .find(" 4 ")
        .map(|at| obelus_text::text_width(&drawn[..at]) + 1)
        .expect("the number");
    let caret = obelus_ui::cursor_position(screen, &app).expect("no caret in the box");
    assert_eq!(
        usize::from(caret.y),
        y,
        "the caret is not on the number's row"
    );
    assert_eq!(
        usize::from(caret.x),
        digit + 1,
        "the caret is not after the number:\n{dump}"
    );

    support::press(&mut app, KeyCode::Right);
    let top = app.settings().expect("the settings").top();
    // On the value itself, where a press means enter when nothing is up.
    app.handle(Event::Pointer {
        kind: obelus_app::event::Pointer::Pressed,
        x: u16::try_from(digit).expect("a column"),
        y: u16::try_from(y).expect("a row"),
    });
    app.handle(Event::Scroll { rows: 3, at: None });
    let settings = app.settings().expect("the settings");
    assert!(settings.dialling().is_some(), "a press let go of the box");
    assert_eq!(settings.top(), top, "a notch moved the page under the box");
    assert_eq!(app.config().tab_width, 4, "a press kept the turn");
    assert_eq!(written_tab_width(&file), None, "a press wrote the turn");
}

/// What a window is told about the picture under the page and how much of
/// it shows.
#[derive(Debug, Default)]
struct Pictured {
    /// Every picture it was told to hang, by its file.
    hung: std::sync::Mutex<Vec<Option<std::path::PathBuf>>>,
    /// Every share of what the theme lets through.
    shares: std::sync::Mutex<Vec<usize>>,
}

impl obelus_app::app::Drawing for Pictured {
    fn hang(&self, wallpaper: Option<&obelus_theme::Wallpaper>) {
        self.hung
            .lock()
            .expect("what was said")
            .push(wallpaper.map(|hung| hung.file.clone()));
    }

    fn picture_strength(&self, share: usize) {
        self.shares.lock().expect("what was said").push(share);
    }

    // The rest are other tests'.
    fn text_size(&self, _: usize) {}

    fn animates(&self, _: bool) {}

    fn bar_tabs(&self, _: bool) {}

    fn use_fonts(&self, _: &[String]) {}

    fn drawn_on(&self, _: ratatui::style::Color) {}

    fn holding(&self, _: ratatui::style::Color, _: ratatui::style::Color) {}

    fn caret_in(&self, _: ratatui::style::Color) {}

    fn caret_is(
        &self,
        _: obelus_app::app::Caret,
        _: Option<obelus_component::layers::Layer>,
        _: bool,
    ) {
    }
}

/// How much of a theme's picture shows reaches the window when it says who
/// it is and again when the setting changes -- and on its own, without the
/// picture being asked for again, because a window asked for a picture
/// reads and decodes the file.
///
/// Broken deliberately three ways: the call taken out of `drawn_by`, which
/// left the window with nothing to start at; taken out of `apply_config`,
/// which left it at a hundred after the file said a hundred and fifty; and
/// the picture said again with the share (`say_the_wallpaper` beside the
/// call in `apply_config`), which hung it a second time.
#[test]
fn how_much_of_the_picture_shows_reaches_the_window_alone() {
    let _turn = crate::turn();
    let scratch = temporary("picture-strength");
    let file = settings_file(&scratch);
    std::fs::create_dir_all(scratch.join("themes/rain")).expect("the directory");
    std::fs::write(
        scratch.join("themes/rain/theme.toml"),
        "base = \"dark\"\n\n[wallpaper]\nfile = \"rain.jpg\"\n",
    )
    .expect("the theme");
    // What is in it is the window's to decode, and a test has no window.
    std::fs::write(scratch.join("themes/rain/rain.jpg"), "not decoded here").expect("the picture");
    std::fs::write(&file, "theme = \"rain\"\n").expect("the settings");

    let mut app = App::new(vec![support::open_fixture("sample.rs")]);
    app.config_file_for_test(file.clone());
    assert!(
        app.wallpaper().is_some(),
        "the theme carries no picture, so this proves nothing"
    );
    let told = std::sync::Arc::new(Pictured::default());
    app.drawn_by(told.clone());
    assert_eq!(
        told.shares.lock().expect("what was said").last().copied(),
        Some(100),
        "the window was not told what to start at"
    );
    let hung = told.hung.lock().expect("what was said").len();

    std::fs::write(&file, "theme = \"rain\"\npicture_strength = 150\n").expect("the settings");
    app.handle(Event::Watched(obelus_watch::Changed { path: file }));
    assert_eq!(app.config().picture_strength, 150, "the file was not read");
    assert_eq!(
        told.shares.lock().expect("what was said").last().copied(),
        Some(150),
        "the change did not reach the window"
    );
    assert_eq!(
        told.hung.lock().expect("what was said").len(),
        hung,
        "the picture was asked for again"
    );
}
