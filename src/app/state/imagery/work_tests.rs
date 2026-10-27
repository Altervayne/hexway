//! What the imagery worker is asked for a jump list item's own icon.

// -- Crate Imports --
use super::super::imagery_work::{ImageryWork, work_of};
use crate::jump::JumpIcon;
use crate::platform::{IconPass, IconSource};
use crate::ui::IconOf;

#[test]
fn a_jump_list_icon_goes_to_the_shell_as_its_own_source_from_the_cache_first() {
    let location = JumpIcon::Location { path: r"%SystemRoot%\system32\shell32.dll".to_owned(), index: -16 };
    for icon in [location, JumpIcon::Item(vec![4, 0, 9, 9, 0, 0])] {
        let work = work_of(&IconOf::Jump(icon.clone()), 24, None, &|_, _| None);
        let asked = match work {
            Some(ImageryWork::Icon { source, pixels, pass }) => Some((source, pixels, pass)),
            _ => None,
        };
        assert_eq!(asked, Some((IconSource::Jump(icon), 24, IconPass::Cached)), "no images folder or window needed");
    }
}
