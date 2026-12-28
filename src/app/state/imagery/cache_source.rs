//! What the icon pack keeps an icon's source as: its kind, and a hash of
//! the source made independently of the icon's key, so two sources whose
//! keys collide are told apart. Only an installed app's icon, a path's and a
//! jump list location's are kept: a window's own icon names a handle, a
//! jump list item's names nothing stable, and pictures, tray pictures and
//! the account's are read from copies of their own. The same hash names a
//! source in the slow notes, whatever size it was asked at.

// -- Crate Imports --
use super::super::imagery_work::ImageryWork;
use crate::config::CachedKind;
use crate::jump::JumpIcon;
use crate::platform::{IconPass, IconSource};

/// A source as the pack keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct CacheSource {
    pub(in crate::app::state) kind: CachedKind,
    pub(in crate::app::state) hash: u64,
}

/// The source `work` is kept under in the pack, or `None` when its icon is
/// never kept.
pub(in crate::app::state) fn cache_source(work: &ImageryWork) -> Option<CacheSource> {
    let ImageryWork::Icon { source, .. } = work else {
        return None;
    };
    Some(match source {
        IconSource::App(name) => CacheSource { kind: CachedKind::App, hash: source_hash(&[b"app", &lower(name)]) },
        IconSource::Path(path) | IconSource::File(path) => CacheSource { kind: CachedKind::Path, hash: source_hash(&[b"path", &lower(path)]) },
        IconSource::Jump(JumpIcon::Location { path, index }) => CacheSource {
            kind: CachedKind::JumpLocation,
            hash: source_hash(&[b"location", &index.to_le_bytes(), &lower(path)]),
        },
        IconSource::Jump(JumpIcon::Item(_)) => return None,
    })
}

/// The source the pack is asked for before the shell, for `work`'s first
/// pass. A full pass of an app or a path follows a miss the pack already
/// answered, so it goes to the shell alone.
pub(in crate::app::state) fn pack_asked_first(work: &ImageryWork) -> Option<CacheSource> {
    match work {
        ImageryWork::Icon { source: IconSource::App(_) | IconSource::Path(_) | IconSource::File(_), pass: IconPass::Full, .. } => None,
        _ => cache_source(work),
    }
}

fn lower(text: &str) -> Vec<u8> {
    text.to_lowercase().into_bytes()
}

/// A rotate-xor-multiply hash over each part after its length, with a
/// final mix: a construction apart from the key's FNV-1a, so a collision of
/// one says nothing of the other. It must stay the same in every run.
fn source_hash(parts: &[&[u8]]) -> u64 {
    let mut hash: u64 = 0x243f_6a88_85a3_08d3;
    for part in parts {
        for byte in (part.len() as u32).to_le_bytes().iter().chain(part.iter()) {
            hash = (hash.rotate_left(5) ^ u64::from(*byte)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
    hash ^ (hash >> 33)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CacheSource, cache_source, pack_asked_first};
    use crate::app::state::imagery_work::ImageryWork;
    use crate::config::CachedKind;
    use crate::jump::JumpIcon;
    use crate::platform::{ForeignWindow, IconPass, IconSource};

    fn icon(source: IconSource, pixels: u32, pass: IconPass) -> ImageryWork {
        ImageryWork::Icon { source, pixels, pass, link_target: None }
    }

    #[test]
    fn an_app_a_path_and_a_location_are_kept_and_nothing_else() {
        let app = cache_source(&icon(IconSource::App("Contoso.App".into()), 24, IconPass::Cached));
        assert_eq!(app.map(|source| source.kind), Some(CachedKind::App));
        let path = cache_source(&icon(IconSource::Path(r"C:\Tools\a.exe".into()), 24, IconPass::Full));
        assert_eq!(path.map(|source| source.kind), Some(CachedKind::Path));
        let location = JumpIcon::Location { path: r"C:\a.dll".into(), index: 3 };
        let location = cache_source(&icon(IconSource::Jump(location), 24, IconPass::Full));
        assert_eq!(location.map(|source| source.kind), Some(CachedKind::JumpLocation));
        assert_eq!(cache_source(&icon(IconSource::Jump(JumpIcon::Item(vec![1, 2])), 24, IconPass::Cached)), None);
        let window = ImageryWork::WindowIcon { window: ForeignWindow::for_test(1, 7), pixels: 24 };
        assert_eq!(cache_source(&window), None, "a window's own icon is never kept");
        assert_eq!(cache_source(&ImageryWork::AccountPicture { size: (24, 24) }), None);
    }

    #[test]
    fn the_hash_names_the_source_whatever_its_size_or_case_and_kinds_stay_apart() {
        let hash = |work: &ImageryWork| cache_source(work).map(|source: CacheSource| source.hash);
        let small = hash(&icon(IconSource::Path(r"C:\Tools\A.exe".into()), 16, IconPass::Cached));
        let large = hash(&icon(IconSource::Path(r"c:\tools\a.exe".into()), 48, IconPass::Full));
        assert_eq!(small, large);
        let app = hash(&icon(IconSource::App(r"c:\tools\a.exe".into()), 16, IconPass::Cached));
        assert_ne!(small, app, "an app named as a path is another source");
    }

    #[test]
    fn a_full_pass_of_an_app_or_a_path_skips_the_pack_and_a_location_asks_it() {
        assert!(pack_asked_first(&icon(IconSource::App("Contoso.App".into()), 24, IconPass::Cached)).is_some());
        assert!(pack_asked_first(&icon(IconSource::App("Contoso.App".into()), 24, IconPass::Full)).is_none());
        assert!(pack_asked_first(&icon(IconSource::Path(r"C:\a.exe".into()), 24, IconPass::Full)).is_none());
        let location = JumpIcon::Location { path: r"C:\a.dll".into(), index: 0 };
        assert!(pack_asked_first(&icon(IconSource::Jump(location), 24, IconPass::Full)).is_some(), "its first pass is full");
    }
}
