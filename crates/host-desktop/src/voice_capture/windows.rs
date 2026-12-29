use std::mem::{size_of, ManuallyDrop};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::{implement, IUnknown, Interface, Ref, HRESULT};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::{
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX, WAVE_FORMAT_PCM,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, BLOB, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;

use super::{Downmixer, VoiceCaptureError, VOICE_SAMPLE_RATE};

const DEVICE_SAMPLE_RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
const BYTES_PER_FRAME: u16 = CHANNELS * 2;
/// 200 ms in the 100 ns units Windows uses.
const BUFFER_DURATION: i64 = 2_000_000;
const ACTIVATION_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_MS: u32 = 50;
/// With no packet for this long the program is quiet, so silence is added.
const QUIET_AFTER: Duration = Duration::from_millis(100);

impl From<windows::core::Error> for VoiceCaptureError {
    fn from(error: windows::core::Error) -> Self {
        Self::Device(error.to_string())
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct ActivationHandler(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for ActivationHandler_Impl {
    fn ActivateCompleted(
        &self,
        _operation: Ref<IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        // SAFETY: only built after CoInitializeEx succeeded on this thread.
        unsafe { CoUninitialize() };
    }
}

struct EventHandle(HANDLE);

impl Drop for EventHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateEventW and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn activate(process_id: u32) -> Result<IAudioClient, VoiceCaptureError> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process_id,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // Never dropped: dropping a PROPVARIANT frees its blob, which is `params`
    // on this stack.
    let variant = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                        pBlobData: (&raw mut params).cast(),
                    },
                },
            }),
        },
    });
    let (sender, completed) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = ActivationHandler(sender).into();
    // SAFETY: `variant` and `params` outlive the call, and Windows copies the
    // parameters before it returns.
    let operation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw const *variant),
            &handler,
        )
    }?;
    completed
        .recv_timeout(ACTIVATION_TIMEOUT)
        .map_err(|_| VoiceCaptureError::Device("Windows did not answer in time".into()))?;
    let mut result = HRESULT(0);
    let mut client: Option<IUnknown> = None;
    // SAFETY: both pointers are valid for the call.
    unsafe { operation.GetActivateResult(&mut result, &mut client) }?;
    result.ok()?;
    Ok(client
        .ok_or_else(|| VoiceCaptureError::Device("Windows returned no recorder".into()))?
        .cast()?)
}

pub(super) fn capture(
    process_id: u32,
    should_stop: &dyn Fn() -> bool,
    on_samples: &mut dyn FnMut(&[f32]),
) -> Result<(), VoiceCaptureError> {
    // SAFETY: balanced by ComGuard on the same thread.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
    let _com = ComGuard;
    let client = activate(process_id)?;
    // The virtual device has no format of its own, so one must be given.
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: CHANNELS,
        nSamplesPerSec: DEVICE_SAMPLE_RATE,
        nAvgBytesPerSec: DEVICE_SAMPLE_RATE * u32::from(BYTES_PER_FRAME),
        nBlockAlign: BYTES_PER_FRAME,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    // SAFETY: plain COM calls on interfaces owned by this function; `format`
    // and the event outlive the stream.
    let (event, capture) = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK
                | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
            BUFFER_DURATION,
            0,
            &format,
            None,
        )?;
        let event = EventHandle(CreateEventW(None, false, false, None)?);
        client.SetEventHandle(event.0)?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        (event, capture)
    };
    let result = read_packets(&capture, &event, should_stop, on_samples);
    // SAFETY: the stream was started above.
    let _ = unsafe { client.Stop() };
    result
}

fn read_packets(
    capture: &IAudioCaptureClient,
    event: &EventHandle,
    should_stop: &dyn Fn() -> bool,
    on_samples: &mut dyn FnMut(&[f32]),
) -> Result<(), VoiceCaptureError> {
    let mut mixer = Downmixer::default();
    let mut samples = Vec::new();
    let mut last_audio = Instant::now();
    while !should_stop() {
        // SAFETY: the event stays open until this function returns.
        unsafe { WaitForSingleObject(event.0, POLL_MS) };
        samples.clear();
        // SAFETY: each GetBuffer is matched by ReleaseBuffer before the next
        // call, and the data is only read in between.
        unsafe {
            while capture.GetNextPacketSize()? > 0 {
                let mut data = std::ptr::null_mut();
                let mut frames = 0;
                let mut flags = 0;
                capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let values = frames as usize * usize::from(CHANNELS);
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    mixer.push(&vec![0; values], &mut samples);
                } else {
                    let packet = std::slice::from_raw_parts(data.cast::<i16>(), values);
                    mixer.push(packet, &mut samples);
                }
                capture.ReleaseBuffer(frames)?;
            }
        }
        if !samples.is_empty() {
            last_audio = Instant::now();
        } else if last_audio.elapsed() >= QUIET_AFTER {
            let quiet = last_audio.elapsed().min(Duration::from_secs(1));
            samples.resize(
                (quiet.as_secs_f32() * VOICE_SAMPLE_RATE as f32) as usize,
                0.0,
            );
            last_audio = Instant::now();
        }
        if !samples.is_empty() {
            on_samples(&samples);
        }
    }
    Ok(())
}
