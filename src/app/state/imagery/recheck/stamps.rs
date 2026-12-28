//! What tells whether an icon's source changed since its icon was kept: a
//! stamp of two numbers, cheap to read. A file's, a folder's or a jump list
//! location's is its size and its write time; a packaged app's is how many
//! packages its family has installed and a hash of their full names, which
//! carry the version; a shortcut app's is its target's, as a file's. A
//! network path is never read, so no stamp waits on a share, and neither is
//! a junction or a symbolic link, whose target may lie anywhere: each reads
//! as no stamp, as a source with nothing to read does, and only the weekly
//! full check sees what changes there. Package names that cannot be read
//! give no stamp at all, so the stamp kept stands. Stamps are read on the
//! lane that read the icon, never on the icon cache's worker.

// -- Std Imports --
use std::time::UNIX_EPOCH;

// -- Crate Imports --
use super::super::super::imagery_work::{ImageryOutcome, ImageryResult, ImageryWork};
use super::super::cache_source::cache_source;
use crate::config::{content_hash, expand_environment_variables};
use crate::jump::JumpIcon;
use crate::platform::{IconResult, IconSource, is_network_path};

/// The stamp of a source with nothing to read, or nothing that could be.
pub(in crate::app::state) const NO_STAMP: [u64; 2] = [0, 0];

/// Reads the full names of the packages installed for a package family, or
/// `None` when they cannot be read.
pub(in crate::app::state) type PackageNames = fn(&str) -> Option<Vec<String>>;

/// What a source's stamp is read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum StampOf {
    /// A file or folder, `%VAR%` not yet expanded.
    File(String),
    /// A packaged app's package family.
    Package(String),
    /// Nothing: an app that is no shortcut, or whose target is not known.
    Nothing,
}

/// What the stamp of `work`'s source is read from.
pub(in crate::app::state) fn stamp_of(work: &ImageryWork) -> StampOf {
    let ImageryWork::Icon { source, link_target, .. } = work else {
        return StampOf::Nothing;
    };
    match source {
        IconSource::App(name) => match name.split_once('!') {
            Some((family, _)) => StampOf::Package(family.to_owned()),
            None => link_target.clone().map_or(StampOf::Nothing, StampOf::File),
        },
        IconSource::Path(path) | IconSource::File(path) | IconSource::Jump(JumpIcon::Location { path, .. }) => StampOf::File(path.clone()),
        IconSource::Jump(JumpIcon::Item(_)) => StampOf::Nothing,
    }
}

/// The stamp `of` reads as now, a package family's names read by `packages`;
/// `None` when the names cannot be read.
pub(in crate::app::state) fn read_stamp(of: &StampOf, packages: PackageNames) -> Option<[u64; 2]> {
    match of {
        StampOf::File(path) => Some(file_stamp(&expand_environment_variables(path.trim()))),
        StampOf::Package(family) => packages(family).map(|names| package_stamp(&names)),
        StampOf::Nothing => Some(NO_STAMP),
    }
}

/// The stamp of the source `outcome` read an image from, for the icon pack
/// to keep with it; `None` when the pack keeps no image of it, or the stamp
/// cannot be read.
pub(in crate::app::state) fn answer_stamp(outcome: &ImageryOutcome, packages: PackageNames) -> Option<[u64; 2]> {
    let ImageryResult::Pixels(IconResult::Pixels(_)) = outcome.result else {
        return None;
    };
    cache_source(&outcome.job.work)?;
    read_stamp(&stamp_of(&outcome.job.work), packages)
}

/// A local file's or folder's size and write time, in nanoseconds since
/// 1970; no stamp for a network path, a junction or a symbolic link, or one
/// that cannot be read.
fn file_stamp(path: &str) -> [u64; 2] {
    if path.is_empty() || is_network_path(path) {
        return NO_STAMP;
    }
    let Ok(facts) = std::fs::symlink_metadata(path) else {
        return NO_STAMP;
    };
    if facts.file_type().is_symlink() {
        return NO_STAMP;
    }
    let written = facts.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    [facts.len(), written.map_or(0, |since| u64::try_from(since.as_nanos()).unwrap_or(u64::MAX))]
}

