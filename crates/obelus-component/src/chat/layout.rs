//! The transcript laid out into rows at a width, and what a row is made of.
//!
//! Here rather than in whoever draws it, because the keys, the caret, a
//! hold and the drawing all walk the same rows: see [`Chat::rows`].

use super::*;

/// Whether what this voice says arrives as the protocol's own text
/// content, which is the thing it asks clients to read as markdown.
///
/// The agent's answer and its thinking do. The reader's own message does
/// not -- Obelus has it as they typed it, and reflowing somebody's words
/// back at them is Obelus deciding what they meant. Nor do the rows Obelus
/// makes up itself: a note, a state, a step of a plan, a run's heading.
///
/// Nor a tool call, which is not one voice: what it carries is the
/// agent's text content and is read as markdown where the row is built,
/// and its title is a line the protocol calls human-readable rather than
/// markdown. Both are decided there, where which of the two is in hand is
/// known.
const fn reads_as_markdown(speaker: Speaker) -> bool {
    matches!(speaker, Speaker::Agent | Speaker::Thought)
}

use crate::page::row_held;

/// One run of a row, in the colour the words themselves have nothing to
/// say about.
#[must_use]
fn plain(text: String) -> Vec<Span> {
    vec![Span::new(text, Ink::Plain)]
}

/// A thing said, laid out for a width, as the runs of each row.
///
/// Markdown where the protocol says the text is markdown, and plain
/// wrapping everywhere else. What an agent said, what it was thinking and
/// what a tool call carries all arrive as `ContentBlock::Text`, which is
/// the one the protocol writes "Clients SHOULD render this text as
/// Markdown" about. A tool call's *title* is not one of those, nor are the
/// lines of a change, nor the reader's own message -- Obelus has that as
/// they typed it and has no business reflowing it -- nor anything Obelus
/// says in its own voice.
///
/// The wrapping is markdown's own, because that is where the difficulty
/// lives: a fenced block does not wrap like a paragraph and a bullet's
/// second line is indented under its first.
///
/// Each row comes with the links on it: the ones markdown wrote as links,
/// and the addresses written out in the words.
///
/// `turned` is which `<details>` in it the reader has turned from how they
/// start, for a text the reader can turn them in; where it is `None` every
/// one is open, because there is nothing to open it by.
fn laid_out(text: &str, width: u16, markdown: bool, turned: Option<&[usize]>) -> Vec<Laid> {
    let written = addresses(text);
    if !markdown {
        return obelus_text::wrapped_from(text, width)
            .into_iter()
            .map(|(said, from)| {
                let spans = vec![Span::from_source(said, Ink::Plain, from)];
                let links = links_on(&spans, &written);
                (spans, None, links, None)
            })
            .collect();
    }
    let rows = match turned {
        Some(turned) => obelus_markdown::render_folding(text, width, &|at, asked_open| {
            asked_open != turned.contains(&at)
        }),
        None => obelus_markdown::render(text, width),
    };
    rows.into_iter()
        .map(|row| match row.rule {
            // A rule has no words of its own, and the transcript has no
            // room for a view that draws one: it is a row like the others,
            // so it is drawn as what it is.
            true => (
                vec![Span::new(
                    "\u{2500}".repeat(usize::from(width.max(1))),
                    Ink::Mark,
                )],
                None,
                Vec::new(),
                None,
            ),
            // A block of code is copied, not followed: an address in it is
            // a line of the code.
            false if row.code.is_some() => (row.spans, row.code, Vec::new(), None),
            false => {
                let found: Vec<_> = row
                    .links
                    .into_iter()
                    .chain(written.iter().cloned())
                    .collect();
                let links = links_on(&row.spans, &found);
                // Only where somebody can turn it: everywhere else it is
                // open, and a heading saying so is a promise of a key.
                let details = row.details.filter(|_| turned.is_some());
                (row.spans, row.code, links, details)
            }
        })
        .collect()
}

/// What rows laid out now at `width` are laid out against: the one answer
/// both the conversation's rows and each thing said's are kept by, so the
/// two cannot be kept by different questions.
///
/// The width, and three things the whole process shares that the same
/// words are laid out differently under. Which characters the window
/// draws as pictures, because a heart laid out one cell wide is drawn two
/// runs into the word after it. The language, because a run's heading and
/// a plan's step are Obelus's words. And how wide a tab is, which the
/// wrapping measures a tab by: missing from here, a conversation open
/// while the reader changed the setting kept what it had said wrapped at
/// the old width for as long as nothing in it moved.
fn laid_against(width: u16) -> LaidAt {
    (
        width,
        obelus_text::pictures_version(),
        obelus_i18n::spoken(),
        obelus_text::tab_width(),
    )
}

