//! The menus of another program's window: its menu bar read as plain data,
//! a submenu opened by the messages a menu of its own would send, and a
//! command posted back. Every message is numbers alone and is given up at its
//! time or once the program stops answering; a caller is off the UI thread, and
//! opening stops at the first one not answered. What a menu says is private to
//! its program: the types that hold words have no `Debug`, so none reaches a
//! log.

// Submodules.
mod choice;
mod front;
mod handles;
mod session;
mod tree;

pub use choice::MenuChoice;
pub use session::{MenuHeld, MenuSession, MenuStep, MenuTrouble};
pub use tree::MenuEntry;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use handles::ForeignMenus;

/// The longest a menu bar may take to read; one that takes more is cut.
const READ_LIMIT: Duration = Duration::from_millis(250);

/// The menu bar of a window as it was read.
pub struct AppMenuBar {
    /// Its entries, each at its own place, with everything under them.
    pub entries: Vec<MenuEntry>,
    /// It went deeper, held more, or took longer than a menu may.
    pub cut: bool,
}

/// The menu bar of `window` with everything in it, or `None` without one, or
/// while the window hangs. Sends the window nothing.
pub fn read_app_menu(window: ForeignWindow) -> Option<AppMenuBar> {
    if !window.is_alive() || window.flags().hung {
        return None;
    }
    let bar = handles::menu_bar(window)?;
    let began = Instant::now();
    let (entries, cut) = tree::read(&ForeignMenus, bar, &|| began.elapsed() >= READ_LIMIT);
    Some(AppMenuBar { entries, cut })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    /// A program's menu words are its own: nothing that holds them can be
    /// printed whole, and nothing that handles them prints.
    #[test]
    fn what_a_menu_says_is_never_printed() {
        let holders = [(include_str!("tree.rs"), "pub struct MenuEntry"), (include_str!("choice.rs"), "pub struct MenuChoice"), (include_str!("mod.rs"), "pub struct AppMenuBar")];
        for (source, holder) in holders {
            let before = source.split(holder).next().expect("the lines before it");
            let derives = before.rsplit("\n\n").next().expect("its own lines");
            assert!(!derives.contains("Debug"), "{holder}");
        }
        let handlers = [
            include_str!("tree.rs"),
            include_str!("choice.rs"),
            include_str!("handles.rs"),
            include_str!("session.rs"),
            include_str!("../../../app/windows/app_menus.rs"),
            include_str!("../../../app/state/app_menu/entry_lines.rs"),
            include_str!("../../../app/state/app_menu/entry_menu.rs"),
            include_str!("../../../app/state/app_menu/entry_choice.rs"),
            include_str!("../../../app/state/app_menu/entry_use.rs"),
            include_str!("../../../app/state/app_menu/menu_reads.rs"),
            include_str!("../../../app/state/app_menu/menu_follow.rs"),
        ];
        for source in handlers {
            for printing in ["print!(", "println!(", "trace_"] {
                assert!(!source.contains(printing), "{printing} in {}", source.lines().next().unwrap_or_default());
            }
        }
    }
}
