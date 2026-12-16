//! The prompt's list.
//!
//! Both layouts occupy whole rows, which is why nothing here has to deal with
//! a double-width glyph cut in half by a vertical edge: a partial-width
//! overlay would leave one cell of a pair showing the code underneath and the
//! other showing the list.

use obelus_component::picker::{
    Marking, Picker, PickerItem, PickerLayout, PickerValue,
    wrapped::{BAR_COLUMNS, BESIDE_GAP, Body, DETAIL_INDENT, WORDS_AT},
};
use obelus_git::FileStatus;
use obelus_text::text_width;
use obelus_theme::Theme;
use ratatui::{
    buffer::Buffer as CellBuffer,
    layout::Rect,
    style::{Color, Style},
    widgets::Widget,
};

use crate::{
    Hint, Marked, Matched, drop_from_left, drop_from_right, editor::SCROLLBAR_WIDTH, fill,
};

/// How many rows of the list a reader gets to walk.
///
/// Fixed rather than sized to the candidates: a boundary that moved as the
/// query narrowed the list would slide the preview up and down under a reader
/// who is looking at it.
///
/// Rows of the *list*, not of the region it is drawn in: a list with tabs
/// spends its first two rows on them, and a reader who asked for ten rows
/// meant ten rows to walk.
const LIST_ROWS: u16 = 10;

// The list lays its wrapped rows out around a bar it cannot see.
const _: () = assert!(BAR_COLUMNS == SCROLLBAR_WIDTH);

/// How wide the column in front of the icon is, where a row that has one
/// puts its mark.
///
/// The glyph and a blank after it, which is what the icon beside it gets.
/// Every mark Obelus draws is one cell; a wider one would push its own row
/// along rather than everybody's.
const MARKER_COLUMNS: u16 = 2;

/// Where the query matched a row's detail, counted from the detail's front.
///
/// A list that matches details matches its label, a space and the detail as
/// one text (`Picker::matches_details`), so what is past the space is the
/// detail's; a list that does not has nothing there, and this is empty.
fn in_the_detail(item: &PickerItem, matched: &[u32]) -> Vec<u32> {
    let from = u32::try_from(item.label.chars().count() + 1).unwrap_or(u32::MAX);
    matched
        .iter()
        .filter_map(|at| at.checked_sub(from))
        .collect()
}

/// How a detail's matches are marked: as a label's are, counted from the
/// detail's front (`in_the_detail`), with the first `skip` characters not
/// drawn.
const fn marked_in_detail<'a>(in_detail: &'a [u32], theme: &Theme, skip: usize) -> Marked<'a> {
    Marked {
        matched: Matched::Indices(in_detail),
        mark: theme.picker_match_background,
        syntax: None,
        skip,
        spelled: None,
    }
}

/// How tall the whole list is: its rows, and the tabs over them.
fn list_region_rows(picker: &Picker, width: u16) -> u16 {
    LIST_ROWS
        .saturating_add(picker.tab_rows())
        .saturating_add(picker.about_rows(width))
}

