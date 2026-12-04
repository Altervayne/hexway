//! A recording of one area of one screen: Media Foundation, the device on
//! the screen's adapter, its capture and the writer on the partial file,
//! made in that order on the recording thread and released in the reverse.
//! Each new frame's area is copied on the GPU into the next texture of a
//! small ring, so the encoder can still be reading the frames before it
//! while the next is copied; a tick with no new frame holds the same
//! texture again. With click rings, a frame with a ring alive is held as a
//! copy with the rings drawn over it (`ring_compositor`), the clean texture
//! left as it was, so a held frame repeated is drawn again from the clean one
//! at the ring's new age; rings that cannot be drawn are said once and the
//! recording goes on without them. A failure on a lost device names the
//! device's own reason.
//! A file the sound stream cannot be added to is made again without it: the
//! video is never lost for its sound.

// -- Std Imports --
use std::path::PathBuf;

// -- Windows Imports --
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, ID3D11Texture2D};

// -- Crate Imports --
use super::super::monitor::ScreenRectangle;
use super::audio_capture::performance_time;
use super::capture_session::CaptureSession;
use super::media_foundation::MediaFoundation;
use super::recording_device::{RecordingDevice, monitor_of};
use super::ring_compositor::{RingCompositor, RingInk, RingMark};
use super::video_format::{EncoderSettings, WriterFormat};
use super::video_writer::VideoWriter;
use super::{RecordingFailure, RecordingStep, refused_at};

/// The textures frames are copied into, in turn.
const RING_SLOTS: usize = 4;

/// What a recording is made for.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordingSetup {
    /// The recorded screen's bounds on the virtual desktop.
    pub screen: ScreenRectangle,
    /// The recorded area in the screen's physical pixels from its top-left
    /// corner, its sides even.
    pub area: ScreenRectangle,
    /// The frame size the area is encoded at, its sides even.
    pub encoded: (u32, u32),
    pub frame_rate: u32,
    /// Draw the cursor into the frames.
    pub pointer: bool,
    /// Draw click rings in this ink; none without.
    pub clicks: Option<RingInk>,
    /// Ask for a hardware encoder.
    pub hardware: bool,
    /// Give the file a sound stream.
    pub sound: bool,
    /// The partial file to create; a file already there refuses the start.
    pub partial: PathBuf,
}

/// What a look for a new frame found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameNews {
    /// A new frame, now held.
    New,
    /// Nothing new since the last look.
    Same,
    /// The screen changed size, rotation or scale, so the area no longer
    /// means what it did.
    ScreenChanged,
    /// The screen is gone: unplugged, or turned off.
    ScreenGone,
}

/// A running recording. Every object in it was made on this thread and is
/// released here; it is not `Send`.
pub struct ScreenRecorder {
    writer: VideoWriter,
    capture: CaptureSession,
    ring: Vec<ID3D11Texture2D>,
    /// The ring slot of the newest frame copied, once there is one.
    newest: Option<usize>,
    /// How old that frame was when taken, in 100-nanosecond units.
    newest_age: Option<i64>,
    /// What draws the click rings, while they are drawn.
    rings: Option<RingCompositor>,
    area: D3D11_BOX,
    device: RecordingDevice,
    media: MediaFoundation,
}

impl ScreenRecorder {
    /// Start recording as `setup` says. The partial file exists from the
    /// moment this returns.
    pub fn open(setup: &RecordingSetup) -> Result<ScreenRecorder, RecordingFailure> {
        let media = MediaFoundation::start()?;
        let monitor = monitor_of(setup.screen)?;
        let device = RecordingDevice::for_monitor(monitor)?;
        let capture = CaptureSession::start(&device, monitor, setup.pointer)?;
        let area = area_within(setup.area, capture.size()).ok_or(refused_at(RecordingStep::Screen))?;
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let ring = (0..RING_SLOTS).map(|_| device.frame_texture(width, height)).collect::<Result<Vec<_>, _>>()?;
        let format = WriterFormat {
            input: (width, height),
            output: setup.encoded,
            frame_rate: setup.frame_rate,
            hardware: setup.hardware,
            sound: setup.sound,
            encoder: EncoderSettings::recording(setup.encoded, setup.frame_rate),
        };
        let writer = match VideoWriter::create(&device, &setup.partial, format) {
            Err(failure) if format.sound && failure.step != RecordingStep::File => {
                eprintln!("hexway: the recording has no sound: {failure}; it records the video alone");
                VideoWriter::create(&device, &setup.partial, WriterFormat { sound: false, ..format })
            }
            made => made,
        }?;
        let rings = setup.clicks.and_then(|ink| match RingCompositor::new(&device, (width, height), ink, RING_SLOTS) {
            Ok(rings) => Some(rings),
            Err(failure) => {
                eprintln!("hexway: the recording marks no clicks: {failure}; it records without them");
                None
            }
        });
        Ok(ScreenRecorder { writer, capture, ring, newest: None, newest_age: None, rings, area, device, media })
    }

    /// Whether the file has a sound stream.
    pub fn has_sound(&self) -> bool {
        self.writer.has_sound()
    }

    /// Whether click rings are drawn: asked for, and neither refused at the
    /// start nor given up after a drawing failed.
    pub fn draws_rings(&self) -> bool {
        self.rings.is_some()
    }

