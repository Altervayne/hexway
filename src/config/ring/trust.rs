//! What a ring item needs trusted before it may run: the rule a bar pin has,
//! on the item's own record. The Commands part of a setup file and a hand
//! edit can both bring an item, so neither is trusted as it lands; one the
//! person adds in Hexway is trusted by that act (`made_ring_trust`).

// -- Crate Imports --
use super::records::RingRecords;
use super::target::RingTarget;
use crate::config::start::TileTarget;
use crate::config::trust::{fingerprint_of, resolved_open_text};

/// What picking the item written as `section` needs trusted when it runs
/// `running` (its own target, or the program an `app:` item falls back to),
/// if `trusted` does not trust it yet: the item, fingerprinted on what it
/// would actually run. A path or a URL needs trust, and so does a Hexway
/// action run as administrator, which only an imported item is checked for.
/// An item the file no
/// longer holds comes back with an empty fingerprint, which nothing can
/// trust.
pub fn untrusted_ring_pick(
    ring: &RingRecords,
    section: &str,
    running: &TileTarget,
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Option<(String, String)> {
    if !matches!(running, TileTarget::Path(_) | TileTarget::Url(_)) && !runs_elevated(running) {
        return None;
    }
    let Some((record, pick)) = ring.picks().find(|(record, _)| record == section) else {
        return Some((section.to_owned(), String::new()));
    };
    let fingerprint = fingerprint_of(&[pick.canonical.clone(), resolved_open_text(running)]);
    (!trusted(&record, &fingerprint)).then_some((record, fingerprint))
}

/// The trust an item keeps when it moves to another ring, and with it to
/// another section: `before` holds it as `old`, `after` as `new`. Each thing
/// it may run that `trusted` trusted it to run is trusted on the new section;
/// what it was not trusted for stays so.
pub fn carried_ring_trust(
    before: &RingRecords,
    old: &str,
    after: &RingRecords,
    new: &str,
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, String)> {
    let Some((_, pick)) = before.picks().find(|(record, _)| record == old) else {
        return Vec::new();
    };
    let own = match &pick.target {
        Some(RingTarget::Tile(tile)) => Some(tile.clone()),
        _ => None,
    };
    let fallback = pick.target_path.clone().map(TileTarget::Path);
    own.into_iter()
        .chain(fallback)
        .filter(|running| untrusted_ring_pick(before, old, running, &|_, _| false).is_some())
        .filter(|running| untrusted_ring_pick(before, old, running, trusted).is_none())
        .filter_map(|running| untrusted_ring_pick(after, new, &running, &|_, _| false))
        .collect()
}

/// Whether `target` is a Hexway action that opens something as administrator.
pub fn runs_elevated(target: &TileTarget) -> bool {
    matches!(target, TileTarget::Builtin(token) if token == "terminal_admin")
}

/// The trust an item the person adds in Hexway is given as it is made: the
/// item written as `section`, fingerprinted on what it may run (its path or
/// link, or the program an `app:` item falls back to). One that asks for no
/// trust gets none.
pub fn made_ring_trust(ring: &RingRecords, section: &str) -> Vec<(String, String)> {
    let made = ring.picks().find(|(record, _)| record == section);
    let running = made.and_then(|(_, pick)| match (&pick.target, &pick.target_path) {
        (Some(RingTarget::Tile(tile @ (TileTarget::Path(_) | TileTarget::Url(_)))), _) => Some(tile.clone()),
        (Some(RingTarget::Tile(TileTarget::App(_))), Some(path)) => Some(TileTarget::Path(path.clone())),
        _ => None,
    });
    running
        .and_then(|running| untrusted_ring_pick(ring, section, &running, &|_, _| false))
        .into_iter()
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{made_ring_trust, untrusted_ring_pick};
    use crate::config::start::TileTarget;
    use crate::config::{came_from_import, store_from_text};

    const RING: &str = "[ring_item.a]\nslot = 1\ntarget = path:C:\\Tools\\x.exe\n\
        [ring_item.b]\nslot = 2\nname = More\n\
        [ring_inner.b.c]\nslot = 1\ntarget = url:https://example.com\norigin = import\n";

    fn tool() -> TileTarget {
        TileTarget::Path(r"C:\Tools\x.exe".to_owned())
    }

    /// The fingerprint `section` asks at when it runs `running`.
    fn print(text: &str, section: &str, running: &TileTarget) -> String {
        let store = store_from_text(text);
        let (record, print) = untrusted_ring_pick(store.ring(), section, running, &|_, _| false).expect("it asks");
        assert_eq!(record, section);
        print
    }

    #[test]
    fn an_item_of_either_ring_asks_until_it_is_trusted_as_it_is() {
        let link = TileTarget::Url("https://example.com".to_owned());
        for (section, running) in [("ring_item.a", tool()), ("ring_inner.b.c", link)] {
            let store = store_from_text(RING);
            let print = print(RING, section, &running);
            let trusted = |record: &str, seen: &str| record == section && seen == print;
            assert!(untrusted_ring_pick(store.ring(), section, &running, &trusted).is_none(), "{section}");
        }
    }

    #[test]
    fn the_fingerprints_are_pinned_so_an_upgrade_never_revokes_trust() {
        // A change to what a ring record is fingerprinted on breaks this, and
        // with it every trust.ini entry already written for one.
        let link = TileTarget::Url("https://example.com".to_owned());
        let found = [
            ("path:C:\\Tools\\x.exe", tool()),
            ("url:https://example.com", link),
            ("app:Contoso.Notes\ntarget_path = C:\\Tools\\x.exe", tool()),
        ]
        .map(|(target, running)| {
            let text = format!(
                "[ring_item.a]\nslot = 1\ntarget = {target}\n[ring_item.b]\nslot = 2\nname = More\n\
                 [ring_inner.b.c]\nslot = 1\ntarget = {target}\n"
            );
            ["ring_item.a", "ring_inner.b.c"].map(|section| print(&text, section, &running))
        });
        let pinned = [
            [
                "cbe74a407d1d02e71d8cc93699679b01039fa5c7c1fbeec7277eeed1b705a58c",
                "5710d37f3cf1cb7e694ce6df0b2376090cf78a768658b9fa59cab5124f822849",
            ],
            [
                "074f8c60ba5cbcb71e9c724fe91016f0f54b5cb195d96ae2f833d92c601fecc7",
                "de3ea067b9366e25dc3b1ed9f6c19ad8d778debc3bd818fb2760c1b6ceb66dae",
            ],
            [
                "3ccfe74eaf24ff4fb94d5905e7c0709c3a3a19322d45e09a7e901f1b68aef6f9",
                "73f80a3a2d29972e2f7c249492543cf722e966ddaf9c07abba31981b96a8a749",
            ],
        ];
        assert_eq!(found, pinned);
    }

    #[test]
    fn an_item_edited_outside_asks_again_and_one_moved_or_renamed_does_not() {
        let before = print(RING, "ring_item.a", &tool());
        let moved = RING.replacen("slot = 1", "slot = 5\nlabel = Tool\norigin = import", 1);
        assert_eq!(print(&moved, "ring_item.a", &tool()), before);
        let other = TileTarget::Path(r"C:\Tools\y.exe".to_owned());
        assert_ne!(print(&RING.replace("x.exe", "y.exe"), "ring_item.a", &other), before);
        assert_ne!(print(RING, "ring_item.a", &other), before, "what runs counts, not only what is written");
        let fallback = RING.replacen("target = path:C:\\Tools\\x.exe", "target = app:X\ntarget_path = C:\\Tools\\x.exe", 1);
        assert_ne!(print(&fallback, "ring_item.a", &tool()), before);
    }

    #[test]
    fn an_app_never_asks_and_an_item_no_longer_there_is_never_trusted() {
        let store = store_from_text(RING);
        let app = TileTarget::App("Contoso.Notes".to_owned());
        assert!(untrusted_ring_pick(store.ring(), "ring_item.a", &app, &|_, _| false).is_none());
        for section in ["ring_item.gone", "ring_item.b", "ring_inner.a.c"] {
            let untrusted = untrusted_ring_pick(store.ring(), section, &tool(), &|_, print| !print.is_empty());
            assert_eq!(untrusted, Some((section.to_owned(), String::new())));
        }
    }

    #[test]
    fn an_item_added_here_is_trusted_alone_on_what_it_runs() {
        let text = "[ring_item.a]\nslot = 1\ntarget = path:C:\\Tools\\x.exe\n\
            [ring_item.b]\nslot = 2\ntarget = path:C:\\Tools\\x.exe\n\
            [ring_item.c]\nslot = 3\ntarget = app:Contoso.Notes\ntarget_path = C:\\Tools\\x.exe\n\
            [ring_item.d]\nslot = 4\ntarget = app:Contoso.Notes\n[ring_item.e]\nslot = 5\ntarget = builtin:lock\n\
            [ring_item.f]\nslot = 6\nname = More\n[ring_inner.f.g]\nslot = 1\ntarget = url:https://example.com\n";
        let store = store_from_text(text);
        let link = TileTarget::Url("https://example.com".to_owned());
        for (section, running) in [("ring_item.a", tool()), ("ring_item.c", tool()), ("ring_inner.f.g", link)] {
            let made = made_ring_trust(store.ring(), section);
            assert_eq!(made, [(section.to_owned(), print(text, section, &running))], "{section} and no other");
        }
        for section in ["ring_item.d", "ring_item.e", "ring_item.f", "ring_item.gone"] {
            assert!(made_ring_trust(store.ring(), section).is_empty(), "{section} asks for none");
        }
    }

    #[test]
    fn an_item_a_setup_file_brought_is_told_from_one_made_here() {
        let store = store_from_text(RING);
        assert!(came_from_import(&store, "ring_inner.b.c"));
        assert!(!came_from_import(&store, "ring_item.a"));
    }
}
