//! Get started, the first run's page, and the setup rows About shares with
//! it: the page sits at the top of the rail only while it shows; "Start
//! empty instead", "Open Screens", Start with Windows, "Done", and About's
//! way back to the page; and Setup's export review and import preview. Each
//! hands the application what it asks for. An import that replaces pages
//! and tiles asks through the inline confirm first.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::pages::Page;
use super::rows::RowId;
use super::target::Target;
use crate::locale::Catalog;
use crate::ui::copy::Phrase;
use crate::ui::start::Arming;

impl SettingsView {
    /// The pages the rail lists with their own entry, in order, About last:
    /// Get started first while it shows. Subpages hang under their parent.
    pub(in crate::ui) fn rail_pages(&self) -> Vec<Page> {
        Page::ALL
            .into_iter()
            .filter(|page| *page != Page::GetStarted || self.model.get_started)
            .filter(|page| page.parent().is_none())
            .collect()
    }

    /// What activating a Get started or setup row does; `None` for a target
    /// that is not one.
    pub(in crate::ui) fn setup_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        if let Some(outcome) = self
            .colours_activate(target)
            .or_else(|| self.start_button_activate(target))
        {
            return Some(outcome);
        }
        let act = SettingsOutcome::action;
        Some(match target {
            Target::Button(RowId::StartEmpty) => act(SettingsAction::StartEmpty),
            Target::Button(RowId::FinishGetStarted) => act(SettingsAction::FinishGetStarted),
            Target::Button(RowId::ShowGetStarted) => act(SettingsAction::ShowGetStarted),
            Target::Button(RowId::ExportSetup) => act(SettingsAction::ExportSetup),
            Target::Button(RowId::ImportSetup) => act(SettingsAction::ImportSetup),
            Target::Line(RowId::ExportParts, index) => act(SettingsAction::ExportPart(index)),
            Target::Button(RowId::ExportSave) => act(SettingsAction::SaveExport),
            Target::Button(RowId::ExportCancel) => act(SettingsAction::CancelExport),
            Target::Segment(RowId::ImportMode, index) => {
                act(SettingsAction::ImportPagesReplace(index == 1))
            }
            Target::Button(RowId::ImportConfirm) => {
                let asks = self
                    .model
                    .import_preview
                    .as_ref()
                    .is_some_and(|preview| preview.replace && !preview.removes.is_empty());
                if !asks {
                    return Some(act(SettingsAction::ConfirmImport));
                }
                let row = RowId::ImportConfirm;
                self.confirm = Some((row, Arming::begin(Instant::now(), false)));
                self.focus = Some(Target::ConfirmNo(row));
                self.focus_visible = true;
                SettingsOutcome::redraw(true)
            }
            Target::Button(RowId::ImportCancel) => act(SettingsAction::CancelImport),
            Target::Button(RowId::RemoveUnusedPictures) => act(SettingsAction::RemoveUnusedPictures),
            Target::Button(RowId::RestorePictures) => act(SettingsAction::RestorePictures),
            Target::Button(RowId::StartButtonPicture) => act(SettingsAction::PickStartButtonPicture),
            Target::Toggle(RowId::StartWithWindows) => match self.model.start_with_windows {
                Some(on) => act(SettingsAction::StartWithWindows(!on)),
                None => SettingsOutcome::unchanged(),
            },
            _ => return None,
        })
    }
}

/// The lines of an export review's or an import preview's list row, each
/// with its word: a part's take or leave, else none.
pub(in crate::ui) fn setup_file_lines<'a>(
    model: &SettingsModel,
    id: RowId,
    catalog: &'a Catalog,
) -> Vec<(String, String, &'a str)> {
    let lines = |lines: &[String]| -> Vec<(String, String, &'a str)> {
        lines
            .iter()
            .map(|line| (line.clone(), String::new(), ""))
            .collect()
    };
    match (id, &model.export_review, &model.import_preview) {
        (RowId::ExportParts, Some(review), _) => review
            .parts
            .iter()
            .map(|(part, taken)| {
                let (state, verb) = if *taken {
                    (copy::PART_IN, copy::PART_LEAVE)
                } else {
                    (copy::PART_OUT, copy::PART_TAKE)
                };
                let name = catalog.text(copy::part_name(*part)).to_owned();
                (name, catalog.text(state).to_owned(), catalog.text(verb))
            })
            .collect(),
        (RowId::ExportLines, Some(review), _) => lines(&review.lines),
        (RowId::ImportLines, _, Some(preview)) => lines(&preview.lines),
        _ => Vec::new(),
    }
}