/// One thing said, laid out, and what it was laid out from -- see
/// `Chat::pieces`.
#[derive(Debug)]
pub(super) struct Piece {
    /// What the whole conversation was being laid out against.
    against: LaidAt,
    /// How deep it was: under a run's heading, or not.
    depth: u8,
    /// The thing said, as it was -- less its pictures: see
    /// [`Said::as_laid_out`].
    pub(super) said: Said,
    /// Which of the conversation's rows, as they were last laid out, it
    /// took.
    ///
    /// A place in those rows rather than a copy of its own: the rows are
    /// kept once, and kept when they go stale -- see [`LaidOut::fresh`].
    pub(super) rows: std::ops::Range<usize>,
}

/// The conversation's rows as they were last laid out, and what against.
#[derive(Debug)]
pub(super) struct LaidOut {
    /// What they were laid out against -- see `laid_against`.
    at: LaidAt,
    /// The rows, marked with what the reader has hold of and what a search
    /// found -- handed out as they are, not copied: see [`Chat::rows`].
    pub(super) rows: std::sync::Arc<Vec<Row>>,
    /// Row index in `rows` where each `Said` (or the run containing it) begins,
    /// including its leading blank row if any, plus one final entry at
    /// `said.len()` for where the trailing `doing`/`plan` section begins.
    said_start: Vec<usize>,
    /// Earliest `Said` index changed since `rows` was laid out
    /// (`self.said.len()` when only the trailing `doing`/`plan` section
    /// changed; `usize::MAX` when `fresh` is `true`).
    pub(super) dirty_from: usize,
    /// What the rows are marked with, once they have been: a laying out
    /// takes rows from the last one, marks and all, so until they are
    /// marked again nobody can say what they carry.
    marks: Option<Marks>,
    /// Whether nothing has changed since they were laid out.
    ///
    /// Kept when they are not, rather than dropped, because the rows of
    /// everything said that has not moved are still in them -- which is
    /// where [`Piece::rows`] says to find them, and the reason no thing
    /// said keeps a copy of its own.
    pub(super) fresh: bool,
}

/// What a conversation's rows are marked with: what the reader has hold
/// of, and the row a search is standing on with what it found there.
type Marks = (
    crate::page::Hold<(usize, Source)>,
    Option<(usize, std::ops::Range<usize>)>,
);

/// Rows being laid out: the ones laid out before, which of the things
/// said have been laid out this time, and the rows so far.
struct Laying<'a> {
    /// The tail of rows as they were last laid out, starting at
    /// `before_offset`.
    before: &'a [Row],
    /// Row index in the previous `laid.rows` where `before[0]` stood.
    before_offset: usize,
    /// Which things said in `seen_offset..` have been laid out this time.
    seen: Vec<bool>,
    /// First `Said` index tracked by `seen`.
    seen_offset: usize,
    /// The rows so far (already holding any preserved prefix
    /// `0..before_offset`).
    rows: &'a mut Vec<Row>,
}

impl Said {
    /// What of this a [`Piece`] keeps: all of it but the pictures.
    ///
    /// The pictures because a picture is megabytes and nothing laid out
    /// reads them -- what a reader's message says is its `text`, the
    /// spelling of its parts. Copied into every piece and compared byte for
    /// byte on every chunk of an answer, a screenshot pasted into a message
    /// was the cost the box had already been rid of once (`Composer`'s
    /// `attached`).
    ///
    /// Every field named, here and in [`Said::lays_out_as`], so that one
    /// added to [`Said`] does not compile until somebody has said whether
    /// the rows are drawn from it.
    fn as_laid_out(&self) -> Self {
        let Self {
            speaker,
            text,
            tag,
            state,
            kind,
            parts: _,
            places,
            change,
            ran,
            words,
            opened,
            run_opened,
            details_turned,
            unsent,
            afar,
        } = self;
        Self {
            speaker: *speaker,
            text: text.clone(),
            tag: tag.clone(),
            state: state.clone(),
            kind: kind.clone(),
            parts: Vec::new(),
            places: places.clone(),
            change: change.clone(),
            ran: ran.clone(),
            words: words.clone(),
            opened: *opened,
            run_opened: *run_opened,
            details_turned: details_turned.clone(),
            unsent: *unsent,
            afar: *afar,
        }
    }

    /// Whether this would be laid out into the rows `kept` was: every
    /// field but the pictures, for the reason [`Said::as_laid_out`] gives.
    fn lays_out_as(&self, kept: &Self) -> bool {
        let Self {
            speaker,
            text,
            tag,
            state,
            kind,
            parts: _,
            places,
            change,
            ran,
            words,
            opened,
            run_opened,
            details_turned,
            unsent,
            afar,
        } = self;
        *speaker == kept.speaker
            && *text == kept.text
            && *tag == kept.tag
            && *state == kept.state
            && *kind == kept.kind
            && *places == kept.places
            && *change == kept.change
            && *ran == kept.ran
            && *words == kept.words
            && *opened == kept.opened
            && *run_opened == kept.run_opened
            && *details_turned == kept.details_turned
            && *unsent == kept.unsent
            && *afar == kept.afar
    }
}

