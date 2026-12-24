//! The glass keys as they resolve, with the lens's colour measured by the
//! renderer: one no text reads on is drawn in its nearest shade, said once
//! where it shows, and the file keeps it as written.

// -- Crate Imports --
use super::accent::{ClampedSeed, ThemeRules, Written, drawn_seed};
use crate::config::diagnostic::FilePolicy;
use crate::config::look::{EffectiveGlass, LookLayer, SECTION_LOOK};

/// The glass of `config.ini`, `settings.ini` and the chosen preset, whose
/// record is `own_section`, with a line when the lens is drawn in another
/// colour than the one written.
pub(super) fn resolve_glass(
    layers: [&LookLayer; 3],
    own_section: &str,
    rules: ThemeRules,
) -> (EffectiveGlass, Vec<String>) {
    let mut glass = EffectiveGlass::layered(layers.map(|layer| &layer.glass));
    if !glass.shows_lens() {
        return (glass, Vec::new());
    }
    let places = [
        (FilePolicy::ConfigFile, SECTION_LOOK),
        (FilePolicy::SettingsFile, SECTION_LOOK),
        (FilePolicy::SettingsFile, own_section),
    ];
    let written = layers.iter().zip(places).find_map(|(layer, (policy, section))| {
        let value = layer.glass.lens_colour?;
        Some(Written { policy, section: section.to_owned(), value, line_number: layer.glass.lens_colour_line })
    });
    let (used, reports) = drawn_seed(written.as_ref(), ClampedSeed::Lens, rules);
    glass.lens_colour_used = used;
    (glass, reports)
}