/// The handover row's help: what `config.ini` holds, or why it stays.
pub(in crate::ui) fn handover_help(model: &SettingsModel, catalog: &Catalog) -> String {
    let Some(facts) = model.handover else {
        return String::new();
    };
    if facts.screens {
        return catalog.text(copy::HANDOVER_SCREENS).to_owned();
    }
    Phrase::new(copy::HANDOVER_HOLDS)
        .with_phrase(
            "settings",
            Phrase::counted(copy::HANDOVER_SETTINGS, facts.settings),
        )
        .with_phrase(
            "launchers",
            Phrase::counted(copy::HANDOVER_LAUNCHERS, facts.launchers),
        )
        .render(catalog)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::ui::settings::SettingsView;
    use crate::ui::settings::outcome::SettingsAction;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::test_model::model;
    use std::time::Instant;

    #[test]
    fn get_started_is_on_the_rail_only_while_it_shows() {
        let view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
        assert!(!view.rail_pages().contains(&Page::GetStarted));
        let mut shown = model();
        shown.get_started = true;
        let view = SettingsView::new(shown, BarStyle::Premium, Catalog::english());
        assert_eq!(view.rail_pages().first(), Some(&Page::GetStarted));
    }

    #[test]
    fn start_with_windows_asks_for_the_other_state_and_waits_when_unknown() {
        let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
        let toggle = Target::Toggle(RowId::StartWithWindows);
        assert_eq!(
            view.activate(toggle, Instant::now()).action,
            SettingsAction::StartWithWindows(true)
        );
        let mut unknown = model();
        unknown.start_with_windows = None;
        let mut view = SettingsView::new(unknown, BarStyle::Premium, Catalog::english());
        assert_eq!(
            view.activate(toggle, Instant::now()).action,
            SettingsAction::None
        );
    }

    #[test]
    fn the_switch_says_when_another_copy_starts_at_sign_in_too() {
        let english = Catalog::english();
        let help = |model: &crate::ui::settings::SettingsModel| {
            let spec = crate::ui::settings::rows::spec_of(RowId::StartWithWindows).expect("a row");
            crate::ui::settings::content::row_text(model, spec, None, (false, Page::About, 0), english).help
        };
        let mut model = model();
        assert_eq!(help(&model), "Hexway starts when you sign in.");
        model.start_with_windows_other = true;
        assert_eq!(help(&model), "Another copy of Hexway also starts when you sign in.");
        model.start_with_windows = None;
        assert_eq!(help(&model), "Windows did not say whether Hexway starts with it.", "unknown says so first");
    }

    #[test]
    fn done_ends_get_started_and_nothing_else_writes_from_the_page() {
        let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
        let now = Instant::now();
        let done = view.activate(Target::Button(RowId::FinishGetStarted), now);
        assert_eq!(done.action, SettingsAction::FinishGetStarted);
        let screens = view.activate(Target::Button(RowId::OpenScreens), now);
        assert_eq!(screens.action, SettingsAction::None);
        assert_eq!(view.page, Page::Screens, "a door to the page");
    }

    #[test]
    fn the_review_and_the_preview_show_only_while_open_and_ask_for_what_they_say() {
        use crate::config::BundlePart;
        use crate::ui::settings::model::{ExportReview, ImportPreview};
        use crate::ui::settings::row_rule::row_shown;
        let closed = model();
        for row in [
            RowId::ExportParts,
            RowId::ExportSave,
            RowId::ImportLines,
            RowId::ImportMode,
        ] {
            assert!(!row_shown(&closed, Page::Setup, 0, row), "{row:?}");
        }
        let mut open = model();
        open.export_review = Some(ExportReview {
            parts: BundlePart::ALL.iter().map(|part| (*part, false)).collect(),
            lines: vec!["notepad.exe".to_owned()],
        });
        open.import_preview = Some(ImportPreview {
            lines: vec!["Adds 1 page.".to_owned()],
            has_pages: true,
            replace: false,
            removes: String::new(),
            can_import: true,
        });
        for row in [
            RowId::ExportParts,
            RowId::ExportCancel,
            RowId::ImportLines,
            RowId::ImportMode,
        ] {
            assert!(row_shown(&open, Page::Setup, 0, row), "{row:?}");
        }
        let lines = super::setup_file_lines(&open, RowId::ExportParts, Catalog::english());
        assert_eq!(lines.len(), BundlePart::ALL.len());
        assert!(lines.iter().all(|(_, _, verb)| !verb.is_empty()));
        let shown = super::setup_file_lines(&open, RowId::ExportLines, Catalog::english());
        assert!(shown.iter().all(|(_, _, verb)| verb.is_empty()));
        let mut view = SettingsView::new(open, BarStyle::Premium, Catalog::english());
        let now = Instant::now();
        let asked = [
            (
                Target::Line(RowId::ExportParts, 5),
                SettingsAction::ExportPart(5),
            ),
            (
                Target::Button(RowId::ExportSave),
                SettingsAction::SaveExport,
            ),
            (
                Target::Segment(RowId::ImportMode, 1),
                SettingsAction::ImportPagesReplace(true),
            ),
            (
                Target::Button(RowId::ImportConfirm),
                SettingsAction::ConfirmImport,
            ),
            (
                Target::Button(RowId::ImportCancel),
                SettingsAction::CancelImport,
            ),
        ];
        for (target, action) in asked {
            assert_eq!(view.activate(target, now).action, action);
        }
    }

    #[test]
    fn a_replacing_import_asks_first_and_an_adding_one_does_not() {
        use crate::ui::settings::model::ImportPreview;
        let preview = |replace: bool, removes: &str| {
            let mut open = model();
            open.import_preview = Some(ImportPreview {
                lines: vec!["Adds 1 page.".to_owned()],
                has_pages: true,
                replace,
                removes: removes.to_owned(),
                can_import: true,
            });
            SettingsView::new(open, BarStyle::Premium, Catalog::english())
        };
        let confirm = Target::Button(RowId::ImportConfirm);
        let now = Instant::now();
        let mut adding = preview(false, "");
        assert_eq!(adding.activate(confirm, now).action, SettingsAction::ConfirmImport);
        let mut empty = preview(true, "");
        assert_eq!(empty.activate(confirm, now).action, SettingsAction::ConfirmImport);
        let mut replacing = preview(true, "2 pages, 9 tiles");
        assert_eq!(replacing.activate(confirm, now).action, SettingsAction::None);
        let (question, _) = super::super::inline_confirm::question_of(
            &replacing.model,
            RowId::ImportConfirm,
            Catalog::english(),
        );
        assert!(question.contains("2 pages, 9 tiles"), "{question}");
        let later = now + std::time::Duration::from_secs(1);
        let yes = Target::ConfirmYes(RowId::ImportConfirm);
        assert_eq!(replacing.activate(yes, later).action, SettingsAction::ConfirmImport);
    }
}
