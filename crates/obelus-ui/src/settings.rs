//! The settings view.
//!
//! A tab row, a rule, and a row per setting: its name on the left, what it
//! does after that in the dim colour, and its control on the right. Whatever
//! has the focus wears the selected row's background, which is what that
//! background means everywhere else on this screen.

use obelus_agent::Listed;
use obelus_component::settings::{
    BotRow, DESCRIPTION_INDENT, Dialling, GROUP_INDENT, HEADING_ROWS, KeyRow, Offering, Refused,
    Settings, Shown,
};
use obelus_config::{Config, Kind, Value};
use obelus_text::text_width;
use obelus_theme::Theme;
use obelus_themes::Card as ThemeCard;
use ratatui::{
    buffer::Buffer as CellBuffer,
    layout::{Position, Rect},
    style::{Modifier, Style},
    widgets::Widget,
};

use crate::{
    Hint, Marked, Matched, Screen, fill, put, rule, truncate_from_right, write, write_marked,
};

/// How narrow a control's column may be.
///
/// Wide enough for `Feature branch` with a gap before its arrow and one
/// after it, because a word and an arrow up against the page's edge read as
/// cut off.
const CONTROL_WIDTH: u16 = 16;

/// Where a control's column starts on a page in this region, and how wide
/// it is.
///
/// One answer for the whole page, so the controls line up down the screen:
/// a column of `on` and `off` and theme names at ragged left edges is three
/// columns pretending to be one. But a share of the page rather than the
/// narrowest it may be, because what is longer than `Feature branch` -- a
/// theme the reader named, the machine's own face, a list of faces -- was
/// cut off on a page with room to spare. Never more than twice the least,
/// because the names and what each one does are what the page is for.
///
/// The keys page keeps the least: what goes there is a key, and a key is
/// short, so a wider column is taken from what each command does and
/// given to nothing.
///
/// Measured as if the page always had a bar, whether or not this one does:
/// a tab that scrolls and one that does not, or a query narrowing a page
/// until it fits, would otherwise move the column a cell or two under the
/// reader's eye.
fn control_column(region: Rect, keys: bool) -> (u16, u16) {
    let room = region.width.saturating_sub(crate::editor::SCROLLBAR_WIDTH);
    let width = match keys {
        true => CONTROL_WIDTH,
        false => (room / 3).clamp(CONTROL_WIDTH, CONTROL_WIDTH * 2),
    };
    (region.x + room.saturating_sub(width + 1), width)
}

/// Where the arrow beside a value goes: after it, and never past the
/// column's own last cell.
///
/// The arrow is put where the value stops, so a value as wide as the
/// column put it in the column beside -- which is the bar's, for the whole
/// page, and a bar with a hole in its own cells is not a bar any more: the
/// window stopped drawing it as a shape and the blocks a terminal has for
/// one came out as a row of squares. The fonts setting did worse without
/// the arrow's help, being a list of names joined with commas and written
/// out to whatever the row had.
fn arrow_at(x: u16, after: u16, width: u16) -> u16 {
    after.saturating_add(1).min(x + width)
}

// What the agent's heading says under its name (`settings-page::when`) is
// the one thing about this group that is not true of the others: Obelus's
// own settings take effect where they stand, and these are about the next
// conversation rather than the one on screen. Said once, under the name,
// rather than on every row -- a fact about the group is not a fact about
// each of its rows, and the rows have a column each of their own to spend.
// And under its environment's (`settings-page::started`), the other moment:
// these reach the process, once, and a running agent has already been
// started.
//
// What an agent's row says where the reader has chosen nothing
// (`settings-page::agents-own`) is a word rather than a blank: the third
// state of one of these rows is a decision like the other two -- leave it
// to the agent -- and a control showing nothing would read as one Obelus
// had failed to fill in.

/// How far a card's words are indented from its edge.
///
/// A card whose text touches the edge of its own background reads as a row
/// of a table rather than as a card.
const INDENT: u16 = 3;

/// The settings, over the whole editor region.
pub struct SettingsView<'a> {
    settings: &'a Settings,
    config: &'a Config,
    theme: &'a Theme,
    /// The agents the registry lists, with what Obelus knows about each.
    agents: Vec<Listed>,
    /// Why the list could not be fetched, if it could not.
    failure: Option<&'a str>,
    /// The themes the registry lists and those taken from it, while the
    /// themes page is showing.
    themes: Vec<ThemeCard>,
    /// Why the registry's list of themes could not be fetched.
    themes_failure: Option<&'a str>,
    /// The agents' own marks, for a terminal that can draw one.
    images: &'a crate::image::Images,
    /// Every command and the key it is on, for the keys page -- under the
    /// layout they start from.
    keys: Vec<(KeyRow, Option<obelus_keymap::KeyChord>)>,
    /// What each active agent offers to be set, and what the reader has
    /// said about each. Empty where no agent is active.
    offerings: Vec<Offering>,
    /// The settings the project has set, and the file it set them in.
    ///
    /// Written the way the reader would write it -- `.obelus/config.toml`,
    /// not the whole path -- because it is a file in the project they are
    /// looking at.
    pinned: Vec<&'static str>,
    /// Which settings the reader's own file named.
    named: Vec<&'static str>,
    /// That file, if there is one.
    project: Option<String>,
    /// Which frame the mark beside an install that is running is on.
    phase: u32,
    /// Whether nothing is over the page, which is whether it may mark the
    /// row the keys are on -- see [`crate::in_front`].
    in_front: bool,
    /// What each setting's words are called on screen, where that is
    /// something other than the word: the setting, the word, and the title.
    ///
    /// The word in force as well as the ones offered, because a file can
    /// say a number the list does not.
    called: Vec<(&'static str, String, String)>,
}

impl<'a> SettingsView<'a> {
    /// Borrows what the view needs, or nothing if the settings are not open.
    #[must_use]
    pub fn new(app: &'a impl Screen) -> Option<Self> {
        Some(Self {
            settings: app.settings()?,
            config: app.config(),
            theme: app.theme(),
            agents: app.listed_agents(),
            failure: app.registry_failure(),
            themes: app.listed_themes(),
            themes_failure: app.themes_failure(),
            images: app.images(),
            keys: app.settings()?.keys(),
            offerings: app.agent_offerings(),
            pinned: app.pinned().to_vec(),
            named: app.readers_named().to_vec(),
            // The file the project has, or the one it would get: the project's
            // page says which file it is writing before there is a file to
            // write, because that is the question a reader opening it has.
            project: (app.settings().is_some_and(Settings::on_project)
                || app.project_config().is_some())
            .then(|| {
                crate::relative_to(
                    &obelus_config::project_path_for(app.working_directory()),
                    app.working_directory(),
                )
                .display()
                .to_string()
            }),
            phase: app.phase(),
            in_front: crate::in_front(app, Some(crate::layers::Layer::Settings)),
            called: obelus_config::ALL
                .iter()
                .flat_map(|setting| {
                    let words = match setting.kind {
                        Kind::Choice(words) => words,
                        _ => &[],
                    };
                    let in_force = match app.config().value_of(setting.key) {
                        Some(Value::Choice(word)) => Some(word),
                        Some(Value::Count(count)) => Some(count.to_string()),
                        _ => None,
                    };
                    // And what a number being turned has got to, which is
                    // in force nowhere yet and is said by its title too.
                    let turned = app
                        .settings()
                        .and_then(Settings::dialling)
                        .filter(|dialling| dialling.key == setting.key)
                        .map(|dialling| dialling.kept().to_string());
                    words
                        .iter()
                        .map(|word| (*word).to_string())
                        .chain(in_force)
                        .chain(turned)
                        .filter_map(|word| {
                            let title = app.called(setting.key, &word)?.into_owned();
                            Some((setting.key, word, title))
                        })
                })
                .collect(),
        })
    }
}

impl SettingsView<'_> {
    /// Every key the page has where the reader is -- [`keys`], from what
    /// the view already holds.
    #[must_use]
    pub fn keys(&self) -> Vec<Hint> {
        keys(self.settings, &self.offerings, &self.agents, &self.themes)
    }
}

