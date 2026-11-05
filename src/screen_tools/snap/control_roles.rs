//! The roles of the controls UI Automation finds, as the readout plate names
//! them in Hexway's own words. UI Automation numbers its control types (its
//! `ControlType` ids, fixed by its documentation); the common ones map to a
//! role here, a few close kinds sharing one. A type not listed has no role,
//! and the plate takes Windows' own word for it instead.

/// A control's role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlRole {
    Button,
    Link,
    TextField,
    Text,
    Document,
    List,
    ListItem,
    Menu,
    MenuItem,
    /// A set of tabs.
    Tabs,
    /// One tab.
    Tab,
    CheckBox,
    RadioButton,
    ComboBox,
    TreeItem,
    Image,
    Toolbar,
    Panel,
    Window,
    Group,
    Header,
    Slider,
    ScrollBar,
    Table,
    /// A row or cell of a table.
    Item,
}

/// The role of UI Automation's control type `control_type`, when it has one.
pub fn control_role(control_type: i32) -> Option<ControlRole> {
    let role = match control_type {
        // Button, split button.
        50000 | 50031 => ControlRole::Button,
        50005 => ControlRole::Link,
        50004 => ControlRole::TextField,
        50020 => ControlRole::Text,
        50030 => ControlRole::Document,
        50008 => ControlRole::List,
        50007 => ControlRole::ListItem,
        // Menu, menu bar.
        50009 | 50010 => ControlRole::Menu,
        50011 => ControlRole::MenuItem,
        50018 => ControlRole::Tabs,
        50019 => ControlRole::Tab,
        50002 => ControlRole::CheckBox,
        50013 => ControlRole::RadioButton,
        50003 => ControlRole::ComboBox,
        50024 => ControlRole::TreeItem,
        50006 => ControlRole::Image,
        50021 => ControlRole::Toolbar,
        50033 => ControlRole::Panel,
        50032 => ControlRole::Window,
        50026 => ControlRole::Group,
        // Header, header item.
        50034 | 50035 => ControlRole::Header,
        50015 => ControlRole::Slider,
        50014 => ControlRole::ScrollBar,
        // Table, data grid.
        50036 | 50028 => ControlRole::Table,
        50029 => ControlRole::Item,
        _ => return None,
    };
    Some(role)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ControlRole, control_role};

    #[test]
    fn the_common_control_types_have_a_role() {
        let mapped = [
            (50000, ControlRole::Button),
            (50031, ControlRole::Button),
            (50005, ControlRole::Link),
            (50004, ControlRole::TextField),
            (50020, ControlRole::Text),
            (50030, ControlRole::Document),
            (50008, ControlRole::List),
            (50007, ControlRole::ListItem),
            (50009, ControlRole::Menu),
            (50010, ControlRole::Menu),
            (50011, ControlRole::MenuItem),
            (50018, ControlRole::Tabs),
            (50019, ControlRole::Tab),
            (50002, ControlRole::CheckBox),
            (50013, ControlRole::RadioButton),
            (50003, ControlRole::ComboBox),
            (50024, ControlRole::TreeItem),
            (50006, ControlRole::Image),
            (50021, ControlRole::Toolbar),
            (50033, ControlRole::Panel),
            (50032, ControlRole::Window),
            (50026, ControlRole::Group),
            (50034, ControlRole::Header),
            (50035, ControlRole::Header),
            (50015, ControlRole::Slider),
            (50014, ControlRole::ScrollBar),
            (50036, ControlRole::Table),
            (50028, ControlRole::Table),
            (50029, ControlRole::Item),
        ];
        for (control_type, role) in mapped {
            assert_eq!(control_role(control_type), Some(role), "{control_type}");
        }
    }

    #[test]
    fn a_type_not_listed_has_no_role_and_takes_windows_word() {
        // Custom, progress bar, an unread type.
        for control_type in [50025, 50012, 0, -1] {
            assert_eq!(control_role(control_type), None, "{control_type}");
        }
    }
}
