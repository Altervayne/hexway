//! The installer window's words measured with the real fonts in every
//! shipped language, English with room for a longer translation: every
//! footer's start and buttons in one band, every confirm's two answers in
//! one row, the window's name in its caption. Then every page is drawn, in
//! both styles and on a short screen, so a page that cannot draw fails here
//! rather than on the person's screen.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::InstallerView;
use super::confirm::{ConfirmId, confirm_words};
use super::footer::language_choices;
use super::model::{
    Busy, FinishCase, FinishProblem, FolderRefusal, FolderRefused, InstallerFacts, InstallerFlow, InstallerModel,
    InstallerPage, InstallerProgram, LeftBehind, LinkMissing, LinksMissing, ModuleOffer, ModulesUndone, NoUpdate, NotOpened, ProgressStep, RunFailure,
    RunProgress, SettingsEnd, TaskbarEnd,
};
use super::page::{Choices, FooterStart, page_spec};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LogicalSize, RenderDevice, TextStyle};
use crate::ui::controls::ButtonKind;

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;
/// The same on the modules page and the pages that open it.
const UPDATE_TOOLS_ROOM: f32 = 1.2;
/// The footer's room between its insets, and the gap the start keeps.
const FOOTER_ROOM: f32 = 600.0 - 64.0;
const START_GAP: f32 = 16.0;

fn shipped() -> Vec<(&'static Catalog, f32)> {
    crate::locale::offered_languages()
        .map(|tag| (Catalog::bundled(tag).expect("bundled"), if tag == "en" { TRANSLATION_ROOM } else { 1.0 }))
        .collect()
}

/// Every reason a folder is refused.
const FOLDER_REFUSALS: [FolderRefusal; 20] = [
    FolderRefusal::Network,
    FolderRefusal::Removable,
    FolderRefusal::HardLinks,
    FolderRefusal::Administrator,
    FolderRefusal::Shared,
    FolderRefusal::MadeElsewhere,
    FolderRefusal::BadName,
    FolderRefusal::CannotReach,
    FolderRefusal::Settings,
    FolderRefusal::Roams,
    FolderRefusal::LowRights,
    FolderRefusal::Temp,
    FolderRefusal::OneDrive,
    FolderRefusal::OwnFiles,
    FolderRefusal::OtherProgram,
    FolderRefusal::OtherAccount,
    FolderRefusal::NotWritable,
    FolderRefusal::NotEmpty,
    FolderRefusal::Link,
    FolderRefusal::TooLong,
];

