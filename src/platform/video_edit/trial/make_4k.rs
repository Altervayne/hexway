//! Makes a 4K clip from the 1080 clip, for the trials that measure speed at
//! 4K when no 4K recording exists. Each decoded frame's picture, its
//! display aperture without the decoder's padding, is tiled 2 x 2 into a
//! frame of twice each side, so text keeps its native density as on a real 4K
//! desktop (an upscale would be too smooth), and is encoded on the hardware
//! encoder with the recorder's settings, at the source's rate and times,
//! video only. The clip is for speed only: its size and quality rows are not
//! a real 4K desktop's. It is written where `HEXWAY_TRIAL_MAKE_4K` says, and
//! never over a file that exists.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{IMFSample, MFCreateMemoryBuffer, MFCreateSample};

// -- Crate Imports --
use super::export::{stored_video, target_bits};
use super::gpu::TrialDevice;
use super::reader::{self, Output};
use super::writer::{self, Bits, VARIANTS, WriterSetup};
use super::{Area, clips, measure, trial_thread};
use crate::platform::probe_video_encoders;

/// The variable naming the file to write.
const OUTPUT_VARIABLE: &str = "HEXWAY_TRIAL_MAKE_4K";
/// Bytes in a BGRA pixel.
const PIXEL: usize = 4;

/// Prints `make4k 4k size=WxH frames=N seconds=S kbps=K` once the clip is
/// written.
#[test]
#[ignore = "writes a 4K clip from HEXWAY_TRIAL_CLIP_1080 to HEXWAY_TRIAL_MAKE_4K; run by hand"]
fn make_a_4k_clip_from_the_1080_clip() {
    const GATE: &str = "make4k";
    let clips = clips(GATE, &["1080"]);
    let Some(clip) = clips.first() else {
        return;
    };
    let Some(output) = std::env::var_os(OUTPUT_VARIABLE).map(PathBuf::from) else {
        measure(GATE, "4k", &format!("refused=unset variable={OUTPUT_VARIABLE}"));
        return;
    };
    if output.exists() {
        measure(GATE, "4k", &format!("refused=file-exists variable={OUTPUT_VARIABLE}"));
        return;
    }
    let _thread = trial_thread();
    if !probe_video_encoders().expect("the encoders are listed").hardware {
        measure(GATE, "4k", "refused=no-hardware-encoder");
        return;
    }
    let device = TrialDevice::new().expect("a hardware D3D11 device");
    let begun = Instant::now();
    let frames = make(&device, &clip.path, &output).expect("the 4K clip is written");
    let seconds = begun.elapsed().as_secs_f64();
    let written = stored_video(&output).expect("the written clip's video stream");
    let (width, height) = written.facts.size;
    measure(
        GATE,
        "4k",
        &format!("size={width}x{height} frames={frames} seconds={seconds:.1} kbps={:.0}", written.bits_per_second() / 1000.0),
    );
}

/// Write the tiled clip of the one at `clip` into a new file at `output`;
/// the frames written.
fn make(device: &TrialDevice, clip: &Path, output: &Path) -> windows::core::Result<u64> {
    let source = stored_video(clip)?;
    let (frames_in, subtype) = reader::open(clip, None, Output::Frames(None))?;
    let subtype = subtype.ok_or_else(windows::core::Error::empty)?;
    let Some(first) = reader::next(&frames_in)? else {
        return Err(windows::core::Error::empty());
    };
    let (width, height) = reader::frame_size(&frames_in)?;
    let picture = reader::picture_area(&frames_in)?;
    let doubled = (picture.width * 2, picture.height * 2);
    let variant = &VARIANTS[0];
    debug_assert_eq!(variant.bits, Bits::Recorder);
    let target_bits = target_bits(variant, &source, Area::whole(doubled));
    let setup = WriterSetup { size: doubled, rate: source.facts.rate, subtype, hardware: true, target_bits };
    let made = writer::create(output, &device.manager, setup, variant)?;
    let (start, default_length) = (first.time, source.frame_length());
    let (mut written, mut next) = (0u64, Some(first));
    while let Some(frame) = next {
        let length = if frame.duration > 0 { frame.duration } else { default_length };
        let pixels = reader::cpu_pixels(&frame.sample, (width, height))?;
        let sample = tiled_sample(&pixels, (width, picture), (frame.time - start, length))?;
        // SAFETY: a sample made here, handed once to the live writer's stream.
        unsafe { made.writer.WriteSample(made.stream, &sample) }?;
        written += 1;
        next = reader::next(&frames_in)?;
    }
    // SAFETY: the live writer, finished once.
    unsafe { made.writer.Finalize() }?;
    Ok(written)
}

