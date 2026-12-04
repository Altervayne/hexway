//! A recording's first frame, read back from its finished file for the
//! history's thumbnail: a Media Foundation source reader with its video
//! processing on decodes the first video stream to RGB32, whose fourth byte
//! carries nothing and is set opaque. The frame's layout and its picture,
//! without a decoder's padding, are read as `frame_layout` reads every
//! decoded frame. The frame is scaled down to the box it is asked for,
//! never up, and its own size and the file's length come back with it.
//! Everything runs on the calling thread, in its COM apartment, under its
//! own start of Media Foundation; a file Media Foundation cannot open (no
//! media pack on Windows N, a partial file) is an error the caller shows as
//! a placeholder.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMFSample, IMFSourceReader, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READERF_ERROR, MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video,
    MFVideoFormat_RGB32,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::media_foundation::MediaFoundation;
use super::{RecordingFailure, RecordingStep, failed_at, refused_at};
use crate::platform::capture::scale_image;
use crate::platform::file_move::wide;
use crate::platform::image_pixels::ImagePixels;
use crate::platform::video_edit::{duration_ms, frame_layout, frame_rows};

/// The most reads the first frame may take: a read can answer with no
/// sample (a gap, a format change) before the first one comes.
const MOST_READS: usize = 64;
const STEP: RecordingStep = RecordingStep::FirstFrame;

/// A recording's first frame and what its file says of itself.
#[derive(Debug, PartialEq, Eq)]
pub struct FirstFrame {
    /// The frame, opaque, scaled down to fit the box it was asked for.
    pub pixels: ImagePixels,
    /// The frame's own size.
    pub width: u32,
    pub height: u32,
    /// The file's length, when it names one.
    pub duration_ms: Option<u64>,
}

/// The first frame of the recording at `path`, scaled down to fit
/// `box_size`.
pub fn first_frame(path: &Path, box_size: (u32, u32)) -> Result<FirstFrame, RecordingFailure> {
    // Started first, so shut down after every object read_frame made.
    let _media = MediaFoundation::start()?;
    let (frame, duration_ms) = read_frame(path)?;
    let (width, height) = (frame.width(), frame.height());
    let (fitted_width, fitted_height) = fitted((width, height), box_size);
    let pixels = if (fitted_width, fitted_height) == (width, height) {
        frame
    } else {
        scale_image(&frame, fitted_width, fitted_height).map_err(|_| refused_at(STEP))?
    };
    Ok(FirstFrame { pixels, width, height, duration_ms })
}

/// The first frame of the file at `path` at its shown size, and the file's
/// length.
fn read_frame(path: &Path) -> Result<(ImagePixels, Option<u64>), RecordingFailure> {
    let path = wide(path);
    let video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    // SAFETY: Media Foundation runs on this thread (`first_frame`); the
    // attributes, the reader and the wanted type are made and used here, and
    // the path is a NUL-terminated wide string that outlives the call.
    let reader = unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1).map_err(failed_at(STEP))?;
        let attributes = attributes.ok_or(refused_at(STEP))?;
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(failed_at(STEP))?;
        let reader = MFCreateSourceReaderFromURL(PCWSTR(path.as_ptr()), &attributes).map_err(failed_at(STEP))?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(failed_at(STEP))?;
        reader.SetStreamSelection(video, true).map_err(failed_at(STEP))?;
        let wanted = MFCreateMediaType().map_err(failed_at(STEP))?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(failed_at(STEP))?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(failed_at(STEP))?;
        reader.SetCurrentMediaType(video, None, &wanted).map_err(failed_at(STEP))?;
        reader
    };
    let duration_ms = duration_ms(&reader);
    let sample = first_sample(&reader, video)?;
    // SAFETY: the reader's type now, after the first sample, so a format
    // change on the way to it is seen.
    let media_type = unsafe { reader.GetCurrentMediaType(video) }.map_err(failed_at(STEP))?;
    let layout = frame_layout(&media_type).map_err(failed_at(STEP))?;
    let rows = frame_rows(&sample, layout).map_err(failed_at(STEP))?;
    let pixels = ImagePixels::new(layout.picture.width, layout.picture.height, rows).ok_or(refused_at(STEP))?;
    Ok((pixels, duration_ms))
}

/// The first video sample the reader gives.
fn first_sample(reader: &IMFSourceReader, video: u32) -> Result<IMFSample, RecordingFailure> {
    let ended = (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32;
    for _ in 0..MOST_READS {
        let mut flags = 0u32;
        let mut sample: Option<IMFSample> = None;
        // SAFETY: a synchronous read into two locals that outlive the call.
        unsafe { reader.ReadSample(video, 0, None, Some(&raw mut flags), None, Some(&raw mut sample)) }
            .map_err(failed_at(STEP))?;
        if let Some(sample) = sample {
            return Ok(sample);
        }
        if flags & ended != 0 {
            break;
        }
    }
    Err(refused_at(STEP))
}

/// The size a frame of `size` takes in `box_size`, its shape kept, never
/// enlarged.
fn fitted((width, height): (u32, u32), (box_width, box_height): (u32, u32)) -> (u32, u32) {
    let scale = (f64::from(box_width) / f64::from(width.max(1))).min(f64::from(box_height) / f64::from(height.max(1))).min(1.0);
    let fit = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (fit(width), fit(height))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{first_frame, fitted};
    use crate::platform::ComApartment;
    use std::path::PathBuf;

    #[test]
    fn a_frame_is_scaled_down_into_its_box_and_never_up() {
        assert_eq!(fitted((1920, 1080), (768, 480)), (768, 432));
        assert_eq!(fitted((640, 360), (768, 480)), (640, 360));
        assert_eq!(fitted((0, 0), (768, 480)), (1, 1));
    }

    /// By hand, on a recording of your own:
    /// `set HEXWAY_FIRST_FRAME=C:\path\to\Screen Recording.mp4` then
    /// `cargo test first_frame_of_a_real_recording -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads a real recording named by HEXWAY_FIRST_FRAME"]
    fn first_frame_of_a_real_recording() {
        let _apartment = ComApartment::enter_multithreaded();
        let path = PathBuf::from(std::env::var_os("HEXWAY_FIRST_FRAME").expect("HEXWAY_FIRST_FRAME names a recording"));
        let frame = first_frame(&path, (768, 480)).expect("its first frame");
        println!("{} x {}, {:?} ms, thumbnail {} x {}", frame.width, frame.height, frame.duration_ms, frame.pixels.width(), frame.pixels.height());
        assert!(frame.pixels.width() <= 768 && frame.pixels.height() <= 480);
        assert!(frame.pixels.bytes().chunks_exact(4).all(|pixel| pixel[3] == 255), "opaque");
    }
}