/// A model of every page and case the window shows.
fn every_model() -> Vec<InstallerModel> {
    let facts = InstallerFacts {
        version: "1.10.10".to_owned(),
        installed: Some("1.10.9".to_owned()),
        folder: r"C:\Users\Someone With A Long Name\AppData\Local\Programs\Hexway".to_owned(),
        size: 9_169_920,
        drive: r"C:\".to_owned(),
        free: Some(4_300_000),
        space_short: true,
        unfinished: true,
        running: true,
        holding: true,
        other_folder: Some(r"F:\Dev\hexway\target\release".to_owned()),
        run_other: true,
        sign_in_this: true,
        history_there: true,
        copies_there: true,
        busy: Some(Busy::KeepOrRevert),
        bluetooth_guard: true,
        download_page: true,
        way_back: Some("1.10.8".to_owned()),
        ..InstallerFacts::default()
    };
    let steps = vec![ProgressStep::Check, ProgressStep::Copy, ProgressStep::Close, ProgressStep::ShortcutsUpdate, ProgressStep::Reopen];
    let progress = |index, failure| InstallerPage::Progress(RunProgress { steps: steps.clone(), index, fraction: 0.4, lock_from: 3, failure });
    let mut pages = vec![InstallerPage::Damaged, InstallerPage::WayBack, InstallerPage::First, progress(1, None), progress(3, None)];
    let mut placing = steps.clone();
    placing[3] = ProgressStep::Placing;
    pages.push(InstallerPage::Progress(RunProgress { steps: placing, index: 3, fraction: 0.4, lock_from: 3, failure: None }));
    let kinds = [Busy::Recording, Busy::Exporting, Busy::UnsavedEdit, Busy::Routine, Busy::Trial, Busy::Bluetooth];
    let mut failures = vec![RunFailure::NotQuitting, RunFailure::InUse, RunFailure::SavePoint, RunFailure::DiskFull, RunFailure::Other];
    failures.extend([RunFailure::OtherSession, RunFailure::DoesNotStart, RunFailure::NotPutBack]);
    failures.extend([RunFailure::MaybeRunning, RunFailure::NotAnswering(Busy::UnsavedEdit)]);
    failures.extend([true, false].map(|opened| RunFailure::WentBack { opened }));
    failures.extend(kinds.into_iter().flat_map(|busy| [RunFailure::Unsaved(busy), RunFailure::Busy(busy)]));
    pages.extend(failures.into_iter().map(|failure| progress(2, Some(failure))));
    pages.extend([NoUpdate::Same, NoUpdate::Newer, NoUpdate::NotInstalled].map(InstallerPage::NoUpdate));
    let problems = [
        None,
        Some(FinishProblem::Breakaway),
        Some(FinishProblem::NotOpened(NotOpened::Blocked)),
        Some(FinishProblem::NotOpened(NotOpened::Removed)),
    ];
    let missing = LinksMissing { start_menu: Some(LinkMissing::Blocked), desktop: Some(LinkMissing::Failed) };
    let undone = ModulesUndone { not_added: true, history_left: true, history_linked: true, left_out: true };
    for problem in problems {
        pages.push(InstallerPage::Finish(FinishCase { problem, ..FinishCase::default() }));
        pages.push(InstallerPage::Finish(FinishCase { reopened: true, ended: true, problem, missing, modules: undone, ..FinishCase::default() }));
        pages.push(InstallerPage::Finish(FinishCase { problem, missing, no_start_entry: true, ..FinishCase::default() }));
    }
    let mut models = Vec::new();
    let refused = |refusal| FolderRefused { refusal, folder: facts.folder.clone(), shown: false };
    let mut every_facts = vec![facts.clone(), InstallerFacts { unreachable: Some(facts.folder.clone()), ..facts.clone() }];
    every_facts.extend(FOLDER_REFUSALS.map(|refusal| InstallerFacts { refused: Some(refused(refusal)), ..facts.clone() }));
    for flow in [InstallerFlow::Install, InstallerFlow::Update, InstallerFlow::Repair, InstallerFlow::Older] {
        for page in &pages {
            models.push(InstallerModel { program: InstallerProgram::Setup, flow, page: page.clone(), facts: facts.clone() });
        }
    }
    for facts in every_facts {
        models.push(InstallerModel { program: InstallerProgram::Setup, flow: InstallerFlow::Install, page: InstallerPage::First, facts });
    }
    // The same version from another build: an update with its own lines.
    let other_build = InstallerFacts { installed: Some(facts.version.clone()), other_build: true, ..facts.clone() };
    for page in &pages {
        models.push(InstallerModel {
            program: InstallerProgram::Setup,
            flow: InstallerFlow::Update,
            page: page.clone(),
            facts: other_build.clone(),
        });
    }
    let uninstaller = |page| InstallerModel {
        program: InstallerProgram::Uninstaller,
        flow: InstallerFlow::Uninstall,
        page,
        facts: facts.clone(),
    };
    let refused = SettingsEnd::NotRecycled(vec![facts.folder.clone(), facts.folder.clone()]);
    models.extend([
        uninstaller(InstallerPage::First),
        uninstaller(progress(0, None)),
        uninstaller(progress(0, Some(RunFailure::NotQuitting))),
        uninstaller(progress(2, Some(RunFailure::TaskbarBusy { goes_on_next: true }))),
        uninstaller(progress(2, Some(RunFailure::TaskbarUnchecked { goes_on_next: false }))),
        uninstaller(progress(2, Some(RunFailure::TaskbarUnchecked { goes_on_next: true }))),
        uninstaller(progress(2, Some(RunFailure::Other))),
        uninstaller(progress(2, Some(RunFailure::OtherStillRecording))),
        uninstaller(InstallerPage::Done {
            settings: refused,
            taskbar: TaskbarEnd::AutoHideNotBack,
            left: LeftBehind { folder: Some(facts.folder.clone()), other_sign_in: true, recording: true },
        }),
    ]);
    models
}

/// The boxes that show the most: every quiet line under the last option.
fn every_choice() -> Choices {
    Choices {
        start_menu: false,
        desktop: false,
        start_with_windows: true,
        open_now: true,
        look_for_updates: false,
        remove_settings: true,
        sheet: true,
        fresh_links: None,
        modules: 0,
        delete_history: true,
        tools: false,
    }
}

/// A first page of `flow` over facts that carry every module, installed.
fn with_hexpick(flow: InstallerFlow) -> InstallerModel {
    let hexpick = ModuleOffer { token: "hexpick", name: "Hexpick", size: Some(1_468_006), installed: true, offered: true, asks_again: false, used_here: false };
    let hexsnap = ModuleOffer { token: "hexsnap", name: "Hexsnap", size: Some(3_145_728), installed: true, offered: true, asks_again: false, used_here: false };
    let hexspan = ModuleOffer { token: "hexspan", name: "Hexspan", size: Some(943_718), installed: true, offered: true, asks_again: false, used_here: false };
    let hexboard = ModuleOffer { token: "hexboard", name: "Hexboard", size: None, installed: true, offered: true, asks_again: false, used_here: false };
    let modules = vec![hexpick, hexsnap, hexspan, hexboard];
    let facts = InstallerFacts { version: "1.1.0".to_owned(), modules, history_there: true, ..InstallerFacts::default() };
    InstallerModel { program: InstallerProgram::Setup, flow, page: InstallerPage::First, facts }
}