/// What the keys do here, and which of them do anything at the moment: the
/// first tab of the palette opened over the page.
///
/// Not the arrows: they walk the tabs and say so on the tab row, where the
/// key *is* the arrow. What is here is what a reader could not guess -- that
/// a setting the project has set can be unset. Nor typing: that the page is
/// filtered by it is said on the row it goes into, before anything has
/// been typed there, and a row for it would be a key nobody presses.
#[must_use]
pub fn hints(settings: &Settings, offerings: &[Offering]) -> Vec<Hint> {
    use crossterm::event::{KeyCode, KeyModifiers};
    let bare = |code| obelus_keymap::KeyChord::new(code, KeyModifiers::NONE);
    // Which row the reader is on, where that changes what a key does. The
    // agent's rows have a `delete` of their own and Obelus's do not.
    let focused = settings
        .rows(offerings)
        .get(settings.focus())
        .copied()
        .filter(|shown| {
            matches!(
                shown,
                Shown::Agent {
                    chosen: Some(_),
                    ..
                }
            )
        });
    // And on the chat page, what the row the reader is on does: most
    // rows there are not values to change but things to do, and "Change"
    // over a row that copies a manifest is a key that says the wrong thing.
    let remote = settings
        .on_bot()
        .then(|| settings.rows(offerings).get(settings.focus()).copied())
        .flatten();
    // And on the agent's environment, the row the reader is on decides
    // both keys: enter on the last row adds rather than changes, and
    // delete takes a variable away.
    let on_row = settings.rows(offerings).get(settings.focus()).copied();
    let adding = matches!(on_row, Some(Shown::AddVariable { .. }));
    let removes = matches!(on_row, Some(Shown::Variable { .. }));
    // And on the arguments, delete takes them away where there are some.
    let clears = matches!(on_row, Some(Shown::Arguments { line, .. }) if !line.is_empty());
    let changes = match settings.on_keys() {
        true => obelus_i18n::settings_page::change_key_about(),
        false => obelus_i18n::settings_page::change_setting_about(),
    };
    let change = obelus_i18n::settings_page::change();
    // And whether that is what enter does in every list -- changing the
    // row it is on -- which is not news.
    let (enter, enter_does, a_lists_own) = match remote {
        Some(Shown::Bot { row, .. }) => match row {
            BotRow::Pair => (
                obelus_i18n::settings_page::pair(),
                obelus_i18n::settings_page::pair_about(),
                false,
            ),
            BotRow::Setup(obelus_bot::platform::Setup::Copy { .. }) => (
                obelus_i18n::settings_page::copy(),
                obelus_i18n::settings_page::copy_about(),
                false,
            ),
            BotRow::Setup(obelus_bot::platform::Setup::Steps { .. }) => (
                obelus_i18n::settings_page::open(),
                obelus_i18n::settings_page::open_steps_about(),
                false,
            ),
            BotRow::Platform | BotRow::Field(_) | BotRow::People => (change, changes, true),
        },
        _ if adding => (
            obelus_i18n::settings_page::add(),
            obelus_i18n::settings_page::add_variable_about(),
            false,
        ),
        _ => (change, changes, true),
    };
    // On a command with no key there is nothing for enter to change, so
    // it is not offered there.
    let nothing_to_change = settings.on_keys()
        && matches!(
            settings.keys().get(settings.focus()),
            Some((KeyRow::Key { .. }, None))
        );
    // The row the reader is on, on the keys page: whether it has a key to
    // take away, and whether its command is off its layout's keys.
    let on_keys_row = settings
        .on_keys()
        .then(|| settings.keys().get(settings.focus()).copied())
        .flatten();
    let on_a_key = matches!(on_keys_row, Some((KeyRow::Key { .. }, Some(_))));
    let changed_here = matches!(
        on_keys_row,
        Some((KeyRow::Key { command, .. }, _)) if settings.resettable(command)
    );
    // And one more key for the command the reader is on, which is always
    // control: enter changes a key, and control adds one.
    let adds = settings.on_keys()
        && matches!(
            settings.keys().get(settings.focus()),
            Some((KeyRow::Key { .. }, _))
        );
    // Pairing does nothing where the chat could not be reached, and a key
    // that does nothing is not offered.
    let pairing_waits = matches!(
        remote,
        Some(Shown::Bot {
            row: BotRow::Pair,
            ..
        })
    ) && !settings.reached().state.may_connect();
    // Forgetting is for a field that has something to forget.
    let forgets = matches!(
        remote,
        Some(Shown::Bot { row: BotRow::Field(field), .. })
            if settings.reached().kept.contains_key(field.key)
    );
    // A number being turned: the arrows turn it, enter keeps what is in the
    // box and escape gives it up -- every key the box has, all said at the
    // row's end, because the palette lets go of the box rather than opening
    // over it and so could never say them. Escape is said here, where it is
    // elsewhere left unsaid, because the box is a question and its two
    // answers belong side by side.
    if settings.dialling().is_some() {
        let key = |code| obelus_keymap::KeyChord::new(code, KeyModifiers::NONE);
        return vec![
            Hint::new(key(KeyCode::Left), obelus_i18n::settings_page::turn())
                .or(key(KeyCode::Right))
                .about(obelus_i18n::settings_page::turn_about())
                .said(true),
            Hint::new(key(KeyCode::Enter), obelus_i18n::settings_page::keep())
                .about(obelus_i18n::settings_page::keep_about())
                .said(true),
            Hint::new(key(KeyCode::Esc), obelus_i18n::settings_page::cancel())
                .about(obelus_i18n::settings_page::cancel_about())
                .said(true),
        ];
    }
    // A row waiting for its key takes every key, so this is the one that
    // does something else there: taking this row's key away, where it has
    // one. Not escape, which gives up on the nearest thing here as
    // everywhere.
    if let Some(binding) = settings.binding_at() {
        return vec![
            Hint::new(
                obelus_keymap::KeyChord::new(KeyCode::Backspace, KeyModifiers::ALT),
                obelus_i18n::settings_page::remove(),
            )
            .about(obelus_i18n::settings_page::remove_key_about())
            .when(binding.replacing),
        ];
    }
    // Delete is the filter's while the filter has something for it, so
    // nothing below says what it does to a row until then.
    let rows_delete = !settings.delete_is_the_filters();
    vec![
        Hint::new(bare(KeyCode::Enter), enter)
            .about(enter_does)
            // Asked of whichever page is showing rather than of the
            // settings: the keys page has rows too, and enter does the same
            // sort of thing to one of them. Not the cards', whose enter is
            // the card's (`agent_hints` / `theme_hints`). And not where it
            // changes the row it is on, which is what enter does in every
            // list: said where it does something else -- pairs, copies,
            // opens, adds -- or on the keys page, where a second enter makes
            // the first news.
            .only_where(!settings.on_cards() && (settings.on_keys() || !a_lists_own))
            .when(settings.row_count(offerings) > 0 && !pairing_waits && !nothing_to_change)
            // Said on the filter's row on the keys page, where a second
            // enter makes the first news; elsewhere enter is a list's own.
            .said(settings.on_keys()),
        Hint::new(
            obelus_keymap::KeyChord::new(KeyCode::Enter, KeyModifiers::CONTROL),
            obelus_i18n::settings_page::add_key(),
        )
        .about(obelus_i18n::settings_page::add_key_about())
        .only_where(settings.on_keys())
        .when(adds)
        .said(true),
        // Taking keys away, each offered only where it would do something:
        // the key on this row, this command put back on its layout's keys,
        // and every command.
        Hint::new(
            obelus_keymap::KeyChord::new(KeyCode::Backspace, KeyModifiers::ALT),
            obelus_i18n::settings_page::remove(),
        )
        .about(obelus_i18n::settings_page::remove_key_about())
        .only_where(settings.on_keys())
        .when(on_a_key),
        Hint::new(
            obelus_keymap::KeyChord::new(KeyCode::Char('r'), KeyModifiers::ALT),
            obelus_i18n::settings_page::reset(),
        )
        .about(obelus_i18n::settings_page::reset_about())
        .only_where(settings.on_keys())
        .when(changed_here),
        Hint::new(
            obelus_keymap::KeyChord::new(
                KeyCode::Char('r'),
                KeyModifiers::ALT | KeyModifiers::SHIFT,
            ),
            obelus_i18n::settings_page::reset_all(),
        )
        .about(obelus_i18n::settings_page::reset_all_about())
        .only_where(settings.on_keys())
        .when(settings.any_changed()),
        // What delete does to a row, which is one of four things or none:
        // only the one this row has is a row of the palette, and it is dim
        // while delete is the filter's.
        Hint::new(bare(KeyCode::Delete), obelus_i18n::settings_page::forget())
            .about(obelus_i18n::settings_page::forget_about())
            .only_where(forgets)
            .when(rows_delete),
        // On an agent's row, and only while there is something to undo:
        // what `delete` leaves there is not a default of Obelus's but the
        // agent's own answer.
        Hint::new(
            bare(KeyCode::Delete),
            obelus_i18n::settings_page::agents_own(),
        )
        .about(obelus_i18n::settings_page::agents_own_about())
        .only_where(focused.is_some())
        .when(rows_delete),
        Hint::new(bare(KeyCode::Delete), obelus_i18n::settings_page::remove())
            .about(obelus_i18n::settings_page::remove_variable_about())
            .only_where(removes)
            .when(rows_delete),
        Hint::new(bare(KeyCode::Delete), obelus_i18n::settings_page::remove())
            .about(obelus_i18n::settings_page::remove_arguments_about())
            .only_where(clears)
            .when(rows_delete),
        Hint::new(bare(KeyCode::Delete), obelus_i18n::settings_page::unset())
            .about(obelus_i18n::settings_page::unset_about())
            .only_where(settings.on_project() && !settings.on_keys() && !settings.on_cards())
            .when(rows_delete),
    ]
}

/// Every key the page has here, with what the keys do to the agent or theme
/// the reader is on where that is the tab they are on.
#[must_use]
pub fn keys(
    settings: &Settings,
    offerings: &[Offering],
    agents: &[Listed],
    themes: &[ThemeCard],
) -> Vec<Hint> {
    let mut keys = hints(settings, offerings);
    if settings.on_agents() {
        let shown = settings.agents(agents);
        let card = shown.get(settings.focus());
        keys.splice(0..0, agent_hints(card));
    } else if settings.on_themes() {
        let shown = settings.themes(themes);
        let card = shown.get(settings.focus());
        keys.splice(0..0, theme_hints(settings, card));
    }
    keys
}

/// What the keys do to the agent the reader is on: toggling activation (or
/// installing one that is not here yet) on `enter`, and updating an outdated
/// one on `alt+u`.
fn agent_hints(card: Option<&Listed>) -> Vec<Hint> {
    use crossterm::event::{KeyCode, KeyModifiers};
    use obelus_agent::Status;

    let bare = |code| obelus_keymap::KeyChord::new(code, KeyModifiers::NONE);
    let (enter, does, can_enter) = match card {
        Some(listed) => match &listed.status {
            Status::Missing | Status::Failed(_) => (
                obelus_i18n::settings_page::install(),
                obelus_i18n::settings_page::install_agent_about(),
                true,
            ),
            Status::Installed | Status::Outdated { .. } if listed.active => (
                obelus_i18n::settings_page::stop_agent(),
                obelus_i18n::settings_page::stop_agent_about(),
                true,
            ),
            Status::Installed | Status::Outdated { .. } => (
                obelus_i18n::settings_page::use_agent(),
                obelus_i18n::settings_page::use_agent_about(),
                true,
            ),
            Status::Installing { .. } | Status::Unavailable(_) => (
                obelus_i18n::settings_page::use_agent(),
                obelus_i18n::settings_page::use_agent_about(),
                false,
            ),
        },
        None => (
            obelus_i18n::settings_page::use_agent(),
            obelus_i18n::settings_page::use_agent_about(),
            false,
        ),
    };
    let can_update = card.is_some_and(|listed| matches!(listed.status, Status::Outdated { .. }));
    vec![
        Hint::new(bare(KeyCode::Enter), enter)
            .about(does)
            .when(can_enter)
            .said(true),
        Hint::new(
            obelus_keymap::KeyChord::new(KeyCode::Char('u'), KeyModifiers::ALT),
            obelus_i18n::settings_page::update(),
        )
        .about(obelus_i18n::settings_page::update_agent_about())
        .only_where(can_update)
        .said(true),
    ]
}

/// What the keys do to the theme the reader is on: the card's button, and
/// taking it away -- each only where it does anything.
fn theme_hints(settings: &Settings, card: Option<&ThemeCard>) -> Vec<Hint> {
    use crossterm::event::{KeyCode, KeyModifiers};
    let bare = |code| obelus_keymap::KeyChord::new(code, KeyModifiers::NONE);
    let (enter, does) = match card {
        Some(card) if card.may_be_worn() => (
            obelus_i18n::settings_page::use_theme(),
            obelus_i18n::settings_page::use_theme_about(),
        ),
        Some(card) if card.installed => (
            obelus_i18n::settings_page::update(),
            obelus_i18n::settings_page::update_theme_about(),
        ),
        _ => (
            obelus_i18n::settings_page::install(),
            obelus_i18n::settings_page::install_theme_about(),
        ),
    };
    vec![
        Hint::new(bare(KeyCode::Enter), enter)
            .about(does)
            .when(card.is_some_and(|card| card.may_be_installed() || card.may_be_worn()))
            .said(true),
        Hint::new(bare(KeyCode::Delete), obelus_i18n::settings_page::remove())
            .about(obelus_i18n::settings_page::remove_theme_about())
            .when(
                card.is_some_and(ThemeCard::may_be_taken_away) && !settings.delete_is_the_filters(),
            )
            .said(true),
    ]
}

/// Where one row of the page is drawn.
struct Placed {
    /// Which of the rows it is.
    at: usize,
    /// The rows it takes: its name, and what its description needs.
    area: Rect,
}

/// The region the rows are drawn in: under the tabs.
///
/// Named so that a pointer can ask where the rows are rather than working
/// it out again from what takes room off the page.
#[must_use]
pub fn rows_region(area: Rect) -> Rect {
    Rect {
        y: area.y + 2,
        height: area.height.saturating_sub(2),
        ..area
    }
}

/// Where each row of the page is drawn, walked once.
///
/// An entry is as tall as what it has to say -- a name, the rows its
/// description takes, and a blank so that the next name is not read as part
/// of it -- and a group's heading takes two more above the first row in it.
/// So which row is at a given height is a walk rather than a division, and
/// a walk written twice is two answers about where a row is. The drawing
/// goes down this and so does the pointer.
///
/// A row of the keys page's table is the exception -- see [`Row::entry`].
/// How many rows of the screen one entry takes: the heading it opens
/// where it opens one, its name, the rows its description takes, and the
/// blank that keeps the next name off it.
///
/// The walk below, as a number. The page is settled by *height* -- an
/// entry is as tall as what it has to say -- so where the page has got
/// to is how many rows are above the first entry showing rather than
/// which entry that is, and the two are not the same number. A front end
/// told the second slides a band one row while the cells moved four.
fn entry_rows(row: &Row) -> u16 {
    let heading = row.opens.as_ref().map_or(0, Heading::rows);
    heading + own_rows(row) + u16::from(row.entry)
}

/// And how many of those are the entry's own: its name, where it has one,
/// and what it does.
///
/// A row with no name is its prose and nothing else: there is nothing to
/// put on a first line -- unless it has a key, which is the line: a
/// command's second key is a row with no name, and one counted as nothing
/// is a row the next command is drawn over.
fn own_rows(row: &Row) -> u16 {
    u16::try_from(row.body.len() + row.warning.len()).unwrap_or(0)
        + u16::from(!row.label.is_empty() || matches!(row.aside, Aside::Words(_)))
}