/// What this list's own keys do, and which of them do anything now: the
/// first tab of the palette opened over it.
///
/// Nothing about enter or escape where those mean what they mean in every
/// list, and nothing about the keys that walk the tabs -- the tab row draws
/// those itself, right where the tabs are.
///
/// A switch says which way it is set, so the palette can say it: there is
/// no row at the foot of a list saying it any more, and a switch a reader
/// has to press to find out what it was is the one thing a switch must
/// never ask of them. Those that are on are said on the row the query is
/// typed into as well (`status::switches`), because what they change is
/// what that query finds.
///
/// Every key the list has, whether or not it does anything on the row the
/// reader is on: one that does not is a dim row, which says the list has it.
#[must_use]
pub fn keys(picker: &Picker) -> Vec<Hint> {
    use crossterm::event::{KeyCode, KeyModifiers};
    if !picker.says_keys() {
        return Vec::new();
    }
    // The agent's background work: enter opens what a row has written, and
    // this stops it -- dim on a row it would do nothing to: work that has
    // ended, work the agent says cannot be stopped, an agent that turned
    // out to stop nothing.
    if picker.listing_tasks().is_some() {
        return vec![
            Hint::new(
                obelus_keymap::KeyChord::new(KeyCode::Char('s'), KeyModifiers::ALT),
                obelus_i18n::picker::stop(),
            )
            .about(obelus_i18n::picker::stop_about())
            .when(picker.stops_this_one())
            .said(true),
        ];
    }
    // The two enters, where a row both holds something and is somewhere to
    // go. Said although a list's enter is normally not news,
    // because here it is: this is the one list where enter does not take
    // the row. Neither is a switch -- what they do depends on the row the
    // reader is on -- so neither draws a setting.
    // Both said on the list's row, so both say what they do on the row the
    // reader is on and nothing where there is none: enter shuts a row that
    // is open, the way the counts' does.
    if picker.rows_open() {
        let enter = |modifiers| obelus_keymap::KeyChord::new(KeyCode::Enter, modifiers);
        let on = picker.selected_item();
        let (word, about) = match on.and_then(|item| item.opens) {
            Some(true) => (
                obelus_i18n::picker::collapse(),
                obelus_i18n::picker::collapse_about(),
            ),
            _ => (
                obelus_i18n::picker::expand(),
                obelus_i18n::picker::expand_about(),
            ),
        };
        return vec![
            Hint::new(enter(KeyModifiers::NONE), word)
                .about(about)
                .when(on.is_some())
                .said(true),
            Hint::new(enter(KeyModifiers::ALT), obelus_i18n::picker::go_there())
                .about(obelus_i18n::picker::go_there_about())
                .when(on.is_some())
                .said(true),
        ];
    }
    // The open documents, whose order is the tabs' and the reader's. The
    // chord and the word the notes move a row with. Greyed while a query is
    // typed: the rows are then in the order of how well they match, and
    // the row above is not the document before.
    if picker.rows_move() {
        let alt = |code| obelus_keymap::KeyChord::new(code, KeyModifiers::ALT);
        return vec![
            Hint::new(alt(KeyCode::Up), obelus_i18n::picker::move_it())
                .or(alt(KeyCode::Down))
                .about(obelus_i18n::picker::move_about())
                .when(picker.query().is_empty())
                .said(true),
        ];
    }
    // The worktrees in a window, for the reason the two enters above are
    // said: here enter is not taking the row into this window but going to
    // another one, which is news, and the enter that does take it is the
    // second one. Both say what they do on the row the reader is on.
    if picker.goes_in_place() {
        use obelus_component::picker::WorktreeEnter;
        let enter = |modifiers| obelus_keymap::KeyChord::new(KeyCode::Enter, modifiers);
        let does = picker.worktree_enter();
        let (word, about) = match does {
            Some(WorktreeEnter::Bring) => (
                obelus_i18n::picker::bring(),
                obelus_i18n::picker::bring_about(),
            ),
            Some(WorktreeEnter::Stay) => (
                obelus_i18n::picker::stay(),
                obelus_i18n::picker::stay_about(),
            ),
            Some(WorktreeEnter::Switch) => (
                obelus_i18n::picker::switch(),
                obelus_i18n::picker::switch_about(),
            ),
            Some(WorktreeEnter::Open) | None => (
                obelus_i18n::picker::new_window(),
                obelus_i18n::picker::new_window_about(),
            ),
        };
        return vec![
            Hint::new(enter(KeyModifiers::NONE), word)
                .about(about)
                .when(does.is_some())
                .said(true),
            Hint::new(enter(KeyModifiers::CONTROL), obelus_i18n::picker::switch())
                .about(obelus_i18n::picker::switch_about())
                .when(picker.switches_here())
                .said(true),
        ];
    }
    let alt = |letter| obelus_keymap::KeyChord::new(KeyCode::Char(letter), KeyModifiers::ALT);
    if picker.is_searching() {
        let how = picker.looks_how();
        let asked = how.unwrap_or_default();
        // Left out where the question does not arise: a tab whose rows a
        // server matched has no pattern to read, and that key is another
        // tab's.
        let here = how.is_some();
        return vec![
            Hint::new(alt('r'), obelus_i18n::picker::regex())
                .about(obelus_i18n::picker::regex_about())
                .set(asked.regex)
                .only_where(here),
            Hint::new(alt('w'), obelus_i18n::picker::word())
                .about(obelus_i18n::picker::word_about())
                .set(asked.word)
                .only_where(here),
            Hint::new(alt('c'), obelus_i18n::picker::case())
                .about(obelus_i18n::picker::case_about())
                .set(asked.sensitive)
                .only_where(here),
            // The other way round from the three above: this one is the
            // symbols tab's, and they are the two that read a text.
            Hint::new(alt('o'), obelus_i18n::picker::outside())
                .about(obelus_i18n::picker::outside_about())
                .set(picker.reaches_outside().unwrap_or(false))
                .only_where(picker.reaches_outside().is_some()),
            // The file list's two, because they are the same settings and
            // the project's tab walks the files they choose.
            Hint::new(alt('i'), obelus_i18n::picker::ignored_files())
                .about(obelus_i18n::picker::search_ignored_about())
                .set(picker.offers_ignored().unwrap_or(false))
                .only_where(picker.offers_ignored().is_some()),
            Hint::new(alt('.'), obelus_i18n::picker::hidden_files())
                .about(obelus_i18n::picker::search_hidden_about())
                .set(picker.offers_hidden().unwrap_or(false))
                .only_where(picker.offers_hidden().is_some()),
        ];
    }
    let offering = picker.offers_ignored();
    let showing = picker.offers_hidden();
    let on_a_path = picker
        .selected_item()
        .is_some_and(|item| item.value.place().is_some());
    vec![
        Hint::new(alt('i'), obelus_i18n::picker::ignored_files())
            .about(obelus_i18n::picker::offer_ignored_about())
            .set(offering.unwrap_or(false))
            .only_where(offering.is_some()),
        // Beside it and not folded into it: what a project said to ignore
        // and what a convention says not to show are two different things
        // kept out, and one switch for both would say one was set when the
        // other was.
        Hint::new(alt('.'), obelus_i18n::picker::hidden_files())
            .about(obelus_i18n::picker::offer_hidden_about())
            .set(showing.unwrap_or(false))
            .only_where(showing.is_some()),
        // Not a switch: what it does depends on the row the reader is on,
        // which is why it draws no setting.
        Hint::new(alt('n'), obelus_i18n::picker::rename())
            .about(obelus_i18n::picker::rename_about())
            .only_where(offering.is_some()),
        // About the row as well, and on the changed tab too: a file git
        // has an answer about is still somewhere a reader may want to
        // paste. Dim where the reader is on nothing, rather than gone,
        // because the list is still a list of files.
        Hint::new(alt('c'), obelus_i18n::picker::copy_path())
            .about(obelus_i18n::picker::copy_path_about())
            .when(on_a_path)
            .only_where(picker.is_listing()),
        Hint::new(alt('a'), obelus_i18n::picker::copy_full_path())
            .about(obelus_i18n::picker::copy_full_path_about())
            .when(on_a_path)
            .only_where(picker.is_listing()),
    ]
}

/// The fewest rows worth giving a preview.
///
/// A preview showing three lines has stopped being a preview and become a
/// strip of decoration above the prompt.
const LEAST_PREVIEW_ROWS: u16 = 4;