/// A system-memory sample of `picture` of `pixels` (a frame `width` pixels
/// across) tiled 2 x 2, at `time` and lasting `length`, in 100-nanosecond
/// units.
fn tiled_sample(pixels: &[u8], (width, picture): (u32, Area), (time, length): (i64, i64)) -> windows::core::Result<IMFSample> {
    let bytes = picture.pixels() as usize * 4 * PIXEL;
    // SAFETY: a buffer made here and locked while its `bytes` are written,
    // then unlocked; the sample is made here.
    unsafe {
        let buffer = MFCreateMemoryBuffer(bytes as u32)?;
        let mut start = std::ptr::null_mut::<u8>();
        let mut capacity = 0u32;
        buffer.Lock(&raw mut start, Some(&raw mut capacity), None)?;
        if (capacity as usize) < bytes {
            let _ = buffer.Unlock();
            return Err(windows::core::Error::empty());
        }
        tile_into(std::slice::from_raw_parts_mut(start, bytes), pixels, (width as usize, picture));
        buffer.Unlock()?;
        buffer.SetCurrentLength(bytes as u32)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        sample.SetSampleTime(time)?;
        sample.SetSampleDuration(length)?;
        Ok(sample)
    }
}

/// Fill `target`, twice `picture`'s width by twice its height, with
/// `picture` of `source`, a frame `width` pixels across, repeated twice
/// across and twice down. The rest of the frame, the decoder's padding, is
/// left out.
fn tile_into(target: &mut [u8], source: &[u8], (width, picture): (usize, Area)) {
    let row = picture.width as usize * PIXEL;
    for (line, out) in target.chunks_exact_mut(row * 2).enumerate() {
        let from = ((picture.top as usize + line % picture.height as usize) * width + picture.left as usize) * PIXEL;
        let (left, right) = out.split_at_mut(row);
        left.copy_from_slice(&source[from..from + row]);
        right.copy_from_slice(&source[from..from + row]);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::Area;
    use super::tile_into;

    /// BGRA pixels, one value per pixel for each of its four bytes.
    fn pixels(values: &[u8]) -> Vec<u8> {
        values.iter().flat_map(|value| [*value; 4]).collect()
    }

    #[test]
    fn a_frame_repeats_twice_across_and_twice_down() {
        let source = pixels(&[1, 2, 3, 4]);
        let mut target = vec![0u8; source.len() * 4];
        tile_into(&mut target, &source, (2, Area::whole((2, 2))));
        let pixel_values: Vec<u8> = target.chunks_exact(4).map(|pixel| pixel[0]).collect();
        assert_eq!(pixel_values, [1, 2, 1, 2, 3, 4, 3, 4, 1, 2, 1, 2, 3, 4, 3, 4]);
    }

    #[test]
    fn only_the_picture_is_tiled_never_the_padding() {
        // A 3 x 3 frame whose picture is its 2 x 2 top left; 9 is padding.
        let source = pixels(&[1, 2, 9, 3, 4, 9, 9, 9, 9]);
        let mut target = vec![0u8; 16 * 4];
        tile_into(&mut target, &source, (3, Area { left: 0, top: 0, width: 2, height: 2 }));
        let pixel_values: Vec<u8> = target.chunks_exact(4).map(|pixel| pixel[0]).collect();
        assert_eq!(pixel_values, [1, 2, 1, 2, 3, 4, 3, 4, 1, 2, 1, 2, 3, 4, 3, 4]);
        let mut offset = vec![0u8; 4 * 4];
        tile_into(&mut offset, &source, (3, Area { left: 1, top: 1, width: 1, height: 1 }));
        assert!(offset.chunks_exact(4).all(|pixel| pixel[0] == 4), "an offset picture is read from its own place");
    }
}
