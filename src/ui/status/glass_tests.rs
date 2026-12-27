//! What the status panels draw on glass, measured on their pixels: their text
//! over anything behind, wherever the pointer is; the shadow beside the panel
//! alone; the square side flush against a bar; and the opaque frame left as
//! it was.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::calendar::sample_calendar;
use super::panel_input::PanelPointer;
use super::{
    BatteryShown, DetailInk, HistoryFeed, HistoryPanel, HistoryRow, LinkShown, MediaFeed, MediaPanel, MediaShown, MixerFeed, MixerLine,
    NetworkShown, PanelFrame, Playback, PowerModeShown, PowerShown, QuickSettingsFeed, QuickSettingsPanel, QuietShown, RadioName, RadioShown,
    RadioStateShown, RadioStrip, RowAct, RowAction, RowDetail, RowThumb, StatusPanel, TimelineAnchor, Transport, TrayPanel, VolumeShown, Well,
};
use crate::config::{BarStyle, DockEdge, ModuleSet};
use crate::locale::Catalog;
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{LogicalPoint, RenderDevice};
use crate::ui::bar::TrayCellShown;
use crate::ui::copy::ShownText;
use crate::ui::glass_frame_tests::{Frame, every_glass, faint_texts};
use crate::ui::hexboard::act_states_harness::act_states;
use crate::ui::hexboard::{BoardPhase, board_harness};

// ##############
// # The panels #
// ##############

fn session(token: u64, title: &str, playback: Playback) -> MediaShown {
    let elapsed = Duration::from_secs(70);
    MediaShown {
        token,
        title: ShownText::clean(title),
        artist: ShownText::clean("A quiet band"),
        app_name: ShownText::clean("Player"),
        icon: None,
        art: None,
        playback,
        transport: Transport { play: true, pause: true, next: true, previous: true, seek: true },
        timeline: Some(TimelineAnchor { at: Instant::now(), elapsed, duration: Some(Duration::from_secs(180)), rate: 0.0 }),
    }
}

fn quick_settings(strip: RadioStrip) -> StatusPanel {
    let line = |key, name: &str, muted, settable| MixerLine {
        key,
        name: ShownText::clean(name),
        icon: None,
        system: false,
        level: 70,
        muted,
        ended: false,
        settable,
    };
    let radio = |name, state| RadioShown { name, state, pending: None, settable: true };
    let feed = QuickSettingsFeed {
        volume: VolumeShown::Level { level: 40, muted: false },
        device: ShownText::clean("Speakers"),
        settable: true,
        media: Some(session(1, "Evening song", Playback::Playing)),
        mixer: MixerFeed::Open(vec![line(1, "Browser", false, true), line(2, "Mail", true, true), line(3, "Backup", false, false)]),
        network: NetworkShown::Connected { link: LinkShown::Wireless, internet: true, name: None },
        rates: Some((1_200_000, 90_000)),
        radios: vec![radio(RadioName::WiFi, RadioStateShown::On), radio(RadioName::Bluetooth, RadioStateShown::Off)],
        strip,
        power: PowerShown {
            battery: Some(BatteryShown { percent: Some(64), charging: false, full: false, minutes_left: Some(130) }),
            energy_saver: false,
            mode: Some(PowerModeShown::Balanced),
        },
        focus: QuietShown::Focus { minutes_left: 18 },
        ..QuickSettingsFeed::default()
    };
    StatusPanel::QuickSettings(Box::new(QuickSettingsPanel::new(feed, Catalog::english(), BarStyle::Premium)))
}

fn history(rows: Vec<HistoryRow>) -> StatusPanel {
    StatusPanel::History(Box::new(HistoryPanel::new(HistoryFeed { rows, capture_key: None, not_added: ModuleSet::NONE }, Catalog::english(), BarStyle::Premium)))
}

fn history_rows() -> Vec<HistoryRow> {
    let act = |act| RowAction { act, enabled: true };
    let inks = [DetailInk::Secondary, DetailInk::Tertiary, DetailInk::Critical];
    let row = |(key, ink): (usize, DetailInk)| HistoryRow {
        key: key as u64,
        well: if key == 1 { Well::Video } else { Well::Letters },
        thumb: RowThumb::None,
        length: (key == 1).then(|| "0:42".to_owned()),
        title: "Meeting notes".to_owned(),
        dimmed: false,
        detail: RowDetail { mark: None, ink, text: "Missing - 14:52".to_owned() },
        actions: vec![act(RowAct::Copy), act(RowAct::Star { on: true })],
        primary: Some(act(RowAct::Copy)),
        open: None,
    };
    inks.into_iter().enumerate().map(row).collect()
}

fn tray(hidden: u64) -> StatusPanel {
    let cell = |id| TrayCellShown { id, tip: vec![ShownText::clean("Sync")], unread: id == 4, ..TrayCellShown::default() };
    let cells = (vec![cell(1), cell(2)], (3..3 + hidden).map(cell).collect());
    StatusPanel::Tray(Box::new(TrayPanel::new(cells, true, 0, Catalog::english(), BarStyle::Premium)))
}