/// Where the preview goes, if there is room for one.
///
/// Below the list rather than beside it: a terminal is usually wider than one
/// column of paths needs and never taller than it could use, and splitting
/// left and right makes both halves narrow at once.
///
/// The list takes its ten rows and the preview takes the rest, so a taller
/// terminal buys more of the file rather than more file names — which is the
/// way round that matters, since the list is filtered by typing and the
/// preview is not.
///
/// Only for a list that said its rows name something to show. A palette of
/// commands has nothing.
#[must_use]
pub fn preview_region(picker: Option<&Picker>, editor: Rect) -> Option<Rect> {
    let picker = picker?;
    if !picker.shows_previews() {
        return None;
    }
    // And only where there is anywhere to put it. The arithmetic below is a
    // full-area list's: a compact one sits on the status bar with nothing
    // under it, so there is no room to divide.
    if picker.layout() != PickerLayout::FullArea {
        return None;
    }
    // The list, the rule between them, and enough left to be worth it.
    let rows = list_region_rows(picker, editor.width);
    if editor.height < rows + 1 + LEAST_PREVIEW_ROWS {
        return None;
    }
    Some(Rect {
        y: editor.y + rows + 1,
        height: editor.height - rows - 1,
        ..editor
    })
}

/// The room a compact list leaves the file it is drawn on.
///
/// The rule above it is the list's too: it is there to say the list and the
/// file are two things, and a row of rule is not a row of file.
#[must_use]
pub fn room_above(picker: &Picker, editor: Rect) -> Rect {
    let region = region(picker, editor);
    let height = region
        .y
        .saturating_sub(1)
        .saturating_sub(editor.y)
        .min(editor.height);
    Rect { height, ..editor }
}

/// Whether a compact list shows what its selection names in that room, and
/// how much of it there is to show in.
///
/// The room above the rows is the code's own room. A compact list is drawn
/// on the file precisely so the file stays readable, and for a row in *that*
/// file the file is the preview: the list scrolls it and the reader looks
/// straight at it. A row in another file has nothing to scroll and nowhere
/// to be shown -- and the answer is not to open it, which would be going
/// somewhere they have not chosen to go. It is to draw that file where this
/// one is.
///
/// Nothing comes or goes as the selection moves: the room above the list is
/// full either way, of one file or of another. Which is what makes this safe
/// to settle per row rather than per list, and what [`Picker::previews`] is
/// careful about where it refuses to.
#[must_use]
pub fn preview_over(picker: Option<&Picker>, above: Rect) -> Option<Rect> {
    let picker = picker?;
    if !picker.shows_previews() || picker.layout() == PickerLayout::FullArea {
        return None;
    }
    (above.height >= LEAST_PREVIEW_ROWS).then_some(above)
}

/// The list, above the prompt.
pub struct PickerView<'a> {
    picker: &'a Picker,
    theme: &'a Theme,
    /// How far the ticker has got, for a row whose mark turns.
    ///
    /// The drawing reads nothing else that changes with time, and it is
    /// here for one thing: a conversation an agent is working in says so
    /// from this list, because that is where a reader who is not looking at
    /// it would see it.
    phase: u32,
    /// Whether nothing is over it, which is whether it may mark the row the
    /// keys are on: only what is nearest the reader does -- see
    /// [`crate::in_front`].
    in_front: bool,
}

impl<'a> PickerView<'a> {
    /// Borrows what a view needs, which is the list and the colours to draw
    /// it in.
    ///
    /// One constructor, including for a list that is not the one taking keys
    /// -- the commands an agent takes, against the box a message is written
    /// in. It is drawn by the same code as every other list, because it is
    /// the same thing to a reader: rows, one of them chosen, what matched
    /// marked.
    #[must_use]
    pub const fn new(picker: &'a Picker, theme: &'a Theme, phase: u32, in_front: bool) -> Self {
        Self {
            picker,
            theme,
            phase,
            in_front,
        }
    }
}

/// Where the list goes within the editor region.
///
/// A compact list sits on the bottom edge and grows upwards only as far as it
/// has to, so the code above stays readable. A full-area list gives up its
/// bottom rows to the preview, and one row between them to the rule that says
/// they are different things.
///
/// A free function rather than a method on the view, because measuring is not
/// drawing: the key handler has to know how tall the list will be in order to
/// size a page, and it was reaching that fact by building a widget it never
/// rendered. Nothing here reads the theme, which is the other half of saying
/// the same thing.
#[must_use]
pub fn region(picker: &Picker, editor: Rect) -> Rect {
    let room = editor;
    match picker.layout() {
        PickerLayout::FullArea => match preview_region(Some(picker), editor) {
            Some(_) => Rect {
                height: list_region_rows(picker, room.width),
                ..room
            },
            None => room,
        },
        PickerLayout::Compact { .. } => {
            let wanted = picker.visible_rows(room.height, room.width);
            Rect {
                y: room.y + room.height - wanted,
                height: wanted,
                ..room
            }
        }
    }
}

/// The rows of the list, within the region it is drawn in.
///
/// A list with tabs keeps its first two rows for them -- the tabs and the rule
/// under them -- and one that says what it is about keeps the rows that takes,
/// so what a reader walks is what is left. One function, shared with the
/// drawing and with everything that has to know how many rows are on screen: a
/// window settled on a height the rows do not have scrolls before the last row
/// it drew, and a page steps further than the reader can see.
#[must_use]
pub fn rows_region(picker: &Picker, region: Rect) -> Rect {
    let above = picker
        .tab_rows()
        .saturating_add(picker.about_rows(region.width));
    Rect {
        y: region.y + above,
        height: region.height.saturating_sub(above),
        ..region
    }
}

