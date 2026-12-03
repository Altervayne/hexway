//! The converter window as drawn and as data: its state (`model`), what it
//! remembers for the session (`memory`), its layout (`page`), its body
//! (`window`) with the two rows (`fields`), Swap and Copy (`buttons`), the
//! echo line (`echo`) and the key hints (`hints`) over its one key table
//! (`keys`), and the category rail: its rows and names (`rail_rows`), its
//! list and scroll (`rail`), the search over names (`rail_search`), what
//! choosing does to the window (`rail_actions`) and its drawing
//! (`rail_draw`, with the search box in `rail_search_draw`); its sizes in a
//! window under the full height are in `compact`. The window sizes between a
//! minimum and what the screen allows: `page` places the parts from its size.
//! The unit picker is a sheet over the page: its lines and scroll (`picker`),
//! its type-to-jump letters (`picker_jump`), what it does to the window
//! (`picker_actions`), its drawing (`picker_draw`) and the marks a unit's line
//! carries (`marks`); the tips of its lines and of Swap are in `tip`. The rail's Tools pages are the Colour page (`colour_model`,
//! `colour_page`) and the Number bases page (`bases_model` over the signed
//! formats of `bases_mode`, `bases_page`, its mode and width choices in
//! `bases_choice`),
//! both a card of rows (`code_card`, placed by `tool_layout`) and kept by
//! `tool_pages`; the pixel density field is `dpi_field`. It reads, converts
//! and writes numbers only through the core Start answers with, so the two
//! never disagree. The window's frame, input and title bar are the settings
//! view's (`ui/settings/converter_mode`).

// Submodules.
mod bases_choice;
mod bases_mode;
mod bases_model;
mod bases_page;
mod buttons;
mod code_card;
mod colour_model;
mod colour_page;
mod compact;
#[cfg(test)]
mod copy_agreement_tests;
mod dpi_field;
mod echo;
mod fields;
mod hints;
mod keys;
mod marks;
mod memory;
mod model;
#[cfg(test)]
mod model_tests;
mod page;
mod picker;
mod picker_actions;
mod picker_draw;
mod picker_jump;
#[cfg(test)]
mod picker_rules_tests;
#[cfg(test)]
mod picker_tests;
mod rail;
mod rail_actions;
mod rail_draw;
mod rail_rows;
mod rail_search;
mod rail_search_draw;
#[cfg(test)]
mod rail_tests;
mod thumb;
mod thumb_draw;
mod tip;
mod tool_layout;
mod tool_pages;
#[cfg(test)]
mod tool_tests;
mod window;

// -- Crate Imports --
use crate::locale::TextKey;

pub use memory::ConverterMemory;
pub use page::CONVERTER_MINIMUM_SIZE;
pub use picker_jump::JUMP_CLEARS_AFTER;
pub use tip::{ConverterTip, ConverterTipOwner};
pub(in crate::ui) use keys::{KeyCommand, chord_command, key_command};
pub(in crate::ui) use model::{ConverterModel, Side};
pub(in crate::ui) use picker::Travel;
pub(in crate::ui) use rail::rail_column;
pub(in crate::ui) use thumb::{ScrollList, TrackPress, dragged_scroll, paged_scroll, press_on_track, thumb_span};
pub(in crate::ui) use rail_rows::Tool;
pub(in crate::ui) use window::{
    ConverterState, ConverterTarget, DPI_LAYOUT, ROW_LAYOUT, SEARCH_LAYOUT, Scene, draw_converter_body,
};

/// The window's name: its caption and its button on the bar.
pub const CONVERTER_TITLE: TextKey = TextKey::new("converter.title");

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one part of the window; the cap counts the lines above
    // a file's test module, for every `.rs` file under this directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_converter_file_stays_within_the_line_cap() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui/converter");
        let mut files = Vec::new();
        crate::line_cap::rust_files_under(&directory, &mut files);
        assert!(files.len() > 1, "the walk found no part of the window");
        for path in &files {
            let contents = std::fs::read_to_string(path).expect("source file is readable");
            let shown = path.strip_prefix(&directory).unwrap_or(path).display();
            let code_lines = crate::line_cap::code_line_count(&contents);
            assert!(
                code_lines <= MAXIMUM_CODE_LINES_PER_FILE,
                "src/ui/converter/{shown} has {code_lines} code lines, over the cap of {MAXIMUM_CODE_LINES_PER_FILE}"
            );
        }
    }
}
