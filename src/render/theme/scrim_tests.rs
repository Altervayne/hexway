//! The scrim is one role: no surface under `src/ui` veils with the base
//! surface at its own 0.72 alpha any more, since the palette holds that veil.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::Palette;
use crate::line_cap::rust_files_under;

/// The veil written by hand, without spaces.
const HAND_WRITTEN: &str = "with_alpha(0.72)";

/// Whether `contents` writes the veil by hand, however it is laid out.
fn writes_the_veil(contents: &str) -> bool {
    let packed: String = contents.chars().filter(|character| !character.is_whitespace()).collect();
    packed.contains(HAND_WRITTEN)
}

#[test]
fn the_scan_finds_the_veil_however_it_is_laid_out() {
    assert!(writes_the_veil("let dim = palette.surface_base.with_alpha(0.72);"));
    assert!(writes_the_veil("palette\n    .surface_base\n    .with_alpha( 0.72 )"));
    assert!(!writes_the_veil("palette.surface_base.with_alpha(TILE_SCRIM_ALPHA)"));
    assert!(!writes_the_veil("palette.surface_base.with_alpha(0.725)"));
}

#[test]
fn no_ui_source_writes_the_scrim_by_hand() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("ui");
    let mut files: Vec<PathBuf> = Vec::new();
    rust_files_under(&root, &mut files);
    assert!(files.iter().any(|path| path.ends_with("start/draw/run_dialog.rs")), "the walk reached Start");
    for path in files {
        let contents = std::fs::read_to_string(&path).expect("source file is readable");
        assert!(!writes_the_veil(&contents), "{} writes the scrim by hand", path.display());
    }
}

#[test]
fn the_scrim_is_the_base_surface_at_the_veil_alpha_on_both_grounds() {
    for palette in [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT] {
        assert_eq!(palette.scrim, palette.surface_base.with_alpha(0.72));
    }
}