/// The row the tabs are drawn on, where the list has any.
///
/// Below whatever the list says about itself, which is the same offset the
/// drawing takes.
#[must_use]
pub fn tab_row(picker: &Picker, region: Rect) -> Option<Rect> {
    (picker.tab_rows() > 0).then(|| Rect {
        y: region.y + picker.about_rows(region.width),
        height: 1,
        ..region
    })
}

/// Which row of the list a point on screen is on, and whether it is on
/// that row's arrow.
///
/// The way back out of the arithmetic the drawing goes in by: the rows
/// start below the tabs and whatever the list says about itself, the
/// window decides which of them is first, and a row's own columns begin
/// one in and two more for every level of depth. Each of those numbers is
/// read here from the same place the drawing takes it, because a pointer
/// that landed on a different row than the one it looks like it landed on
/// is worse than a pointer that does nothing.
///
/// `None` for a point outside the rows, or past the last of them.
#[must_use]
pub fn row_at(picker: &Picker, region: Rect, x: u16, y: u16) -> Option<(usize, bool)> {
    let list = rows_region(picker, region);
    if y < list.y || y >= list.bottom() || x < list.x || x >= list.right() {
        return None;
    }
    // The bar takes the last column, and a row never draws under it.
    let rows = list.width.saturating_sub(SCROLLBAR_WIDTH);
    if x >= list.x.saturating_add(rows) {
        return None;
    }
    if picker.is_wrapping() {
        // Only on a row's words: a heading and the blank rows between are
        // nothing to press, the way they are nothing to stand on.
        let heights = picker.heights(list.width);
        let mut top = list.y;
        for at in picker.window().visible_by_height(&heights, list.height) {
            let (_, above, body) = picker.wrapped_row(at, list.width)?;
            let start = top.saturating_add(above.rows());
            top = start.saturating_add(body.rows());
            if y >= start && y < top {
                return Some((at, false));
            }
        }
        return None;
    }
    let first = picker.first_visible(list.height);
    let at = first + usize::from(y - list.y);
    let item = picker.matches().nth(at)?;
    // The row's own columns, in the order the drawing spends them: one to
    // stand clear of the edge, two for every level in, and then the arrow.
    let indent = 1u16.saturating_add(item.depth.saturating_mul(2).min(rows / 3));
    let on_the_arrow = item.opens.is_some()
        && x >= list.x.saturating_add(indent)
        && x < list.x.saturating_add(indent).saturating_add(MARKER_COLUMNS);
    Some((at, on_the_arrow))
}

/// How many rows of the list a reader will actually see, given the room.
///
/// The two above composed, which is the only question anybody outside this
/// module asks: the window follows the selection when it knows how many rows
/// are on screen, the matched characters are worked out for those rows, and a
/// page moves by that many. Named once so that three callers cannot each get
/// the composition slightly wrong.
#[must_use]
pub fn rows_drawn(picker: &Picker, room: Rect) -> u16 {
    rows_region(picker, region(picker, room)).height
}

impl Widget for PickerView<'_> {
    fn render(self, area: Rect, cells: &mut CellBuffer) {
        if area.height == 0 || area.width == 0 {
            return;
        }

        // The whole region first. A list with fewer rows than the region
        // would otherwise leave the code showing underneath, which reads as a
        // half-drawn screen rather than as a short list.
        fill(
            cells,
            area,
            Style::new()
                .fg(self.theme.foreground)
                .bg(self.theme.background),
        );

        // What the list is about, above everything: a question the reader
        // did not start needs its words before its answers, and a rule
        // under them is what makes the answers read as answers rather than
        // as more of the sentence.
        let about_rows = self.picker.about_rows(area.width);
        if let Some(about) = self.picker.what_about()
            && about_rows > 0
        {
            let words = obelus_text::wrapped(about, area.width.saturating_sub(2));
            for (row, words) in words.iter().enumerate().take(usize::from(about_rows) - 1) {
                let Ok(row) = u16::try_from(row) else { break };
                crate::write(
                    cells,
                    area.x + 1,
                    area.y + row,
                    words,
                    Style::new()
                        .fg(self.theme.foreground)
                        .bg(self.theme.background),
                );
            }
            crate::rule(
                cells,
                Rect {
                    y: area.y + about_rows - 1,
                    height: 1,
                    ..area
                },
                self.theme,
            );
        }

        // The tabs next, with their own rule under them, and the list below
        // whatever they took. The rule is why a tab row reads as a heading
        // over the list rather than as its first row.
        let list = rows_region(self.picker, area);
        let tabs = self.picker.tab_rows();
        if tabs > 0 {
            let under = Rect {
                y: area.y + about_rows,
                height: area.height.saturating_sub(about_rows),
                ..area
            };
            crate::tabs(
                cells,
                under,
                self.picker.tabs(),
                self.picker.tab(),
                self.theme,
                self.in_front,
            );
            crate::rule(
                cells,
                Rect {
                    y: under.y + 1,
                    height: 1,
                    ..area
                },
                self.theme,
            );
        }

        // Nothing to list. A region of background says only that a key did
        // something and nothing came of it; the reason is the whole content
        // of that region. Below the tabs rather than instead of them: an
        // empty tab is the one place a reader most needs to see the others.
        if let Some(reason) = self.picker.nothing_to_show() {
            match self.picker.is_filling() {
                Some(_) => crate::nothing_yet(cells, list, reason, self.phase, self.theme),
                None => crate::nothing(cells, list, reason, self.theme),
            }
            return;
        }
        if self.picker.is_wrapping() {
            self.wrapped(cells, list);
            return;
        }

        // The same bar the editor has, for the same reason: a window over
        // something longer than itself should say how much longer. The rows
        // give up its column, so a row never draws under it.
        let first = self.picker.first_visible(list.height);
        let rows = Rect {
            width: list.width.saturating_sub(SCROLLBAR_WIDTH),
            ..list
        };
        // Only when the matches do not fit, which is the window's own
        // answer -- the same one every other list asks it for.
        let matched = self.picker.match_count();
        let scrollable = self.picker.window().scrollable(list.height);
        let bar = scrollable
            .then(|| crate::scrollbar(cells, list, first, matched, self.theme))
            .flatten();

        // Where this list has got to, for a front end that can draw it
        // arriving rather than simply being there -- and the bar beside
        // it, which moves its own share of the same distance. The bar is
        // the one the drawing above just made, rather than a second one
        // worked out from the same numbers.
        if let Ok(top) = i64::try_from(first) {
            crate::shapes::scrolled(rows, top, bar);
        }

        // No row is the reader's in a list that is only read, so none is
        // marked as theirs -- nor in one something else is over.
        let selected =
            (self.in_front && !self.picker.is_only_read()).then(|| self.picker.selected());
        for (row, (index, item)) in self
            .picker
            .matches()
            .enumerate()
            .skip(first)
            .take(usize::from(list.height))
            .enumerate()
        {
            let Ok(row) = u16::try_from(row) else { break };
            self.row(
                cells,
                rows,
                rows.y + row,
                item,
                Some(index) == selected,
                self.picker.indices_at(index),
            );
        }
    }
}