/// A row of a thing said, laid out: its runs, the block of code it is part
/// of, the links on it, and the `<details>` it is the heading of.
type Laid = (
    Vec<Span>,
    Option<obelus_row::Code>,
    Vec<Link>,
    Option<obelus_row::Details>,
);

/// The links among `found` whose words are on a row, by the row's own
/// characters.
fn links_on(spans: &[Span], found: &[(std::ops::Range<usize>, String)]) -> Vec<Link> {
    let mut links: Vec<Link> = found
        .iter()
        .filter_map(|(words, to)| {
            Some(Link {
                characters: row_held(spans, words.start, words.end)?,
                to: to.clone(),
            })
        })
        .collect();
    // An address written out as a link's own words is found twice, and is
    // one link.
    links.sort_by_key(|link| link.characters.start);
    links.dedup_by(|later, earlier| later.characters.start < earlier.characters.end);
    links
}

/// Every web address written out in a text, and where it is.
///
/// Written out rather than linked: an address an agent puts in a sentence
/// is one the reader would otherwise have to hold and copy out. Where it
/// ends is a guess, and the guess is the one a reader makes -- at a space
/// or a character no address is written with, before the full stop of the
/// sentence it ends, and before a bracket it did not open.
fn addresses(text: &str) -> Vec<(std::ops::Range<usize>, String)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = ["https://", "http://"]
        .iter()
        .filter_map(|scheme| text.get(from..)?.find(scheme))
        .min()
        .map(|at| from + at)
    {
        let rest = &text[start..];
        let mut end = rest
            .find(|c: char| !c.is_ascii_graphic() || matches!(c, '<' | '>' | '"' | '`' | '|'))
            .unwrap_or(rest.len());
        while let Some(last) = rest[..end].chars().last() {
            let said = &rest[..end];
            let unopened = |open: char, close: char| {
                last == close && said.matches(close).count() > said.matches(open).count()
            };
            match matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' | '_')
                || unopened('(', ')')
                || unopened('[', ']')
            {
                true => end -= 1,
                false => break,
            }
        }
        let said = &rest[..end];
        if said
            .split_once("://")
            .is_some_and(|(_, host)| !host.is_empty())
        {
            found.push((start..start + end, said.to_string()));
        }
        from = start + end.max(1);
    }
    found
}

impl Chat {
    /// Everything said, as rows wrapped to a width.
    ///
    /// A blank row between one speaker and the next: a transcript with no
    /// space in it reads as one voice.
    ///
    /// The rows that are kept, not a copy of them. They are asked for twice
    /// a frame, and a frame is twelve a second while the agent is at work:
    /// copying out every row of a long conversation each time, and throwing
    /// the copy away, kept the loop's thread busy for a third of every
    /// second the agent worked -- measured on a conversation in `obg`, with
    /// nothing being laid out again at all.
    #[must_use]
    pub fn rows(&self, width: u16) -> std::sync::Arc<Vec<Row>> {
        // Against more than the width: see `laid_against`. Taken out and
        // put back, because laying out again reads the rows it replaces.
        let at = laid_against(width);
        let kept = self.laid.borrow_mut().take();
        let mut laid = match kept {
            Some(laid) if laid.fresh && laid.at == at => laid,
            // Same layout parameters: keep `0..start_said` rows in place inside
            // `laid.rows` without cloning or re-comparing historical items, and
            // only lay out from `start_said` onward.
            Some(mut laid) if laid.at == at && !laid.said_start.is_empty() => {
                let mut start_said = laid
                    .dirty_from
                    .min(self.said.len())
                    .min(laid.said_start.len() - 1);
                let tail_only_doing =
                    start_said == self.said.len() && self.said.len() == laid.said_start.len() - 1;
                if !tail_only_doing {
                    while start_said > 0 {
                        let prev = start_said - 1;
                        let same_old_run = start_said < laid.said_start.len() - 1
                            && laid.said_start[start_said] == laid.said_start[prev];
                        let prev_is_tool = self
                            .said
                            .get(prev)
                            .is_some_and(|said| said.speaker == Speaker::Tool);
                        if same_old_run || prev_is_tool {
                            start_said = prev;
                        } else {
                            break;
                        }
                    }
                }
                let prefix_rows = laid.said_start[start_said];
                let no_marks = (crate::page::Hold::default(), None);
                let clean_marks = laid.marks.as_ref() == Some(&no_marks);
                let rows = std::sync::Arc::make_mut(&mut laid.rows);
                let tail = rows.split_off(prefix_rows);
                laid.said_start.truncate(start_said);
                self.lay_out_from(
                    start_said,
                    width,
                    prefix_rows,
                    &tail,
                    rows,
                    &mut laid.said_start,
                );
                laid.fresh = true;
                laid.dirty_from = usize::MAX;
                if !(clean_marks && self.held == no_marks.0 && self.found.is_none()) {
                    laid.marks = None;
                }
                laid
            }
            // What was laid out before at another width (or cold start): build
            // from scratch while reusing unchanged pieces from `before`.
            before => {
                let mut rows = Vec::new();
                let mut said_start = Vec::with_capacity(self.said.len() + 1);
                self.lay_out_from(
                    0,
                    width,
                    0,
                    before.as_ref().map_or(&[], |laid| &laid.rows),
                    &mut rows,
                    &mut said_start,
                );
                LaidOut {
                    at,
                    rows: std::sync::Arc::new(rows),
                    said_start,
                    dirty_from: usize::MAX,
                    marks: None,
                    fresh: true,
                }
            }
        };
        self.mark(&mut laid);
        let rows = std::sync::Arc::clone(&laid.rows);
        *self.laid.borrow_mut() = Some(laid);
        rows
    }

