//! The logo a group's heading wears: the three module groups of the Screen
//! tools page each take their module's, every other group none (Hexsnap's
//! recording group, a screen tool's setting of Hexway's own, has none).

// -- Crate Imports --
use super::copy::{GROUP_HEXPICK, GROUP_HEXSNAP, GROUP_HEXSPAN};
use crate::locale::TextKey;
use crate::ui::ModuleLogo;

/// The logo of the group `group`, when it is a module's.
pub(super) fn group_logo(group: TextKey) -> Option<ModuleLogo> {
    [(GROUP_HEXPICK, ModuleLogo::Hexpick), (GROUP_HEXSPAN, ModuleLogo::Hexspan), (GROUP_HEXSNAP, ModuleLogo::Hexsnap)]
        .into_iter()
        .find_map(|(key, logo)| (key == group).then_some(logo))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::group_logo;
    use crate::locale::TextKey;
    use crate::ui::ModuleLogo;

    #[test]
    fn only_the_three_module_groups_take_a_logo() {
        assert_eq!(group_logo(TextKey::new("settings.group.hexpick")), Some(ModuleLogo::Hexpick));
        assert_eq!(group_logo(TextKey::new("settings.group.hexspan")), Some(ModuleLogo::Hexspan));
        assert_eq!(group_logo(TextKey::new("settings.group.hexsnap")), Some(ModuleLogo::Hexsnap));
        assert_eq!(group_logo(TextKey::new("settings.group.hexsnap_record")), None);
        assert_eq!(group_logo(TextKey::new("settings.group.look")), None);
    }
}
