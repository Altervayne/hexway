//! The word the readout plate gives a control's role: Hexway's own, in
//! Hexway's language, for a role it knows; Windows' word for any other; and
//! "control" where the app gives neither.

// -- Crate Imports --
use crate::locale::{Catalog, TextKey};
use crate::screen_tools::{ControlRole, FoundArea};
use crate::ui::copy::{
    SNAP_KIND_CONTROL, SNAP_KIND_WINDOW, SNAP_ROLE_BUTTON, SNAP_ROLE_CHECK_BOX, SNAP_ROLE_COMBO_BOX, SNAP_ROLE_DOCUMENT,
    SNAP_ROLE_GROUP, SNAP_ROLE_HEADER, SNAP_ROLE_IMAGE, SNAP_ROLE_ITEM, SNAP_ROLE_LINK, SNAP_ROLE_LIST,
    SNAP_ROLE_LIST_ITEM, SNAP_ROLE_MENU, SNAP_ROLE_MENU_ITEM, SNAP_ROLE_PANEL, SNAP_ROLE_RADIO_BUTTON,
    SNAP_ROLE_SCROLL_BAR, SNAP_ROLE_SLIDER, SNAP_ROLE_TAB, SNAP_ROLE_TABLE, SNAP_ROLE_TABS, SNAP_ROLE_TEXT,
    SNAP_ROLE_TEXT_FIELD, SNAP_ROLE_TOOLBAR, SNAP_ROLE_TREE_ITEM,
};

/// The catalog's word for `role`.
fn role_key(role: ControlRole) -> TextKey {
    match role {
        ControlRole::Button => SNAP_ROLE_BUTTON,
        ControlRole::Link => SNAP_ROLE_LINK,
        ControlRole::TextField => SNAP_ROLE_TEXT_FIELD,
        ControlRole::Text => SNAP_ROLE_TEXT,
        ControlRole::Document => SNAP_ROLE_DOCUMENT,
        ControlRole::List => SNAP_ROLE_LIST,
        ControlRole::ListItem => SNAP_ROLE_LIST_ITEM,
        ControlRole::Menu => SNAP_ROLE_MENU,
        ControlRole::MenuItem => SNAP_ROLE_MENU_ITEM,
        ControlRole::Tabs => SNAP_ROLE_TABS,
        ControlRole::Tab => SNAP_ROLE_TAB,
        ControlRole::CheckBox => SNAP_ROLE_CHECK_BOX,
        ControlRole::RadioButton => SNAP_ROLE_RADIO_BUTTON,
        ControlRole::ComboBox => SNAP_ROLE_COMBO_BOX,
        ControlRole::TreeItem => SNAP_ROLE_TREE_ITEM,
        ControlRole::Image => SNAP_ROLE_IMAGE,
        ControlRole::Toolbar => SNAP_ROLE_TOOLBAR,
        ControlRole::Panel => SNAP_ROLE_PANEL,
        ControlRole::Window => SNAP_KIND_WINDOW,
        ControlRole::Group => SNAP_ROLE_GROUP,
        ControlRole::Header => SNAP_ROLE_HEADER,
        ControlRole::Slider => SNAP_ROLE_SLIDER,
        ControlRole::ScrollBar => SNAP_ROLE_SCROLL_BAR,
        ControlRole::Table => SNAP_ROLE_TABLE,
        ControlRole::Item => SNAP_ROLE_ITEM,
    }
}

/// The plate's word for what `element` is.
pub(super) fn role_word(element: &FoundArea, catalog: &Catalog) -> String {
    match element.role {
        Some(role) => catalog.text(role_key(role)).to_owned(),
        None if !element.windows_role.is_empty() => element.windows_role.clone(),
        None => catalog.text(SNAP_KIND_CONTROL).to_owned(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::role_word;
    use crate::locale::Catalog;
    use crate::screen_tools::{ControlRole, FoundArea, VirtualRect};

    fn element(role: Option<ControlRole>, windows_role: &str) -> FoundArea {
        let area = VirtualRect { left: 0, top: 0, right: 9, bottom: 9 };
        FoundArea { area, name: String::new(), role, windows_role: windows_role.to_owned() }
    }

    #[test]
    fn a_known_role_takes_hexway_s_word_in_hexway_s_language() {
        let (english, french) = (Catalog::english(), Catalog::bundled("fr").expect("bundled"));
        assert_eq!(role_word(&element(Some(ControlRole::Button), "Schaltfl\u{e4}che"), english), "button");
        assert_eq!(role_word(&element(Some(ControlRole::Button), "button"), french), "bouton");
        assert_eq!(role_word(&element(Some(ControlRole::Panel), ""), english), "panel");
        assert_eq!(role_word(&element(Some(ControlRole::Panel), ""), french), "panneau");
        assert_eq!(role_word(&element(Some(ControlRole::Window), ""), english), "window");
    }

    #[test]
    fn an_unknown_role_takes_windows_word_and_none_at_all_is_a_control() {
        let english = Catalog::english();
        assert_eq!(role_word(&element(None, "progress bar"), english), "progress bar");
        assert_eq!(role_word(&element(None, ""), english), "control");
    }
}