/// How many rows of the screen are above the first entry a page shows.
fn rows_above(rows: &[Row], first: usize) -> usize {
    rows.iter()
        .take(first)
        .map(|row| usize::from(entry_rows(row)))
        .sum()
}

/// Whether a page's rows are more than the screen has, which is whether it
/// has a bar and gives that column up to it.
///
/// Asked in rows and not of the window, which counts entries: an entry here
/// is as tall as what it says.
fn scrolls(rows: &[Row], height: u16) -> bool {
    rows_above(rows, rows.len()) > usize::from(height)
}

fn placed(region: Rect, rows: &[Row], window: &obelus_component::window::Window) -> Vec<Placed> {
    let mut placed = Vec::new();
    let mut y = region.y;
    for (at, row) in rows
        .iter()
        .enumerate()
        // The window's own top and not one pulled up to the focus: a bar
        // the reader has dragged leaves the focus off the page, and the
        // page has to go where the bar says it is.
        .skip(window.top())
    {
        if y >= region.bottom() {
            break;
        }
        if let Some(heading) = &row.opens {
            y += heading.rows();
            if y >= region.bottom() {
                break;
            }
        }
        // Counted the same way the component counts it, because the walk
        // down the page and the window deciding what is on screen must not
        // disagree about where a row ends.
        let tall = own_rows(row);
        placed.push(Placed {
            at,
            area: Rect {
                y,
                height: tall.min(region.bottom().saturating_sub(y)),
                ..region
            },
        });
        // And the blank under it, whatever it says, wherever the row is an
        // entry: the blank is what makes an entry an entry, and a setting
        // whose name is the whole of it has no gloss to keep it off the
        // next name. Said on the row rather than read off its gloss -- a row
        // with an empty gloss and a row of a table look the same from here,
        // and `Settings::setting_rows`, which the window is settled by,
        // counts the blank for the first and is not asked about the second.
        y += tall + u16::from(row.entry);
    }
    placed
}

/// Where a press landed on the settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// On a row of the settings or chat tab; `switch` is true when the press
    /// landed in the right-hand control column.
    Row {
        /// Index of the row.
        at: usize,
        /// Whether the press landed on the row's control column.
        switch: bool,
    },
    /// On an agent card on the agents tab.
    AgentCard {
        /// Index of the card among the currently filtered agents.
        at: usize,
        /// Total number of currently filtered agents.
        count: usize,
        /// Whether the press landed directly on the card's `Update ▸` label.
        update: bool,
    },
}

/// One coloured segment of an agent card's right-hand corner state, with its
/// horizontal placement on the card's title row.
struct StateSpan {
    /// Leftmost cell column where this segment is drawn.
    x: u16,
    /// Display width in terminal cells.
    width: u16,
    /// Text drawn for this segment.
    words: String,
    /// Foreground colour.
    colour: ratatui::style::Color,
    /// Whether this segment is the clickable `Update ▸` label.
    is_update: bool,
}

impl SettingsView<'_> {
    /// Which row or card of the page a point on screen is on.
    ///
    /// A method rather than a function beside the others, because how tall
    /// a row or card is depends on the rows the *view* makes: a description is
    /// wrapped to the room there is, and the wrapping is this view's own
    /// arithmetic. Whoever wants to know where a press landed builds the
    /// view and asks it, the way the conversation is asked.
    ///
    /// `None` for a point outside the rows, on a group's heading, or past
    /// the last of them. For settings rows, `switch` is the right-hand column,
    /// which is where a row draws what it is set to. For agent cards, `update`
    /// is true when the point lands on the `Update ▸` label in the card's
    /// top-right corner.
    #[must_use]
    pub fn row_at(&self, area: Rect, x: u16, y: u16) -> Option<Hit> {
        let region = rows_region(area);
        if x < region.x || x >= region.right() {
            return None;
        }
        if self.settings.on_agents() {
            return self.agent_card_at(region, x, y);
        }
        let rows = self.rows(region);
        let window = self.settings.window();
        let found = placed(region, &rows, window)
            .into_iter()
            .find(|placed| y >= placed.area.y && y < placed.area.y + placed.area.height)?;
        let room = match scrolls(&rows, region.height) {
            true => region.width.saturating_sub(crate::editor::SCROLLBAR_WIDTH),
            false => region.width,
        };
        let (aside, _) = control_column(region, self.settings.on_keys());
        Some(Hit::Row {
            at: found.at,
            switch: x >= aside && x < region.x + room,
        })
    }

    /// Which agent card `(x, y)` landed on, and whether it hit `Update ▸`.
    fn agent_card_at(&self, region: Rect, x: u16, y: u16) -> Option<Hit> {
        let listed = self.settings.agents(&self.agents);
        if listed.is_empty() {
            return None;
        }
        let card_area = Rect {
            width: region.width.saturating_sub(crate::editor::SCROLLBAR_WIDTH),
            ..region
        };
        if x < card_area.x || x >= card_area.right() {
            return None;
        }
        let width = Settings::card_width(region.width);
        let first = self.settings.top().min(listed.len().saturating_sub(1));
        let mut card_y = card_area.y;
        for (index, agent) in listed.iter().enumerate().skip(first) {
            if card_y >= card_area.bottom() {
                break;
            }
            let rows = self.settings.card_rows(agent, width);
            let visible_end = card_y.saturating_add(rows).min(card_area.bottom());
            if y >= card_y && y < visible_end {
                let update = y == card_y
                    && self.state_spans(card_area, agent).1.iter().any(|span| {
                        span.is_update && x >= span.x && x < span.x.saturating_add(span.width)
                    });
                return Some(Hit::AgentCard {
                    at: index,
                    count: listed.len(),
                    update,
                });
            }
            card_y = card_y.saturating_add(rows + 1);
        }
        None
    }

    /// Where the caret is, while a number is being turned: after what its
    /// box says, on the row it is turned on.
    ///
    /// A number is a box once enter is pressed on it -- the digits go in
    /// and backspace takes them out -- and a box is marked by the caret
    /// sitting in it. Never on the keys page, whose rows are not the
    /// settings' and which has no number to turn.
    #[must_use]
    pub fn caret(&self, area: Rect) -> Option<Position> {
        let dialling = self.settings.dialling()?;
        if self.settings.on_keys() {
            return None;
        }
        let region = rows_region(area);
        let rows = self.rows(region);
        let found = placed(region, &rows, self.settings.window())
            .into_iter()
            .find(|placed| placed.at == self.settings.focus())?;
        let (aside, width) = control_column(region, false);
        let said = u16::try_from(text_width(&self.dial_said(dialling))).unwrap_or(width);
        let x = aside + said;
        (x < aside + width).then_some(Position { x, y: found.area.y })
    }
}

impl Widget for SettingsView<'_> {
    fn render(self, area: Rect, cells: &mut CellBuffer) {
        fill(
            cells,
            area,
            Style::new()
                .fg(self.theme.foreground)
                .bg(self.theme.background),
        );
        if area.height < 3 || area.width < CONTROL_WIDTH + 4 {
            return;
        }

        // The tabs, through the same function every other tab row goes
        // through: what a tab looks like is not this page's business.
        // Where the tabs end, which is what says whether anything else
        // fits on this row.
        let after = crate::tabs(
            cells,
            area,
            &self.settings.tabs(),
            self.settings.tab(),
            self.theme,
            self.in_front,
        );
        // Which file a change on this page is written to, on the tab row
        // and kept there: it is the whole of what makes this page different
        // from the other one, and a reader who cannot see it is a reader
        // editing something they have to remember.
        if let Some(project) = self
            .settings
            .on_project()
            .then_some(self.project.as_deref())
            .flatten()
        {
            // Past the arrows that walk the tabs, which sit at the edge --
            // and only where the tabs themselves have left room for it.
            // Fitting on the row is not the question: a name that fits and
            // starts before the tabs end is a name written over them, which
            // is what a narrow screen got.
            let arrows = 4;
            let width = u16::try_from(obelus_text::text_width(project)).unwrap_or(0);
            let at = area.right().saturating_sub(width + arrows + 2);
            if at > after + 1 {
                write(
                    cells,
                    at,
                    area.y,
                    project,
                    Style::new().fg(self.theme.gutter).bg(self.theme.background),
                );
            }
        }
        rule(
            cells,
            Rect {
                y: area.y + 1,
                height: 1,
                ..area
            },
            self.theme,
        );

        // Through the one function that answers it, which the pointer and
        // the window both ask as well: three workings-out of what the tabs
        // leave is three chances to draw the page into a different region
        // from the one it was settled against.
        let region = rows_region(area);

        // The agents are a page of cards rather than a column of controls:
        // a reader choosing between forty programs is reading about them,
        // and a row of a table has nowhere to say what one is.
        if self.settings.on_agents() {
            self.agents(cells, region);
            return;
        }
        // And so are the themes, for the same reason and one more: there is
        // no picture of one on its card, so its words are all there is.
        if self.settings.on_themes() {
            self.themes(cells, region);
            return;
        }

        // The keys are a column of the same rows: a command, what it does,
        // and the key it is on -- with the row the reader is binding saying
        // so where its description was.
        if self.settings.on_keys() {
            let rows: Vec<Row> = self
                .keys
                .iter()
                .map(|(row, chord)| match row {
                    // The entry the settings page would draw for it, gloss
                    // and blank and all: it is a setting, and drawn as one
                    // more row of the table under it, it read as a command
                    // called `Layout`.
                    KeyRow::Setting(setting) => self.row(
                        &Shown::Obelus {
                            setting,
                            opens: None,
                        },
                        obelus_component::settings::description_width(region.width),
                    ),
                    // A row a key, and the command named on the first of
                    // them only: the rows under it are more of its keys.
                    KeyRow::Key { command, slot } => Row {
                        opens: None,
                        label: match slot {
                            0 => command.name().to_string(),
                            _ => String::new(),
                        },
                        matched: match slot {
                            0 => self.settings.matched_in(command.name()),
                            _ => None,
                        },
                        detail: self.saying(*command, *slot, chord.is_some()),
                        aside: Aside::Words(chord.map(|chord| chord.label()).unwrap_or_default()),
                        body: Vec::new(),
                        entry: false,
                        warning: Vec::new(),
                        pinned: None,
                        // Once, beside the name: the rows under it are
                        // more of the same command's keys.
                        scope: (*slot == 0 && self.settings.changed(*command))
                            .then_some(Scope::Changed),
                    },
                })
                .collect();
            self.column(
                cells,
                region,
                &rows,
                obelus_i18n::settings_page::no_command_matches(),
            );
            return;
        }

        let rows = self.rows(region);
        self.column(
            cells,
            region,
            &rows,
            obelus_i18n::settings_page::no_setting_matches(),
        );
    }
}

