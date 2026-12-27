//! About's Licences group: Hexway's licence and the third-party notices, the
//! files Setup placed beside the programs, and the source code's page. A copy
//! without a file has its row wait, and says so; with no page of the source
//! code, its row is absent.

// -- Crate Imports --
use super::super::outcome::SettingsAction;

/// A row of the group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum LicenceRow {
    Hexway,
    ThirdParty,
    Source,
}

/// What the rows open, each `None` when there is nothing to open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LicenceFacts {
    /// The paths of the two files.
    pub licence: Option<String>,
    pub third_party: Option<String>,
    /// The address of the source code's page.
    pub source: Option<&'static str>,
}

impl LicenceRow {
    /// What the row's button asks for; `None` when there is nothing to open.
    pub(in crate::ui) fn action(self, facts: &LicenceFacts) -> Option<SettingsAction> {
        match self {
            LicenceRow::Hexway => facts.licence.clone().map(SettingsAction::OpenTextFile),
            LicenceRow::ThirdParty => facts.third_party.clone().map(SettingsAction::OpenTextFile),
            LicenceRow::Source => facts.source.map(SettingsAction::OpenWindowsPage),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LicenceFacts, LicenceRow};
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::ui::settings::outcome::SettingsAction;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::row_rule::{reason, row_shown};
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::{SettingsView, test_model};

    const FILES: [RowId; 2] = [RowId::Licence(LicenceRow::Hexway), RowId::Licence(LicenceRow::ThirdParty)];
    const SOURCE: RowId = RowId::Licence(LicenceRow::Source);

    #[test]
    fn a_copy_without_its_files_says_so_and_its_buttons_wait() {
        let model = test_model::model();
        for row in FILES {
            let waits = reason(&model, Page::About, 0, row).expect("nothing to open");
            assert!(waits.holds && waits.link.is_none() && row_shown(&model, Page::About, 0, row));
            assert_eq!(Catalog::english().text(waits.text), "This copy came without its licence files.");
        }
    }

    #[test]
    fn each_row_opens_its_own_file_and_the_source_code_its_page() {
        let mut model = test_model::model();
        assert!(!row_shown(&model, Page::About, 0, SOURCE), "no address, no row");
        model.licences = LicenceFacts {
            licence: Some(r"C:\Apps\Hexway\LICENSE".to_owned()),
            third_party: Some(r"C:\Apps\Hexway\THIRD_PARTY_LICENSES.md".to_owned()),
            source: Some("https://source.test/hexway"),
        };
        assert!(row_shown(&model, Page::About, 0, SOURCE));
        assert!(FILES.iter().all(|row| reason(&model, Page::About, 0, *row).is_none()));
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        let mut opened = |row| view.activate(Target::Button(row), std::time::Instant::now()).action;
        assert_eq!(opened(FILES[0]), SettingsAction::OpenTextFile(r"C:\Apps\Hexway\LICENSE".to_owned()));
        assert_eq!(opened(FILES[1]), SettingsAction::OpenTextFile(r"C:\Apps\Hexway\THIRD_PARTY_LICENSES.md".to_owned()));
        assert_eq!(opened(SOURCE), SettingsAction::OpenWindowsPage("https://source.test/hexway"));
    }
}
