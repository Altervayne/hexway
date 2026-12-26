//! Every open surface, named once. A rebuilt render device moves each onto
//! itself (`rebind_surface`) and a palette change draws each again
//! (`repaint_every_window`); both walk `SurfaceKind::ALL`, so a surface kind
//! added to the list joins the two together, and a kind left out of either
//! match does not build.

// -- Crate Imports --
use super::AppState;
use super::settings_window::Pane;
use crate::error::Error;
use crate::render::{Error as RenderError, RenderDevice};

/// One kind of window or window family the app draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SurfaceKind {
    Bars,
    Start,
    DragWindow,
    RunChip,
    Flyout,
    StatusFlyout,
    HoverCard,
    Notices,
    EdgeLines,
    Banners,
    ScreenTool,
    SettingsPanes,
    ConverterTip,
    SnapEditors,
    Ring,
    Notch,
}

impl SurfaceKind {
    /// Every kind, in the order a rebuilt device moves them.
    pub(super) const ALL: [SurfaceKind; 16] = [
        SurfaceKind::Bars,
        SurfaceKind::Start,
        SurfaceKind::DragWindow,
        SurfaceKind::RunChip,
        SurfaceKind::Flyout,
        SurfaceKind::StatusFlyout,
        SurfaceKind::HoverCard,
        SurfaceKind::Notices,
        SurfaceKind::EdgeLines,
        SurfaceKind::Banners,
        SurfaceKind::ScreenTool,
        SurfaceKind::SettingsPanes,
        SurfaceKind::ConverterTip,
        SurfaceKind::SnapEditors,
        SurfaceKind::Ring,
        SurfaceKind::Notch,
    ];
}

impl AppState {
    /// Move every surface of `kind` onto `device`. A kind that holds no
    /// surface of its own (the edge lines are made again on the new device, a
    /// ring closed as the old one was lost) has nothing to move.
    pub(super) fn rebind_surface(&mut self, kind: SurfaceKind, device: &RenderDevice) -> Result<(), Error> {
        let rebound: Result<(), RenderError> = match kind {
            SurfaceKind::Bars => self.bars.iter_mut().try_for_each(|bar| bar.surface.rebind(device)),
            SurfaceKind::Start => return self.start.rebind(device),
            SurfaceKind::DragWindow => self.drag_window.surface.rebind(device),
            SurfaceKind::RunChip => self.runs.chip.surface.rebind(device),
            SurfaceKind::Flyout => {
                self.flyout.surface.rebind(device)?;
                self.flyout.submenu.surface.rebind(device)
            }
            SurfaceKind::StatusFlyout => self.status_flyout.surface.rebind(device),
            SurfaceKind::HoverCard => self.status.card.rebind(device),
            SurfaceKind::Notices => self.rebind_notices(device),
            SurfaceKind::EdgeLines | SurfaceKind::Ring => Ok(()),
            SurfaceKind::Banners => self.rebind_banners(device),
            SurfaceKind::ScreenTool => self.screen_tool.rebind(device),
            SurfaceKind::SettingsPanes => Pane::ALL.into_iter().try_for_each(|pane| {
                self.settings_app.pane_mut(pane).map_or(Ok(()), |instance| instance.surface.rebind(device))
            }),
            SurfaceKind::ConverterTip => self.settings_app.converter_tip.rebind(device),
            SurfaceKind::SnapEditors => self.snap_editors.rebind(device),
            SurfaceKind::Notch => self.shelf.notch.as_mut().map_or(Ok(()), |notch| notch.surface.rebind(device)),
        };
        rebound.map_err(Error::from)
    }

    /// Draw every surface of `kind` again with the palette now. A surface
    /// drawn only when it shows (the drag window, the tips) takes the new
    /// palette at its next frame.
    fn repaint_surface(&mut self, kind: SurfaceKind) {
        match kind {
            // Each bar draws now, which also asks again for the tray's
            // pictures: their key carries the ink.
            SurfaceKind::Bars => (0..self.bars.len()).for_each(|index| self.draw_bar_now(index)),
            SurfaceKind::Start => {
                if self.start.visible {
                    self.start.handle.invalidate_all();
                    self.start.shadow_handle.invalidate_all();
                }
            }
            SurfaceKind::DragWindow | SurfaceKind::ConverterTip => {}
            SurfaceKind::RunChip => self.redraw_run_chip(),
            SurfaceKind::Flyout => self.place_and_draw_flyout(),
            SurfaceKind::StatusFlyout => {
                if self.status_flyout.visible {
                    self.place_and_draw_status();
                }
            }
            SurfaceKind::HoverCard => self.drop_hover_card(),
            SurfaceKind::Notices => self.redraw_notices(),
            SurfaceKind::EdgeLines => self.remake_edge_lines(),
            SurfaceKind::Banners => self.restack_banners(),
            SurfaceKind::ScreenTool => self.restore_screen_tool_frames(),
            SurfaceKind::SettingsPanes => Pane::ALL.into_iter().for_each(|pane| self.draw_pane(pane)),
            SurfaceKind::SnapEditors => self.draw_snap_editors(),
            SurfaceKind::Ring => self.draw_ring(),
            SurfaceKind::Notch => self.draw_notch_now(),
        }
    }

    /// The palette changed: every open window draws again with it, at once.
    pub(super) fn repaint_every_window(&mut self) {
        SurfaceKind::ALL.into_iter().for_each(|kind| self.repaint_surface(kind));
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SurfaceKind;

    /// What the device-loss path moves onto a new device, one name per kind.
    const MOVED_BY_THE_REBIND: [&str; 14] = [
        "Bars",
        "Start",
        "DragWindow",
        "RunChip",
        "Flyout",
        "StatusFlyout",
        "HoverCard",
        "Notices",
        "Banners",
        "ScreenTool",
        "SettingsPanes",
        "ConverterTip",
        "SnapEditors",
        "Notch",
    ];

    #[test]
    fn the_walk_names_every_kind_the_device_loss_path_moves() {
        let named: Vec<String> = SurfaceKind::ALL.iter().map(|kind| format!("{kind:?}")).collect();
        for moved in MOVED_BY_THE_REBIND {
            assert!(named.iter().any(|name| name == moved), "{moved} is not in the walk");
        }
        let unmoved: Vec<&String> = named.iter().filter(|name| !MOVED_BY_THE_REBIND.contains(&name.as_str())).collect();
        assert_eq!(unmoved, ["EdgeLines", "Ring"], "only what is made again on the new device, and what closed with the old one");
        let distinct = SurfaceKind::ALL.iter().enumerate().all(|(index, kind)| !SurfaceKind::ALL[..index].contains(kind));
        assert!(distinct, "each kind once");
    }

    #[test]
    fn the_device_loss_path_moves_surfaces_only_through_the_walk() {
        let source = include_str!("render_recovery.rs");
        let (code, _) = source.split_once("// # Tests #").expect("the tests start after the code");
        assert!(code.contains("self.rebind_surface(kind, &render_device)"), "the walk moves them");
        assert!(!code.contains(".rebind("), "no surface is moved by name");
    }
}
