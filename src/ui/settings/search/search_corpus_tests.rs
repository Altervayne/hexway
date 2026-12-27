//! What a person types still finds the row it meant, whatever the row's help
//! says: words that once only a row's help carried, in English and French,
//! each with the row it finds. A help made shorter moves its meaningful words
//! into the row's keywords or its sheet, so none of these stops finding its
//! row. Every row search offers keeps words of its own in every catalog.

// -- Crate Imports --
use super::{search_rows, searched};
use crate::config::StatusIcon;
use crate::locale::Catalog;
use crate::ui::settings::colours::Seed;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::{RowId, home_of, page_rows};

/// A query, the catalog it is typed in, and the row it must find.
const CORPUS: &[(&str, &str, RowId)] = &[
    // Appearance.
    ("alert", "en", RowId::CustomAccent),
    ("stroke", "en", RowId::Accent),
    ("reduced", "en", RowId::Motion),
    ("title", "en", RowId::Width),
    ("glyph letters", "en", RowId::LivingMark),
    ("alerte", "fr", RowId::CustomAccent),
    ("trait", "fr", RowId::Accent),
    ("reduites", "fr", RowId::Motion),
    ("titre", "fr", RowId::Width),
    ("connexion", "fr", RowId::LivingMark),
    // Colours.
    ("light", "en", RowId::Surfaces),
    ("fog", "en", RowId::Surfaces),
    ("light", "en", RowId::Mode),
    ("clair", "fr", RowId::Surfaces),
    ("fog", "fr", RowId::Surfaces),
    ("suivre windows", "fr", RowId::Mode),
    ("selections", "en", RowId::Seed(Seed::Accent)),
    ("outlined", "en", RowId::ObjectColours),
    ("oldest", "en", RowId::AddObjectColour),
    ("selections", "fr", RowId::Seed(Seed::Accent)),
    ("ancienne", "fr", RowId::AddObjectColour),
    // Start button.
    ("compact", "en", RowId::StartButton),
    ("hover", "en", RowId::StartButtonPreview),
    ("centered", "en", RowId::StartButtonSearch),
    ("compact", "fr", RowId::StartButton),
    ("remplissage", "fr", RowId::StartButton),
    ("centree", "fr", RowId::StartButtonSearch),
    // Screens.
    ("plugged", "en", RowId::ScreenBar),
    ("maximized", "en", RowId::KeepStatusVisible),
    ("fullscreen", "en", RowId::AttentionReveal),
    ("arranges", "en", RowId::ScreenMap),
    ("rebranche", "fr", RowId::ScreenBar),
    ("agrandies", "fr", RowId::KeepStatusVisible),
    ("plein ecran", "fr", RowId::AttentionReveal),
    // Bar.
    ("overflows", "en", RowId::WindowButtons),
    ("count", "en", RowId::Grouping),
    ("previews", "en", RowId::PreviewDelay),
    ("compteur", "fr", RowId::Grouping),
    ("deborder", "fr", RowId::WindowButtons),
    // Calendar.
    ("sync", "en", RowId::CalendarFiles),
    ("montreal", "en", RowId::WorldPlace),
    ("synchronise", "fr", RowId::CalendarFiles),
    ("montreal", "fr", RowId::WorldPlace),
    // Quick settings.
    ("inactive", "en", RowId::VolumeWheel),
    ("crash", "en", RowId::BluetoothGuard),
    ("ethernet", "en", RowId::NetworkName),
    ("duplicated", "en", RowId::QuietPresenting),
    ("cable", "en", RowId::StatusIcon(StatusIcon::Network)),
    ("inactives", "fr", RowId::VolumeWheel),
    ("plantage", "fr", RowId::BluetoothGuard),
    ("ethernet", "fr", RowId::NetworkName),
    ("cable", "fr", RowId::StatusIcon(StatusIcon::Network)),
    // Tray.
    ("arrow", "en", RowId::TrayIcons),
    ("fleche", "fr", RowId::TrayIcons),
    // Start.
    ("drags", "en", RowId::LockLayout),
    ("toggles", "en", RowId::StartHotkey),
    ("deposer", "fr", RowId::LockLayout),
    ("premier plan", "fr", RowId::StartHotkey),
    ("bigger picture", "en", RowId::NotchSize),
    ("taille encoche", "fr", RowId::NotchSize),
    // Quick ring.
    ("second ring", "en", RowId::RingItems),
    ("thumb", "en", RowId::RingSideButton),
    ("side button", "en", RowId::RingSideButton),
    ("bouton lateral", "fr", RowId::RingSideButton),
    ("pouce", "fr", RowId::RingSideButton),
    ("bigger", "en", RowId::RingSize),
    ("signposts", "en", RowId::RingShape),
    ("panneaux", "fr", RowId::RingShape),
    ("second anneau", "fr", RowId::RingItems),
    ("anneau", "fr", RowId::RingHotkey),
    // Routines.
    ("wait", "en", RowId::NewRoutine),
    ("search", "en", RowId::NewCommand),
    ("attendre", "fr", RowId::NewRoutine),
    ("recherche", "fr", RowId::NewCommand),
    // Hives.
    ("returns", "en", RowId::PutBackHotkey),
    ("happens", "en", RowId::HiveMode),
    ("portent", "fr", RowId::MemberTabs),
    ("deplacees", "fr", RowId::PutBackHotkey),
    // Keyboard.
    ("comma", "en", RowId::LeaveWinKeyTo),
    ("panel", "en", RowId::TrayHotkey),
    ("virgules", "fr", RowId::LeaveWinKeyTo),
    ("panneau", "fr", RowId::TrayHotkey),
    ("shortcuts", "en", RowId::ShortcutList),
    ("raccourcis", "fr", RowId::ShortcutList),
    // Windows taskbar.
    ("security", "en", RowId::WinKeyShortcuts),
    ("cycles", "en", RowId::WinKeyShortcuts),
    ("paths", "en", RowId::LeaveWinKeyTo),
    ("crashes", "en", RowId::TaskbarWayBack),
    ("explorer", "en", RowId::TaskbarWayBack),
    ("securite", "fr", RowId::WinKeyShortcuts),
    ("defiler", "fr", RowId::WinKeyShortcuts),
    ("plante", "fr", RowId::TaskbarWayBack),
    ("chemins", "fr", RowId::LeaveWinKeyTo),
    // Setup.
    ("lock", "en", RowId::ConfigFile),
    ("pins", "en", RowId::ResetAll),
    ("days", "en", RowId::RemoveUnusedPictures),
    ("cadenas", "fr", RowId::ConfigFile),
    ("epingles", "fr", RowId::ResetAll),
    ("jours", "fr", RowId::RemoveUnusedPictures),
    // About.
    ("menu", "en", RowId::Quit),
    ("translation", "en", RowId::Language),
    ("menu", "fr", RowId::Quit),
    ("anglais", "fr", RowId::Language),
    // Words a shorter help gave to its keywords, one or more per row.
    ("resting", "en", RowId::Accent),
    ("repos", "fr", RowId::Accent),
    ("red", "en", RowId::CustomAccent),
    ("rouge", "fr", RowId::CustomAccent),
    ("checked", "en", RowId::CustomizeColours),
    ("verifies", "fr", RowId::CustomizeColours),
    ("animations", "en", RowId::StartupReveal),
    ("animations", "fr", RowId::CalmOnSaver),
    ("vestibular", "en", RowId::Motion),
    ("glissement", "fr", RowId::Motion),
    ("pointed", "en", RowId::StartButtonPreview),
    ("survol", "fr", RowId::StartButtonPreview),
    ("edges", "en", RowId::ScreenMap),
    ("deplacer", "fr", RowId::ScreenMap),
    ("colours", "en", RowId::ScreenContent),
    ("couleurs", "fr", RowId::ScreenContent),
    ("main", "en", RowId::ScreenWindows),
    ("principale", "fr", RowId::ScreenWindows),
    ("pointer", "en", RowId::AttentionReveal),
    ("pointeur", "fr", RowId::AttentionReveal),
    ("independants", "fr", RowId::EdgeEverywhere),
    ("middle", "en", RowId::HotkeyScreen),
    ("centre", "fr", RowId::HotkeyScreen),
    ("content", "en", RowId::OnTheBar),
    ("contenu", "fr", RowId::OnTheBar),
    ("application", "fr", RowId::QuickSettingsPage),
    ("arrow", "en", RowId::TrayPage),
    ("fleche", "fr", RowId::TrayPage),
    ("adaptive", "en", RowId::WindowButtons),
    ("adaptatif", "fr", RowId::WindowButtons),
    ("taskbar alignment", "en", RowId::Alignment),
    ("center", "en", RowId::Alignment),
    ("alignement de la barre", "fr", RowId::Alignment),
    ("beside status", "en", RowId::MediaPlace),
    ("a cote etat", "fr", RowId::MediaPlace),
    ("link", "en", RowId::Agenda),
    ("lien", "fr", RowId::Agenda),
    ("privacy", "en", RowId::NextEvent),
    ("confidentialite", "fr", RowId::NextEvent),
    ("french", "en", RowId::WorldCities),
    ("anglais", "en", RowId::WorldCities),
    ("anglais", "fr", RowId::WorldCities),
    ("english", "fr", RowId::WorldCities),
    ("status icons", "en", RowId::IndicatorApps),
    ("icones etat", "fr", RowId::IndicatorApps),
    ("icons", "en", RowId::MiddleClick),
    ("icones", "fr", RowId::MiddleClick),
    ("notch", "en", RowId::VolumeWheel),
    ("cran", "fr", RowId::VolumeWheel),
    ("windows sounds", "en", RowId::VolumePerApp),
    ("sons", "fr", RowId::VolumePerApp),
    ("player icon", "en", RowId::MediaTitles),
    ("lecteur", "fr", RowId::MediaTitles),
    ("panel", "en", RowId::HiddenPlayers),
    ("panneau", "fr", RowId::HiddenPlayers),
    ("ordre", "fr", RowId::Band),
    ("virtual machines", "en", RowId::LeaveWinKeyTo),
    ("machines virtuelles", "fr", RowId::LeaveWinKeyTo),
    ("administrator", "en", RowId::WinKeyStart),
    ("administrator", "fr", RowId::WinKeyStart),
    ("administrateur", "fr", RowId::WinKeyStart),
    ("watched", "en", RowId::WinKeyStart),
    ("elevated", "en", RowId::WinKeyStart),
    ("wins", "en", RowId::ConfigFile),
    ("prioritaire", "fr", RowId::ConfigFile),
    ("trust", "en", RowId::ImportSetup),
    ("confiance", "fr", RowId::ImportSetup),
    ("emporter", "fr", RowId::ExportSetup),
    ("prive", "fr", RowId::ExportLines),
    ("verrouillees", "fr", RowId::ImportMode),
    ("folder", "en", RowId::Backups),
    ("dossier", "fr", RowId::Backups),
    ("restore", "en", RowId::RemoveUnusedPictures),
    ("restaurer", "fr", RowId::RemoveUnusedPictures),
    ("hive", "en", RowId::ResetColours),
    ("ruches", "fr", RowId::ResetColours),
    // Modules and each module's page.
    ("erase", "en", RowId::ManageHistory),
    ("extra tools", "en", RowId::ModuleCards),
    ("effacer", "fr", RowId::ManageHistory),
    ("ajouter un module", "fr", RowId::ModuleCards),
    ("eyedropper", "en", RowId::PickHotkey),
    ("css", "en", RowId::CopyFormat),
    ("ruler", "en", RowId::MeasureHotkey),
    ("scaled", "en", RowId::RulerUnit),
    ("magnet", "en", RowId::SnapToEdges),
    ("pipette", "fr", RowId::PickHotkey),
    ("css", "fr", RowId::CopyFormat),
    ("regle", "fr", RowId::MeasureHotkey),
    ("echelle", "fr", RowId::RulerUnit),
    ("magnetisme", "fr", RowId::SnapToEdges),
    // Hexsnap.
    ("prtsc", "en", RowId::PrintScreen),
    ("snipping tool", "en", RowId::SnipOpens),
    ("png", "en", RowId::SaveCaptures),
    ("editor", "en", RowId::AfterCapture),
    ("screenshots", "en", RowId::SaveFolder),
    ("chromium", "en", RowId::FindControls),
    ("capture area", "en", RowId::HexsnapSnapToEdges),
    ("mp4", "en", RowId::RecordFolder),
    ("timer", "en", RowId::Countdown),
    ("mic", "en", RowId::Microphone),
    ("speakers", "en", RowId::SystemSound),
    ("cursor", "en", RowId::Pointer),
    ("click", "en", RowId::Clicks),
    ("ring", "en", RowId::Clicks),
    ("impr", "fr", RowId::PrintScreen),
    ("outil capture", "fr", RowId::SnipOpens),
    ("png", "fr", RowId::SaveCaptures),
    ("editeur", "fr", RowId::AfterCapture),
    ("apres", "fr", RowId::AfterCapture),
    ("images", "fr", RowId::SaveFolder),
    ("reperer", "fr", RowId::FindControls),
    ("zone", "fr", RowId::HexsnapSnapToEdges),
    ("videos", "fr", RowId::RecordFolder),
    ("minuterie", "fr", RowId::Countdown),
    ("micro", "fr", RowId::Microphone),
    ("haut-parleurs", "fr", RowId::SystemSound),
    ("curseur", "fr", RowId::Pointer),
    ("clic", "fr", RowId::Clicks),
    ("anneau", "fr", RowId::Clicks),
];