impl SettingsView<'_> {
    /// The rows of the settings page, as the drawing and the pointer both
    /// need them.
    ///
    /// Made here rather than in the component because how tall one is
    /// belongs to the drawing: a description is wrapped to the room there
    /// is, and the number of rows that takes is what says where the next
    /// name sits.
    fn rows(&self, region: Rect) -> Vec<Row> {
        let width = obelus_component::settings::description_width(region.width);
        self.settings
            .rows(&self.offerings)
            .iter()
            .map(|shown| {
                let mut row = self.row(shown, width);
                // Asked of the row the component hands out, whatever kind
                // of row it is, so that anything with something wrong with
                // it says so the same way -- and `Settings::setting_rows`
                // counts the same rows for it.
                row.warning = self
                    .settings
                    .warning_of(shown)
                    .map(|warning| self.settings.wrapped(&warning, width))
                    .unwrap_or_default();
                row
            })
            .collect()
    }

    /// What a setting's control says it is set to.
    ///
    /// A word by its title where it has one: the list it is chosen from
    /// says the title, and a row that went back to the word would be a
    /// second name for the one choice. A number with a title is drawn as
    /// its title, which is a word.
    fn value_of(&self, setting: &obelus_config::Setting) -> Value {
        let title = |word: &str| self.title(setting.key, word);
        match Settings::value_of(setting, self.config) {
            Value::Choice(word) => Value::Choice(title(&word).unwrap_or(word)),
            Value::Count(count) => {
                title(&count.to_string()).map_or(Value::Count(count), Value::Choice)
            }
            value => value,
        }
    }

    /// What a word of a setting is called on the page, where it is called
    /// anything but itself.
    fn title(&self, key: &str, word: &str) -> Option<String> {
        self.called
            .iter()
            .find(|(called, said, _)| *called == key && said == word)
            .map(|(.., title)| title.clone())
    }

    /// What a number being turned says in its box: what was typed, digit by
    /// digit, while the reader is typing; otherwise what it has got to, by
    /// its title where it has one -- `A week` turned to `8 days` and back
    /// is the row the reader pressed enter on, and `7` would be a second
    /// name for it.
    fn dial_said(&self, dialling: &Dialling) -> String {
        if dialling.typing {
            return dialling.typed.clone();
        }
        self.title(dialling.key, &dialling.typed)
            .unwrap_or_else(|| dialling.typed.clone())
    }

    /// One of them, without what is wrong with it.
    fn row(&self, shown: &Shown, width: u16) -> Row {
        match shown {
            Shown::Obelus { setting, opens } => Row {
                opens: opens.map(Heading::Group),
                label: setting.name().to_string(),
                matched: self.settings.matched(setting),
                detail: None,
                // What it does, on its own rows under the name: beside
                // it, the two were competing for one row -- and the one
                // that lost was the description, cut off with an
                // ellipsis on exactly the rows that had most to
                // explain.
                body: self.settings.wrapped(setting.about(), width),
                warning: Vec::new(),
                entry: true,
                // A box where the value was, while it is being turned: the
                // number is changed beside its name and not somewhere else.
                aside: match self.settings.dialling() {
                    Some(dialling) if dialling.key == setting.key => {
                        Aside::Dial(dialling.clone(), self.dial_said(dialling))
                    }
                    _ => Aside::Control(setting.kind, self.value_of(setting)),
                },
                // On the reader's page, the file that has this one
                // instead of them. On the project's, nothing: a setting
                // the project has is exactly what that page is for.
                pinned: (!self.settings.on_project())
                    .then(|| {
                        self.pinned
                            .contains(&setting.key)
                            .then(|| self.project.clone())
                            .flatten()
                    })
                    .flatten(),
                // And on the project's page, which layer the value showing
                // comes from -- the project's own included.
                scope: self.settings.on_project().then(|| self.scope(setting)),
            },
            Shown::Agent {
                offer,
                chosen,
                opens,
                ..
            } => {
                // Three answers, and the word on the row is a different
                // one in each: what they chose, what the agent is left
                // to decide, and a choice the agent has since stopped
                // offering -- which is a line in their settings file
                // that will do nothing.
                let (word, said) = match chosen {
                    None => (
                        obelus_i18n::settings_page::agents_own().to_string(),
                        Said::Agents,
                    ),
                    Some(value) => match offer.name_of(value) {
                        Some(name) => (name.to_string(), Said::Reader),
                        None => ((*value).to_string(), Said::Gone),
                    },
                };
                Row {
                    opens: opens.map(|name| Heading::Agent(name.to_string())),
                    label: offer.name.clone(),
                    matched: self.settings.matched_in(&offer.name),
                    detail: None,
                    body: self
                        .settings
                        .wrapped(offer.about.as_deref().unwrap_or_default(), width),
                    warning: Vec::new(),
                    entry: true,
                    aside: Aside::Chosen(word, said),
                    // Neither column is this group's: what an agent
                    // starts on is the reader's alone, so no project can
                    // have taken it and there is no layer to name.
                    pinned: None,
                    scope: None,
                }
            }
            Shown::Bot { row, opens } => Row {
                opens: opens.map(|name| Heading::Remote(name.to_string())),
                label: shown.label().to_string(),
                matched: self.settings.matched_in(shown.label()),
                detail: None,
                body: self.settings.wrapped(shown.about(), width),
                warning: Vec::new(),
                entry: true,
                aside: self.bot_aside(*row),
                // The reader's alone, the whole page: there is no project
                // that could have taken a row of it, and no layer to name.
                pinned: None,
                scope: None,
            },
            Shown::Arguments { opens, .. } => Row {
                opens: opens.map(|agent| Heading::Started(agent.to_string())),
                label: shown.label().to_string(),
                matched: self.settings.matched_in(shown.label()),
                detail: None,
                // The line, or that there is none -- see `Shown::about`.
                body: self.settings.wrapped(shown.about(), width),
                warning: Vec::new(),
                entry: true,
                aside: Aside::Does(String::new(), true),
                pinned: None,
                scope: None,
            },
            Shown::Variable { name, opens, .. } => Row {
                opens: opens.map(|agent| Heading::Started(agent.to_string())),
                label: (*name).to_string(),
                matched: self.settings.matched_in(name),
                detail: None,
                // What it holds -- see `Shown::about` for why it is here
                // and not in the control.
                body: self.settings.wrapped(shown.about(), width),
                warning: Vec::new(),
                entry: true,
                aside: Aside::Does(String::new(), true),
                // The reader's alone, like the agent's settings above it.
                pinned: None,
                scope: None,
            },
            Shown::AddVariable { opens, .. } => Row {
                opens: opens.map(|agent| Heading::Started(agent.to_string())),
                label: shown.label().to_string(),
                matched: self.settings.matched_in(shown.label()),
                detail: None,
                body: self.settings.wrapped(shown.about(), width),
                warning: Vec::new(),
                entry: true,
                aside: Aside::Does(String::new(), true),
                pinned: None,
                scope: None,
            },
            Shown::Silent { saying, opens } => Row {
                opens: Some(Heading::Agent((*opens).to_string())),
                label: String::new(),
                matched: None,
                detail: None,
                body: self.settings.wrapped(saying, width),
                warning: Vec::new(),
                entry: true,
                aside: Aside::Nothing,
                pinned: None,
                scope: None,
            },
        }
    }
}

/// One row of a page: what it is called, which of its characters the query
/// matched, what it is, and what sits on the right.
struct Row {
    /// The heading this row opens, where it is the first of its group.
    ///
    /// Part of the row rather than a row of its own, so the focus never
    /// lands on it and `down` means one distance: an entry is its heading,
    /// its name, what it does, and the blank after.
    opens: Option<Heading>,
    label: String,
    matched: Option<std::ops::Range<usize>>,
    detail: Option<(String, ratatui::style::Color)>,
    aside: Aside,
    /// What it does, under the name and indented, already broken into the
    /// rows it takes. Empty on a row of the keys page's table.
    body: Vec<String>,
    /// Whether it is an entry, with a blank under it, or a row of a table.
    ///
    /// The row's and not the page's, because the keys page is both: the
    /// layout is a setting, with its gloss under it and the blank keeping
    /// it off the commands, and a command is a name, what it does and its
    /// chord on the one row, with no gloss for a blank to keep off the next.
    entry: bool,
    /// What is wrong with what it is set to, under what it does and in the
    /// colour of something that will not work, broken into its rows --
    /// see `Shown::warning`. Empty where nothing is.
    warning: Vec<String>,
    /// Which layer the value showing comes from, on the project's page.
    ///
    /// `None` on the reader's, where the question is the other one: not
    /// "whose is this" but "who has taken it from me", which the file's
    /// name and a lock answer.
    scope: Option<Scope>,
    /// The file that has this one, when it is not the reader's to change.
    ///
    /// Named on the row rather than said when the reader tries to move it:
    /// a row that answers only when pushed is a row that looks like every
    /// other until it is, and what a reader wants to know here is which of
    /// these are theirs.
    pinned: Option<String>,
}

/// A heading on the settings page: one of Obelus's groups, or the agent.
///
/// Two, because they are not the same height. The agent's carries a line
/// saying that what is under it is about the next conversation, which is
/// the one thing true of that group and no other -- and a heading that is
/// sometimes two rows and sometimes three has to say which it is before
/// anything is laid out.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Heading {
    /// One of Obelus's own groups.
    Group(obelus_config::Group),
    /// The active agent, by the name it goes by.
    Agent(String),
    /// What the active agent is started with -- its arguments and its
    /// environment -- by the agent's name.
    Started(String),
    /// The chat this machine can be reached from, or the page's own word for
    /// none -- with where it stands said at the right of the same row.
    Remote(String),
}

impl Heading {
    /// How many rows it takes, the blank under it included.
    const fn rows(&self) -> u16 {
        match self {
            Self::Group(_) | Self::Remote(_) => 2,
            Self::Agent(_) | Self::Started(_) => HEADING_ROWS,
        }
    }
}

/// Where the word in an agent row's control came from.
///
/// Three, because a row that is not set is not a row set to something: an
/// agent's setting the reader has said nothing about is in the agent's
/// hands, which is a decision and not a blank. And a value the agent has
/// stopped offering is neither -- it is a line in the settings file that
/// will do nothing, and the only way to find that out is to be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    /// The reader chose it, and the agent still offers it.
    Reader,
    /// They have said nothing: whatever the agent opens on stands.
    Agents,
    /// They chose it and the agent does not offer it any more.
    Gone,
}

/// Which of the three layers a value comes from.
///
/// The reader's own is `global`, which is the word `git config` has taught
/// everybody who works in a repository, and is less slippery than "yours" on
/// a page where everything is in some sense theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    /// This project's own settings file.
    Project,
    /// The reader's, wherever this system keeps them.
    Global,
    /// Nobody's: what Obelus ships with.
    Default,
    /// On the keys page, a command the reader has put on keys other than
    /// its layout's: their own, said against the layout rather than
    /// against Obelus's defaults, which on that page are the layout.
    Changed,
}

impl Scope {
    /// The word for it.
    fn word(self) -> &'static str {
        match self {
            Self::Project => obelus_i18n::settings_page::scope_project(),
            Self::Global => obelus_i18n::settings_page::scope_global(),
            Self::Default => obelus_i18n::settings_page::scope_default(),
            Self::Changed => obelus_i18n::settings_page::scope_changed(),
        }
    }
}

/// What a row shows on the right.
enum Aside {
    /// What one of the agent's settings is to start on, and where that
    /// word came from.
    ///
    /// Always a word and an arrow, a switch included: every one of these
    /// has a third answer -- leave it to the agent -- and a tick has two
    /// sides to say it with. A tick that meant "off" and "Obelus says
    /// nothing" by turns would be a control that cannot be read.
    Chosen(String, Said),
    /// Nothing at all, on a row that is prose rather than a setting.
    Nothing,
    /// A setting's control: a switch, or the word it is set to.
    Control(Kind, Value),
    /// A number being turned, and what its box says.
    Dial(Dialling, String),
    /// Words -- the key a command is on, and nothing when it is on none.
    Words(String),
    /// What pressing the row does or opens, and whether it can be pressed
    /// here: the ink says which, and the background stays.
    Does(String, bool),
}

