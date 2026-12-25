//! The room the window list asks of the bar: an icon button's length and the
//! gap between buttons on this bar, what parts the hives from the windows,
//! the floor the fixed modules always leave it (one button and the "+N"
//! tile), and the run that holds every button with nothing folded into "+N",
//! which the media controls yield to.

// -- Crate Imports --
use super::fit::{FitMode, LABEL_NARROWEST, ROW};
use super::placement::WindowListInput;
use crate::ui::bar::metrics::ISLAND_GAP;
use crate::ui::bar::plan::PlanContext;
use crate::ui::bar::spec::Orientation;

/// The gap between docked buttons.
pub(super) const DOCKED_GAP: f32 = 4.0;
/// How far the last hive stands from the first window.
pub(super) const HIVE_PARTING: f32 = 16.0;

/// An icon button's length along this bar.
pub(super) fn icon_main(context: &PlanContext<'_>) -> f32 {
    let spec = context.spec;
    let plate_cross = context.frame.element_cross;
    if spec.is_wide() {
        ROW
    } else if spec.is_islands() && spec.orientation() == Orientation::Horizontal {
        plate_cross + 8.0
    } else {
        plate_cross
    }
}

/// The gap between two buttons: 4 docked, none where they abut.
pub(super) fn button_gap(context: &PlanContext<'_>) -> f32 {
    if context.spec.is_islands() { 0.0 } else { DOCKED_GAP }
}

/// The room the fixed modules always leave the list: one button and the
/// "+N" tile.
pub(in crate::ui::bar) fn list_floor(context: &PlanContext<'_>) -> f32 {
    icon_main(context) * 2.0 + button_gap(context)
}

/// The padding round the list's own islands along the bar; none docked.
pub(in crate::ui::bar) fn list_padding(context: &PlanContext<'_>) -> f32 {
    if context.spec.is_islands() { context.frame.island_padding.max(4.0) } else { 0.0 }
}

/// What parts the last hive from the first window beyond one button gap:
/// the hive parting docked, the gap to the windows' own island and both
/// islands' padding on islands.
pub(super) fn hive_parting(context: &PlanContext<'_>) -> f32 {
    if context.spec.is_islands() {
        ISLAND_GAP + list_padding(context) * 2.0
    } else {
        HIVE_PARTING - button_gap(context)
    }
}

/// The shortest run that shows every button of `input` with nothing folded
/// into "+N", the hives' parting included.
pub(in crate::ui::bar) fn whole_list_run(context: &PlanContext<'_>, input: &WindowListInput) -> f32 {
    let count = input.keys.len();
    if count == 0 {
        return 0.0;
    }
    let gap = button_gap(context);
    let button = match input.mode {
        Some(FitMode::Labels) if !context.spec.is_wide() => LABEL_NARROWEST,
        _ => icon_main(context),
    };
    let parted = input.hives > 0 && input.hives < count;
    let parting = if parted { hive_parting(context) + gap } else { 0.0 };
    count as f32 * (button + gap) - gap + parting
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{list_floor, whole_list_run};
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::ui::bar::layout_tests::spec;
    use crate::ui::bar::metrics::cross_frame;
    use crate::ui::bar::plan::PlanContext;
    use crate::ui::bar::window_list::{FitMode, WindowListInput};

    #[test]
    fn the_floor_is_one_button_and_the_plus_tile() {
        for (form, floor) in [(BarForm::Docked, 84.0), (BarForm::Islands, 80.0)] {
            let look = spec(DockEdge::Bottom, form, BarStyle::Premium, 48.0, BarWidth::Slim);
            let frame = cross_frame(&look);
            let context = PlanContext {
                spec: &look,
                frame: &frame,
                length: 1920.0,
                band: 48.0,
                compact: false,
                drop_telemetry: false,
                drop_world: false,
                media: None,
                floor: 0.0,
                tray_fold: 0,
                tray_hidden: false,
                compact_chips: false,
                drop_date: false,
                last_step: false,
            };
            assert_eq!(list_floor(&context), floor, "{form:?}");
            let input = WindowListInput {
                keys: vec![1, 2, 3],
                children: Vec::new(),
                mode: Some(FitMode::Icons),
                hives: 0,
                dock: Vec::new(),
            };
            let icons = whole_list_run(&context, &input);
            let labels = whole_list_run(&context, &WindowListInput { mode: Some(FitMode::Labels), ..input.clone() });
            assert!(labels > icons);
            assert_eq!(whole_list_run(&context, &WindowListInput { keys: Vec::new(), ..input }), 0.0);
        }
    }

    #[test]
    fn the_hives_part_by_the_island_they_really_take() {
        use crate::config::BarStyle;
        for (form, style, parting) in [
            (BarForm::Docked, BarStyle::Premium, 16.0),
            (BarForm::Islands, BarStyle::Premium, 16.0),
            (BarForm::Islands, BarStyle::Console, 40.0),
        ] {
            let look = spec(DockEdge::Bottom, form, style, 48.0, BarWidth::Slim);
            let frame = cross_frame(&look);
            let context = PlanContext {
                spec: &look,
                frame: &frame,
                length: 1920.0,
                band: 48.0,
                compact: false,
                drop_telemetry: false,
                drop_world: false,
                media: None,
                floor: 0.0,
                tray_fold: 0,
                tray_hidden: false,
                compact_chips: false,
                drop_date: false,
                last_step: false,
            };
            let input = |hives| WindowListInput { keys: vec![1, 2, 3], children: Vec::new(), mode: Some(FitMode::Icons), hives, dock: Vec::new() };
            let parted = whole_list_run(&context, &input(1)) - whole_list_run(&context, &input(0));
            assert_eq!(parted, parting, "{form:?} {style:?}");
        }
    }
}