    /// Says what a search of the conversation found on the row it is
    /// standing on, or that it has stopped looking.
    pub fn find(&mut self, found: Option<(usize, std::ops::Range<usize>)>) {
        self.found = found;
    }

    /// Marks the rows with what the reader has hold of and what a search
    /// found, where they are not marked with that already.
    ///
    /// On the kept rows rather than on each laying out, so that a drag
    /// across a long conversation does not lay the whole of it out again for
    /// every report the terminal sends: the two ends of a selection are
    /// places in what was said, and which characters of which rows that is
    /// depends only on the rows. Every mark is taken off first, because the
    /// last marks are on these rows and on any a laying out took from them.
    fn mark(&self, laid: &mut LaidOut) {
        let marks = (self.held, self.found.clone());
        if laid.marks.as_ref() == Some(&marks) {
            return;
        }
        // Copied only where somebody still has the rows these replace.
        let rows = std::sync::Arc::make_mut(&mut laid.rows);
        for row in rows.iter_mut() {
            row.held = None;
            row.found = None;
        }
        self.held.mark(rows);
        if let Some((at, found)) = marks.1.as_ref()
            && let Some(row) = rows.get_mut(*at)
        {
            row.found = Some(found.clone());
        }
        laid.marks = Some(marks);
    }

    /// Lays out `start_said..self.said.len()` plus the trailing `doing`/`plan`
    /// rows onto `rows` (which already holds the untouched prefix
    /// `0..prefix_rows`), reusing unchanged pieces from `tail` where possible.
    fn lay_out_from(
        &self,
        start_said: usize,
        width: u16,
        prefix_rows: usize,
        tail: &[Row],
        rows: &mut Vec<Row>,
        said_start: &mut Vec<usize>,
    ) {
        // A thing said that is no longer there has nothing to be kept for,
        // and one kept at an index something else now holds is compared
        // with that and found to differ.
        self.pieces.borrow_mut().truncate(self.said.len());
        let mut laying = Laying {
            before: tail,
            before_offset: prefix_rows,
            seen: vec![false; self.said.len().saturating_sub(start_said)],
            seen_offset: start_said,
            rows,
        };
        let mut at = start_said;
        let mut first = start_said == 0;
        while at < self.said.len() {
            let run = self.run_from(at);
            let row_begin = laying.rows.len();
            for _ in run.clone() {
                said_start.push(row_begin);
            }
            if !first {
                laying.rows.push(self.blank(at));
            }
            first = false;
            match run.len() >= LEAST_TO_FOLD {
                // A run of one kind, under a heading of its own: thirty
                // tool calls in a turn is a log, and a reader looking for
                // what the agent *did* should not have to scroll past the
                // machine to find it.
                true => self.run_rows(run.clone(), width, &mut laying),
                false => {
                    for index in run.clone() {
                        self.kept_rows(index, 0, width, &mut laying);
                    }
                }
            }
            at = run.end;
        }
        // Where each thing said was taken from is a place in `before`, and
        // one not laid out this time -- a call inside a run that is shut --
        // would be left naming a place in rows that are about to go. Only
        // `start_said..` was rebuilt; `0..start_said` still points at valid
        // rows in the preserved prefix.
        let mut pieces = self.pieces.borrow_mut();
        for (offset, seen) in laying.seen.iter().enumerate() {
            if !seen && let Some(piece) = pieces.get_mut(start_said + offset) {
                *piece = None;
            }
        }
        drop(pieces);
        said_start.push(laying.rows.len());
        let rows = laying.rows;
        // And what is happening now, under the last of it: the foot of the
        // transcript is where the next thing will appear, which is where a
        // reader is already looking.
        if let Some(doing) = self.doing.as_deref() {
            if !self.said.is_empty() {
                rows.push(self.blank(self.said.len()));
            }
            // The agent's list for this turn, where it has one: one row
            // saying which step it is on, and the whole of it under that
            // for a reader who wants to see whether it understood the job
            // -- which is the moment they would interrupt it.
            //
            // Folded to the one row by default. While the agent works the
            // transcript is filling with the thing the reader is actually
            // watching, and seven rows of checklist is a third of the
            // screen held for the whole turn.
            let planning = !self.plan.is_empty();
            rows.push(Row {
                speaker: Speaker::Doing,
                spans: plain(match planning {
                    true => self.step_now(),
                    false => doing.to_string(),
                }),
                first: true,
                state: None,
                kind: String::new(),
                place: None,
                away: None,
                links: Vec::new(),
                from: None,
                held: None,
                found: None,
                // Anchored one past the end of what was said, which is the
                // one index that can never name a [`Said`]: a plan is not a
                // thing that was said, and giving it an index into the
                // transcript would be filing it as one.
                folds: planning.then_some(Folds::Plan),
                open: self.plan_open,
                unsent: None,
                again: None,
                marker: None,
                changed: None,
                code: None,
                depth: 0,
            });
            if planning && self.plan_open {
                rows.extend(self.plan.iter().flat_map(|step| {
                    obelus_text::wrapped(&step.said, width.saturating_sub(DEEPER))
                        .into_iter()
                        .enumerate()
                        .map(|(line, text)| Row {
                            speaker: Speaker::Step,
                            spans: plain(text),
                            from: None,
                            held: None,
                            found: None,
                            first: false,
                            // On the first row of a step only, so a step
                            // that wraps is one step with one mark.
                            state: (line == 0).then(|| step.state.clone()),
                            kind: String::new(),
                            away: None,
                            links: Vec::new(),
                            place: None,
                            folds: None,
                            open: false,
                            unsent: None,
                            again: None,
                            marker: None,
                            changed: None,
                            code: None,
                            depth: 1,
                        })
                }));
            }
        }
    }