#[test]
fn the_modules_footers_fit_their_band_and_the_page_draws() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let switch: f32 = language_choices().iter().map(|(_, name)| measure(name, TextStyle::Body).ceil() + 24.0).sum::<f32>() + 6.0;
    let mut over = Vec::new();
    for (catalog, growth) in shipped() {
        for flow in [InstallerFlow::Install, InstallerFlow::Update, InstallerFlow::Repair] {
            for tools in [false, true] {
                let choices = Choices { tools, modules: 0, ..every_choice() };
                let spec = page_spec(&with_hexpick(flow), choices, catalog);
                let buttons: f32 = spec
                    .buttons
                    .iter()
                    .map(|shown| {
                        let style = if shown.kind == ButtonKind::Accent { TextStyle::CaptionStrong } else { TextStyle::Caption };
                        (measure(&shown.label, style) + 24.0).ceil() + 8.0
                    })
                    .sum();
                // The update and repair pages' four controls leave room for
                // a translation a fifth longer than English, not a third.
                let width = (switch + START_GAP + buttons) * growth.min(UPDATE_TOOLS_ROOM);
                if width > FOOTER_ROOM {
                    over.push(format!("{} {flow:?} tools {tools}: the footer needs {width}", catalog.tag()));
                }
                let mut view = InstallerView::new(with_hexpick(flow), catalog, BarStyle::Premium, Duration::from_millis(500));
                view.choices = choices;
                device
                    .draw_pixels(600, 96, |context| view.draw(context, &Palette::CORRIDOR))
                    .unwrap_or_else(|error| panic!("{} {flow:?}: {error}", catalog.tag()));
            }
        }
    }
    assert!(over.is_empty(), "{}", over.join("\n"));
}

#[test]
fn every_footer_and_every_confirm_fits_its_band() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let button = |label: &str, kind| {
        let style = if kind == ButtonKind::Accent { TextStyle::CaptionStrong } else { TextStyle::Caption };
        (measure(label, style) + 24.0).ceil()
    };
    let switch: f32 = language_choices().iter().map(|(_, name)| measure(name, TextStyle::Body).ceil() + 24.0).sum::<f32>() + 6.0;
    let choices = every_choice();
    for (catalog, growth) in shipped() {
        for model in every_model() {
            let spec = page_spec(&model, choices, catalog);
            let buttons: f32 = spec.buttons.iter().map(|shown| button(&shown.label, shown.kind) + 8.0).sum();
            let start = match &spec.start {
                FooterStart::None => 0.0,
                FooterStart::Language => switch + START_GAP,
                FooterStart::Reason(words) => 20.0 + measure(words, TextStyle::Caption) + START_GAP,
            };
            let width = (start + buttons) * growth;
            assert!(width <= FOOTER_ROOM, "{} {:?} {:?}: the footer needs {width}", catalog.tag(), model.flow, model.page);
        }
        let model = &every_model()[0];
        for id in [ConfirmId::Cancel, ConfirmId::End, ConfirmId::Older, ConfirmId::Remove] {
            let words = confirm_words(id, model, catalog);
            let width = (button(&words.yes, ButtonKind::Critical) + 8.0 + button(&words.no, ButtonKind::Plain)) * growth;
            assert!(width <= FOOTER_ROOM, "{} {id:?}: the answers need {width}", catalog.tag());
        }
        for title in [super::copy::SETUP_WINDOW, super::copy::UNINSTALLER_WINDOW] {
            let width = measure(catalog.text(title), TextStyle::Caption) * growth;
            assert!(width <= 600.0 - 92.0 - 8.0 - 42.0, "{} {}: {width}", catalog.tag(), title.key());
        }
    }
}

#[test]
fn every_page_draws_in_both_styles_and_on_a_short_screen() {
    let device = RenderDevice::new().expect("a render device");
    for (catalog, _) in shipped() {
        for model in every_model() {
            for (style, height) in [(BarStyle::Premium, 472.0), (BarStyle::Console, 416.0)] {
                let mut view = InstallerView::new(model.clone(), catalog, style, Duration::from_millis(500));
                view.set_size(LogicalSize { width: 600.0, height });
                view.choices = every_choice();
                device
                    .draw_pixels(600, 96, |context| view.draw(context, &Palette::CORRIDOR))
                    .unwrap_or_else(|error| panic!("{} {:?} {style:?}: {error}", catalog.tag(), model.page));
                assert!(view.body.bottom <= height && view.body.top == 40.0, "{:?}", view.body);
            }
        }
    }
}
