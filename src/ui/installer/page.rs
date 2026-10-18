//! A page's words and parts as the model makes them: its heading, the lead
//! lines under it, a card of one-line facts and rows with a checkbox, the
//! progress bar with its step, a failure's card, and the footer: what sits
//! at its start and its buttons, the primary last. Pure, so every page's
//! words are tested without drawing.

// -- Crate Imports --
use super::copy;
use super::model::{Busy, InstallerFacts, InstallerModel, InstallerPage, InstallerProgram};
use super::target::{ButtonId, CheckId};
use crate::locale::Catalog;
use crate::ui::controls::ButtonKind;

/// What a one-line fact leads with, and its ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum LineLook {
    Plain,
    /// Secondary ink: what still stands after a failure.
    Quiet,
    /// The critical cross and ink: what went wrong.
    Critical,
    /// The reason hexagon: something the page waits on or warns of.
    Reason,
}

/// One part of a page's card.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) enum Part {
    Line {
        text: String,
        look: LineLook,
        /// A refusal under the line, with Try again.
        refusal: Option<String>,
        /// Paths under the line, one each.
        paths: Vec<String>,
    },
    Row {
        label: String,
        help: Vec<String>,
        check: CheckId,
        on: bool,
        disabled: bool,
        /// The info button after the label; the sheet under the row when open.
        info: bool,
        sheet: bool,
    },
}

/// The progress bar and the lines under it.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct ProgressSpec {
    pub(in crate::ui) fraction: f32,
    pub(in crate::ui) step: Option<String>,
    pub(in crate::ui) note: Option<String>,
}

/// What the footer's start holds.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) enum FooterStart {
    None,
    Language,
    /// Why Cancel is off, after the reason hexagon.
    Reason(String),
}

/// One footer button.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct FooterButton {
    pub(in crate::ui) id: ButtonId,
    pub(in crate::ui) label: String,
    pub(in crate::ui) kind: ButtonKind,
    pub(in crate::ui) disabled: bool,
    /// Enter acts on it when no button has the focus.
    pub(in crate::ui) primary: bool,
    /// Esc and the close box act on it.
    pub(in crate::ui) escape: bool,
}

/// A whole page.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct PageSpec {
    pub(in crate::ui) heading: String,
    /// Lines under the heading, each with whether it is quiet.
    pub(in crate::ui) leads: Vec<(String, bool)>,
    pub(in crate::ui) card: Vec<Part>,
    pub(in crate::ui) progress: Option<ProgressSpec>,
    pub(in crate::ui) failure: Vec<Part>,
    pub(in crate::ui) start: FooterStart,
    pub(in crate::ui) buttons: Vec<FooterButton>,
}

/// The person's choices the page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct Choices {
    pub(in crate::ui) start_with_windows: bool,
    pub(in crate::ui) open_now: bool,
    pub(in crate::ui) remove_settings: bool,
    pub(in crate::ui) sheet: bool,
}

pub(in crate::ui) fn line(text: String, look: LineLook) -> Part {
    Part::Line { text, look, refusal: None, paths: Vec::new() }
}

pub(super) fn button(id: ButtonId, label: &str, kind: ButtonKind) -> FooterButton {
    FooterButton { id, label: label.to_owned(), kind, disabled: false, primary: false, escape: false }
}

impl FooterButton {
    pub(super) fn primary(self) -> FooterButton {
        FooterButton { primary: true, ..self }
    }

    pub(super) fn escape(self) -> FooterButton {
        FooterButton { escape: true, ..self }
    }

    pub(super) fn disabled(self, disabled: bool) -> FooterButton {
        FooterButton { disabled, ..self }
    }
}

/// `bytes` as a size in megabytes, to a tenth, in `catalog`'s language.
pub(in crate::ui) fn megabytes(bytes: u64, catalog: &Catalog) -> String {
    let tenths = (bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0;
    catalog.fill(copy::MEGABYTES, [&catalog.decimal_text(&format!("{tenths:.1}"))])
}

/// The page `model` shows with `choices` made.
pub(in crate::ui) fn page_spec(model: &InstallerModel, choices: Choices, catalog: &Catalog) -> PageSpec {
    match &model.page {
        InstallerPage::Damaged => damaged_page(&model.facts, catalog),
        InstallerPage::First if model.program == InstallerProgram::Uninstaller => {
            super::uninstall_page::uninstall_page(&model.facts, choices, catalog)
        }
        InstallerPage::First => super::first_pages::first_page(model.flow, &model.facts, choices, catalog),
        InstallerPage::Progress(progress) => super::progress_page::progress_page(model, progress, catalog),
        InstallerPage::Finish(case) => super::finish_page::finish_page(model.flow, &model.facts, *case, choices, catalog),
        InstallerPage::Done { settings, taskbar, left } => {
            super::uninstall_page::done_page(settings, *taskbar, left, catalog)
        }
    }
}

pub(super) fn empty_page(heading: String) -> PageSpec {
    PageSpec {
        heading,
        leads: Vec::new(),
        card: Vec::new(),
        progress: None,
        failure: Vec::new(),
        start: FooterStart::None,
        buttons: Vec::new(),
    }
}

fn damaged_page(facts: &InstallerFacts, catalog: &Catalog) -> PageSpec {
    let mut page = empty_page(catalog.text(copy::STOPPED_TITLE).to_owned());
    page.card = vec![
        line(catalog.text(copy::DAMAGED).to_owned(), LineLook::Critical),
        line(catalog.text(copy::NOTHING_INSTALLED).to_owned(), LineLook::Quiet),
    ];
    if facts.download_page {
        page.buttons.push(button(ButtonId::DownloadPage, catalog.text(copy::OPEN_DOWNLOAD_PAGE), ButtonKind::Plain));
    }
    page.buttons.push(button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Accent).primary().escape());
    page.start = FooterStart::Language;
    page
}

/// The one line that says what a running Hexway is busy with.
pub(in crate::ui) fn busy_line(busy: Option<Busy>, catalog: &Catalog) -> Option<Part> {
    let key = match busy? {
        Busy::Routine => copy::BUSY_ROUTINE,
        Busy::Trial => copy::BUSY_TRIAL,
        Busy::KeepOrRevert => copy::BUSY_KEEP_OR_REVERT,
        Busy::Bluetooth => copy::BUSY_BLUETOOTH,
    };
    Some(line(catalog.text(key).to_owned(), LineLook::Reason))
}
