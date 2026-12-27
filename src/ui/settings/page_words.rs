//! A row's label and help as the window says them. Words that name a page
//! are templates filled from that page's own name, so a page that moves or
//! is renamed never leaves a row naming the old one: a page's reset, the
//! rows that open another page, and the lines that point to one.

// -- Crate Imports --
use super::pages::Page;
use super::rows::{RowId, RowSpec};
use crate::locale::{Catalog, TemplateKey};

/// `{page}`: the page's name. A page's reset.
const RESET_PAGE_LABEL: TemplateKey<1> = TemplateKey::new("settings.row.reset_page.label", ["page"]);
/// `{page}`: the name of the page the row opens, as the rail names it.
const PAGE_DOOR_LABEL: TemplateKey<1> = TemplateKey::new("settings.row.page_door.label", ["page"]);
const CALENDAR_DOOR_LABEL: TemplateKey<1> = TemplateKey::new("settings.row.calendar_page.label", ["page"]);
const QUICK_SETTINGS_DOOR_LABEL: TemplateKey<1> =
    TemplateKey::new("settings.row.quick_settings_page.label", ["page"]);
const WINDOW_SCOPE_HELP: TemplateKey<1> = TemplateKey::new("settings.row.window_scope.help", ["page"]);
const SCREEN_SIZE_HELP: TemplateKey<1> = TemplateKey::new("settings.row.screen_size.help", ["page"]);
const SCREEN_FORM_HELP: TemplateKey<1> = TemplateKey::new("settings.row.screen_form.help", ["page"]);
const SCREEN_ALIGNMENT_HELP: TemplateKey<1> = TemplateKey::new("settings.row.screen_alignment.help", ["page"]);
const WAY_BACK_HELP: TemplateKey<1> = TemplateKey::new("settings.row.way_back.help", ["page"]);
const FINISH_HELP: TemplateKey<1> = TemplateKey::new("settings.row.finish_get_started.help", ["page"]);

/// Which of a row's words name a page, and which page.
struct PageWords {
    label: Option<TemplateKey<1>>,
    help: Option<TemplateKey<1>>,
    page: Page,
}

const fn label(key: TemplateKey<1>, page: Page) -> Option<PageWords> {
    Some(PageWords {
        label: Some(key),
        help: None,
        page,
    })
}

const fn help(key: TemplateKey<1>, page: Page) -> Option<PageWords> {
    Some(PageWords {
        label: None,
        help: Some(key),
        page,
    })
}

fn page_words(id: RowId) -> Option<PageWords> {
    match id {
        RowId::ResetPage(page) => label(RESET_PAGE_LABEL, page),
        RowId::CustomizeColours => label(PAGE_DOOR_LABEL, Page::Colours),
        RowId::StartButtonPage => label(PAGE_DOOR_LABEL, Page::StartButton),
        RowId::CalendarPage => label(CALENDAR_DOOR_LABEL, Page::Calendar),
        RowId::QuickSettingsPage => label(QUICK_SETTINGS_DOOR_LABEL, Page::QuickSettings),
        RowId::TrayPage => label(PAGE_DOOR_LABEL, Page::Tray),
        RowId::TaskbarPage => label(PAGE_DOOR_LABEL, Page::Taskbar),
        RowId::OpenScreens => label(PAGE_DOOR_LABEL, Page::Screens),
        RowId::WindowScope => help(WINDOW_SCOPE_HELP, Page::Screens),
        RowId::ScreenThickness | RowId::ScreenWidth => help(SCREEN_SIZE_HELP, Page::Appearance),
        RowId::ScreenForm => help(SCREEN_FORM_HELP, Page::Appearance),
        RowId::ScreenAlignment => help(SCREEN_ALIGNMENT_HELP, Page::Bar),
        RowId::WayBack => help(WAY_BACK_HELP, Page::About),
        RowId::FinishGetStarted => help(FINISH_HELP, Page::About),
        _ => None,
    }
}

/// The row's label in `catalog`, its page's name filled in; `None` for a row
/// whose label is a name the model gives.
pub(in crate::ui) fn row_label(spec: &RowSpec, catalog: &Catalog) -> Option<String> {
    match page_words(spec.id) {
        Some(PageWords { label: Some(key), page, .. }) => Some(catalog.fill(key, [catalog.text(page.name())])),
        _ => spec.label.map(|key| catalog.text(key).to_owned()),
    }
}