fn board(phase: BoardPhase, hidden: bool) -> StatusPanel {
    let sample = if phase == BoardPhase::Welcome { board_harness::sample_welcome } else { board_harness::sample_panel };
    let mut panel = sample(BarStyle::Premium, Catalog::english());
    panel.set_hidden(hidden, hidden);
    StatusPanel::Hexboard(Box::new(panel))
}

/// One of each, and those that show other lines when they have less to show.
pub(super) fn panels() -> Vec<(&'static str, StatusPanel)> {
    // What lies over the clipboard history is opaque: its lines alone are on glass.
    let lines = act_states(BarStyle::Premium, Catalog::english()).into_iter().filter(|(state, _)| state.starts_with("line-"));
    let sessions = vec![session(1, "Evening song", Playback::Playing), session(2, "Morning show", Playback::Paused)];
    let media = |sessions: Vec<MediaShown>| {
        let current = sessions.first().map(|session| session.token);
        StatusPanel::Media(MediaPanel::new(MediaFeed { current, sessions }, Catalog::english(), BarStyle::Premium, Instant::now()))
    };
    let mut panels = vec![
        ("calendar", StatusPanel::Calendar(Box::new(sample_calendar(false)))),
        ("year", StatusPanel::Calendar(Box::new(sample_calendar(true)))),
        ("quick settings", quick_settings(RadioStrip::KeepOff)),
        ("refused", quick_settings(RadioStrip::Refused)),
        ("media", media(sessions)),
        ("no media", media(Vec::new())),
        ("tray", tray(6)),
        ("no icons", tray(0)),
        ("history", history(history_rows())),
        ("no history", history(Vec::new())),
        ("clipboard history", board(BoardPhase::List, false)),
        ("no clipboard history", board(BoardPhase::Welcome, false)),
        ("no previews", board(BoardPhase::List, true)),
    ];
    panels.extend(lines.map(|(state, panel)| (state, StatusPanel::Hexboard(Box::new(panel)))));
    panels
}

/// `panel` with its words measured, against a bar on `flush`.
pub(super) fn fitted(device: &RenderDevice, mut panel: StatusPanel, flush: Option<DockEdge>) -> StatusPanel {
    let context = device.text_core().measure_context();
    panel.set_frame(PanelFrame { flush, seam: flush.map(|_| 60.0), ..PanelFrame::default() });
    panel.fit_height(2000.0);
    panel.fit_text(&|text, style| context.measure_text(text, style).width);
    panel
}

pub(super) fn frame(device: &RenderDevice, panel: &StatusPanel, palette: &Palette, dpi: u32) -> Frame {
    Frame::of(device, panel.painter(palette).as_mut(), panel.size(), dpi)
}

// #########
// # Tests #
// #########

fn assert_read(device: &RenderDevice, name: &str, panel: &StatusPanel, glass: &GlassPanel, dpi: u32) {
    let faint = faint_texts(device, panel.painter(&glass.opaque).as_mut(), panel.size(), dpi, glass.palette.text_disabled);
    assert!(faint.is_empty(), "{name}: {faint:#?}");
}

#[test]
fn every_text_of_every_panel_reads_over_white_and_over_black() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        for (what, panel) in panels() {
            let mut panel = fitted(&device, panel, Some(DockEdge::Bottom));
            panel.set_glass(Some(glass.clone()));
            assert_read(&device, &format!("{name}, {what}"), &panel, &glass, 144);
        }
    }
}

/// Every plate a pointer lights, and every one it presses, on one look of each
/// ground: a wrong colour or two plates over each other show on any.
#[test]
fn every_text_still_reads_wherever_the_pointer_rests_or_presses() {
    const STEP: f32 = 16.0;
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass().into_iter().filter(|(name, _)| ["frosted-dark", "amber-light"].contains(&name.as_str())) {
        for (what, panel) in panels().into_iter().filter(|(what, _)| !what.starts_with("no ")) {
            let mut panel = fitted(&device, panel, Some(DockEdge::Bottom));
            panel.set_glass(Some(glass.clone()));
            let (size, mut lit) = (panel.size(), 0);
            for row in 0..(size.height / STEP) as u32 {
                // One column along the rows, and one through what stands at their end.
                for x in [60.0, size.width - 40.0] {
                    let at = LogicalPoint { x, y: (row as f32 + 0.5) * STEP };
                    if !panel.on_pointer(PanelPointer::Moved(at)).redraw {
                        continue;
                    }
                    lit += 1;
                    assert_read(&device, &format!("{name}, {what}, hovered at {at:?}"), &panel, &glass, 96);
                    panel.on_pointer(PanelPointer::Pressed(at));
                    assert_read(&device, &format!("{name}, {what}, pressed at {at:?}"), &panel, &glass, 96);
                    panel.on_pointer(PanelPointer::Exited);
                }
            }
            assert!(lit > 0, "{what}: nothing lights");
        }
    }
}