    /// The run of things said that begins at `at`: as many tool calls of
    /// one kind as follow one another, or the one thing that is not.
    fn run_from(&self, at: usize) -> std::ops::Range<usize> {
        let Some(said) = self.said.get(at) else {
            // Never empty: the caller walks by the end of what this
            // returns, and an empty range would leave it where it was.
            return at..at + 1;
        };
        if said.speaker != Speaker::Tool {
            return at..at + 1;
        }
        let mut end = at + 1;
        while self
            .said
            .get(end)
            .is_some_and(|next| next.speaker == Speaker::Tool && next.kind == said.kind)
        {
            end += 1;
        }
        at..end
    }

    /// A run of tool calls: its heading, and its members when it is open.
    fn run_rows(&self, run: std::ops::Range<usize>, width: u16, laying: &mut Laying<'_>) {
        let Some(said) = self.said.get(run.start) else {
            return;
        };
        let members: Vec<&Said> = self.said[run.clone()].iter().collect();
        let count = run.len();
        // What they have in common, where they have it: a run of reads is a
        // run of files, and a run of commands is a run of calls.
        let what = match members.iter().all(|said| !said.places.is_empty()) {
            true => obelus_i18n::chat::run_of_files(count),
            false => obelus_i18n::chat::run_of_calls(count),
        };
        // The state of the run is the state of the worst of it: one that
        // failed is the news, and one still running is why the row moves.
        let state = members
            .iter()
            .filter_map(|said| said.state.as_deref())
            .fold(None, |worst: Option<&str>, state| match (worst, state) {
                (Some("failed"), _) | (_, "failed") => Some("failed"),
                (Some("in_progress"), _) | (_, "in_progress") => Some("in_progress"),
                (Some("pending"), _) | (_, "pending") => Some("pending"),
                (_, state) => Some(state),
            });
        let open = self.is_run_open(run.start);
        laying.rows.push(Row {
            speaker: Speaker::Tool,
            spans: plain(what),
            from: None,
            held: None,
            found: None,
            first: true,
            state: state.map(str::to_string),
            kind: said.kind.clone(),
            place: None,
            away: None,
            links: Vec::new(),
            folds: Some(Folds::Run(run.start)),
            open,
            unsent: None,
            again: None,
            marker: None,
            changed: None,
            code: None,
            depth: 0,
        });
        if open {
            for index in run {
                self.kept_rows(index, 1, width, laying);
            }
        }
    }