    /// Write `samples`, left then right, as the sound at `time` lasting
    /// `length`, in 100-nanosecond units.
    pub fn write_sound(&mut self, time: i64, length: i64, samples: &[i16]) -> Result<(), RecordingFailure> {
        self.writer.write_sound(time, length, samples)
    }

    /// Take the newest frame when one came, copying its area into the ring.
    pub fn take_newest_frame(&mut self) -> Result<FrameNews, RecordingFailure> {
        if self.capture.is_closed() {
            return Ok(FrameNews::ScreenGone);
        }
        let frame = match self.capture.newest_frame() {
            Ok(Some(frame)) => frame,
            Ok(None) => return Ok(FrameNews::Same),
            Err(failure) => return Err(self.named(failure)),
        };
        if frame.resized {
            return Ok(FrameNews::ScreenChanged);
        }
        let slot = self.newest.map_or(0, |newest| (newest + 1) % RING_SLOTS);
        // SAFETY: both textures live on this device, the box lies inside the
        // frame (checked at the start, and the frame is not resized), and the
        // device is multithread protected against the encoder's threads.
        unsafe {
            self.device.context.CopySubresourceRegion(&self.ring[slot], 0, 0, 0, 0, &frame.texture, 0, Some(&self.area));
        }
        self.newest = Some(slot);
        // The frame's time and the sound's are read on the same counter.
        self.newest_age = frame.composed.map(|composed| (performance_time() - composed).max(0));
        Ok(FrameNews::New)
    }

    /// How old the newest frame taken was when it was taken, in
    /// 100-nanosecond units, when Windows said when it was composed.
    pub fn frame_age(&self) -> Option<i64> {
        self.newest_age
    }

    /// Hold the newest frame copied as the sample at `time`, in
    /// 100-nanosecond units, until its length is known, with `marks` drawn
    /// over a copy of it when there are any. Its ring texture is the one the
    /// next new frame does not overwrite.
    pub fn hold_frame(&mut self, time: i64, marks: &[RingMark]) -> Result<(), RecordingFailure> {
        let Some(slot) = self.newest else {
            return Err(refused_at(RecordingStep::Write));
        };
        let drawn = match self.rings.as_mut().filter(|_| !marks.is_empty()) {
            Some(rings) => rings.compose(&self.device.context, &self.ring[slot], marks).map(|drawn| Some(drawn.clone())),
            None => Ok(None),
        };
        let drawn = match drawn {
            Ok(drawn) => drawn,
            Err(failure) if self.device.lost_reason().is_some() => return Err(self.named(failure)),
            Err(failure) => {
                eprintln!("hexway: the click rings could not be drawn: {failure}; the recording goes on without them");
                self.rings = None;
                None
            }
        };
        let texture = drawn.as_ref().unwrap_or(&self.ring[slot]);
        self.writer.hold(texture, time).map_err(|failure| self.named(failure))
    }

    /// Write the held sample lasting `length`, in 100-nanosecond units.
    pub fn write_held(&mut self, length: i64) -> Result<(), RecordingFailure> {
        self.writer.write_held(length).map_err(|failure| self.named(failure))
    }

    /// Stop the capture, finish the file and release everything, Media
    /// Foundation last.
    pub fn finish(self) -> Result<(), RecordingFailure> {
        let ScreenRecorder { writer, capture, ring, rings, device, media, .. } = self;
        drop(capture);
        let finished = writer.finish();
        drop(rings);
        drop(ring);
        drop(device);
        drop(media);
        finished
    }

    /// `failure`, with the device's own reason when the device is lost.
    fn named(&self, failure: RecordingFailure) -> RecordingFailure {
        match self.device.lost_reason() {
            Some(code) => RecordingFailure { code, ..failure },
            None => failure,
        }
    }
}

/// `area` as a box on a frame of `size`, when it lies inside it and is not
/// empty.
fn area_within(area: ScreenRectangle, (width, height): (u32, u32)) -> Option<D3D11_BOX> {
    let inside = area.left >= 0 && area.top >= 0 && area.right > area.left && area.bottom > area.top;
    let fits = inside && area.right as u32 <= width && area.bottom as u32 <= height;
    fits.then_some(D3D11_BOX {
        left: area.left as u32,
        top: area.top as u32,
        front: 0,
        right: area.right as u32,
        bottom: area.bottom as u32,
        back: 1,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::area_within;
    use crate::platform::ScreenRectangle;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    #[test]
    fn only_an_area_inside_the_frame_is_copied() {
        let copied = area_within(rect(3, 3, 1917, 1077), (1920, 1080)).expect("inside");
        assert_eq!((copied.left, copied.top, copied.right, copied.bottom, copied.back), (3, 3, 1917, 1077, 1));
        assert!(area_within(rect(0, 0, 1920, 1080), (1920, 1080)).is_some());
        assert!(area_within(rect(0, 0, 1922, 1080), (1920, 1080)).is_none());
        assert!(area_within(rect(-2, 0, 100, 100), (1920, 1080)).is_none());
        assert!(area_within(rect(10, 10, 10, 100), (1920, 1080)).is_none());
    }
}
