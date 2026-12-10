//! Which H.264 encoders this machine has: a hardware one on a graphics
//! adapter, the software one Windows ships, or none, as on Windows N
//! editions without the Media Feature Pack. The probe only lists them; the
//! sink writer's start is what proves one takes a given frame size.

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, MFMediaType_Video, MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG, MFT_ENUM_FLAG_HARDWARE,
    MFT_ENUM_FLAG_SORTANDFILTER, MFT_ENUM_FLAG_SYNCMFT, MFT_REGISTER_TYPE_INFO, MFTEnumEx, MFVideoFormat_H264,
};
use windows::Win32::System::Com::CoTaskMemFree;

// -- Crate Imports --
use super::media_foundation::MediaFoundation;
use super::{RecordingFailure, RecordingStep, failed_at};

/// The H.264 encoders found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncoderProbe {
    pub hardware: bool,
    pub software: bool,
}

/// List the H.264 encoders. Runs Media Foundation for the call.
pub fn probe_video_encoders() -> Result<EncoderProbe, RecordingFailure> {
    let _media = MediaFoundation::start()?;
    let hardware = encoder_count(MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER)? > 0;
    let software = encoder_count(MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER)? > 0;
    Ok(EncoderProbe { hardware, software })
}

/// How many video encoders of the kind `flags` name give H.264.
fn encoder_count(flags: MFT_ENUM_FLAG) -> Result<u32, RecordingFailure> {
    let output = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
    let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    // SAFETY: the output type outlives the call, which fills the two
    // out-params with an array it allocates and its length.
    unsafe { MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, flags, None, Some(&output), &mut activates, &mut count) }
        .map_err(failed_at(RecordingStep::EncoderProbe))?;
    if !activates.is_null() {
        for index in 0..count as usize {
            // SAFETY: each of the `count` entries is an owned reference,
            // read once and released here.
            drop(unsafe { std::ptr::read(activates.add(index)) });
        }
        // SAFETY: the array the call allocated, freed once.
        unsafe { CoTaskMemFree(Some(activates as *const core::ffi::c_void)) };
    }
    Ok(count)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{encoder_count, probe_video_encoders};
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::ComApartment;
    use crate::platform::recording::media_foundation::MediaFoundation;
    use crate::platform::recording::{EncoderSettings, RecordingDevice, VideoWriter, WriterFormat};
    use windows::Win32::Media::MediaFoundation::{
        MFT_ENUM_FLAG, MFT_ENUM_FLAG_ALL, MFT_ENUM_FLAG_ASYNCMFT, MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SORTANDFILTER,
    };

    /// How many of `rounds` probes found a hardware encoder, and the failures.
    fn hardware_found(rounds: usize, com: bool) -> (usize, usize) {
        let _apartment = com.then(ComApartment::enter_multithreaded);
        (0..rounds).fold((0, 0), |(found, failed), _| match probe_video_encoders() {
            Ok(probe) => (found + usize::from(probe.hardware), failed),
            Err(_) => (found, failed + 1),
        })
    }

    /// The count each flag set gives, or its failure.
    fn counts() -> String {
        let _media = MediaFoundation::start().expect("Media Foundation starts");
        let sets: [(&str, MFT_ENUM_FLAG); 4] = [
            ("hw", MFT_ENUM_FLAG_HARDWARE),
            ("hw_sorted", MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER),
            ("hw_async_sorted", MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_ASYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER),
            ("all_sorted", MFT_ENUM_FLAG_ALL | MFT_ENUM_FLAG_SORTANDFILTER),
        ];
        let found: Vec<String> = sets
            .iter()
            .map(|(name, flags)| match encoder_count(*flags) {
                Ok(count) => format!("{name}={count}"),
                Err(failure) => format!("{name}=failed:0x{:08X}", failure.code),
            })
            .collect();
        found.join(" ")
    }

    /// By hand: the probe is asked in turn and from eight threads at once,
    /// with and without COM, then beside up to six open hardware encoders;
    /// one line per round, and every answer must be the first one.
    #[test]
    #[ignore = "lists the machine's encoders many times, from several threads and beside open encoders; run by hand"]
    fn the_probe_gives_the_same_answer_every_time() {
        const ROUNDS: usize = 50;
        // A line of its own: the harness writes the test's name ahead of the first.
        println!();
        let first = probe_video_encoders().expect("the encoders are listed");
        println!("probe first hardware={} software={}", first.hardware, first.software);
        let expected = |rounds: usize| if first.hardware { rounds } else { 0 };
        println!("probe counts com={}", {
            let _apartment = ComApartment::enter_multithreaded();
            counts()
        });
        println!("probe counts no_com={}", std::thread::spawn(counts).join().expect("joins"));
        for com in [true, false] {
            let (found, failed) = std::thread::spawn(move || hardware_found(ROUNDS, com)).join().expect("joins");
            println!("probe sequence com={com} rounds={ROUNDS} hardware={found} failed={failed}");
            assert_eq!((found, failed), (expected(ROUNDS), 0), "in turn, com={com}");
            let threads: Vec<_> = (0..8).map(|_| std::thread::spawn(move || hardware_found(ROUNDS / 5, com))).collect();
            let (found, failed) = threads.into_iter().map(|thread| thread.join().expect("joins")).fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
            println!("probe threads=8 com={com} rounds={} hardware={found} failed={failed}", 8 * ROUNDS / 5);
            assert_eq!((found, failed), (expected(8 * ROUNDS / 5), 0), "from eight threads, com={com}");
        }
        let _apartment = ComApartment::enter_multithreaded();
        let media = MediaFoundation::start().expect("Media Foundation starts");
        let scratch = ScratchDirectory::new("encoder_probe_held");
        let device = RecordingDevice::default_adapter().expect("a device");
        let mut held = Vec::new();
        for index in 0..6 {
            let size = (1920, 1080);
            let encoder = EncoderSettings::recording(size, 30);
            let format = WriterFormat { input: size, output: size, frame_rate: 30, hardware: true, sound: false, encoder };
            let made = VideoWriter::create(&device, &scratch.path.join(format!("held-{index}.mp4")), format);
            println!("probe held={} writer={} {}", held.len(), made.as_ref().map_or_else(|failure| format!("failed:0x{:08X}", failure.code), |_| "made".to_owned()), counts());
            held.extend(made.ok());
            let (found, failed) = hardware_found(10, true);
            println!("probe held={} rounds=10 hardware={found} failed={failed}", held.len());
            assert_eq!((found, failed), (expected(10), 0), "beside {} open encoders", held.len());
        }
        drop(held);
        drop(media);
    }
}