impl PickerView<'_> {
    /// The rows of a list whose rows wrap, and the headings over their runs.
    ///
    /// Laid out by the list itself -- see `obelus_component::picker::wrapped`
    /// -- because how tall a row is has to be the same answer here, where
    /// the list's height is worked out and where its window settles. What is
    /// left here is where each piece goes and what colour it is.
    fn wrapped(&self, cells: &mut CellBuffer, list: Rect) {
        let rows = Rect {
            width: list.width.saturating_sub(SCROLLBAR_WIDTH),
            ..list
        };
        let heights = self.picker.heights(list.width);
        let shown = self
            .picker
            .window()
            .visible_by_height(&heights, list.height);
        // In screen rows rather than in items, both of them: the bar says how
        // much of the *list* is above, and a front end that slides the band
        // is told how many rows it moved.
        let total: usize = heights.iter().copied().map(usize::from).sum();
        let above: usize = heights[..shown.start]
            .iter()
            .copied()
            .map(usize::from)
            .sum();
        let bar = (total > usize::from(list.height))
            .then(|| {
                let bar = crate::scrollbar(cells, list, above, total, self.theme);
                // A row of the bar is a row of the screen, and what the
                // window is moved by is a whole item.
                crate::bars::in_items(bar, &heights);
                bar
            })
            .flatten();
        if let Ok(top) = i64::try_from(above) {
            crate::shapes::scrolled(rows, top, bar);
        }

        let columns = self.picker.columns(list.width);
        // The words stop where the trailing column's gap begins, which is
        // what the rows were wrapped to: clipped there, a row that came out
        // a cell wider than it was measured could not run into the time.
        let words = Rect {
            width: WORDS_AT.saturating_add(columns.label).min(rows.width),
            ..rows
        };
        let mut y = rows.y;
        for at in shown {
            let Some((item, above, body)) = self.picker.wrapped_row(at, list.width) else {
                break;
            };
            if !above.first {
                y = y.saturating_add(1);
            }
            if above.headed
                && let Some(heading) = &item.section
            {
                if y < rows.bottom() {
                    crate::heading(
                        cells,
                        Rect {
                            y,
                            height: 1,
                            ..rows
                        },
                        heading,
                        self.theme,
                    );
                }
                y = y.saturating_add(2);
            }
            let height = body.rows();
            self.wrapped_body(
                cells,
                Rect {
                    y,
                    height: height.min(rows.bottom().saturating_sub(y)),
                    ..rows
                },
                words,
                item,
                &body,
                at,
            );
            y = y.saturating_add(height);
        }
    }

    /// One wrapped row's words: its mark, its label, its detail under it or
    /// beside it, and its trailing words on its first row.
    fn wrapped_body(
        &self,
        cells: &mut CellBuffer,
        area: Rect,
        words: Rect,
        item: &PickerItem,
        body: &Body,
        place: usize,
    ) {
        if area.height == 0 {
            return;
        }
        let matched = self.picker.indices_at(place);
        let background =
            match self.in_front && place == self.picker.selected() && !self.picker.is_only_read() {
                true => self.theme.selected_row_background,
                false => self.theme.background,
            };
        // Dim where it cannot be chosen, and the whole of it: a dim row with
        // a bright name in it reads as available.
        let style = match item.enabled {
            true => Style::new().fg(self.theme.foreground).bg(background),
            false => Style::new().fg(self.theme.gutter).bg(background),
        };
        let dim = style.fg(self.theme.gutter);
        // Every row of it, so the selection is one block and not a stripe
        // with the rest of the row hanging off it.
        fill(cells, area, style);
        let words = Rect {
            y: area.y,
            height: area.height,
            ..words
        };

        if let Some((marking, marker)) = item.marker.as_ref() {
            let colour = match marking {
                Marking::Unwritten | Marking::Waiting => self.theme.status_stale,
                Marking::Aside | Marking::Working => self.theme.gutter,
            };
            let marker = match marker.is_empty() {
                true => crate::spinning(self.phase).to_string(),
                false => marker.clone(),
            };
            at(
                cells,
                area,
                1,
                area.y,
                &marker,
                style.fg(colour),
                &Marked::plain(),
            );
        }

        let mut y = area.y;
        let mut label_end = WORDS_AT;
        let last = body.label.len().saturating_sub(1);
        for (row, range) in body.label.iter().enumerate() {
            if y >= area.bottom() {
                return;
            }
            // The whole label up to where this row stops, with what came
            // before it skipped: the matched positions count from the front
            // of the label, and this is how they still land where they
            // belong.
            let end = at(
                cells,
                words,
                WORDS_AT,
                y,
                &item.label[..range.end],
                style,
                &Marked {
                    matched: Matched::Indices(matched),
                    mark: self.theme.picker_match_background,
                    syntax: None,
                    skip: item.label[..range.start].chars().count(),
                    spelled: None,
                },
            );
            if row == 0 {
                label_end = end;
            }
            if row == last && body.label_cut {
                at(cells, words, end, y, "\u{2026}", style, &Marked::plain());
            }
            y += 1;
        }

        let in_detail = in_the_detail(item, matched);
        if body.beside
            && let Some(detail) = item.detail.as_deref()
        {
            at(
                cells,
                words,
                label_end.saturating_add(BESIDE_GAP),
                area.y,
                detail,
                dim,
                &marked_in_detail(&in_detail, self.theme, 0),
            );
        } else if let Some(detail) = item.detail.as_deref() {
            let last = body.detail.len().saturating_sub(1);
            for (row, range) in body.detail.iter().enumerate() {
                if y >= area.bottom() {
                    break;
                }
                if row == 0
                    && let Some(mark) = self.picker.detail_mark()
                {
                    at(
                        cells,
                        words,
                        WORDS_AT,
                        y,
                        &mark.to_string(),
                        dim,
                        &Marked::plain(),
                    );
                }
                // Up to where this row stops with what came before skipped,
                // as the label's rows are, so a match lands where it is.
                let end = at(
                    cells,
                    words,
                    WORDS_AT + DETAIL_INDENT,
                    y,
                    &detail[..range.end],
                    dim,
                    &marked_in_detail(
                        &in_detail,
                        self.theme,
                        detail[..range.start].chars().count(),
                    ),
                );
                if row == last && body.detail_cut {
                    at(cells, words, end, y, "\u{2026}", dim, &Marked::plain());
                }
                y += 1;
            }
        }

        // On the first row, against the right-hand edge, where the column
        // of them is read straight down.
        if let Some(trailing) = item.trailing.as_deref() {
            let width = u16::try_from(text_width(trailing)).unwrap_or(u16::MAX);
            if let Some(offset) = area.width.checked_sub(width.saturating_add(1))
                && offset >= words.width
            {
                at(cells, area, offset, area.y, trailing, dim, &Marked::plain());
                capped_if_keys(
                    item,
                    area.x + offset,
                    area.y,
                    trailing,
                    background,
                    self.theme,
                );
            }
        }
    }

    /// One row: its background, then its icon, label, detail and key.
    fn row(
        &self,
        cells: &mut CellBuffer,
        area: Rect,
        y: u16,
        item: &PickerItem,
        chosen: bool,
        matched: &[u32],
    ) {
        let background = if chosen {
            self.theme.selected_row_background
        } else {
            self.theme.background
        };
        // A row that cannot be chosen is drawn in the colour the gutter uses
        // -- present, and plainly not for now. Its own colours are dropped
        // with it: a dim row with a bright name in it reads as available.
        let style = if item.enabled {
            Style::new().fg(self.theme.foreground).bg(background)
        } else {
            Style::new().fg(self.theme.gutter).bg(background)
        };
        // A row that names a thing is coloured by what it names, in the same
        // colours the code itself uses: an outline of a file is a list of
        // its own words, and reading it should feel like reading the file.
        // The matched characters still win over this -- why a row is in the
        // list beats what the row is.
        let label_style = match (item.status, item.kind) {
            // Nothing wins over a row that cannot be chosen: a dim row with
            // a bright name in it reads as available, which is the one
            // thing the dim is there to deny. Nothing in Obelus currently
            // makes a row that is both disabled and carries a status, so
            // there is no test under this -- it is here because the rule
            // written above it was not true.
            _ if !item.enabled => style,
            // What git says wins over what the syntax layer says: a list of
            // a project's files is mostly files nobody has touched, and the
            // few that have been are what a reader is looking for.
            (Some(FileStatus::Changed), _) => style.fg(self.theme.change_modified),
            (Some(FileStatus::New), _) => style.fg(self.theme.change_added),
            // The colour a deleted line wears in the margin, and struck
            // through: the name is of something that is not there, and a
            // list where that is the only difference is a list a reader
            // has to look twice at. A terminal that has not got the
            // attribute ignores it and the colour still says it.
            (Some(FileStatus::Gone), _) => style
                .fg(self.theme.change_removed)
                .add_modifier(ratatui::style::Modifier::CROSSED_OUT),
            // Dim, because the project said it does not keep this one: it is
            // in the list only because the reader asked for the ignored
            // ones too, and a build artefact in the same ink as the source
            // beside it is a list that has stopped saying which is which.
            (Some(FileStatus::Ignored), _) => style.fg(self.theme.gutter),
            // The kind's colour and not its slant: a problem says its
            // severity through this too, and a hint's borrows the comment's
            // -- which would slant a row that is not a comment.
            (None, Some(kind)) => style.fg(self.theme.syntax.colour(kind)),
            (None, None) => style,
        };
        fill(
            cells,
            Rect {
                y,
                height: 1,
                ..area
            },
            style,
        );

        // Two columns a level, which is enough to see and cheap enough to
        // spend: an outline of deeply nested code otherwise pushes the names
        // off the row it is meant to be showing.
        let mut column = 1u16.saturating_add(item.depth.saturating_mul(2).min(area.width / 3));
        // Before the icon, because it is not part of the name: it says
        // something about the row rather than about the thing it names.
        //
        // In whichever colour that is. A mark for work that is not on disk
        // gets the one the status row marks the same fact in, and is not
        // dimmed: it is the one thing in a list of files a reader must not
        // miss, and the gutter's grey -- which is the colour of a line
        // number, chosen to recede -- made it something to notice only once
        // it was pointed out. The rest do want to recede, and get it: a
        // fold arrow is the arrow the gutter and the transcript draw, and a
        // reader who learnt the mark there has to find it here.
        // A row that opens wears the arrow, in the colour a mark beside a
        // name wears. Drawn from what the row *says* about itself rather
        // than from a marker that happens to hold an arrow: the same field
        // the keys and the pointer ask, so the mark and what pressing it
        // does cannot come apart.
        let arrow = item
            .opens
            .map(|open| (self.theme.gutter, format!("{} ", crate::opens(open))));
        if let Some((marking, marker)) = item.marker.as_ref() {
            let colour = match marking {
                Marking::Unwritten => self.theme.status_stale,
                Marking::Aside => self.theme.gutter,
                // An agent at work in a conversation nobody is looking at,
                // and one waiting on an answer: the second is the reader's
                // to do something about, so it is the one that stands out.
                Marking::Working => self.theme.gutter,
                Marking::Waiting => self.theme.status_stale,
            };
            // A mark with nothing in it is one that turns: the frame comes
            // from the ticker rather than from the row, because what it is
            // saying is that time is passing somewhere else.
            let marker = match marker.is_empty() {
                true => crate::spinning(self.phase).to_string(),
                false => marker.clone(),
            };
            // With a blank column after it, the way the icon has one: two
            // glyphs touching read as one glyph nobody has seen before.
            let marker = format!("{marker} ");
            column = at(
                cells,
                area,
                column,
                y,
                &marker,
                style.fg(colour),
                &Marked::plain(),
            );
        } else if let Some((colour, arrow)) = arrow {
            column = at(
                cells,
                area,
                column,
                y,
                &arrow,
                style.fg(colour),
                &Marked::plain(),
            );
        } else if self.picker.marked() {
            // The column is kept on the rows that have nothing to put in
            // it, so that the icons and the names of a list line up. A name
            // that sat two columns right of its neighbours because that
            // file is unwritten says the same thing twice, and says it in a
            // way that makes the list harder to read down.
            column = column.saturating_add(MARKER_COLUMNS);
        }
        if let Some(icon) = item.icon {
            let mut glyph = String::new();
            glyph.push(icon);
            // In the label's own colour, because the glyph is part of the
            // name: a file git says has changed is a changed file picture
            // and all, and an icon left in the plain foreground reads as a
            // second thing on the row with a colour of its own.
            column = at(
                cells,
                area,
                column,
                y,
                &glyph,
                label_style,
                &Marked::plain(),
            );
            // One blank column after it, always. The terminal allocates one
            // cell for a private-use codepoint, and the icons in a Nerd
            // Font's non-`Mono` variant are drawn two cells wide, so the
            // glyph bleeds to the right. This is what it bleeds into.
            column = column.saturating_add(1);
        }

        // What the right-aligned text needs, plus a gap, comes out of
        // everything else's room first -- but never more than half the row.
        // It used to be the one part that never got cut, which was right
        // while it held a key hint or a line number; a search row's trailing
        // is a path, and a path longer than the row left the label with no
        // columns at all: a list of icons with nothing beside them.
        let trailing = item.trailing.as_deref().unwrap_or_default();
        // Right of everything, including the trailing: a number is read down
        // a column, and a column with a ragged right edge is a column a
        // reader has to find the end of on every row.
        let counted = item
            .changed
            .map(|(added, removed)| (format!("+{added}"), format!("\u{2212}{removed}")));
        let counted_columns = counted.as_ref().map_or(0, |(up, down)| {
            u16::try_from(text_width(up) + text_width(down) + 2).unwrap_or(u16::MAX)
        });
        let wanted = if trailing.is_empty() {
            counted_columns
        } else {
            u16::try_from(text_width(trailing) + 2)
                .unwrap_or(u16::MAX)
                .saturating_add(counted_columns)
        };
        let reserved = wanted.min(area.width / 2);
        let limit = area.width.saturating_sub(1).saturating_sub(reserved);
        let inner = Rect {
            width: limit,
            ..area
        };

        // A path too long for the row loses its head, not its tail: the file
        // name is the part being looked for, and the directories above it
        // are the part already known. A sentence is the other way round and
        // loses its end, where the words it can spare are.
        //
        // Either way the cut is marked. It used to be that a sentence simply
        // ran out of row, which a reader cannot tell from a sentence that
        // ends there: a commit subject stopping mid-word reads as a subject
        // whose author stopped mid-word.
        //
        // A version's room is taken first, as the trailing's is: a path cut
        // short still says which commit it is, where one run long would
        // have run over the only word telling it from the file on disk.
        let version = item.version.as_deref().unwrap_or_default();
        let versioned = match version.is_empty() {
            true => 0,
            false => text_width(version) + 2,
        };
        let room = usize::from(limit.saturating_sub(column)).saturating_sub(versioned);
        let label_at = column;
        let total = item.label.chars().count();
        let (dropped, elided) = match item.prose {
            true => (0, drop_from_right(&item.label, room)),
            false => (drop_from_left(&item.label, room), 0),
        };
        if dropped >= total || elided >= total {
            // Not even room for the ellipsis.
            return;
        }
        if dropped > 0 {
            column = at(cells, inner, column, y, "\u{2026}", style, &Marked::plain());
        }
        // Cut before it is written rather than left to run off the edge, so
        // there is a column for the mark. The characters kept are the ones
        // the label started with, so the matched indices and the syntax runs
        // -- which count from the front -- still land where they belong.
        let shown = match elided {
            0 => item.label.as_str(),
            _ => {
                let end = item
                    .label
                    .char_indices()
                    .nth(total - elided)
                    .map_or(item.label.len(), |(index, _)| index);
                &item.label[..end]
            }
        };
        column = at(
            cells,
            inner,
            column,
            y,
            shown,
            label_style,
            &Marked {
                matched: Matched::Indices(matched),
                mark: self.theme.picker_match_background,
                syntax: item
                    .colours
                    .as_deref()
                    .filter(|runs| !runs.is_empty())
                    .map(|runs| (runs, self.theme)),
                skip: dropped,
                spelled: None,
            },
        );
        // In the row's own style and not the label's: the mark says the row
        // ran out of room, which is a fact about the row and not part of
        // what it says. The same reason the one in front of a path is.
        if elided > 0 {
            column = at(cells, inner, column, y, "\u{2026}", style, &Marked::plain());
        }
        // Beside the name and in the colour the status row writes it in,
        // after the same path: what is on screen is not simply the file at
        // this path, which is the one thing a reader must not walk past.
        if !version.is_empty() {
            let start = column.saturating_add(2);
            if start < limit {
                column = at(
                    cells,
                    inner,
                    start,
                    y,
                    version,
                    style.fg(self.theme.status_stale),
                    &Marked::plain(),
                );
            }
        }

        let dim = style.fg(self.theme.gutter);
        if let Some(detail) = &item.detail {
            // In the list's one column where it asked for one, and never over
            // the label: a label cut short still ends before it. Only drawn
            // when its start still lies inside `inner`: `write_marked` returns
            // its starting column untouched when clipped out, which would
            // push `column` past `limit` and suppress the count beside it.
            let from = self.picker.detail_column().map_or(column, |widest| {
                column.max(label_at.saturating_add(u16::try_from(widest).unwrap_or(u16::MAX)))
            });
            let start = from.saturating_add(2);
            if start < limit {
                let in_detail = in_the_detail(item, matched);
                column = at(
                    cells,
                    inner,
                    start,
                    y,
                    detail,
                    dim,
                    &marked_in_detail(&in_detail, self.theme, 0),
                );
            }
        }

        if !trailing.is_empty() {
            // Cut from the left, like a label: the end of a path is the file
            // name and the line, which is the part that says where to go.
            let room = usize::from(reserved.saturating_sub(2));
            let dropped = drop_from_left(trailing, room);
            let shown = trailing.chars().count().saturating_sub(dropped);
            if shown > 0
                && let Ok(offset) = u16::try_from(
                    usize::from(area.width.saturating_sub(counted_columns))
                        .saturating_sub(text_width(trailing) + 1),
                )
                .map(|offset| offset.max(area.width.saturating_sub(reserved).saturating_add(1)))
                && offset >= column
            {
                if dropped > 0 {
                    at(cells, area, offset, y, "\u{2026}", dim, &Marked::plain());
                    at(
                        cells,
                        area,
                        offset + 1,
                        y,
                        trailing,
                        dim,
                        &Marked {
                            skip: dropped + 1,
                            ..Marked::plain()
                        },
                    );
                } else {
                    at(cells, area, offset, y, trailing, dim, &Marked::plain());
                    // Only whole: a run cut from the left has lost the start
                    // of a key, and a cap round half a key says it is a key.
                    capped_if_keys(
                        item,
                        area.x + offset,
                        y,
                        trailing,
                        style.bg.unwrap_or(self.theme.background),
                        self.theme,
                    );
                }
            }
        }

        // Last, at the row's right-hand edge, in the colours the margin marks
        // the same two facts in. Never cut: its width came out of the label's
        // before the label was, and a number missing a digit is worse than no
        // number -- so a row with no room for it keeps its name instead.
        if let Some((up, down)) = counted {
            let width = u16::try_from(text_width(&up) + text_width(&down) + 1).unwrap_or(u16::MAX);
            if let Some(offset) = area.width.checked_sub(width + 1)
                && offset >= column
            {
                let after = at(
                    cells,
                    area,
                    offset,
                    y,
                    &up,
                    style.fg(self.theme.change_added),
                    &Marked::plain(),
                );
                at(
                    cells,
                    area,
                    after.saturating_add(1),
                    y,
                    &down,
                    style.fg(self.theme.change_removed),
                    &Marked::plain(),
                );
            }
        }
    }
}

/// Says a cap round each key at the end of a row whose end is keys: a
/// command's, and one of the keys of the view the palette is open over.
///
/// Asked of the row's value rather than of the words, because a row's end
/// is a path or a line number as often as a key, and it is what the row
/// *is* that says which.
fn capped_if_keys(item: &PickerItem, x: u16, y: u16, trailing: &str, ground: Color, theme: &Theme) {
    if matches!(item.value, PickerValue::Key(_) | PickerValue::Command(_)) {
        crate::cap_the_keys_in(x, y, trailing, ground, theme);
    }
}

/// The shared row writer, for a column counted from the row's own left
/// edge rather than from the screen's.
///
/// Every list in Obelus draws its characters through
/// [`crate::write_marked`] -- what marks a match, what colours a line of
/// code, what a truncated head skips. A picker's rows are laid out relative
/// to the row, so this is the one line of arithmetic between the two.
fn at(
    cells: &mut CellBuffer,
    area: Rect,
    column: u16,
    y: u16,
    contents: &str,
    style: Style,
    marked: &Marked<'_>,
) -> u16 {
    crate::write_marked(cells, area, area.x + column, y, contents, style, marked)
        .saturating_sub(area.x)
}
