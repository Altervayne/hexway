//! Picking an app, file or folder for a Start tile or a side panel icon, a
//! picture for the Start button, a calendar file, and an item of the quick
//! ring. The system's Open dialog is modal to the window that asked and pumps
//! messages, so it runs outside every handler; while it is up that window
//! stays. The pick then pins the path as a tile, puts a quick command opening
//! it in the side panel's first icon row, or adds it to the ring. A path asks
//! before its first run, as every path does, but the ring's: that one is
//! trusted as it is added.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::super::AppState;
use super::super::picture_words::{DIALOG_ALL_FILES, DIALOG_PICTURES, DIALOG_TITLE};
use super::super::settings_window::Pane;
use super::super::start_close::StartClose;
use crate::config::{ImportMode, LayoutEdit, TileTarget, path_name};
use crate::locale::TextKey;
use crate::platform::{PickKind, PickerWords, SystemEvent, pick_path};
use crate::ui::PathKind;

const CHOOSE_FILE: TextKey = TextKey::new("picture.dialog.choose_file");
const CHOOSE_FOLDER: TextKey = TextKey::new("picture.dialog.choose_folder");
const CHOOSE_SETUP: TextKey = TextKey::new("settings.setup_file.open_title");
const CHOOSE_CALENDAR: TextKey = TextKey::new("settings.calendar.open_title");
const DIALOG_CALENDARS: TextKey = TextKey::new("settings.calendar.filter");

/// What a picked path is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum PathUse {
    /// A tile at the end of this page of Start.
    Tile {
        page: usize,
    },
    /// An action at the end of the side panel, asked for from Settings, and
    /// from Start.
    SettingsItem,
    SideItem,
    /// An item of the quick ring, asked for from Settings: of its first ring,
    /// or of the second ring the item `parent` opens.
    RingItem {
        parent: Option<String>,
        spot: crate::config::RingSpot,
    },
    /// The editors' field of this row.
    EditorField(crate::ui::StepRow),
    /// Where a setup file is written, and the one read.
    ExportSetup,
    ImportSetup,
    /// The Start button's own picture.
    StartButtonPicture,
    /// The calendar file of this slot, from 0.
    CalendarFile(u8),
    /// The folder Hexsnap's chip saves a capture into that could not be
    /// saved where the settings say.
    CaptureFolder,
    /// The folder Hexsnap's settings save captures into, or recordings.
    SnapFolder {
        recordings: bool,
    },
    /// The program the clipboard history leaves out.
    ProgramLeftOut,
}

impl AppState {
    /// Show the Open dialog for a path of `kind`, outside the handler, over
    /// the window `path_use` came from.
    pub(in crate::app::state) fn pick_path_for(&mut self, path_use: PathUse, kind: PathKind) {
        if self.runs.dialog_open.get() {
            return;
        }
        let owner = match path_use {
            PathUse::EditorField(_) => match self.settings_app.record.as_ref() {
                Some(instance) => instance.handle,
                None => return,
            },
            PathUse::SettingsItem
            | PathUse::RingItem { .. }
            | PathUse::ExportSetup
            | PathUse::ImportSetup
            | PathUse::StartButtonPicture
            | PathUse::SnapFolder { .. }
            | PathUse::ProgramLeftOut
            | PathUse::CalendarFile(_) => match self.settings_app.instance.as_ref() {
                Some(instance) => instance.handle,
                None => return,
            },
            PathUse::CaptureFolder => match self.snap_chip_window() {
                Some(window) => window,
                None => return,
            },
            _ => self.start.handle,
        };
        let catalog = self.catalog();
        let (title, pick) = match (&path_use, kind) {
            (PathUse::ImportSetup, _) => (CHOOSE_SETUP, PickKind::File),
            (PathUse::StartButtonPicture, _) => (DIALOG_TITLE, PickKind::Picture),
            (PathUse::CalendarFile(_), _) => (CHOOSE_CALENDAR, PickKind::Calendar),
            (_, PathKind::File) => (CHOOSE_FILE, PickKind::File),
            (_, PathKind::Folder) => (CHOOSE_FOLDER, PickKind::Folder),
        };
        let words = PickerWords {
            title: catalog.text(title).to_owned(),
            pictures: catalog.text(DIALOG_PICTURES).to_owned(),
            all_files: catalog.text(DIALOG_ALL_FILES).to_owned(),
            calendars: catalog.text(DIALOG_CALENDARS).to_owned(),
        };
        let open = Rc::clone(&self.runs.dialog_open);
        let slot = Rc::clone(&self.runs.picked_path);
        let poster = self.host.handle().worker_poster();
        open.set(true);
        self.settings_app.editor_dialog = matches!(path_use, PathUse::EditorField(_));
        let scheduled = self.host.handle().run_outside_handler(move || {
            let picked = pick_path(owner, &words, pick).map_err(|error| error.to_string());
            open.set(false);
            *slot.borrow_mut() = Some((path_use, picked));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            self.runs.dialog_open.set(false);
            self.settings_app.editor_dialog = false;
            eprintln!("hexway: the Open dialog could not be shown: {error}");
        }
    }

    /// The Open dialog closed: use what it picked. Over Start, a pick made
    /// while another window took the foreground only hides Start.
    pub(in crate::app::state) fn drain_picked_path(&mut self) {
        let picked = self.runs.picked_path.borrow_mut().take();
        let Some((path_use, picked)) = picked else {
            return;
        };
        self.settings_app.editor_dialog = false;
        let over_start = matches!(path_use, PathUse::Tile { .. } | PathUse::SideItem);
        if over_start && self.start.visible && !self.start.handle.is_foreground() {
            self.close_start(StartClose::GiveBack);
            return;
        }
        // A capture's folder dialog closed with none gives the capture back.
        if path_use == PathUse::CaptureFolder && !matches!(picked, Ok(Some(_))) {
            if let Err(error) = &picked {
                eprintln!("hexway: {error}");
            }
            return self.capture_folder_closed();
        }
        let path = match picked {
            Ok(Some(path)) => path.to_string_lossy().into_owned(),
            Ok(None) => return,
            Err(error) => {
                eprintln!("hexway: {error}");
                return;
            }
        };
        // What the pick changes is said in the window it was made for.
        self.settings_app.acting = match path_use {
            PathUse::EditorField(_) => Pane::Record,
            _ => Pane::Settings,
        };
        match path_use {
            PathUse::Tile { page } => self.commit_layout_edit(LayoutEdit::Pin {
                label: path_name(&path),
                target: TileTarget::Path(path),
                target_path: None,
                page,
                cell: None,
            }),
            PathUse::SettingsItem => self.add_path_from_settings(&path),
            PathUse::RingItem { parent, spot } => self.add_path_to_ring(parent.as_deref(), spot, path),
            PathUse::SideItem => self.add_path_item(&path),
            PathUse::EditorField(row) => self.with_settings_view(|view| view.browsed(row, &path)),
            PathUse::ExportSetup => self.write_setup(path.into()),
            PathUse::ImportSetup => self.read_setup(path.into(), ImportMode::AddPages),
            PathUse::StartButtonPicture => self.import_start_button_picture(path.into()),
            PathUse::CalendarFile(slot) => self.commit_calendar_file(slot, path),
            PathUse::CaptureFolder => self.save_kept_capture_in(path.into()),
            PathUse::SnapFolder { recordings } => self.commit_snap_folder(recordings, path.into()),
            PathUse::ProgramLeftOut => self.leave_out_file(&path),
        }
    }
}