    /// One thing said, as the rows it takes: as it was laid out last time,
    /// where nothing it was laid out from has moved.
    ///
    /// Everything [`Chat::said_rows`] reads is in what this compares: the
    /// thing said, where it is -- which is the slot it is kept in, and is
    /// written into its rows -- how deep, and what the whole conversation's
    /// rows are laid out against.
    fn kept_rows(&self, at: usize, depth: u8, width: u16, laying: &mut Laying<'_>) {
        let Some(said) = self.said.get(at) else {
            return;
        };
        if let Some(offset) = at.checked_sub(laying.seen_offset)
            && let Some(seen) = laying.seen.get_mut(offset)
        {
            *seen = true;
        }
        let against = laid_against(width);
        let start = laying.rows.len();
        let kept = self
            .pieces
            .borrow()
            .get(at)
            .and_then(Option::as_ref)
            .filter(|piece| {
                piece.against == against && piece.depth == depth && said.lays_out_as(&piece.said)
            })
            .and_then(|piece| {
                let from = piece.rows.start.checked_sub(laying.before_offset)?;
                let to = piece.rows.end.checked_sub(laying.before_offset)?;
                laying.before.get(from..to)
            })
            .map(|rows| laying.rows.extend_from_slice(rows))
            .is_some();
        if !kept {
            laying.rows.extend(self.said_rows(at, depth, width));
        }
        let rows = start..laying.rows.len();
        let mut pieces = self.pieces.borrow_mut();
        if pieces.len() <= at {
            pieces.resize_with(at + 1, || None);
        }
        match pieces[at].as_mut() {
            // Only where they now are: what it was laid out from is what
            // was just compared, and copying it again is the cost that
            // leaving out the pictures was for.
            Some(piece) if kept => piece.rows = rows,
            _ => {
                pieces[at] = Some(Piece {
                    against,
                    depth,
                    said: said.as_laid_out(),
                    rows,
                });
            }
        }
    }

