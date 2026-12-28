//! What the imagery workers do off the UI thread (`imagery_worker` starts
//! them): a shell icon at an exact size (none for an app whose shortcut
//! points at a network path), another app's window's own icon (asking the
//! window, under a short timeout), a tray icon, an app's overlay icon or a
//! thumbnail toolbar button's icon from the tray's own copy, a tile's own
//! picture decoded for the exact box it fills, a media session's art decoded
//! from memory for its box, a file's thumbnail, the Windows account (its name, policies and
//! power offer, and its picture for the avatar), the names programs give
//! themselves, whether files are there, and a picked picture imported into the images folder (caps
//! checked, shrunk, encoded as PNG, then written once under its content
//! name). Only a stored picture's bare name is ever turned into a path, and
//! only inside the images folder.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

// -- Crate Imports --
use super::apps_list::program_names::read_programs;
use super::picture_words::{not_stored, refusal_phrase};
use crate::app::windows::program_cache::SharedProgramCache;
use crate::app::account::{AccountAsk, AccountReading, read_account};
use crate::config::{expand_environment_variables, image_file, store_image};
use crate::jump::JumpIcon;
use crate::platform::{
    ForeignWindow, IconPass, IconResult, IconSource, PathPresence, PictureFit, SeenFile, decode_art, decode_picture,
    file_thumbnail, import_picture, is_dangerous_ending, is_network_path, look_at_files, probe_path, read_account_picture, shell_icon, window_icon,
};
use crate::ui::copy::Phrase;
use crate::ui::{IconOf, PictureFit as ShownFit};

/// One piece of work for the worker.
#[derive(Clone)]
pub(in crate::app) enum ImageryWork {
    Icon {
        source: IconSource,
        pixels: u32,
        pass: IconPass,
        /// The target of the shortcut an app is, when it is one: on a
        /// network path, the app has no icon, as a path there has none.
        link_target: Option<String>,
    },
    /// The thumbnail of the file at `path`, for a box of `size` pixels.
    Thumbnail { path: PathBuf, size: (u32, u32) },
    /// A window's own icon.
    WindowIcon { window: ForeignWindow, pixels: u32 },
    /// A stored picture, for a box of exactly this many pixels.
    Picture {
        path: PathBuf,
        size: (u32, u32),
        fit: PictureFit,
    },
    /// A media session's art, from its bytes, for a square box of `pixels`.
    Art {
        bytes: std::sync::Arc<[u8]>,
        pixels: u32,
    },
    /// The tray icon `icon`'s picture of `serial`, from the tray's own copy,
    /// for a square box of `pixels`; re-inked to `ink` when it is a dark
    /// grey glyph against a surface of relative luminance `surface`.
    TrayPicture {
        copy: std::sync::Arc<crate::platform::TrayIconCopy>,
        pixels: u32,
        ink: (u8, u8, u8),
        surface: f32,
        icon: u64,
        serial: u64,
    },
    /// An app's overlay icon, from the tray's own copy, for a square box of
    /// `pixels`, as the app drew it; `sequence` is its place in the badge
    /// book.
    OverlayPicture {
        copy: std::sync::Arc<crate::platform::TrayIconCopy>,
        pixels: u32,
        sequence: u64,
    },
    /// A thumbnail toolbar button's icon, from the tray's own copy, for a
    /// square box of `pixels`, as the app drew it.
    ThumbPicture {
        copy: std::sync::Arc<crate::platform::TrayIconCopy>,
        pixels: u32,
    },
    /// A picked file, to store no larger than `longest_side`.
    Import {
        path: PathBuf,
        folder: PathBuf,
        longest_side: u32,
    },
    /// A read of the Windows account, and its picture for a box of `size`.
    Account(AccountAsk),
    AccountPicture { size: (u32, u32) },
    /// What each program says about itself, read into the shared cache.
    ReadPrograms { paths: Vec<String>, cache: SharedProgramCache },
    /// Whether each path is there, and what each file on the shelf is now.
    ProbePaths { paths: Vec<String> },
    LookAtFiles { paths: Vec<PathBuf> },
    /// Whether Windows calls each file name ending dangerous to open.
    RateEndings { endings: Vec<String> },
}