/// How many full names there are, and a hash of them whatever their order
/// or case.
fn package_stamp(names: &[String]) -> [u64; 2] {
    let mut names: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    names.sort_unstable();
    let joined: Vec<u8> = names.iter().flat_map(|name| name.bytes().chain([0])).collect();
    [names.len() as u64, content_hash(&joined)]
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{NO_STAMP, StampOf, answer_stamp, read_stamp, stamp_of};
    use crate::app::state::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::scratch::ScratchDirectory;
    use crate::jump::JumpIcon;
    use crate::platform::{IconPass, IconResult, IconSource, ImagePixels};

    fn icon(source: IconSource, link_target: Option<&str>) -> ImageryWork {
        ImageryWork::Icon { source, pixels: 24, pass: IconPass::Cached, link_target: link_target.map(str::to_owned) }
    }

    /// No package family is ever asked for.
    fn no_packages(family: &str) -> Option<Vec<String>> {
        panic!("{family} was asked for")
    }

    fn two_versions(family: &str) -> Option<Vec<String>> {
        assert_eq!(family, "Contoso.Notes_8wekyb3d8bbwe");
        Some(vec!["Contoso.Notes_2.0.0.0_x64__8wekyb3d8bbwe".into(), "Contoso.Notes_1.0.0.0_neutral__8wekyb3d8bbwe".into()])
    }

    fn the_same_in_another_order(_: &str) -> Option<Vec<String>> {
        Some(vec!["CONTOSO.NOTES_1.0.0.0_NEUTRAL__8WEKYB3D8BBWE".into(), "Contoso.Notes_2.0.0.0_x64__8wekyb3d8bbwe".into()])
    }

    fn updated(_: &str) -> Option<Vec<String>> {
        Some(vec!["Contoso.Notes_2.1.0.0_x64__8wekyb3d8bbwe".into(), "Contoso.Notes_1.0.0.0_neutral__8wekyb3d8bbwe".into()])
    }

    #[test]
    fn a_path_s_stamp_is_its_size_and_write_time_and_changes_with_the_file() {
        let scratch = ScratchDirectory::new("recheck_stamp_path");
        let file = scratch.path.join("tool.exe");
        std::fs::write(&file, b"four").expect("the scratch file is written");
        let of = stamp_of(&icon(IconSource::Path(file.display().to_string()), None));
        assert_eq!(of, StampOf::File(file.display().to_string()));
        let first = read_stamp(&of, no_packages).expect("a file's stamp reads");
        assert_eq!(first[0], 4, "its size");
        assert_ne!(first[1], 0, "its write time");
        assert_eq!(read_stamp(&of, no_packages), Some(first), "unchanged, read again");
        std::fs::write(&file, b"longer").expect("the scratch file is rewritten");
        assert_ne!(read_stamp(&of, no_packages), Some(first));
        std::fs::remove_file(&file).expect("the scratch file goes");
        assert_eq!(read_stamp(&of, no_packages), Some(NO_STAMP), "a file gone has no stamp");
    }

    #[test]
    fn a_junction_is_never_read_as_its_target() {
        let scratch = ScratchFolder::new("recheck_stamp_junction");
        let (real, linked) = (scratch.path.join("real"), scratch.path.join("linked"));
        std::fs::create_dir(&real).expect("the scratch folder is made");
        scratch.junction(&linked, &real);
        let of = |path: &std::path::Path| StampOf::File(path.display().to_string());
        assert_ne!(read_stamp(&of(&real), no_packages), Some(NO_STAMP), "the folder itself reads");
        assert_eq!(read_stamp(&of(&linked), no_packages), Some(NO_STAMP));
    }

    #[test]
    fn an_answer_is_stamped_only_with_pixels_of_a_kept_kind() {
        let scratch = ScratchDirectory::new("recheck_stamp_answer");
        let file = scratch.write("tool.exe", b"tool");
        let work = icon(IconSource::Path(file.display().to_string()), None);
        let answer = |result| ImageryOutcome { job: ImageryJob { key: 1, work: work.clone() }, result: ImageryResult::Pixels(result) };
        let image = ImagePixels::new(1, 1, vec![0; 4]).expect("1 by 1");
        assert_eq!(answer_stamp(&answer(IconResult::Pixels(image)), no_packages).map(|stamp| stamp[0]), Some(4));
        assert_eq!(answer_stamp(&answer(IconResult::Unavailable), no_packages), None, "no image to keep");
        let picture = ImageryOutcome { job: ImageryJob { key: 2, work: ImageryWork::AccountPicture { size: (1, 1) } }, result: ImageryResult::Pixels(IconResult::Unavailable) };
        assert_eq!(answer_stamp(&picture, no_packages), None);
    }

    #[test]
    fn a_shortcut_app_s_stamp_is_its_target_s_and_one_with_no_target_has_none() {
        let scratch = ScratchDirectory::new("recheck_stamp_link");
        let target = scratch.path.join("notes.exe");
        std::fs::write(&target, b"seven b").expect("the scratch target is written");
        let target = target.display().to_string();
        let of = stamp_of(&icon(IconSource::App("Contoso.Notes".into()), Some(&target)));
        assert_eq!(of, StampOf::File(target));
        assert_eq!(read_stamp(&of, no_packages).map(|stamp| stamp[0]), Some(7));
        assert_eq!(stamp_of(&icon(IconSource::App("Contoso.Notes".into()), None)), StampOf::Nothing);
        assert_eq!(read_stamp(&StampOf::Nothing, no_packages), Some(NO_STAMP));
    }

    #[test]
    fn a_network_path_is_never_read() {
        let of = stamp_of(&icon(IconSource::Path(r"\\server\share\tool.exe".into()), None));
        assert_eq!(read_stamp(&of, no_packages), Some(NO_STAMP));
        let behind = stamp_of(&icon(IconSource::App("Contoso.Share".into()), Some(r"\\server\share\tool.exe")));
        assert_eq!(read_stamp(&behind, no_packages), Some(NO_STAMP), "nor a shortcut's target there");
    }

    #[test]
    fn a_packaged_app_s_stamp_follows_its_family_s_full_names() {
        let of = stamp_of(&icon(IconSource::App("Contoso.Notes_8wekyb3d8bbwe!App".into()), Some(r"C:\ignored.exe")));
        assert_eq!(of, StampOf::Package("Contoso.Notes_8wekyb3d8bbwe".into()), "a packaged app is no shortcut");
        let stamp = read_stamp(&of, two_versions).expect("the names read");
        assert_eq!(stamp[0], 2);
        assert_eq!(read_stamp(&of, the_same_in_another_order), Some(stamp), "order and case do not count");
        assert_ne!(read_stamp(&of, updated), Some(stamp), "a new version does");
        assert_eq!(read_stamp(&of, |_| None), None, "names that cannot be read give no stamp");
    }

    #[test]
    fn a_location_is_stamped_as_its_file_and_an_item_not_at_all() {
        let location = JumpIcon::Location { path: r"%SystemRoot%\a.dll".into(), index: 2 };
        assert_eq!(stamp_of(&icon(IconSource::Jump(location), None)), StampOf::File(r"%SystemRoot%\a.dll".into()));
        assert_eq!(stamp_of(&icon(IconSource::Jump(JumpIcon::Item(vec![1])), None)), StampOf::Nothing);
        assert_eq!(stamp_of(&ImageryWork::AccountPicture { size: (1, 1) }), StampOf::Nothing);
    }
}