#[test]
fn a_panel_is_let_through_whole_with_its_shadow_beside_it_and_its_flush_side_square() {
    let device = RenderDevice::new().expect("a render device");
    let (_, glass) = every_glass().swap_remove(1);
    let tint = glass.palette.surface_raised;
    let wanted = [tint.blue, tint.green, tint.red, 1.0].map(|level| level * tint.alpha * 255.0);
    let near = |own: [f32; 4]| own.iter().zip(wanted).all(|(own, wanted)| (own - wanted).abs() <= 2.0);
    for flush in [None, Some(DockEdge::Bottom), Some(DockEdge::Top), Some(DockEdge::Left), Some(DockEdge::Right)] {
        for dpi in [96, 144] {
            let mut panel = fitted(&device, tray(6), flush);
            panel.set_glass(Some(glass.clone()));
            let (frame, plate) = (frame(&device, &panel, &glass.opaque, dpi), panel.glass_plate());
            let bounds = plate.bounds;
            assert!(near(frame.pixel(bounds.left + 4.0, (bounds.top + bounds.bottom) / 2.0)), "{flush:?}, {dpi}: a strip of bare panel");
            let corners = [
                (bounds.left, bounds.top, plate.corners.top_left, 1.0, 1.0),
                (bounds.right, bounds.top, plate.corners.top_right, -1.0, 1.0),
                (bounds.left, bounds.bottom, plate.corners.bottom_left, 1.0, -1.0),
                (bounds.right, bounds.bottom, plate.corners.bottom_right, -1.0, -1.0),
            ];
            let square = corners.iter().filter(|(_, _, radius, ..)| *radius == 0.0).count();
            assert_eq!(square, if flush.is_some() { 2 } else { 0 }, "{flush:?}");
            for (x, y, radius, across, down) in corners {
                let inside = frame.pixel(x + across * 2.0, y + down * 2.0);
                let covered = near(inside);
                assert_eq!(covered, radius == 0.0, "{flush:?}, {dpi}: {inside:?} at {x}, {y}");
            }
            for (edge, x, y) in [
                (DockEdge::Left, bounds.left - 2.0, (bounds.top + bounds.bottom) / 2.0),
                (DockEdge::Right, bounds.right + 2.0, (bounds.top + bounds.bottom) / 2.0),
            ] {
                if flush != Some(edge) {
                    assert!(frame.pixel(x, y)[3] > 0.0, "{flush:?}, {dpi}: the shadow beside it");
                }
            }
        }
    }
}

#[test]
fn a_panel_taken_off_glass_draws_what_it_drew_before_it_had_any() {
    let device = RenderDevice::new().expect("a render device");
    let (_, glass) = every_glass().swap_remove(1);
    for palette in [Palette::CORRIDOR, glass.opaque] {
        for (what, panel) in panels() {
            let mut panel = fitted(&device, panel, Some(DockEdge::Bottom));
            let before = frame(&device, &panel, &palette, 96);
            panel.set_glass(Some(glass.clone()));
            let on = frame(&device, &panel, &palette, 96);
            panel.set_glass(None);
            let after = frame(&device, &panel, &palette, 96);
            assert_eq!(before.size, on.size, "{what}: glass moves nothing");
            assert!(before.rows == after.rows && before.rows != on.rows, "{what}");
        }
    }
}

#[test]
fn a_chamfered_panel_takes_no_glass() {
    let console = |style| StatusPanel::Media(MediaPanel::new(MediaFeed::default(), Catalog::english(), style, Instant::now()));
    assert!(!console(BarStyle::Console).takes_glass() && console(BarStyle::Premium).takes_glass());
    assert!(panels().iter().all(|(_, panel)| panel.takes_glass()));
}

/// Writes every panel in every material on both grounds at 100 and 150
/// percent into the folder `HEXWAY_PICTURES` names.
#[test]
#[ignore = "writes pictures"]
fn the_status_panels_on_glass_are_written_as_pictures() {
    use crate::ui::bar::{png, wallpaper};
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for dpi in [96, 144] {
        for (name, glass) in every_glass() {
            for (over, behind) in [("wallpaper", wallpaper as fn(f32, f32) -> [f32; 3]), ("white", |_, _| [255.0; 3]), ("black", |_, _| [0.0; 3])] {
                let shown = ["calendar", "quick settings", "media", "tray", "history"];
                let frames: Vec<Frame> = panels()
                    .into_iter()
                    .filter(|(what, _)| shown.contains(what))
                    .map(|(_, panel)| {
                        let mut panel = fitted(&device, panel, Some(DockEdge::Bottom));
                        panel.set_glass(Some(glass.clone()));
                        panel.on_pointer(PanelPointer::Moved(LogicalPoint { x: 60.0, y: 100.0 }));
                        frame(&device, &panel, &glass.opaque, dpi)
                    })
                    .collect();
                let (rows, width, height) = crate::ui::glass_frame_tests::sheet(&frames, behind);
                std::fs::write(folder.join(format!("status-{name}-{over}-{}.png", dpi * 100 / 96)), png(&rows, width, height)).expect("written");
            }
        }
    }
}