/// A job: its work and the key its pixels are kept under.
#[derive(Clone)]
pub(in crate::app) struct ImageryJob {
    pub(in crate::app) key: u64,
    pub(in crate::app) work: ImageryWork,
}

/// What the worker made of a job.
pub(in crate::app) enum ImageryResult {
    Pixels(IconResult),
    /// A stored picture's bare name, or why the picture was refused.
    Imported(Result<String, Phrase>),
    Account(AccountReading),
    ProgramsRead,
    PathsProbed(Vec<(String, PathPresence)>),
    FilesSeen(Vec<(PathBuf, SeenFile)>),
    EndingsRated(Vec<(String, bool)>),
}

/// A job and what came of it.
pub(in crate::app) struct ImageryOutcome {
    pub(in crate::app) job: ImageryJob,
    pub(in crate::app) result: ImageryResult,
}

pub(in crate::app) fn serve(job: ImageryJob, _: &AtomicBool) -> ImageryOutcome {
    let result = match &job.work {
        ImageryWork::Icon { source, pixels, pass, link_target } => ImageryResult::Pixels(match link_target {
            Some(target) if behind_network(target) => IconResult::Unavailable,
            _ => shell_icon(source, *pixels, *pass),
        }),
        ImageryWork::Thumbnail { path, size } => ImageryResult::Pixels(file_thumbnail(path, *size)),
        ImageryWork::WindowIcon { window, pixels } => ImageryResult::Pixels(window_icon(*window, *pixels)),
        ImageryWork::Picture { path, size, fit } => {
            ImageryResult::Pixels(match decode_picture(path, *size, *fit) {
                Ok(pixels) => IconResult::Pixels(pixels),
                Err(_) => IconResult::Unavailable,
            })
        }
        ImageryWork::Art { bytes, pixels } => ImageryResult::Pixels(match decode_art(bytes, (*pixels, *pixels)) {
            Ok(pixels) => IconResult::Pixels(pixels),
            Err(_) => IconResult::Unavailable,
        }),
        ImageryWork::Account(ask) => ImageryResult::Account(read_account(*ask)),
        ImageryWork::ReadPrograms { paths, cache } => { read_programs(paths, cache); ImageryResult::ProgramsRead }
        ImageryWork::ProbePaths { paths } => ImageryResult::PathsProbed(probe_all(paths)),
        ImageryWork::LookAtFiles { paths } => ImageryResult::FilesSeen(look_at_files(paths.clone())),
        ImageryWork::AccountPicture { size } => {
            ImageryResult::Pixels(read_account_picture(*size).map_or(IconResult::Unavailable, IconResult::Pixels))
        }
        ImageryWork::TrayPicture { copy, pixels, ink, surface, .. } => ImageryResult::Pixels(tray_pixels(copy, *pixels, *ink, *surface)),
        ImageryWork::OverlayPicture { copy, pixels, .. } | ImageryWork::ThumbPicture { copy, pixels } => {
            ImageryResult::Pixels(copy.pixels(*pixels).map_or(IconResult::Unavailable, IconResult::Pixels))
        }
        ImageryWork::RateEndings { endings } => {
            ImageryResult::EndingsRated(endings.iter().map(|ending| (ending.clone(), is_dangerous_ending(ending))).collect())
        }
        ImageryWork::Import { path, folder, longest_side } => ImageryResult::Imported(
            import_picture(path, *longest_side)
                .map_err(refusal_phrase)
                .and_then(|png| {
                    store_image(folder, &png).map_err(|error| not_stored(error.to_string()))
                }),
        ),
    };
    ImageryOutcome { job, result }
}