#[test]
fn each_word_a_person_types_finds_its_row_in_its_language() {
    let lost: Vec<String> = CORPUS
        .iter().chain(super::board_corpus_tests::BOARD_CORPUS)
        .filter(|(query, tag, row)| {
            let catalog = Catalog::bundled(tag).expect("bundled");
            !search_rows(query, catalog).iter().any(|hit| hit.spec.id == *row)
        })
        .map(|(query, tag, row)| format!("{tag} {query:?} -> {row:?}"))
        .collect();
    assert!(lost.is_empty(), "no longer found:\n{}", lost.join("\n"));
}

#[test]
fn the_corpus_holds_words_for_every_searched_page_in_both_languages() {
    let page_of = |row: RowId| {
        Page::ALL
            .into_iter()
            .find(|page| page_rows(*page).iter().any(|spec| spec.id == row) && home_of(row).is_none_or(|home| home == *page))
    };
    for page in Page::ALL.into_iter().filter(|page| *page != Page::GetStarted) {
        for tag in ["en", "fr"] {
            let count = CORPUS.iter().chain(super::board_corpus_tests::BOARD_CORPUS).filter(|(_, language, row)| *language == tag && page_of(*row) == Some(page)).count();
            let own = page_rows(page).iter().filter(|spec| searched(spec.id) && page_of(spec.id) == Some(page)).count();
            let least = own.min(2);
            assert!(count >= least, "{tag} {page:?}: {count} words");
        }
    }
}

#[test]
fn every_row_search_offers_keeps_words_of_its_own_in_every_catalog() {
    for tag in crate::locale::offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for page in Page::ALL.into_iter().filter(|page| *page != Page::GetStarted) {
            for spec in page_rows(page).iter().filter(|spec| searched(spec.id)) {
                assert!(!catalog.text(spec.keywords).trim().is_empty(), "{tag} {:?} has no keywords", spec.id);
            }
        }
    }
}
