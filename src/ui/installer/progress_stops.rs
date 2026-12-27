//! What the progress page says and offers when a run stops for work not saved,
//! a program that answers nothing or may still run, a busy Hexway, one in
//! another session, or a new version that does not start: each names what happened, what stands, and the way out.

// -- Crate Imports --
use super::copy;
use super::model::{Busy, InstallerFacts, RunFailure};
use super::page::{FooterButton, LineLook, Part, button, line};
use super::stop_copy;
use super::target::ButtonId;
use crate::locale::Catalog;
use crate::ui::controls::ButtonKind;

/// The lines and the buttons of `failure`; `None` for one the progress page
/// words itself.
pub(super) fn stop_card(failure: RunFailure, facts: &InstallerFacts, catalog: &Catalog) -> Option<(Vec<Part>, Vec<FooterButton>)> {
    let version = facts.version.as_str();
    // What going back leads to: the version kept, when an earlier one is.
    let installed = facts.way_back.as_deref().or(facts.installed.as_deref()).unwrap_or(version);
    let text = |key| catalog.text(key).to_owned();
    let plain = |id, key| button(id, catalog.text(key), ButtonKind::Plain).escape();
    let try_again = || button(ButtonId::TryAgain, catalog.text(copy::TRY_AGAIN), ButtonKind::Accent).primary();
    let waits = || vec![plain(ButtonId::Cancel, copy::CANCEL), try_again()];
    let ends = || vec![button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Accent).primary().escape()];
    let (first, second, buttons) = match failure {
        RunFailure::Unsaved(busy) => {
            let (first, second) = match busy {
                Busy::Recording => (stop_copy::UNSAVED_RECORDING, stop_copy::UNSAVED_RECORDING_NEXT),
                Busy::Exporting => (stop_copy::UNSAVED_EXPORT, stop_copy::UNSAVED_EXPORT_NEXT),
                _ => (stop_copy::UNSAVED_EDIT, stop_copy::UNSAVED_EDIT_NEXT),
            };
            (text(first), text(second), waits())
        }
        RunFailure::Busy(busy) => {
            let first = match busy {
                Busy::Trial | Busy::KeepOrRevert => stop_copy::STOP_KEEP,
                Busy::Bluetooth => stop_copy::STOP_BLUETOOTH,
                _ => stop_copy::STOP_ROUTINE,
            };
            (text(first), text(stop_copy::STOP_BUSY_NEXT), ends())
        }
        RunFailure::NotAnswering(_) => (text(stop_copy::NOT_ANSWERING), text(stop_copy::NOT_ANSWERING_NEXT), waits()),
        RunFailure::MaybeRunning => (text(stop_copy::MAYBE_RUNNING), text(stop_copy::MAYBE_RUNNING_NEXT), waits()),
        RunFailure::OtherSession => (text(stop_copy::OTHER_SESSION), text(stop_copy::OTHER_SESSION_NEXT), waits()),
        RunFailure::DoesNotStart => {
            let back = catalog.fill(stop_copy::PUT_BACK, [installed]);
            let buttons = vec![
                plain(ButtonId::Close, copy::CLOSE),
                button(ButtonId::TryAgain, catalog.text(copy::TRY_AGAIN), ButtonKind::Plain),
                button(ButtonId::PutBack, &back, ButtonKind::Accent).primary(),
            ];
            (catalog.fill(stop_copy::DOES_NOT_START, [version]), catalog.fill(stop_copy::DOES_NOT_START_NEXT, [installed]), buttons)
        }
        RunFailure::WentBack { opened } => {
            let second = if opened { stop_copy::WENT_BACK_OPENED } else { stop_copy::WENT_BACK_CLOSED };
            (catalog.fill(stop_copy::WENT_BACK, [version, installed]), text(second), ends())
        }
        RunFailure::NotPutBack => (catalog.fill(stop_copy::NOT_PUT_BACK, [installed]), text(stop_copy::NOT_PUT_BACK_NEXT), vec![plain(ButtonId::Close, copy::CLOSE), try_again()]),
        _ => return None,
    };
    Some((vec![line(first, LineLook::Critical), line(second, LineLook::Quiet)], buttons))
}
