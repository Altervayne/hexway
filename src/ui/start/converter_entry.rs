//! Start's ways into the converter window: the Converter action, put first
//! when the query names it and left out where an answer already offers the
//! window; the "Convert 10 km..." row for a value and a unit with nothing to
//! convert to; and Ctrl+Enter or a click on an answer card's "Open in
//! converter", which opens the window on the answer's raw value.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::answers::bare_value;
use super::catalog::{Entry, EntryRun, ResultLine, action_glyph};
use super::keys::OPEN_IN_CONVERTER;
use super::start_copy::{
    CONVERT_VALUE, CONVERT_VALUE_LINE, CONVERTER_SUBTITLE, HEADER_ACTIONS, HEADER_TRAY, HINT_OPEN,
};
use super::tiles::TileGlyph;
use super::{Start, StartAction, StartKey, StartModifiers, StartOutcome, StartRun};
use crate::locale::{Catalog, folded_text};
use crate::ui::copy::converter_first_words;
use crate::ui::widget::QuickAction;

/// Arrange the converter's entries among `lines`, whose first `answers` lines
/// are the answers: `query` and its folded form `needle` say what was asked.
/// An answer that opens the window leaves the Converter action out. A query
/// that equals one of its words or its name puts it first, with its header,
/// before every other section; a value and a unit with nothing to convert to
/// get the "Convert ..." row there instead; any other query ranks the action
/// as the others.
pub(super) fn arrange(lines: &mut Vec<ResultLine>, answers: usize, (query, needle): (&str, &[char]), catalog: &Catalog) {
    let at = lines.iter().position(is_converter_action);
    if let Some(ResultLine::Entry(entry)) = at.map(|at| &mut lines[at]) {
        entry.hint = HINT_OPEN;
        if !entry.off {
            entry.subtitle = catalog.text(CONVERTER_SUBTITLE).to_owned();
        }
    }
    let offered = lines[..answers].iter().any(|line| matches!(line, ResultLine::Answer(found) if found.open_with.is_some()));
    if offered {
        if let Some(at) = at {
            take(lines, at);
        }
        return;
    }
    if let Some(bare) = bare_value(query, catalog) {
        let entry = Entry {
            title: catalog.fill(CONVERT_VALUE, [&bare.typed]),
            subtitle: catalog.fill(CONVERT_VALUE_LINE, [&bare.typed]),
            hint: HINT_OPEN,
            glyph: TileGlyph::Glyph(action_glyph(QuickAction::Converter)),
            matched: (0, 0),
            run: EntryRun::Converter(bare.prefill),
            icon: None,
            app: None,
            record: None,
            keywords: String::new(),
            off: false,
        };
        // A name that starts with the query ("4K Video Downloader") keeps the
        // first place, so Enter still opens it.
        let held = lines[answers..].iter().any(|line| starts_with_query(line, needle));
        if held {
            place_after(lines, answers, entry);
        } else {
            lines.splice(answers..answers, [ResultLine::Header(HEADER_ACTIONS), ResultLine::Entry(entry)]);
        }
        return;
    }
    let first = at
        .filter(|&at| names_converter(&lines[at], needle, catalog))
        .and_then(|at| take(lines, at));
    if let Some(entry) = first {
        lines.splice(answers..answers, [ResultLine::Header(HEADER_ACTIONS), ResultLine::Entry(entry)]);
    }
}

/// Whether `line` is an app, a window or a command whose name starts with the
/// folded query.
fn starts_with_query(line: &ResultLine, needle: &[char]) -> bool {
    let ResultLine::Entry(entry) = line else {
        return false;
    };
    let own = matches!(entry.run, EntryRun::Quick(..) | EntryRun::Converter(_));
    !own && folded_text(&entry.title).chars().take(needle.len()).eq(needle.iter().copied())
}

/// Put `entry` at the head of the actions section, which follows the names
/// that start the query; a section of its own, before the tray's, when there
/// is none.
fn place_after(lines: &mut Vec<ResultLine>, answers: usize, entry: Entry) {
    let find = |header| lines.iter().skip(answers).position(|line| matches!(line, ResultLine::Header(key) if *key == header));
    if let Some(section) = find(HEADER_ACTIONS) {
        lines.insert(answers + section + 1, ResultLine::Entry(entry));
        return;
    }
    let end = find(HEADER_TRAY).map_or(lines.len(), |tray| answers + tray);
    lines.splice(end..end, [ResultLine::Header(HEADER_ACTIONS), ResultLine::Entry(entry)]);
}

fn is_converter_action(line: &ResultLine) -> bool {
    matches!(line, ResultLine::Entry(entry) if matches!(entry.run, EntryRun::Quick(QuickAction::Converter, None)))
}

/// Whether the folded query is exactly the entry's name or one of the
/// converter's first words, in any language.
fn names_converter(line: &ResultLine, needle: &[char], catalog: &Catalog) -> bool {
    let ResultLine::Entry(entry) = line else {
        return false;
    };
    let same = |text: &str| folded_text(text.trim()).chars().eq(needle.iter().copied());
    same(&entry.title) || converter_first_words(catalog).iter().any(|word| same(word))
}

/// The entry at `at`, out of its section; the section's header goes with it
/// when it was the last one.
fn take(lines: &mut Vec<ResultLine>, at: usize) -> Option<Entry> {
    let ResultLine::Entry(entry) = lines.remove(at) else {
        return None;
    };
    let heads = at > 0 && matches!(&lines[at - 1], ResultLine::Header(key) if *key == HEADER_ACTIONS);
    if heads && lines.get(at).is_none_or(|next| matches!(next, ResultLine::Header(_))) {
        lines.remove(at - 1);
    }
    Some(entry)
}

impl Start {
    /// Enter in Results: with Ctrl on an answer that opens the window, open it
    /// there; otherwise the selected line runs as Enter always runs it.
    pub(super) fn results_enter(&mut self, modifiers: StartModifiers) -> StartOutcome {
        let Some(index) = self.selected else {
            return StartOutcome::unchanged();
        };
        if (StartKey::Enter, modifiers) == OPEN_IN_CONVERTER {
            if let Some(outcome) = self.open_in_converter(index) {
                return outcome;
            }
        }
        self.activate_line(index, Instant::now())
    }

    /// Open the converter on the answer at `index`, if it has a page there.
    pub(super) fn open_in_converter(&self, index: usize) -> Option<StartOutcome> {
        let Some(ResultLine::Answer(answer)) = self.lines.get(index) else {
            return None;
        };
        let prefill = answer.open_with.clone()?;
        Some(StartOutcome::action(StartAction::Run(StartRun::OpenConverter(prefill))))
    }
}
