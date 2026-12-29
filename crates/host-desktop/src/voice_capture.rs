//! Fork: sound of one program, for live subtitles.
//!
//! Windows only. The program's own output is recorded, never the microphone
//! or other programs, and samples are only handed to the caller: nothing is
//! written to disk here.

/// Samples per second handed to the caller, the rate speech models expect.
pub const VOICE_SAMPLE_RATE: usize = 16_000;

#[cfg(windows)]
mod windows;

#[derive(Debug, thiserror::Error)]
pub enum VoiceCaptureError {
    #[error("recording a program's sound is only supported on Windows")]
    Unsupported,
    #[error("the program's sound could not be recorded: {0}")]
    Device(String),
}

pub fn voice_capture_supported() -> bool {
    cfg!(windows)
}

/// Records the sound of `process_id` and the programs it started until
/// `should_stop` returns true. Blocks, so call it on its own thread.
///
/// `on_samples` receives mono samples between -1 and 1. Windows sends nothing
/// while the program is quiet; silence is filled in so the caller can tell
/// when a sentence ended.
pub fn capture_process_voice(
    process_id: u32,
    should_stop: &dyn Fn() -> bool,
    on_samples: &mut dyn FnMut(&[f32]),
) -> Result<(), VoiceCaptureError> {
    #[cfg(windows)]
    {
        windows::capture(process_id, should_stop, on_samples)
    }
    #[cfg(not(windows))]
    {
        let _ = (process_id, should_stop, on_samples);
        Err(VoiceCaptureError::Unsupported)
    }
}

/// Turns interleaved 48 kHz stereo into 16 kHz mono, keeping the frames that
/// do not fill a whole output sample for the next packet.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Default)]
struct Downmixer {
    sum: f32,
    frames: u8,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Downmixer {
    const FRAMES_PER_SAMPLE: u8 = 3;

    fn push(&mut self, stereo: &[i16], output: &mut Vec<f32>) {
        for frame in stereo.as_chunks::<2>().0 {
            self.sum += (f32::from(frame[0]) + f32::from(frame[1])) / 65_536.0;
            self.frames += 1;
            if self.frames == Self::FRAMES_PER_SAMPLE {
                output.push(self.sum / f32::from(Self::FRAMES_PER_SAMPLE));
                self.sum = 0.0;
                self.frames = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmixing_keeps_leftover_frames_between_packets() {
        let mut mixer = Downmixer::default();
        let mut output = Vec::new();
        mixer.push(&[16_384; 8], &mut output);
        assert_eq!(output, [0.5]);
        mixer.push(&[16_384; 4], &mut output);
        assert_eq!(output, [0.5, 0.5]);
    }

    #[test]
    fn opposite_channels_cancel_out() {
        let mut output = Vec::new();
        Downmixer::default().push(&[1000, -1000, 1000, -1000, 1000, -1000], &mut output);
        assert_eq!(output, [0.0]);
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_report_that_recording_is_unsupported() {
        assert!(!voice_capture_supported());
        assert!(matches!(
            capture_process_voice(1, &|| true, &mut |_| {}),
            Err(VoiceCaptureError::Unsupported)
        ));
    }
}