impl SettingsView<'_> {
    /// A page's rows, drawn one to a row.
    ///
    /// One loop for the settings and for the keys, because they are the
    /// same row: something named on the left, something to the right of it,
    /// and the characters the query matched marked the way every list marks
    /// them. What differs is what the two halves hold.
    fn column(&self, cells: &mut CellBuffer, region: Rect, rows: &[Row], empty: &str) {
        let plain = Style::new()
            .fg(self.theme.foreground)
            .bg(self.theme.background);
        if rows.is_empty() {
            crate::nothing(
                cells,
                Rect {
                    height: 1,
                    ..region
                },
                empty,
                self.theme,
            );
            return;
        }

        // The same bar every other list has when there is more of it than
        // there is screen -- measured in rows, as the page of cards is: an
        // entry is as tall as what it says, so a page of a dozen of them can
        // be twice the screen, and one measured in entries was a page that
        // fitted, with no bar and nothing kept out of the bar's column.
        let window = self.settings.window();
        let first = window.top().min(rows.len());
        let above = rows_above(rows, first);
        let scrolling = scrolls(rows, region.height);
        let bar = scrolling
            .then(|| {
                let total = rows_above(rows, rows.len());
                let bar = crate::scrollbar(cells, region, above, total, self.theme);
                // And what the window is moved by is the entry.
                let heights: Vec<u16> = rows.iter().map(entry_rows).collect();
                crate::bars::in_items(bar, &heights);
                bar
            })
            .flatten();
        // And where the list has got to, for a front end that can draw it
        // arriving rather than simply being there, in the same rows.
        if let Ok(top) = i64::try_from(above) {
            crate::shapes::scrolled(
                Rect {
                    width: region.width.saturating_sub(crate::editor::SCROLLBAR_WIDTH),
                    ..region
                },
                top,
                bar,
            );
        }
        let room = match scrolling {
            true => region.width.saturating_sub(crate::editor::SCROLLBAR_WIDTH),
            false => region.width,
        };
        let (aside_at, control) = control_column(region, self.settings.on_keys());
        // Where a name starts: in from the group's heading on the settings
        // page, and hard against the edge on the keys page, which has no
        // groups to be in.
        let name_at = region.x + 1 + u16::from(!self.settings.on_keys()) * GROUP_INDENT;
        // Where what a row *does* starts, measured over the whole page
        // rather than taken from each name: a column of names is read down,
        // and prose that started at a different column on every row would
        // be four beginnings to find rather than one.
        let names = rows
            .iter()
            .filter(|row| row.detail.is_some())
            .map(|row| obelus_text::text_width(&row.label))
            .max()
            .unwrap_or(0);
        let detail_at = name_at + u16::try_from(names).unwrap_or(0) + 2;
        // Walked by height rather than by row, because an entry is as tall
        // as what it has to say: a name, the rows its description takes, and
        // a blank so that the next name is not read as part of it. Every
        // height here is one on the pages whose rows are one row each, which
        // is the same walk it always was.
        //
        // Walked once, in `placed`, because a pointer has to land on the
        // row it looks like it landed on: the drawing going one way and the
        // pointing going the other down two copies of this would be two
        // answers about where a row is.
        for at in placed(region, rows, window) {
            let (index, row) = (at.at, &rows[at.at]);
            let y = at.area.y;
            let focused = self.in_front && index == self.settings.focus();
            let background = if focused {
                self.theme.selected_row_background
            } else {
                self.theme.background
            };
            // The background covers the name and what it says, but not the
            // blank under them: a run of colour that reached into the gap
            // would close it up again.
            // The heading above it, where this row opens a group. Outside
            // the entry's own background, because it belongs to the group
            // and not to the setting that happens to come first in it: a
            // heading wearing the selected row's colour would read as part
            // of the row under it.
            if let Some(opens) = row.opens.as_ref() {
                self.heading(
                    cells,
                    Rect {
                        y: y.saturating_sub(opens.rows()),
                        height: opens.rows(),
                        // Short of the bar, the same as the rows under it:
                        // the column a bar is in is the bar's for the whole
                        // page, and a heading that filled the region blanked
                        // the block in its own rows -- so the page's bar came
                        // out with a gap at every group, and in the window,
                        // where a bar is a shape and the blocks are a bar
                        // saying where it is, it stopped being drawn as one.
                        width: room,
                        ..region
                    },
                    opens,
                );
            }
            let area = Rect {
                width: room,
                ..at.area
            };
            fill(cells, area, plain.bg(background));
            let area = Rect { height: 1, ..area };

            // What the row says about where it came from, measured before
            // the name is: it is written between the two, so the name is cut
            // to what is left rather than to the whole row.
            // The lock is the reader's page saying "not here". The project's
            // page has none: there, everything is here.
            let lock = u16::from(obelus_icons::enabled() && row.pinned.is_some()) * 2;
            // Where what is left of the value stops: the value's own column,
            // or two cells short of it on a row being turned, whose arrow
            // that turns it down goes in front of the number rather than
            // pushing the number along -- a value that moved two cells when
            // enter was pressed on it read as the row jumping.
            let edge = match row.aside {
                Aside::Dial(..) => aside_at.saturating_sub(DIAL_OPENS),
                _ => aside_at,
            };
            // Where the value showing comes from, on whichever page is not
            // the one that has it: the file's name and a lock on the
            // reader's, the word `yours` or `default` on the project's. One
            // column, because it is one question.
            let source = row
                .pinned
                .as_deref()
                .or(row.scope.map(Scope::word))
                .map(|source| {
                    let room = edge.saturating_sub(name_at + 3 + lock);
                    truncate_from_right(source, usize::from(room))
                });
            let reserved = source.as_deref().map_or(0, |source| {
                u16::try_from(obelus_text::text_width(source)).unwrap_or(0) + lock + 1
            });

            // Cut to what is left before the right-hand column: a line
            // running under it reads as part of it.
            let width = edge.saturating_sub(name_at + 1 + reserved);
            let label = truncate_from_right(&row.label, usize::from(width));
            // Through the shared writer, so the characters the query
            // matched carry the background every other list marks a match
            // with: a row in a narrowed list has to say why it is in it.
            // The ink says whether a row can be used, which is the rule
            // everywhere here: a setting the project has is not this reader's
            // to move, and a row that looked live until they pressed it
            // would be a row that lied.
            // Dim says "not yours to use here", which on the reader's page
            // is exactly what a setting the project has taken is. On the
            // project's page it would be the opposite of the truth: a row the
            // project has not got is the one thing on that page a reader *can*
            // do something to -- pressing it is how a setting becomes the
            // project's. So there the row is ordinary, and what is dim is
            // the word saying where the value showing comes from, and the
            // control showing it.
            let ink = match row.pinned {
                Some(_) => plain.fg(self.theme.gutter),
                None => plain,
            };
            // The word saying which layer a value comes from is dim where
            // that layer is not this page's, and ordinary where it is: the
            // column is then read down for what this project has decided.
            let said = match row.scope {
                Some(Scope::Project) | None => plain,
                Some(_) => plain.fg(self.theme.gutter),
            };
            let after = write_marked(
                cells,
                area,
                name_at,
                y,
                &label,
                ink.bg(background),
                &Marked::matched(
                    run_of(row.matched.clone()),
                    self.theme.picker_match_background,
                ),
            );
            if let Some((detail, colour)) = row.detail.as_ref() {
                // Into its own column, two past the longest name: near
                // enough to the name to read as one phrase, and in a line
                // down the page so that the page is read as a table.
                let at = detail_at.max(after + 2);
                // And a blank before the right-hand column, or a
                // description that fills its room runs into the key.
                let left = edge.saturating_sub(at + reserved + 1);
                write(
                    cells,
                    at,
                    y,
                    &truncate_from_right(detail, usize::from(left)),
                    plain.fg(*colour).bg(background),
                );
            }
            // Where it came from, in the space the reader would otherwise
            // reach across, and a lock against the control itself: the name
            // says which file has it and the lock says it is shut, which
            // between them is the whole answer without a word of prose.
            if let Some(source) = &source {
                let width = u16::try_from(obelus_text::text_width(source)).unwrap_or(0);
                write(
                    cells,
                    edge.saturating_sub(width + lock + 1),
                    y,
                    source,
                    said.fg(if row.pinned.is_some() {
                        self.theme.gutter
                    } else {
                        said.fg.unwrap_or(self.theme.foreground)
                    })
                    .bg(background),
                );
                if obelus_icons::enabled() && row.pinned.is_some() {
                    put(
                        cells,
                        edge.saturating_sub(2),
                        y,
                        '\u{f033e}',
                        plain.fg(self.theme.gutter).bg(background),
                    );
                }
            }

            match &row.aside {
                Aside::Control(kind, value) => draw_control(
                    cells,
                    Rect::new(aside_at, y, control, 1),
                    *kind,
                    value,
                    self.theme,
                    background,
                    row.pinned.is_none() && row.scope != Some(Scope::Project),
                ),
                Aside::Dial(dialling, said) => draw_dial(
                    cells,
                    Rect::new(aside_at, y, control, 1),
                    dialling,
                    said,
                    self.theme,
                    background,
                ),
                Aside::Words(words) => {
                    let keys = truncate_from_right(words, usize::from(control));
                    // Against the column's right edge, so a command's keys,
                    // one to a row, end in a line however long each is.
                    let width = u16::try_from(text_width(&keys)).unwrap_or(control);
                    let key_at = aside_at + control.saturating_sub(width);
                    write(
                        cells,
                        key_at,
                        y,
                        &keys,
                        plain.fg(self.theme.foreground).bg(background),
                    );
                    // The row's own ground either side, whichever row it is:
                    // a cap on the row the reader is on is drawn over the
                    // colour that says so.
                    crate::cap_around(
                        key_at,
                        y,
                        &keys,
                        text_width(&keys),
                        background,
                        background,
                        self.theme.gutter,
                    );
                }
                Aside::Chosen(word, said) => {
                    // The reader's choice in the ordinary ink; the agent's
                    // own in the dim one, which everywhere here means "not
                    // Obelus's doing"; and one the agent has stopped
                    // offering in the colour a card's failure is in,
                    // because it is a line that will do nothing and the
                    // reader is the only one who can fix it.
                    let ink = match said {
                        Said::Reader => self.theme.foreground,
                        Said::Agents => self.theme.gutter,
                        Said::Gone => self.theme.change_removed,
                    };
                    let after = write(
                        cells,
                        aside_at,
                        y,
                        &truncate_from_right(word, usize::from(control)),
                        plain.fg(ink).bg(background),
                    );
                    // Pointing right, at the value, the way every other
                    // list on this page does.
                    put(
                        cells,
                        arrow_at(aside_at, after, control),
                        y,
                        '\u{25b8}',
                        plain.fg(self.theme.gutter).bg(background),
                    );
                }
                Aside::Does(word, usable) => {
                    let after = write(
                        cells,
                        aside_at,
                        y,
                        &truncate_from_right(word, usize::from(control)),
                        plain
                            .fg(match usable {
                                true => self.theme.foreground,
                                false => self.theme.gutter,
                            })
                            .bg(background),
                    );
                    put(
                        cells,
                        arrow_at(aside_at, after, control),
                        y,
                        '\u{25b8}',
                        plain.fg(self.theme.gutter).bg(background),
                    );
                }
                // A row that is prose has nothing on the right: there is
                // nothing to set.
                Aside::Nothing => {}
            }

            // What it does, under its name and indented under it, in the
            // dim colour: it is the answer to a question the name has
            // already asked, so it is read after the name or not at all.
            //
            // A row with no name is prose and nothing else -- the reason
            // an agent's group has no rows -- so it starts on the row
            // itself, and at the column the names are in: it stands in for
            // them rather than explaining one.
            let named = usize::from(!row.label.is_empty());
            let indent = match named {
                0 => 0,
                _ => DESCRIPTION_INDENT - 1,
            };
            for (offset, line) in row.body.iter().enumerate() {
                let Ok(offset) = u16::try_from(offset + named) else {
                    break;
                };
                if y + offset >= region.bottom() {
                    break;
                }
                write(
                    cells,
                    name_at + indent,
                    y + offset,
                    line,
                    plain.fg(self.theme.gutter).bg(background),
                );
            }
            // And what is wrong with it, straight under what it does and
            // in the ink a value that will not work is drawn in: the two
            // are the one fact, said in words and in colour.
            for (offset, line) in row.warning.iter().enumerate() {
                let Ok(offset) = u16::try_from(offset + named + row.body.len()) else {
                    break;
                };
                if y + offset >= region.bottom() {
                    break;
                }
                write(
                    cells,
                    name_at + indent,
                    y + offset,
                    line,
                    plain.fg(self.theme.change_removed).bg(background),
                );
            }

            // And a blank before the next one, which is the whole of what
            // makes an entry an entry.
        }
    }

    /// A group's name, and the blank that sets it off from its settings.
    ///
    /// The word and nothing else. What says where one group ends and the
    /// next begins is that a group's settings are indented under its name --
    /// the way a description is indented under the setting it is about, and
    /// the way a file is indented under its directory in the counts. So
    /// there is no rule to draw and no second colour to hold: a page whose
    /// groups were told apart by a line across it would have six lines on
    /// it, counting the tabs', and the lines would be the
    /// loudest thing on a page of words.
    ///
    /// Bold, which is the third thing it could have been and the one that
    /// costs no room and draws no line: the weight is on the word itself,
    /// so what tells a heading from a setting is the heading. The same
    /// answer a heading gets when Obelus is reading somebody's markdown,
    /// which is where the reader has met it before.
    fn heading(&self, cells: &mut CellBuffer, area: Rect, opens: &Heading) {
        let plain = Style::new()
            .fg(self.theme.foreground)
            .bg(self.theme.background);
        fill(cells, area, plain);
        let started;
        let name = match opens {
            Heading::Group(group) => group.label(),
            Heading::Agent(name) | Heading::Remote(name) => name.as_str(),
            Heading::Started(name) => {
                started = obelus_i18n::settings_page::started_with(name.as_str());
                started.as_str()
            }
        };
        write(
            cells,
            area.x + 1,
            area.y,
            &truncate_from_right(name, usize::from(area.width.saturating_sub(2))),
            plain
                .fg(self.theme.status_foreground)
                .add_modifier(Modifier::BOLD),
        );
        // And under the agent's name, when what is under it takes effect.
        // The group is the only one on this page whose settings are about
        // somewhere else, and a reader who changes one and goes back to a
        // conversation that has not moved has been told nothing.
        let when = match opens {
            Heading::Agent(_) => Some(obelus_i18n::settings_page::when()),
            Heading::Started(_) => Some(obelus_i18n::settings_page::started()),
            Heading::Group(_) | Heading::Remote(_) => None,
        };
        if let Some(when) = when
            && area.height > 1
        {
            write(
                cells,
                area.x + 1,
                area.y + 1,
                &truncate_from_right(when, usize::from(area.width.saturating_sub(2))),
                plain.fg(self.theme.gutter),
            );
        }
    }

    /// What a row of the chat page shows on the right.
    ///
    /// A word and an arrow on every one, because every one opens or does
    /// something; and the words are what is so now -- the platform, the
    /// ends of a token, who is paired, the code that is waiting.
    fn bot_aside(&self, row: BotRow) -> Aside {
        let reached = self.settings.reached();
        match row {
            BotRow::Platform => Aside::Does(
                reached
                    .platform
                    .map_or(obelus_i18n::settings_page::off(), |platform| platform.name)
                    .to_string(),
                true,
            ),
            BotRow::Field(field) => match reached.kept.get(field.key) {
                Some(kept) => Aside::Does(kept.clone(), true),
                None => Aside::Does(obelus_i18n::settings_page::not_set().to_string(), true),
            },
            BotRow::People => Aside::Does(
                match reached.people.is_empty() {
                    true => obelus_i18n::settings_page::nobody().to_string(),
                    false => reached.people.join(", "),
                },
                true,
            ),
            // Only where it could be sent: a code for a chat that cannot be
            // reached is a code nobody can use. Dim rather than gone, the
            // way every row here that cannot be used is -- which takes a
            // word to be dim, until there is a code to show instead.
            BotRow::Pair => Aside::Does(
                reached
                    .pairing
                    .clone()
                    .unwrap_or_else(|| obelus_i18n::settings_page::make_a_code().to_string()),
                reached.state.may_connect(),
            ),
            BotRow::Setup(setup) => Aside::Does(
                match setup {
                    obelus_bot::platform::Setup::Copy { .. } => obelus_i18n::settings_page::copy(),
                    obelus_bot::platform::Setup::Steps { .. } => obelus_i18n::settings_page::open(),
                }
                .to_string(),
                true,
            ),
        }
    }

    /// Which layer the value on a row comes from, on the project's page.
    ///
    /// All three, including the project's own: a column where two of the three
    /// have a word and the third is blank asks the reader to read an
    /// absence. `git config --global` against a repository's own is the
    /// vocabulary they already have for this.
    fn scope(&self, setting: &obelus_config::Setting) -> Scope {
        if self.pinned.contains(&setting.key) {
            return Scope::Project;
        }
        // Whether their file speaks about it, which is the same question
        // the line above asks of the project's. Whether what it says differs
        // from the default is a different question and the wrong one: a
        // reader who wrote a setting down and happened to agree with Obelus
        // would be told they had never been here.
        match self.named.contains(&setting.key) {
            true => Scope::Global,
            false => Scope::Default,
        }
    }

    /// What a command's row says beside its name.
    ///
    /// What it does, unless the reader is binding it: then it is what the
    /// page is waiting for, or why the key they pressed will not do. On the
    /// row because that is where they are looking and it is that binding
    /// the answer is about -- the status row here is the page's filter, and
    /// a passing note would be cleared by the very next keystroke.
    fn saying(
        &self,
        command: obelus_command::Command,
        slot: usize,
        has_a_key: bool,
    ) -> Option<(String, ratatui::style::Color)> {
        let Some(binding) = self
            .settings
            .binding_at()
            .filter(|binding| binding.command == command && binding.slot == slot)
        else {
            // What it does once, beside its name; the rows of its other
            // keys say nothing there.
            return (slot == 0).then(|| (command.spec().title().to_string(), self.theme.gutter));
        };
        match self.settings.refused() {
            Some((chord, Refused::Taken(taken))) => Some((
                obelus_i18n::settings_page::key_is_taken(taken.name(), chord.label()),
                self.theme.change_removed,
            )),
            Some((chord, Refused::Never(why))) => Some((
                format!("{}: {why}", chord.label()),
                self.theme.change_removed,
            )),
            // One line, because most commands have one key and so one row
            // to say it on. And the one key that does something else here,
            // because a row waiting for its key takes every other one -- the
            // palette's included, so this row is the only place to say it.
            None => Some((
                match binding.replacing && has_a_key {
                    true => obelus_i18n::settings_page::press_the_new_key(
                        obelus_keymap::KeyChord::new(
                            crossterm::event::KeyCode::Backspace,
                            crossterm::event::KeyModifiers::ALT,
                        )
                        .label(),
                    ),
                    false => obelus_i18n::settings_page::press_a_key().to_string(),
                },
                self.theme.change_modified,
            )),
        }
    }
}

