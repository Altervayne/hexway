//! What the imagery workers are asked for a jump list item's own icon and an
//! installed app's icon, and which shortcut targets are behind the network.
//! Nothing here calls the shell.

// -- Crate Imports --
use super::super::imagery_work::{ImageryWork, behind_network, work_of};
use crate::jump::JumpIcon;
use crate::platform::{IconPass, IconSource};
use crate::ui::IconOf;

/// The icon work a request for `of` at 24 pixels makes, with no images
/// folder, no window, and `link` as every app's shortcut target.
fn asked(of: &IconOf, link: Option<&str>) -> Option<(IconSource, u32, IconPass, Option<String>)> {
    let link_of = |_: &str| link.map(str::to_owned);
    match work_of(of, 24, None, &|_, _| None, &link_of) {
        Some(ImageryWork::Icon { source, pixels, pass, link_target }) => Some((source, pixels, pass, link_target)),
        _ => None,
    }
}

#[test]
fn a_jump_list_location_skips_the_cached_pass_and_an_item_tries_the_cache_first() {
    let location = JumpIcon::Location { path: r"%SystemRoot%\system32\shell32.dll".to_owned(), index: -16 };
    let asked_for = asked(&IconOf::Jump(location.clone()), None);
    assert_eq!(asked_for, Some((IconSource::Jump(location), 24, IconPass::Full, None)), "the shell's cache never holds a location");
    let item = JumpIcon::Item(vec![4, 0, 9, 9, 0, 0]);
    let asked_for = asked(&IconOf::Jump(item.clone()), None);
    assert_eq!(asked_for, Some((IconSource::Jump(item), 24, IconPass::Cached, None)), "no images folder or window needed");
}

#[test]
fn an_app_carries_its_shortcut_target_and_a_path_carries_none() {
    let app = asked(&IconOf::App("Contoso.Tool".to_owned()), Some(r"C:\Tools\tool.exe"));
    assert_eq!(app.and_then(|(.., link)| link).as_deref(), Some(r"C:\Tools\tool.exe"));
    let path = asked(&IconOf::Path(r"C:\Tools\tool.exe".to_owned()), Some(r"C:\Other\other.exe"));
    assert_eq!(path.map(|(.., link)| link), Some(None), "only an app is a shortcut");
}

#[test]
fn a_shortcut_to_a_network_path_is_behind_the_network_and_a_local_one_is_not() {
    let shares = [r"\\server\share\tool.exe", r"\\?\UNC\server\share\tool.exe", "//server/share/tool.exe", r"  \\server\share\tool.exe "];
    for share in shares {
        assert!(behind_network(share), "{share}");
    }
    for local in [r"C:\Tools\tool.exe", r"%SystemRoot%\notepad.exe", "tool.exe", ""] {
        assert!(!behind_network(local), "{local}");
    }
}