/// The row's help in `catalog`, its page's name filled in.
pub(in crate::ui) fn row_help(spec: &RowSpec, catalog: &Catalog) -> Option<String> {
    match page_words(spec.id) {
        Some(PageWords { help: Some(key), page, .. }) => Some(catalog.fill(key, [catalog.text(page.name())])),
        _ => spec.help.map(|key| catalog.text(key).to_owned()),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{row_help, row_label};
    use crate::locale::Catalog;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::{RowId, page_rows};

    #[test]
    fn a_page_named_in_a_row_is_the_page_s_own_name_in_every_language() {
        for catalog in [Catalog::english(), Catalog::bundled("fr").expect("bundled")] {
            for page in Page::ALL {
                for spec in page_rows(page) {
                    let label = row_label(spec, catalog).unwrap_or_default();
                    assert!(!label.contains('{'), "{:?}: {label}", spec.id);
                    let help = row_help(spec, catalog).unwrap_or_default();
                    assert!(!help.contains('{'), "{:?}: {help}", spec.id);
                }
            }
            let reset = page_rows(Page::Bar).iter().find(|spec| spec.id == RowId::ResetPage(Page::Bar)).expect("a reset");
            assert!(row_label(reset, catalog).expect("a label").contains(catalog.text(Page::Bar.name())));
        }
    }

    #[test]
    fn each_templated_row_names_the_page_it_means() {
        let table = [
            (RowId::ResetPage(Page::Calendar), Page::Calendar),
            (RowId::CustomizeColours, Page::Colours),
            (RowId::StartButtonPage, Page::StartButton),
            (RowId::CalendarPage, Page::Calendar),
            (RowId::QuickSettingsPage, Page::QuickSettings),
            (RowId::TrayPage, Page::Tray),
            (RowId::TaskbarPage, Page::Taskbar),
            (RowId::OpenScreens, Page::Screens),
            (RowId::WindowScope, Page::Screens),
            (RowId::ScreenThickness, Page::Appearance),
            (RowId::ScreenWidth, Page::Appearance),
            (RowId::ScreenForm, Page::Appearance),
            (RowId::ScreenAlignment, Page::Bar),
            (RowId::WayBack, Page::About),
            (RowId::FinishGetStarted, Page::About),
        ];
        for (row, page) in table {
            assert_eq!(super::page_words(row).map(|words| words.page), Some(page), "{row:?}");
        }
        assert!(super::page_words(RowId::Quit).is_none(), "a row naming no page");
    }

    /// Every `settings.*` text of a catalog file, by its full key.
    fn settings_texts(source: &str) -> Vec<(String, String)> {
        let mut section = String::new();
        let mut texts = Vec::new();
        for line in source.lines().map(str::trim).filter(|line| !line.starts_with('#')) {
            if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
                section = name.to_owned();
            } else if let Some((key, text)) = line.split_once('=') {
                if section.starts_with("settings") {
                    texts.push((format!("{section}.{}", key.trim()), text.trim().to_owned()));
                }
            }
        }
        texts
    }

    #[test]
    fn no_setting_types_a_page_name_or_a_path() {
        // How a sentence points at a page by its name, in each language.
        let english = ["{name} page", "from {name}", "on {name}", "in {name}", "Open {name}", "open {name}", "see {name}"];
        let french = ["page {name}", "depuis {name}", "dans {name}", "sur {name}", "Ouvrez {name}", "ouvrez {name}", "voir {name}"];
        let shipped = [
            ("en", include_str!("../../../locales/en.txt"), english, "Settings, "),
            ("fr", include_str!("../../../locales/fr.txt"), french, "Param\u{e8}tres, "),
        ];
        for (tag, source, around, settings_path) in shipped {
            let catalog = Catalog::bundled(tag).expect("bundled");
            // Start, the bar, the tray, the Start button and the Windows taskbar
            // and the modules are things as well as pages ("Start pages",
            // "pinned on the bar", "Open Hexsnap"): only a path marks them.
            let things = [Page::Start, Page::Bar, Page::Tray, Page::StartButton, Page::Taskbar];
            let a_thing = |page: Page| things.contains(&page) || page.module().is_some();
            let names: Vec<(&str, bool)> = Page::ALL.into_iter().map(|page| (catalog.text(page.name()), a_thing(page))).collect();
            // The Windows Settings app is named, never a path through it.
            let windows_settings = catalog.text(crate::locale::TextKey::new("action.windows_settings"));
            let types_a_page = |text: &str| {
                let text = text.replace(windows_settings, "");
                text.contains(settings_path)
                    || names.iter().any(|(name, thing)| {
                        let words = around.iter().filter(|_| !thing).map(|pattern| pattern.replace("{name}", name));
                        words.chain([format!("{name} > "), format!("> {name}")]).any(|typed| text.contains(&typed))
                    })
            };
            for (key, text) in settings_texts(source) {
                assert!(!types_a_page(&text), "{tag} {key} types a page or a path: {text}");
            }
            let caught = |text: String| assert!(types_a_page(&text), "{tag}: the guard misses {text:?}");
            let keyboard = catalog.text(Page::Keyboard.name());
            let about = catalog.text(Page::About.name());
            match tag {
                "fr" => [format!("Ouvrez {keyboard} pour le changer."), format!("Pour cela, voir {about}.")].map(caught),
                _ => [format!("Open {keyboard} to change it."), format!("For that, see {about}.")].map(caught),
            };
        }
    }
}