/// How many rows a card takes, before its reason for having failed.
///
/// Three: what it is called, what it is, and who wrote it. A fourth when an
/// install went wrong, and a blank one after each so that a card reads as a
/// card rather than as three rows of a table.
impl SettingsView<'_> {
    /// The agents, as cards.
    fn agents(&self, cells: &mut CellBuffer, area: Rect) {
        let plain = Style::new()
            .fg(self.theme.foreground)
            .bg(self.theme.background);
        let dim = plain.fg(self.theme.gutter);

        let listed = self.settings.agents(&self.agents);
        if listed.is_empty() {
            let reason = match (self.agents.is_empty(), self.failure) {
                // Two ways to have nothing, and the reader's next move
                // differs: wait, or look at their network.
                (true, Some(why)) => obelus_i18n::settings_page::agents_failed(why),
                (true, None) => obelus_i18n::settings_page::fetching_agents().to_string(),
                (false, _) => obelus_i18n::settings_page::no_agent_matches().to_string(),
            };
            write(
                cells,
                area.x + INDENT,
                area.y,
                &truncate_from_right(&reason, usize::from(area.width.saturating_sub(INDENT * 2))),
                dim,
            );
            return;
        }

        // Which card is at the top is the page's own, moved only when the
        // focus leaves the window -- so a step that is not at an edge
        // scrolls nothing. Heights here are for laying the cards out, not
        // for deciding where the window is.
        let width = Settings::card_width(area.width);
        let heights: Vec<u16> = listed
            .iter()
            .map(|agent| self.settings.card_rows(agent, width) + 1)
            .collect();
        let focus = self.settings.focus().min(listed.len().saturating_sub(1));
        let (area, first) = self.beside_the_bar(cells, area, &heights);

        let mut y = area.y;
        for (index, agent) in listed.iter().enumerate().skip(first) {
            if y >= area.bottom() {
                break;
            }
            // What is left of the page under it, rather than the page's own
            // height moved down to this row: a card told it had the whole
            // of one draws off the bottom of the region, and what is under
            // the region is somebody else's row -- which the last card on
            // screen wrote its third line across.
            self.card(
                cells,
                Rect {
                    y,
                    height: area.bottom().saturating_sub(y),
                    ..area
                },
                agent,
                self.in_front && index == focus,
            );
            y += heights[index];
        }
    }

    /// The bar beside a page of cards, and what it leaves them: the column
    /// they are drawn in, and which card is at the top of it.
    fn beside_the_bar(&self, cells: &mut CellBuffer, area: Rect, heights: &[u16]) -> (Rect, usize) {
        // The window's top, which a dragged bar has put away from the
        // focus -- see `placed` -- and never past the last card.
        let first = self.settings.top().min(heights.len().saturating_sub(1));

        // The same bar the page of settings has, measured in rows rather
        // than in cards: a card is as tall as its description needs, so
        // how far down a page of them the reader is cannot be counted in
        // cards.
        let rows = |taken: &[u16]| taken.iter().map(|rows| usize::from(*rows)).sum::<usize>();
        let total = rows(heights);
        let top = rows(&heights[..first]);
        let bar = (total > usize::from(area.height))
            .then(|| {
                let bar = crate::scrollbar(cells, area, top, total, self.theme);
                // And what the window is moved by is the card.
                crate::bars::in_items(bar, heights);
                bar
            })
            .flatten();
        // And where the page of cards has got to, in the same rows the
        // bar is measured in.
        if let Ok(top) = i64::try_from(top) {
            crate::shapes::scrolled(
                Rect {
                    width: area.width.saturating_sub(crate::editor::SCROLLBAR_WIDTH),
                    ..area
                },
                top,
                bar,
            );
        }
        // And the column it is in is kept back from the cards whether
        // there is a bar in it or not. Handing it back would re-wrap every
        // description the moment one appeared -- and it is the width
        // `Settings::card_width` already answers with, which is what the
        // window and the marks are laid out at.
        let area = Rect {
            width: area.width.saturating_sub(crate::editor::SCROLLBAR_WIDTH),
            ..area
        };
        (area, first)
    }

    /// One card.
    ///
    /// Three rows and a blank one: what it is called, what it is, and the
    /// facts about it -- version, who wrote it, under what licence. The
    /// version lives with those rather than beside the name, where it
    /// competes with the one thing a reader is scanning for; the right-hand
    /// corner carries only the thing that can be pressed.
    ///
    /// The focused card is the one with a background. No bar down its side:
    /// a block of coloured rows already reads as one thing, and a bar is a
    /// second mark saying the same thing in a different language.
    fn card(&self, cells: &mut CellBuffer, area: Rect, agent: &Listed, focused: bool) {
        let background = if focused {
            self.theme.selected_row_background
        } else {
            self.theme.background
        };
        let plain = Style::new().fg(self.theme.foreground).bg(background);
        let dim = plain.fg(self.theme.gutter);

        // Where the words start, and how much room they have. Indented,
        // because a card whose text touches the edge of its background
        // reads as a row of a table.
        let left = area.x + INDENT;
        let inner = area.width.saturating_sub(INDENT * 2);
        let failure = match &agent.status {
            obelus_agent::Status::Failed(why) => Some(why.as_str()),
            _ => None,
        };
        let described = self.settings.wrapped(&agent.agent.description, inner);
        let rows = self.settings.card_rows(agent, inner);

        for row in 0..rows {
            if area.y + row >= area.bottom() {
                break;
            }
            fill(
                cells,
                Rect {
                    y: area.y + row,
                    height: 1,
                    ..area
                },
                plain,
            );
        }

        let mut name_at = left;
        if obelus_icons::enabled() {
            // The agent's real mark where the terminal can show a picture,
            // and a glyph where it cannot. Both are two cells wide, so the
            // words start in the same place either way -- which is why the
            // one that fails is allowed to fail silently.
            if !self
                .images
                .draw(cells, left, area.y, &agent.agent.id, focused)
            {
                put(
                    cells,
                    left,
                    area.y,
                    obelus_icons::for_agent(&agent.agent.id),
                    plain.fg(self.theme.gutter_current),
                );
            }
            // Two blank columns after a glyph: one the glyph bleeds into,
            // because a Nerd Font draws these two cells wide, and one to
            // read by.
            name_at = left + 3;
        }

        let (state, spans) = self.state_spans(area, agent);
        let taken = u16::try_from(text_width(&state)).unwrap_or(0);
        let room = inner.saturating_sub(taken + 2);
        write_marked(
            cells,
            Rect {
                y: area.y,
                height: 1,
                ..area
            },
            name_at,
            area.y,
            &truncate_from_right(&agent.agent.name, usize::from(room)),
            plain,
            &Marked::matched(
                run_of(self.settings.matched_in(&agent.agent.name)),
                self.theme.picker_match_background,
            ),
        );
        for span in &spans {
            write(cells, span.x, area.y, &span.words, plain.fg(span.colour));
        }

        // Under the name rather than under the glyph: the glyph is a mark
        // on the card, and the words are a column.
        let mut y = area.y + 1;
        for row in &described {
            if y >= area.bottom() {
                return;
            }
            write(cells, name_at, y, row, dim);
            y += 1;
        }
        if described.is_empty() {
            y += 1;
        }

        if y < area.bottom() {
            write(
                cells,
                name_at,
                y,
                &truncate_from_right(&self.facts(agent), usize::from(inner.saturating_sub(3))),
                dim,
            );
            y += 1;
        }
        // Why it did not install, under the card it is about: a reason on
        // the status bar is gone by the next keystroke, and this one is
        // about something still on screen.
        if let Some(why) = failure
            && y < area.bottom()
        {
            write(
                cells,
                name_at,
                y,
                &truncate_from_right(
                    &format!("\u{f0159} {why}"),
                    usize::from(inner.saturating_sub(3)),
                ),
                plain.fg(self.theme.change_removed),
            );
        }
    }

    /// The line of facts under a card's description.
    ///
    /// The version first, because it is the one a reader compares against
    /// what they have -- and when there is something newer, both numbers
    /// and the arrow between them.
    fn facts(&self, agent: &Listed) -> String {
        let mut facts: Vec<String> = Vec::new();
        match &agent.status {
            obelus_agent::Status::Outdated { installed }
            | obelus_agent::Status::Installing {
                replacing: Some(installed),
            } => {
                facts.push(format!("{installed} \u{2192} {}", agent.agent.version));
            }
            _ if !agent.agent.version.is_empty() => facts.push(agent.agent.version.clone()),
            _ => {}
        }
        if !agent.agent.authors.is_empty() {
            facts.push(agent.agent.authors.join(", "));
        }
        if !agent.agent.license.is_empty() {
            facts.push(agent.agent.license.clone());
        }
        facts.join(" \u{b7} ")
    }

    /// Placed right-hand state segments for an agent card, shared by drawing
    /// ([`Self::card`]) and hit-testing ([`Self::agent_card_at`]).
    fn state_spans(&self, area: Rect, agent: &Listed) -> (String, Vec<StateSpan>) {
        let pieces = self.state_of(agent);
        let state: String = pieces.iter().map(|(words, _, _)| words.as_str()).collect();
        let Ok(offset) = u16::try_from(
            usize::from(area.width).saturating_sub(text_width(&state) + usize::from(INDENT)),
        ) else {
            return (state, Vec::new());
        };
        let mut x = area.x + offset;
        let mut spans = Vec::with_capacity(pieces.len());
        for (words, colour, is_update) in pieces {
            let width = u16::try_from(text_width(&words)).unwrap_or(u16::MAX);
            spans.push(StateSpan {
                x,
                width,
                words,
                colour,
                is_update,
            });
            x = x.saturating_add(width);
        }
        (state, spans)
    }

    /// What a card's right-hand corner says, in what colour, and whether each
    /// piece is the clickable `Update ▸` label.
    ///
    /// An active agent keeps its green `● Active` badge even when a newer
    /// version is available, with `Update ▸` beside it -- the same way a worn
    /// theme card does (`theme_state`).
    fn state_of(&self, agent: &Listed) -> Vec<(String, ratatui::style::Color, bool)> {
        use obelus_agent::Status;
        let active = (
            format!("\u{25cf} {}", obelus_i18n::settings_page::active()),
            self.theme.change_added,
            false,
        );
        let update = (
            format!("{} \u{25b8}", obelus_i18n::settings_page::update()),
            self.theme.change_modified,
            true,
        );
        match &agent.status {
            Status::Installed if agent.active => vec![active],
            Status::Installed => vec![(
                obelus_i18n::settings_page::installed().to_string(),
                self.theme.gutter,
                false,
            )],
            Status::Outdated { .. } if agent.active => vec![
                active,
                (" \u{b7} ".to_string(), self.theme.gutter, false),
                update,
            ],
            Status::Outdated { .. } => vec![update],
            Status::Missing | Status::Failed(_) => vec![(
                format!("{} \u{25b8}", obelus_i18n::settings_page::install()),
                self.theme.foreground,
                false,
            )],
            Status::Installing { .. } => {
                vec![(self.installing(agent), self.theme.foreground, false)]
            }
            Status::Unavailable(why) => vec![((*why).to_string(), self.theme.gutter, false)],
        }
    }

    /// What an install that is running says about itself.
    ///
    /// Bytes and a time only when there are bytes to count: a package
    /// manager is asked to do the whole job and says nothing until it has,
    /// so the card says it is running and nothing it cannot know -- which
    /// is why the mark in front turns. For as long as `npm` is silent it is
    /// the one thing on the card that says the install has not stopped.
    fn installing(&self, agent: &Listed) -> String {
        format!("{} {}", crate::spinning(self.phase), Self::how_far(agent))
    }

    /// How far an install has got, in words -- and an update says it is
    /// one, because that is what the button it came from said.
    fn how_far(agent: &Listed) -> String {
        let updating = matches!(
            agent.status,
            obelus_agent::Status::Installing { replacing: Some(_) }
        );
        let Some(progress) = agent.progress else {
            return doing(updating, None);
        };
        match (progress.fraction(), progress.remaining()) {
            (Some(fraction), Some(left)) => {
                let percent = (fraction * 100.0).round() as u32;
                let seconds = left.as_secs().max(1);
                match updating {
                    true => obelus_i18n::settings_page::updating_left(percent, seconds),
                    false => obelus_i18n::settings_page::installing_left(percent, seconds),
                }
            }
            (Some(fraction), None) => doing(updating, Some((fraction * 100.0).round() as u32)),
            _ => doing(updating, None),
        }
    }
}