    /// One thing said, as the rows it takes.
    fn said_rows(&self, at: usize, depth: u8, width: u16) -> Vec<Row> {
        let Some(said) = self.said.get(at) else {
            return Vec::new();
        };
        let room = width.saturating_sub(u16::from(depth) * DEEPER);
        let inside = room.saturating_sub(DEEPER);

        // What a call carries, under the call's own row -- which is what
        // folds it, because a diff is the one thing an agent sends that is
        // longer than the screen and a plan is the other. Neither is prose:
        // the row says what the call is and this is what it is about.
        //
        // One shape for the words and the lines, and both of them where a
        // call has both. They were two arms once, the change first and
        // returning, so a call that said why it was changing something had
        // the why dropped -- and the protocol puts them in one list.
        //
        // The words first: they are the account of the change, and an
        // account after the thing it accounts for is a footnote.
        // What the call carries that is not its own title over again --
        // dropped here rather than where the rows are drawn, because what
        // is wrong is the row: a fold is a promise of something behind it,
        // and behind a copy of the heading there is nothing. Nothing is
        // assumed about what an agent means by it: a call whose words say
        // something of their own keeps every row it had, and one that
        // starts saying something gets them back in the update that does.
        // Kept with which of the words each is, because a place in the
        // transcript has to say which text of a thing said it is in and
        // the filtering above loses the count.
        let carried: Vec<(usize, &String)> = said
            .words
            .iter()
            .enumerate()
            .filter(|(_, words)| words.trim() != said.text.trim())
            .collect();
        if said.speaker == Speaker::Tool && (!carried.is_empty() || !said.change.is_empty()) {
            // Wrapped, like the title of a call that carries nothing --
            // which is the same title and was the only one being wrapped.
            // Put down as one run however long it was, the calls whose
            // headings ran off the side were exactly the ones with
            // something behind them to read, and a command Obelus had run
            // is a title as long as the command.
            //
            // The first row is what opens and what folds; the rest are the
            // rest of the same words, at the same depth and from the same
            // text, so a place in the title is still a place in the title.
            //
            // A few rows of it are shown whatever the fold says, and the
            // rest goes behind it.
            //
            // All of it was drawn once, which nobody noticed while a title
            // was a handful of words: it wrapped to one row and there was
            // no rest of it. A command is a title as long as the command,
            // and an agent that writes a script into a heredoc sends the
            // whole script as the title -- so a closed call sat there with
            // twenty rows of shell under a mark saying it was shut, and
            // the key that was supposed to put it away moved one row of
            // output.
            //
            // Then all of it went behind the fold, and a command of two
            // rows -- which is most of them -- could not be read without
            // opening the call and reading it past its own output. The
            // reader is looking at a transcript of commands: the command
            // is the thing on the row.
            //
            // So a cap, which is what a card's own prose gets and for the
            // same reason: somebody else's text may be as long as it likes
            // and may not push what it belongs to off the screen. Under it
            // the whole command is on the page and opening the call is
            // about the output. Over it the arrow on the first row says
            // there is more, which is what that arrow says about
            // everything else behind it.
            let mut title =
                laid_out(&said.text, room, reads_as_markdown(said.speaker), None).into_iter();
            let (spans, links) = title.next().map_or_else(
                || (plain(String::new()), Vec::new()),
                |(spans, _, links, _)| (spans, links),
            );
            let mut rows = vec![Row {
                changed: (!said.change.is_empty())
                    .then(|| obelus_git::change::counted(&said.change)),
                links,
                ..self.opening(
                    said,
                    spans,
                    depth,
                    Some(Folds::Said(at)),
                    Some((at, Source::Text)),
                )
            }];
            // The rows of it that are shown closed as well as open.
            let open = self.is_open(at);
            let shown = match open {
                true => usize::MAX,
                false => MOST_TITLE_ROWS.saturating_sub(1),
            };
            rows.extend(title.by_ref().take(shown).map(|(spans, _, links, _)| Row {
                links,
                ..Self::under(said, spans, depth, Some((at, Source::Text)))
            }));
            if open {
                // Markdown, unless Obelus is running a command for this
                // call: then these words are the command and what it has
                // printed, put here by [`Chat::running`], and a terminal's
                // bytes are not prose. Read as markdown they lose the line
                // between the command and its output -- one newline is a
                // soft break -- which is a call saying it ran something
                // that it never ran.
                rows.extend(carried.iter().flat_map(|(which, words)| {
                    laid_out(words, inside, said.ran.is_none(), None)
                        .into_iter()
                        .map(|(spans, code, links, _)| Row {
                            code,
                            links,
                            ..Self::under(said, spans, depth + 1, Some((at, Source::Words(*which))))
                        })
                }));
                // A diff's own markers, which words do not get: "it is
                // changing this" and "it is saying this" are different
                // news, and the markers are where a reader takes that in.
                rows.extend(said.change.iter().enumerate().flat_map(|(which, line)| {
                    laid_out(&line.text, inside, false, None)
                        .into_iter()
                        .map(move |(spans, ..)| Row {
                            marker: line.marker,
                            ..Self::under(said, spans, depth + 1, Some((at, Source::Change(which))))
                        })
                }));
            }
            return rows;
        }

        let words = laid_out(
            &said.text,
            room,
            reads_as_markdown(said.speaker),
            Some(&said.details_turned),
        );
        // A `<details>` heading folds what is under it, by where it is in
        // what was said.
        let folds = |details: Option<obelus_row::Details>| {
            details.map(|details| Folds::Details {
                said: at,
                at: details.at,
                asked_open: details.asked_open,
            })
        };
        // Thinking long enough to be worth putting away gets a heading of
        // its own, which is what folds it. Obelus does not fold it away by
        // itself -- an agent's reasoning about the code is often the most
        // of what a turn is worth -- but a reader who has read it should be
        // able to close it. Short thinking is just the words: a heading
        // over three words is two rows saying one thing.
        if said.speaker != Speaker::Thought || words.len() < LEAST_TO_FOLD {
            return words
                .into_iter()
                .enumerate()
                .map(|(row, (spans, code, links, details))| {
                    let folds = folds(details);
                    Row {
                        code,
                        links,
                        folds,
                        open: folds.is_some_and(|what| self.is_open_now(what)),
                        ..match row {
                            0 => self.opening(said, spans, depth, folds, Some((at, Source::Text))),
                            _ => Self::under(said, spans, depth, Some((at, Source::Text))),
                        }
                    }
                })
                .collect();
        }
        // The heading is Obelus's word for what is behind it, not the
        // agent's: there is nothing in it to take a copy of.
        let mut rows = vec![self.opening(
            said,
            plain(obelus_i18n::chat::thought().to_string()),
            depth,
            Some(Folds::Said(at)),
            None,
        )];
        if self.is_open(at) {
            rows.extend(
                laid_out(&said.text, inside, true, Some(&said.details_turned))
                    .into_iter()
                    .map(|(spans, code, links, details)| {
                        let folds = folds(details);
                        Row {
                            code,
                            links,
                            folds,
                            open: folds.is_some_and(|what| self.is_open_now(what)),
                            ..Self::under(said, spans, depth + 1, Some((at, Source::Text)))
                        }
                    }),
            );
        }
        rows
    }

    /// The row a thing said begins with.
    ///
    /// It carries the glyph and everything that is true of the whole of it:
    /// where it has got to, the file it names, and whether there is more
    /// behind it than it is showing.
    fn opening(
        &self,
        said: &Said,
        spans: Vec<Span>,
        depth: u8,
        folds: Option<Folds>,
        from: Option<(usize, Source)>,
    ) -> Row {
        Row {
            speaker: said.speaker,
            spans,
            from,
            held: None,
            found: None,
            first: true,
            state: said.state.clone(),
            kind: said.kind.clone(),
            place: said
                .places
                .first()
                .map(|place| (place.clone(), said.places.len() - 1)),
            // Where it points on the web, which only one voice has: a row
            // the reader was sent away by keeps the address it sent them
            // to, so pressing the key on it sends them again.
            away: match said.speaker {
                Speaker::Away => said.words.first().cloned(),
                _ => None,
            },
            links: Vec::new(),
            folds,
            open: folds.is_some_and(|what| self.is_open_now(what)),
            unsent: match said.unsent {
                true => from.map(|(at, _)| at),
                false => None,
            },
            again: match (said.speaker, said.unsent) {
                (Speaker::Reader, false) => from.map(|(at, _)| at),
                _ => None,
            },
            marker: None,
            changed: None,
            code: None,
            depth,
        }
    }

