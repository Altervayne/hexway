//! The progress page: its title for the run, the bar with the step under
//! way, the note that the Windows taskbar shows for a moment during an
//! update, and Cancel, which can no longer stop the run once its files are
//! being swapped, nor ever once an uninstall started. A failure stops the
//! line and shows its card: what went wrong and what still stands, with the
//! way out it offers.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFlow, InstallerModel, InstallerProgram, ProgressStep, RunFailure, RunProgress};
use super::page::{FooterStart, LineLook, PageSpec, ProgressSpec, button, empty_page, line};
use super::progress_stops::stop_card;
use super::target::ButtonId;
use crate::locale::Catalog;
use crate::ui::controls::ButtonKind;

/// The progress page's title for `flow`.
fn progress_title(flow: InstallerFlow, catalog: &Catalog) -> &str {
    catalog.text(match flow {
        InstallerFlow::Install | InstallerFlow::Older => copy::PROGRESS_INSTALL,
        InstallerFlow::Update => copy::PROGRESS_UPDATE,
        InstallerFlow::Repair => copy::PROGRESS_REPAIR,
        InstallerFlow::Uninstall => copy::PROGRESS_UNINSTALL,
    })
}

fn step_words(step: ProgressStep, catalog: &Catalog) -> &str {
    catalog.text(match step {
        ProgressStep::Check => copy::STEP_CHECK,
        ProgressStep::Copy => copy::STEP_COPY,
        ProgressStep::Close => copy::STEP_CLOSE,
        ProgressStep::Shortcuts => copy::STEP_SHORTCUTS,
        ProgressStep::ShortcutsUpdate => copy::STEP_SHORTCUTS_REPAIR,
        ProgressStep::Placing => copy::STEP_FINISHING,
        ProgressStep::Reopen => copy::STEP_REOPEN,
        ProgressStep::TaskbarBack => copy::STEP_TASKBAR_BACK,
        ProgressStep::Remove => copy::STEP_REMOVE,
        ProgressStep::Recycle => copy::STEP_RECYCLE,
    })
}

/// The progress page for `progress`.
pub(super) fn progress_page(model: &InstallerModel, progress: &RunProgress, catalog: &Catalog) -> PageSpec {
    let facts = &model.facts;
    let uninstalling = model.program == InstallerProgram::Uninstaller;
    let mut page = empty_page(progress_title(model.flow, catalog).to_owned());
    let count = progress.steps.len().max(1) as f32;
    let step = progress.steps.get(progress.index.min(progress.steps.len().saturating_sub(1))).copied();
    // A failure past Closing Hexway has put the old one back: the step it
    // stopped on would be stale.
    let step_shown = matches!(
        progress.failure,
        None | Some(RunFailure::NotQuitting | RunFailure::Unsaved(_) | RunFailure::NotAnswering(_) | RunFailure::DoesNotStart | RunFailure::TaskbarBusy { .. } | RunFailure::TaskbarUnchecked { .. })
    );
    let note_shown = facts.holding && !uninstalling && progress.failure.is_none();
    page.progress = Some(ProgressSpec {
        fraction: ((progress.index as f32 + progress.fraction) / count).clamp(0.0, 1.0),
        step: step.filter(|_| step_shown).map(|step| step_words(step, catalog).to_owned()),
        note: note_shown.then(|| catalog.text(copy::PROGRESS_TASKBAR).to_owned()),
    });
    let installed = facts.installed.clone().unwrap_or_else(|| facts.version.clone());
    let fill = |key| catalog.fill(key, [installed.as_str()]);
    let nothing_or_works = if model.flow == InstallerFlow::Install {
        catalog.text(copy::NOTHING_INSTALLED).to_owned()
    } else {
        fill(copy::STILL_WORKS)
    };
    let close = || button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Plain).escape();
    let try_again = || button(ButtonId::TryAgain, catalog.text(copy::TRY_AGAIN), ButtonKind::Accent).primary();
    let cancel = || button(ButtonId::Cancel, catalog.text(copy::CANCEL), ButtonKind::Plain).escape();
    let failure = |first: String, second: String| {
        vec![line(first, LineLook::Critical), line(second, LineLook::Quiet)]
    };
    if let Some((lines, buttons)) = progress.failure.and_then(|failure| stop_card(failure, facts, catalog)) {
        (page.failure, page.buttons) = (lines, buttons);
        return page;
    }
    match progress.failure {
        Some(RunFailure::NotQuitting) => {
            let second = if uninstalling { copy::NOTHING_REMOVED } else { copy::STILL_RUNNING };
            page.failure = failure(catalog.text(copy::NOT_RESPONDING).to_owned(), fill(second));
            page.buttons = vec![
                cancel(),
                button(ButtonId::End, catalog.text(copy::END_HEXWAY), ButtonKind::Critical),
                try_again(),
            ];
            // An update never ends Hexway.
            page.buttons.retain(|button| !facts.updating || button.id != ButtonId::End);
        }
        Some(stop @ (RunFailure::TaskbarBusy { .. } | RunFailure::TaskbarUnchecked { .. })) => {
            let (first, second) = match stop {
                RunFailure::TaskbarUnchecked { goes_on_next: true } => (copy::TASKBAR_STILL_UNCHECKED, copy::TASKBAR_UNCHECKED_LAST),
                RunFailure::TaskbarUnchecked { .. } => (copy::TASKBAR_UNCHECKED, copy::TASKBAR_BUSY_AGAIN),
                RunFailure::TaskbarBusy { goes_on_next: true } => (copy::TASKBAR_BUSY, copy::TASKBAR_BUSY_LAST),
                _ => (copy::TASKBAR_BUSY, copy::TASKBAR_BUSY_AGAIN),
            };
            page.failure = failure(catalog.text(first).to_owned(), catalog.text(second).to_owned());
            page.buttons = vec![cancel(), try_again()];
        }
        Some(RunFailure::InUse) => {
            page.failure = failure(catalog.text(copy::IN_USE).to_owned(), fill(copy::UPDATE_KEPT));
            page.buttons = vec![cancel(), try_again()];
        }
        Some(RunFailure::SavePoint) => {
            page.failure = failure(catalog.text(copy::SAVE_POINT).to_owned(), fill(copy::REOPENED));
            page.buttons = vec![close(), try_again()];
        }
        Some(RunFailure::DiskFull) => {
            page.failure = failure(catalog.text(copy::DISK_FILLED).to_owned(), nothing_or_works);
            page.buttons = vec![button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Accent).primary().escape()];
        }
        Some(stop) => {
            page.failure = if uninstalling {
                let recording = (stop == RunFailure::OtherStillRecording).then_some((copy::STILL_RECORDING, LineLook::Quiet));
                let lines = std::iter::once((copy::UNINSTALL_OTHER, LineLook::Critical)).chain(recording);
                lines.map(|(key, look)| line(catalog.text(key).to_owned(), look)).collect()
            } else {
                failure(catalog.text(copy::OTHER).to_owned(), nothing_or_works)
            };
            page.buttons = vec![button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Accent).primary().escape()];
        }
        None => {
            // An uninstall runs to its end once started: every step can run
            // again, none can be undone half way.
            let locked = uninstalling || progress.index >= progress.lock_from;
            page.buttons = vec![cancel().disabled(locked)];
            if locked {
                page.start = FooterStart::Reason(catalog.text(copy::NO_CANCEL).to_owned());
            }
        }
    }
    page
}