/// The themes page: the registry's two groups of cards, each under its
/// name.
///
/// The agents' card, with a group's heading over the first of each and a
/// glyph that says which of dark and light the page is -- the one fact about
/// a theme a reader can act on without trying it.
impl SettingsView<'_> {
    /// The themes, as cards.
    fn themes(&self, cells: &mut CellBuffer, area: Rect) {
        let plain = Style::new()
            .fg(self.theme.foreground)
            .bg(self.theme.background);
        let dim = plain.fg(self.theme.gutter);

        let shown = self.settings.themes(&self.themes);
        if shown.is_empty() {
            let reason = match (self.themes.is_empty(), self.themes_failure) {
                (true, Some(why)) => obelus_i18n::settings_page::themes_failed(why),
                (true, None) => obelus_i18n::settings_page::fetching_themes().to_string(),
                (false, _) => obelus_i18n::settings_page::no_theme_matches().to_string(),
            };
            write(
                cells,
                area.x + INDENT,
                area.y,
                &truncate_from_right(&reason, usize::from(area.width.saturating_sub(INDENT * 2))),
                dim,
            );
            return;
        }

        let width = Settings::card_width(area.width);
        let heights: Vec<u16> = (0..shown.len())
            .map(|at| self.settings.theme_rows(&shown, at, width) + 1)
            .collect();
        let focus = self.settings.focus().min(shown.len().saturating_sub(1));
        let (area, first) = self.beside_the_bar(cells, area, &heights);

        let mut y = area.y;
        for (index, card) in shown.iter().enumerate().skip(first) {
            if y >= area.bottom() {
                break;
            }
            // The group's name over the first of its cards, the way a group
            // of settings is headed -- and part of that card's height, so
            // the window moves the two together.
            let mut at = y;
            if Settings::opens_a_group(&shown, index) {
                write(
                    cells,
                    area.x + 1,
                    at,
                    &truncate_from_right(
                        card.theme.group.heading(),
                        usize::from(area.width.saturating_sub(2)),
                    ),
                    plain
                        .fg(self.theme.status_foreground)
                        .add_modifier(Modifier::BOLD),
                );
                at += 2;
            }
            if at < area.bottom() {
                self.theme_card(
                    cells,
                    Rect {
                        y: at,
                        height: area.bottom().saturating_sub(at),
                        ..area
                    },
                    card,
                    self.in_front && index == focus,
                );
            }
            y += heights[index];
        }
    }

    /// One theme's card: its name and where it stands, what it is, and the
    /// facts about it -- who made it, when, and whose the picture is.
    fn theme_card(&self, cells: &mut CellBuffer, area: Rect, card: &ThemeCard, focused: bool) {
        let background = if focused {
            self.theme.selected_row_background
        } else {
            self.theme.background
        };
        let plain = Style::new().fg(self.theme.foreground).bg(background);
        let dim = plain.fg(self.theme.gutter);

        let left = area.x + INDENT;
        let inner = area.width.saturating_sub(INDENT * 2);
        let failure = match &card.status {
            obelus_themes::Status::Failed(why) => Some(why.as_str()),
            _ => None,
        };
        let described = self.settings.wrapped(&card.theme.description, inner);
        let rows = 2
            + u16::try_from(described.len().max(1)).unwrap_or(u16::MAX)
            + u16::from(failure.is_some());
        for row in 0..rows {
            if area.y + row >= area.bottom() {
                break;
            }
            fill(
                cells,
                Rect {
                    y: area.y + row,
                    height: 1,
                    ..area
                },
                plain,
            );
        }

        let mut name_at = left;
        if obelus_icons::enabled() {
            let glyph = match card.theme.dark {
                true => obelus_icons::ui::DARK,
                false => obelus_icons::ui::LIGHT,
            };
            put(
                cells,
                left,
                area.y,
                glyph,
                plain.fg(self.theme.gutter_current),
            );
            // A blank the glyph bleeds into, and one to read by.
            name_at = left + 3;
        }

        let pieces = self.theme_state(card);
        let state: String = pieces.iter().map(|(words, _)| words.as_str()).collect();
        let taken = u16::try_from(text_width(&state)).unwrap_or(0);
        let room = inner.saturating_sub(taken + 2 + (name_at - left));
        write_marked(
            cells,
            Rect {
                y: area.y,
                height: 1,
                ..area
            },
            name_at,
            area.y,
            &truncate_from_right(&card.theme.name, usize::from(room)),
            plain,
            &Marked::matched(
                run_of(self.settings.matched_in(&card.theme.name)),
                self.theme.picker_match_background,
            ),
        );
        if let Ok(offset) = u16::try_from(
            usize::from(area.width).saturating_sub(text_width(&state) + usize::from(INDENT)),
        ) {
            let mut x = area.x + offset;
            for (words, colour) in &pieces {
                write(cells, x, area.y, words, plain.fg(*colour));
                x = x.saturating_add(u16::try_from(text_width(words)).unwrap_or(u16::MAX));
            }
        }

        let mut y = area.y + 1;
        for row in &described {
            if y >= area.bottom() {
                return;
            }
            write(cells, name_at, y, row, dim);
            y += 1;
        }
        if described.is_empty() {
            y += 1;
        }
        if y < area.bottom() {
            write(
                cells,
                name_at,
                y,
                &truncate_from_right(
                    &Self::theme_facts(card),
                    usize::from(inner.saturating_sub(3)),
                ),
                dim,
            );
            y += 1;
        }
        if let Some(why) = failure
            && y < area.bottom()
        {
            write(
                cells,
                name_at,
                y,
                &truncate_from_right(
                    &format!("\u{f0159} {why}"),
                    usize::from(inner.saturating_sub(3)),
                ),
                plain.fg(self.theme.change_removed),
            );
        }
    }

    /// The line of facts under a theme's description.
    ///
    /// The picture's licence is there because a reader putting one behind
    /// their work is owed whose it is -- and "No wallpaper" says the other
    /// answer, which a card that said nothing would leave a guess. A theme
    /// the registry no longer lists has none of these to say; and one the
    /// reader's own file of the same name stands in front of says so, or
    /// installing it would seem to have done nothing.
    fn theme_facts(card: &ThemeCard) -> String {
        let theme = &card.theme;
        let mut facts: Vec<String> = Vec::new();
        if !theme.author.is_empty() {
            facts.push(theme.author.clone());
        }
        if !theme.updated.is_empty() {
            facts.push(theme.updated.clone());
        }
        match &theme.wallpaper {
            Some(credit) => facts.push(match &credit.license {
                Some(license) => obelus_i18n::settings_page::wallpaper_licensed(license.as_str()),
                // Nobody may hand it on, so it comes from its author: which
                // is the one thing to say where a licence would go.
                None => obelus_i18n::settings_page::wallpaper_from_author().to_string(),
            }),
            None if card.status != obelus_themes::Status::Delisted => {
                facts.push(obelus_i18n::settings_page::no_wallpaper().to_string());
            }
            None => {}
        }
        if card.shadowed {
            facts.push(obelus_i18n::settings_page::shadowed(theme.name.as_str()));
        }
        facts.join(" \u{b7} ")
    }

    /// What a theme card's right-hand corner says, and in what colour.
    ///
    /// The theme being worn says so, and not instead of what can be done to
    /// it: one that is behind says `Update` beside it, and one on its way says
    /// how far -- the corner is the one place a card says either, and a worn
    /// theme that hid them was updated by a key nothing on the card offered.
    /// It is a piece at a time, each in its own colour, so that `In use`
    /// keeps the green it is said in everywhere beside an update's yellow.
    fn theme_state(&self, card: &ThemeCard) -> Vec<(String, ratatui::style::Color)> {
        use obelus_themes::Status;
        let in_use = (
            format!("\u{25cf} {}", obelus_i18n::settings_page::in_use()),
            self.theme.change_added,
        );
        let update = (
            format!("{} \u{25b8}", obelus_i18n::settings_page::update()),
            self.theme.change_modified,
        );
        match &card.status {
            Status::Installing(progress) => vec![(
                format!(
                    "{} {}",
                    crate::spinning(self.phase),
                    how_far(card.installed, *progress)
                ),
                self.theme.foreground,
            )],
            _ if card.worn && card.may_be_installed() => {
                vec![in_use, (" \u{b7} ".to_string(), self.theme.gutter), update]
            }
            _ if card.worn => vec![in_use],
            Status::Installed => vec![(
                obelus_i18n::settings_page::installed().to_string(),
                self.theme.gutter,
            )],
            Status::Delisted => vec![(
                obelus_i18n::settings_page::no_longer_listed().to_string(),
                self.theme.gutter,
            )],
            Status::Outdated => vec![update],
            Status::Missing | Status::Failed(_) if card.installed => vec![update],
            Status::Missing | Status::Failed(_) => {
                vec![(
                    format!("{} \u{25b8}", obelus_i18n::settings_page::install()),
                    self.theme.foreground,
                )]
            }
        }
    }
}