    /// A row that continues something already begun.
    fn under(said: &Said, spans: Vec<Span>, depth: u8, from: Option<(usize, Source)>) -> Row {
        Row {
            speaker: said.speaker,
            spans,
            from,
            held: None,
            found: None,
            first: false,
            state: None,
            kind: said.kind.clone(),
            place: None,
            away: None,
            links: Vec::new(),
            folds: None,
            open: false,
            unsent: None,
            again: None,
            marker: None,
            changed: None,
            code: None,
            depth,
        }
    }

    /// The row that separates one thing said from the next.
    fn blank(&self, at: usize) -> Row {
        Row {
            speaker: self.said.get(at).map_or(Speaker::Note, |said| said.speaker),
            spans: Vec::new(),
            // A blank is not a word of anybody's.
            from: None,
            held: None,
            found: None,
            first: false,
            state: None,
            kind: String::new(),
            place: None,
            away: None,
            links: Vec::new(),
            folds: None,
            open: false,
            unsent: None,
            again: None,
            marker: None,
            changed: None,
            code: None,
            depth: 0,
        }
    }

    /// Whether the thing a mark folds is open.
    ///
    /// The one answer for all three, because the row that draws the mark
    /// has to agree with the key that presses it: which of them a row is
    /// about is now on the row, so neither has to guess from an index.
    pub(super) fn is_open_now(&self, what: Folds) -> bool {
        match what {
            Folds::Said(at) => self.is_open(at),
            Folds::Run(at) => self.is_run_open(at),
            Folds::Plan => self.plan_open,
            Folds::Details {
                said,
                at,
                asked_open,
            } => {
                asked_open
                    != self
                        .said
                        .get(said)
                        .is_some_and(|said| said.details_turned.contains(&at))
            }
        }
    }

    /// Whether what one thing said begins is open.
    fn is_open(&self, at: usize) -> bool {
        let Some(said) = self.said.get(at) else {
            return false;
        };
        if let Some(open) = said.opened {
            return open;
        }
        if said.speaker == Speaker::Thought {
            return true;
        }
        // A change is open while it is the question: the agent is asking to
        // make it, and what it is asking about is the lines. Once it is
        // made the file itself has them, and Obelus draws a file's changes
        // in the margin beside them -- so the block folds away and the row
        // that opens it stays. A command still running is the same case:
        // what it is printing is the thing being waited on.
        //
        // Having failed is not on this list, and was. The reasoning was
        // that a reader whose tests have just failed is looking for the
        // failure -- true, and not Obelus's to act on, because "failed" is
        // a word from the agent and a great many commands say it without
        // anything being wrong. `grep` exits 1 with nothing to report,
        // `diff` exits 1 on a difference, `test` exits 1 for false: an
        // agent asking a question with a command gets a non-zero answer
        // and marks the call failed, and Obelus was throwing the output of
        // every one of those open and holding it open. What is left is the
        // mark, which says where to look, and the key, which is one press.
        matches!(said.state.as_deref(), Some("pending" | "in_progress"))
    }

    /// Whether the run of calls beginning at `at` is open.
    ///
    /// What the reader said about it, and otherwise shut. A run is a log:
    /// Obelus makes one out of a stretch of calls of a kind exactly
    /// because nobody reads a log line by line, and a run that decides for
    /// itself when to be a log again is a run the reader cannot keep shut.
    ///
    /// It used to open itself when any of its calls had failed, and that
    /// is what this is about. One call in eight says failed -- which an
    /// agent says of a `grep` that matched nothing as readily as of a
    /// build that fell over -- and eight calls came open, with a cross on
    /// the heading over them. Seven of them had nothing to say. The
    /// heading still carries the worst state of what is inside it, so
    /// nothing is hidden: what has gone is a shut thing opening itself.
    ///
    /// Asked of the run rather than of the call it begins at, which is what
    /// it used to be. A run is named by that call and so they shared an
    /// answer: opening the run set the call's `opened`, the call's own mark
    /// read it back, and enter on the first call of a run shut the run.
    fn is_run_open(&self, at: usize) -> bool {
        self.said
            .get(at)
            .and_then(|said| said.run_opened)
            .unwrap_or(false)
    }
}
