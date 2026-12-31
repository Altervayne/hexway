//! The user interface: the widgets, the bar that lays them out and draws them,
//! the glyphs, the shared controls, and Start. Stays windows-rs-free: drawing
//! goes through the safe `render::RenderContext`.

// Submodules.
mod bar;
mod controls;
mod converter;
pub mod copy;
#[cfg(test)]
mod glass_frame_tests;
mod glyphs;
mod hexboard;
mod hexpick;
mod hexsnap;
mod hexspan;
mod hover_card;
mod installer;
mod instruments;
mod module_history;
pub mod motion;
mod overlays;
mod popups;
mod ring;
mod run_chip;
mod settings;
mod shelf;
#[cfg(test)]
mod small_on_glass_tests;
mod snap_editor;
mod start;
mod status;
mod update;
mod widget;
mod widgets;

// Re-exported UI API consumed by `app`. The application builds each bar from
// its resolved spec and Start from the settings, translates platform
// key/pointer events into their ui-level input types, and draws both.
pub use bar::{TrayCellShown, TrayHit, TrayShown, draw_lifted_tray_icon};
pub(crate) use bar::tray_picture_key;
pub use bar::{
    CallKind, CallShown, LaneState, OverlayShown, ProgressShown, SlotBadge, overlay_picture_key, progress_percent,
};
pub use bar::{
    Bar, BarPainter, BarSpec, HiveFace, HiveSegment, InputOutcome, KeyMove, MemberRow, MergeDrop, MergeTarget, ModuleKind,
    DOCK_REACH, Magnify, PointerEvent, PointerPlace, StartAnchor, StartSlice, StatusGesture, StatusImage, StatusPointer, WindowButtonHit,
    SlotFace, WindowChild, WindowListView, WindowSlot, band_thickness, hive_monograms,
};
#[cfg(test)]
pub(crate) use popups::LINK_ROWS;
pub use popups::JUMP_HEIGHTS;
pub use popups::{AppLine, AppMenuFacts, MenuWalk, OtherScreen, Side, WindowAct, WindowBar, app_menu_rows};
pub use popups::{HoverAt, HoverStep, QuickLinkFacts, QuickLinkItem, QuickLinkScope, hover_step, quick_link_rows};
pub use popups::{
    CardLayout, FlyoutChoice, FlyoutKey, FlyoutKind, FlyoutOutcome, FlyoutPointer, FlyoutRow,
    MenuAction, OutlinePainter, ThumbButtonShown, ThumbPicture, VOLUME_CHIP_SIZE, VolumeChipContent, VolumeChipPainter,
    VolumeChipView, WindowCard, WindowFlyout, thumb_image_key, thumb_picture_key,
};
pub(crate) use ring::{
    RingFace, RingIcon, RingStage, RingView, choose_ring_items, draw_quick_ring, draw_ring_icon, icon_requests as ring_icon_requests,
    RingMarks, action_logo, draw_cell_alone, draw_marked_ring, ring_back, ring_face, ring_form, second_ring_face,
};
pub use run_chip::{
    LineOffer, RoutineProgress, RunChip, RunChipAction, RunChipMode, RunChipView, StationState,
};
pub use shelf::{
    CardAct, ShelfContent, CardKey, CardNotice, CardOutcome, CardPointer, NOTCH_REST_WIDTH, NotchFrame, ShelfFacts, ShelfNotch, ShelfSlot,
    ShelfSummary, shelf_detail,
};
pub use start::{
    AppList, FileVersion, HeldRevision, IconOf, IconRequest, LIFT_MARGIN, Landing, Rendition, START_SIZE, Start, StartAction,
    StartActionEntry, StartApp, StartButton, StartContent, StartKey, StartKeyEvent, StartModifiers,
    StartOutcome, StartPainter, StartPlacement, StartPointerEvent, StartRun, StartSeam,
    StartWindow, TileIdentity, TileStatus, draw_start_shadow, layout_notice_words, page_icon_requests, rows_within,
    start_size,
};
pub use start::{
    AskAnswer, AskLine, CommandContent, CommandKind, Creation, PathKind, PictureFit, RunAsk, SideAction, SideChange,
    SideList, SideOffer, SideSlot, SideTarget, StartCommand,
};
pub use start::{AccountPickerEvent, AccountView, AvatarPicture, OffReason, PowerRows, SessionRows};
pub use start::{JumpAsk, StartJumpList, jump_heading};
pub use start::head_overhang;
pub use widgets::{APP_NAME_TEXT, AVATAR_SIDE, BAR_CHIP_TEXT, BarChip, BarChips};
pub use start::{AnswerSources, Prefill, TileGlyph, button_face};
pub use status::{
    AgendaFeed, AgendaFile, AgendaFileState, CalendarFeed, CalendarNow, CalendarPanel,
    PANEL_MARGIN, PanelAction, PanelFrame, PanelKey, PanelOutcome, PanelPointer, WindowsPage, WorldClockLine,
    event_title,
};
pub use status::{
    MediaFeed, MediaPanel, MediaPanelCommand, MediaShown, MixerFeed, MixerLine, OutputKind, Playback,
    QuickSettingsFeed, QuickSettingsPanel, StatusPanel, TimelineAnchor, Transport, TrayPanel, VolumeShown,
};
pub use status::{
    DetailInk, DetailMark, HistoryFeed, HistoryPanel, HistoryRow, RowAct, RowAction, RowDetail, RowThumb, Well,
};
pub use status::{
    BatteryShown, LinkShown, NetworkShown, PowerModeShown, PowerShown, RadioName, RadioShown, RadioStateShown,
    RadioStrip,
};
pub use overlays::{
    BalloonBanner, BannerPart, EDGE_LINE_BAND, EdgeLine, IDENTIFY_MARGIN, IDENTIFY_PLATE, COUNT_MARK, NoticeButton,
    NoticeChip, draw_bar_ghost, draw_edge_line, draw_identify,
    DOCK_CALL_HOP, DOCK_LINE_AWAY, DOCK_LINE_BAND, DockLine, draw_dock_line,
};
pub use settings::editor::{
    ActionChoice, AppChoice, EditorItem, EditorModel, EditorRun, HiveAction, HiveChoice, HiveLine, HiveZone,
    MemberLine, RecordOpen, RecordRequest, RematchedStep, WindowChoice,
};
pub use settings::{
    BoardAction, BoardFacts, ClipboardSpace, BandChoice, CalendarFileLine, CalendarModel, CaptionCommand, ColourAction, ColoursModel, GlassLook, GroundVerdict, TrayLine, WindowsTrayLine, ChordKey, ChordKeyEvent,
    ExportReview, FolderKind, FolderLine, BandCascade, BandLine, BandOffer, band_lines,
    HandoverFacts, HiveHotkey, ImportPreview, ReviewLine, SeedDraft, RECORD_MINIMUM_SIZE, RECORD_SIZE, RunAnswer,
    HotkeyTarget, LicenceFacts, Page, RememberedScreen, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE, ScreenLine,
    MagnifyRest, PresetLook, ScreenToolsFacts, SettingsAction, SettingsModel, SettingsOutcome, SettingsPainter, SettingsView, ShellLine,
    RingAction, RingKind, RingLine, RingOffer, RingPageModel,
    ModulesModel, SnapFacts, StepRow, TaskbarAction, TaskbarFacts, TaskbarState, TerminalModel, WinKeySwitch, edge_name, screen_number, win_v_needs,
};
pub use settings::{Holder, LineSource, LineState, ListGroup, ShortcutLine, ShortcutsModel, WinKey};
pub use converter::{
    CONVERTER_MINIMUM_SIZE, CONVERTER_TITLE, ConverterMemory, ConverterTip, ConverterTipOwner,
    JUMP_CLEARS_AFTER,
};
pub use settings::ConverterAction;
pub use module_history::{
    Fact, FactLabel, HistoryAction, HistoryFilter, HistoryKind, HistoryMemory, HistoryNotice, HistoryToast, HistoryView, HistoryWindowFeed,
    MODULES_HISTORY_MINIMUM_SIZE, Strip, ThumbBox, WindowItem, thumb_pixels,
};
pub use glyphs::{LogoState, ModuleLogo, paint_own_icon};
pub use hexboard::{
    BOARD_SIZE, BoardAct, BoardClock, BoardFile, BoardNotes, BoardPanel, BoardPause, BoardPaused, BoardPhase, BoardPreview, PREVIEW_WELL, THUMB_SIDES, WinVOffer,
    board_preview_key, board_thumb_key,
};
pub use hexpick::{
    HISTORY_SIZE, MINIMUM_HEIGHT, PickControl, PickPainter, PickScreen, colour_text, pick_control, pick_shortcut,
};
pub use hexsnap::{
    BORDER, CaptureChip, CapturePainter, CaptureScreen, ChipAction, ChipFace, FACE_SIDE, HeldFacts, NoteMark,
    RECORD_BAR_MARGIN, RecordBar, RecordBarAction, RecordBarFace, RecordEnd, SavedAfter, SnapControl, StripSide,
    THUMBNAIL, chip_size, draw_countdown_face, draw_record_strip, file_size_words, length_words, pre_record_folded,
    record_bar_size, record_chip_face, size_words, snap_control, snap_shortcut,
};
#[cfg(test)]
pub(crate) use settings::sample_settings;
#[cfg(test)]
pub use hexsnap::card_fits;
pub use snap_editor::{
    BandKey, BaseStill, BoxKey, CANNOT_EDIT_SIZE, CannotEditAct, CaptionPart, CaretTimer, ClipKey, EDITOR_CAPTION_HEIGHT, EditorKey,
    EditorLook, EditorOutcome, EditorPointer, EditorScene, EditorTarget, EditorTipOwner, EditorView, ExportAct, TextClipboard,
    VideoAsk, VideoView, ZoomKey, caption_cells, draw_snap_editor, minimum_size, minimum_size_video, open_picture, open_size, open_size_video,
    paint_document, paint_marks,
};
#[cfg(test)]
pub use snap_editor::TransportPart;
pub use hexspan::{SpanControl, SpanPainter, SpanScreen, span_control, span_shortcut};
pub use instruments::bar_state::{BarControl, BarPhase, BarState};
pub use instruments::loupe::LoupeShown;
pub use installer::{
    Busy, FinishCase, FinishProblem, FolderRefusal, FolderRefused, INSTALLER_CAPTION_HEIGHT, INSTALLER_SIZE,
    InstallerAction, InstallerFacts, InstallerFlow, InstallerModel, InstallerOutcome, InstallerPage, InstallerProgram,
    InstallerView, LeftBehind, LinkMissing, LinksMissing, ModulesUndone, NoUpdate, NotOpened, ProgressStep, RunProgress, RunFailure, SettingsEnd, TaskbarEnd,
    installer_caption_buttons, installer_height, begin_unasked,
};
pub use installer::ModuleOffer;
pub use hover_card::{
    CARD_MARGIN, CardContent, CardTarget, ChordTipPainter, HoverCardLayout, HoverCardPainter, clock_card, with_chord_row,
};
pub use status::{AttentionShown, InUseShown, IndicatorKind, IndicatorsShown, LanguageShown, QuietShown};
pub use popups::{CardMiniature, CardZone, FIRST_COLOURS, PreviewSource};
pub use settings::copy as settings_copy;
pub use settings::UpdatesFacts;
pub use update::{
    CardFace, CardShown, CheckFailure, DETAILS_TITLE as UPDATE_DETAILS_TITLE, DetailsFace, UPDATE_CARD_SIZE, UpdateAct, UpdateCard,
    UpdateCommand, UpdateEvent, UpdateFailure, UpdateLine, UpdateMoment, UpdateState, UpdateWait, Updated, card_face, details_face,
    details_size, line_words, update_line_size,
};
pub use widget::{AppMenuPart, Needs, QuickAction, WidgetAction};
pub use widgets::MediaPart;
pub use widgets::{ClockReading, StartPicture, WorldReading};

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one concern of the interface; the cap counts the lines
    // above a file's test module, for every `.rs` file under this directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_ui_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/ui", MAXIMUM_CODE_LINES_PER_FILE);
    }
}