/// How far a theme's install has got, in words.
fn how_far(updating: bool, progress: Option<obelus_themes::install::Progress>) -> String {
    doing(
        updating,
        progress
            .and_then(|progress| progress.fraction())
            .map(|fraction| (fraction * 100.0).round() as u32),
    )
}

/// An install or an update under way, and how far it has got where that
/// is known -- an agent's and a theme's alike.
fn doing(updating: bool, percent: Option<u32>) -> String {
    match (updating, percent) {
        (true, Some(percent)) => obelus_i18n::settings_page::updating_percent(percent),
        (false, Some(percent)) => obelus_i18n::settings_page::installing_percent(percent),
        (true, None) => obelus_i18n::settings_page::updating().to_string(),
        (false, None) => obelus_i18n::settings_page::installing().to_string(),
    }
}

/// A matched run, as the shared writer takes it.
fn run_of(run: Option<std::ops::Range<usize>>) -> Matched<'static> {
    run.map_or(Matched::Nothing, |run| Matched::Run(run.start, run.end))
}

/// How many cells in front of the value's column a number being turned puts
/// the arrow that turns it down: the arrow, and a space.
const DIAL_OPENS: u16 = 2;

/// Writes a number being turned: what its box says, between the arrows that
/// turn it.
///
/// An arrow is in the dim ink where the dial goes no further that way,
/// which is how the row says it has reached an end -- in the ink, and not
/// by taking the arrow away, which would move the number under the caret.
/// What the box opened with is held, in the colour everything held is
/// drawn in, because the first digit takes its place.
fn draw_dial(
    cells: &mut CellBuffer,
    at: Rect,
    dialling: &Dialling,
    said: &str,
    theme: &Theme,
    background: ratatui::style::Color,
) {
    let style = Style::new().bg(background);
    let ink = |goes: bool| match goes {
        true => style.fg(theme.foreground),
        false => style.fg(theme.gutter),
    };
    let (dial, now) = (dialling.dial, dialling.kept());
    put(
        cells,
        at.x.saturating_sub(DIAL_OPENS),
        at.y,
        '\u{25c2}',
        ink(now > dial.least),
    );
    let said = truncate_from_right(said, usize::from(at.width.saturating_sub(DIAL_OPENS)));
    let words = match dialling.held && !said.is_empty() {
        true => style.fg(theme.foreground).bg(theme.selection_background),
        false => style.fg(theme.foreground),
    };
    let after = write(cells, at.x, at.y, &said, words);
    put(
        cells,
        arrow_at(at.x, after, at.width),
        at.y,
        '\u{25b8}',
        ink(now < dial.most),
    );
}

/// Writes a control: a switch, or the word a droplist is set to, in the
/// row of the control's column it is given.
fn draw_control(
    cells: &mut CellBuffer,
    at: Rect,
    kind: Kind,
    value: &Value,
    theme: &Theme,
    background: ratatui::style::Color,
    usable: bool,
) {
    let (x, y, width) = (at.x, at.y, at.width);
    let style = Style::new().bg(background);
    // A control the reader cannot move is drawn in the dim ink, value and
    // all: what it is set to is still worth seeing -- it is what this project
    // has decided -- and what they cannot do about it is said the way
    // everything unusable here says it.
    let ink = if usable {
        theme.foreground
    } else {
        theme.gutter
    };
    match (kind, value) {
        // A tick, drawn by the one thing that draws ticks: the palette's
        // switches have them, a card has them, and a note has one in front
        // of it -- a reader who has learnt this shape in one of those should
        // not have to learn a second one here.
        (Kind::Switch, Value::Switch(on)) => {
            crate::ticked(cells, x, y, *on, style.fg(ink));
        }
        (Kind::Count(_), Value::Count(count)) => {
            let after = write(cells, x, y, &count.to_string(), style.fg(ink));
            put(
                cells,
                arrow_at(x, after, width),
                y,
                '\u{25b8}',
                style.fg(theme.gutter),
            );
        }
        (Kind::Names, Value::Names(names)) => {
            // Joined the way the file writes them, which is the way a
            // reader would say them out loud: the order is the answer, so
            // it is drawn in order and nothing is sorted.
            let said = match names.is_empty() {
                // Not "none": what happens with an empty list is that the
                // machine's own face is used, and a row that said
                // "nothing" would be a row saying no text is drawn.
                true => obelus_i18n::settings_page::system_font().to_string(),
                false => names.join(", "),
            };
            let after = write(
                cells,
                x,
                y,
                &truncate_from_right(&said, usize::from(width)),
                style.fg(ink),
            );
            put(
                cells,
                arrow_at(x, after, width),
                y,
                '\u{25b8}',
                style.fg(theme.gutter),
            );
        }
        (Kind::Choice(_) | Kind::Count(_), Value::Choice(word)) => {
            let after = write(
                cells,
                x,
                y,
                &truncate_from_right(word, usize::from(width)),
                style.fg(ink),
            );
            // Pointing right, at the value: the list it opens is the
            // ordinary compact one and comes up wherever that comes up, so
            // an arrow pointing down would be pointing at whatever happens
            // to be under this row.
            put(
                cells,
                arrow_at(x, after, width),
                y,
                '\u{25b8}',
                style.fg(theme.gutter),
            );
        }
        (kind, value) => {
            tracing::debug!(?kind, ?value, "a control with nothing to draw");
        }
    }
}

#[cfg(test)]
mod tests {
    use obelus_component::window::Window;
    use ratatui::layout::Rect;

    use super::{Aside, Heading, Row, placed, rows_above};

    /// One entry: a name, a description of `about` rows, and a heading
    /// where it opens a group.
    fn a_setting(label: &str, about: usize, opens: Option<Heading>) -> Row {
        Row {
            opens,
            label: label.to_string(),
            matched: None,
            detail: None,
            aside: Aside::Nothing,
            body: vec!["what it does".to_string(); about],
            warning: Vec::new(),
            entry: true,
            scope: None,
            pinned: None,
        }
    }

    /// Where a page settled by height has got to is how many rows are
    /// above the entry, not which entry it is.
    ///
    /// Two walks that have to agree. The rows are laid out by height --
    /// an entry is its heading, its name, what it does and a blank -- and
    /// what the page says about where it has got to is read as a number
    /// of *screen rows*: a front end subtracts one frame's from the next
    /// and slides the band by the difference.
    ///
    /// Deliberate break: answer `first` from `rows_above`, which is the
    /// entry the window is on and is what this said before. Both
    /// assertions go red. Stepping the focus one entry then slid the band
    /// one row while the cells moved four, and the gap was filled out of
    /// the page it scrolled off three rows out of place.
    #[test]
    fn a_page_settled_by_height_says_where_it_is_in_rows() {
        let group = Heading::Group(obelus_config::Group::Appearance);
        let rows = [
            a_setting("theme", 1, Some(group)),
            a_setting("fonts", 2, None),
            a_setting("animation", 1, None),
            a_setting("text size", 1, None),
        ];
        // Tall enough for all of them, so that what is drawn is the whole
        // page and every entry's row can be read off it.
        let region = Rect {
            x: 0,
            y: 3,
            width: 60,
            height: 30,
        };
        let mut window = Window::default();
        window.set_count(rows.len());

        // Each entry is drawn where the number says it is, heading and
        // all -- which is the whole of what the number means.
        for at in placed(region, &rows, &window) {
            let heading = usize::from(rows[at.at].opens.as_ref().map_or(0, Heading::rows));
            assert_eq!(
                usize::from(at.area.y - region.y),
                rows_above(&rows, at.at) + heading,
                "entry {}",
                at.at
            );
        }
        // And the number is not the entry, which is the mistake it is
        // here to stop: every entry on this page is three rows or more.
        assert_ne!(rows_above(&rows, 2), 2);
    }
}
