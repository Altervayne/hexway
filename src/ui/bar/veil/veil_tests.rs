//! The hover veil over the Start button on docked bars, left-aligned and
//! centred, top and bottom: the search field's frame sits evenly inside the
//! veil on every side, the logo as far inside the frame as ever, and on a
//! console bar the veil keeps from its plate's
//! start what the clock's veil keeps from its plate's end.

// -- Crate Imports --
use crate::config::{BarAlignment, BarForm};
use crate::render::LogicalRect;
use crate::render::theme::Palette;
use crate::ui::bar::Bar;
use crate::ui::bar::layout_tests::{TOLERANCE, bar_size, every_spec, lay_out_default};
use crate::ui::bar::spec::{BarSpec, ModuleKind};
use crate::ui::glyphs::logo_slot_width;
use crate::ui::widgets::{field_frame, logo_center};

/// The bar of `spec` laid out at 1920, with the veil's bounds and the plate
/// under it for the element of `kind`.
fn veil_over(spec: BarSpec, kind: ModuleKind) -> Option<(LogicalRect, LogicalRect, bool)> {
    let size = bar_size(&spec, 1920.0, 1080.0);
    let mut bar = Bar::new(spec, crate::locale::Catalog::english());
    bar.layout = lay_out_default(&spec, size);
    bar.bar_size = size;
    let element = *bar.layout.elements.iter().find(|element| element.kind == kind)?;
    bar.interaction.hovered = Some(element.path);
    let (shape, _) = bar.hovered_plate(&Palette::CORRIDOR)?;
    let plate = bar.layout.containers.get(element.container)?.bounds;
    Some((shape.bounds(), plate, element.compact))
}

/// The docked top and bottom bars, left-aligned and centred.
fn docked_specs() -> Vec<BarSpec> {
    let docked = every_spec()
        .into_iter()
        .filter(|spec| spec.form == BarForm::Docked && spec.edge.is_horizontal());
    docked
        .flat_map(|spec| [spec, BarSpec { alignment: BarAlignment::Centred, ..spec }])
        .collect()
}

#[test]
fn the_start_field_sits_evenly_inside_its_veil_on_every_docked_bar() {
    let mut fields = 0;
    for spec in docked_specs() {
        let Some((veil, _, false)) = veil_over(spec, ModuleKind::StartButton) else {
            continue;
        };
        let field = field_frame(veil);
        let insets = [field.left - veil.left, field.top - veil.top, veil.right - field.right, veil.bottom - field.bottom];
        assert!(insets.iter().all(|inset| (inset - insets[0]).abs() < TOLERANCE && *inset > 0.0), "{spec:?}: {insets:?}");
        let logo_start = logo_center(veil, false, false).x - logo_slot_width() / 2.0;
        assert!((logo_start - field.left - 8.0).abs() < TOLERANCE, "{spec:?}: the logo 8 inside the field");
        fields += 1;
    }
    assert!(fields > 0, "a Start that shows its field");
}

#[test]
fn the_start_veil_keeps_from_its_plate_what_the_clock_s_keeps_on_every_console_bar() {
    for spec in docked_specs().into_iter().filter(BarSpec::is_console) {
        let (Some((start, start_plate, _)), Some((clock, clock_plate, _))) =
            (veil_over(spec, ModuleKind::StartButton), veil_over(spec, ModuleKind::Clock))
        else {
            panic!("{spec:?}: Start and the clock");
        };
        let start_inset = start.left - start_plate.left;
        let clock_inset = clock_plate.right - clock.right;
        assert!((start_inset - clock_inset).abs() < TOLERANCE, "{spec:?}: {start_inset} at Start, {clock_inset} at the clock");
    }
}