fn probe_all(paths: &[String]) -> Vec<(String, PathPresence)> {
    paths.iter().map(|path| (path.clone(), probe_path(path))).collect()
}

/// Whether a shortcut's `link_target` (`%VAR%` expanded) is on a network
/// path, so the app it opens is given no icon and the shell is not asked.
pub(in crate::app::state) fn behind_network(link_target: &str) -> bool {
    is_network_path(&expand_environment_variables(link_target.trim()))
}

/// A tray icon's copy at `pixels` square, re-inked to `ink` when it is a
/// dark grey glyph against a surface of relative luminance `surface`.
fn tray_pixels(copy: &crate::platform::TrayIconCopy, pixels: u32, ink: (u8, u8, u8), surface: f32) -> IconResult {
    let Some(decoded) = copy.pixels(pixels) else {
        return IconResult::Unavailable;
    };
    if !crate::tray::wants_reink(decoded.bytes(), surface) {
        return IconResult::Pixels(decoded);
    }
    let inked = crate::tray::reinked(decoded.bytes(), ink);
    crate::platform::ImagePixels::new(decoded.width(), decoded.height(), inked).map_or(IconResult::Unavailable, IconResult::Pixels)
}

/// The work an icon request asks for, or `None` for a picture with no folder
/// or with a name that is not one, or a window no longer there. `window_of`
/// finds a tracked window by its handle bits and process; `link_of` the
/// target of the shortcut an installed app is, by its parsing name.
pub(in crate::app) fn work_of(
    of: &IconOf,
    pixels: u32,
    images_folder: Option<&PathBuf>,
    window_of: &dyn Fn(isize, u32) -> Option<ForeignWindow>,
    link_of: &dyn Fn(&str) -> Option<String>,
) -> Option<ImageryWork> {
    Some(match of {
        IconOf::Window { bits, process_id, .. } => ImageryWork::WindowIcon {
            window: window_of(*bits, *process_id)?,
            pixels,
        },
        IconOf::App(name) => ImageryWork::Icon {
            source: IconSource::App(name.clone()),
            pixels,
            pass: IconPass::Cached,
            link_target: link_of(name),
        },
        IconOf::Path(path) | IconOf::File(path) => ImageryWork::Icon {
            source: if matches!(of, IconOf::File(_)) { IconSource::File(path.clone()) } else { IconSource::Path(path.clone()) },
            pixels,
            pass: IconPass::Cached,
            link_target: None,
        },
        IconOf::Picture { name, width, height, fit } => ImageryWork::Picture {
            path: image_file(images_folder?, name)?,
            size: (*width, *height),
            fit: picture_fit(*fit),
        },
        IconOf::AppPicture { name, fit } => ImageryWork::Picture {
            path: image_file(images_folder?, name)?,
            size: (pixels, pixels),
            fit: picture_fit(*fit),
        },
        IconOf::AccountPicture { width, height, .. } => ImageryWork::AccountPicture { size: (*width, *height) },
        // A location is read from its file, which the shell's cache never
        // holds, so it skips the cached pass.
        IconOf::Jump(icon) => {
            let pass = if matches!(icon, JumpIcon::Location { .. }) { IconPass::Full } else { IconPass::Cached };
            ImageryWork::Icon { source: IconSource::Jump(icon.clone()), pixels, pass, link_target: None }
        }
        IconOf::Thumbnail { file, height } => ImageryWork::Thumbnail { path: PathBuf::from(&file.path), size: (pixels, *height) },
    })
}

/// How a picture covers its box, in the codec's terms.
fn picture_fit(fit: ShownFit) -> PictureFit {
    match fit {
        ShownFit::Contain => PictureFit::Contain,
        ShownFit::Cover { focus, zoom } => PictureFit::Cover {
            focus: (f32::from(focus.0) / 100.0, f32::from(focus.1) / 100.0),
            zoom: f32::from(zoom) / 100.0,
        },
    }
}
