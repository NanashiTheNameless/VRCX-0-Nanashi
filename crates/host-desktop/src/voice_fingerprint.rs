//! Fork: turns a voice into numbers that can be compared (sherpa-onnx).
//!
//! The library is not part of the app. The user downloads it together with its
//! model when they turn on voice separation for live subtitles.
use std::ffi::{c_char, c_void, CString};
use std::path::Path;

use libloading::Library;

#[derive(Debug, thiserror::Error)]
pub enum VoiceFingerprintError {
    #[error("the voice library could not be loaded: {0}")]
    Library(#[from] libloading::Error),
    #[error("the voice model could not be loaded")]
    Model,
}

#[repr(C)]
struct ExtractorConfig {
    model: *const c_char,
    num_threads: i32,
    debug: i32,
    provider: *const c_char,
}

type Handle = *const c_void;

/// The part of sherpa-onnx's C interface that is used here.
struct Api {
    create: unsafe extern "C" fn(*const ExtractorConfig) -> Handle,
    destroy: unsafe extern "C" fn(Handle),
    dimension: unsafe extern "C" fn(Handle) -> i32,
    create_stream: unsafe extern "C" fn(Handle) -> Handle,
    destroy_stream: unsafe extern "C" fn(Handle),
    accept: unsafe extern "C" fn(Handle, i32, *const f32, i32),
    finish: unsafe extern "C" fn(Handle),
    is_ready: unsafe extern "C" fn(Handle, Handle) -> i32,
    compute: unsafe extern "C" fn(Handle, Handle) -> *const f32,
    destroy_result: unsafe extern "C" fn(*const f32),
}

impl Api {
    fn load(path: &Path) -> Result<Self, libloading::Error> {
        // SAFETY: the caller only passes the library this app downloaded and
        // checked, and the signatures are those of its header.
        unsafe {
            let library = open(path)?;
            let api = Self {
                create: *library.get(b"SherpaOnnxCreateSpeakerEmbeddingExtractor\0")?,
                destroy: *library.get(b"SherpaOnnxDestroySpeakerEmbeddingExtractor\0")?,
                dimension: *library.get(b"SherpaOnnxSpeakerEmbeddingExtractorDim\0")?,
                create_stream: *library
                    .get(b"SherpaOnnxSpeakerEmbeddingExtractorCreateStream\0")?,
                destroy_stream: *library.get(b"SherpaOnnxDestroyOnlineStream\0")?,
                accept: *library.get(b"SherpaOnnxOnlineStreamAcceptWaveform\0")?,
                finish: *library.get(b"SherpaOnnxOnlineStreamInputFinished\0")?,
                is_ready: *library.get(b"SherpaOnnxSpeakerEmbeddingExtractorIsReady\0")?,
                compute: *library.get(b"SherpaOnnxSpeakerEmbeddingExtractorComputeEmbedding\0")?,
                destroy_result: *library
                    .get(b"SherpaOnnxSpeakerEmbeddingExtractorDestroyEmbedding\0")?,
            };
            // It keeps threads of its own, so it must stay loaded.
            std::mem::forget(library);
            Ok(api)
        }
    }
}

#[cfg(windows)]
unsafe fn open(path: &Path) -> Result<Library, libloading::Error> {
    use libloading::os::windows::{Library as WindowsLibrary, LOAD_WITH_ALTERED_SEARCH_PATH};
    // Windows has an onnxruntime.dll of its own, which is too old. This looks
    // next to the library first.
    WindowsLibrary::load_with_flags(path, LOAD_WITH_ALTERED_SEARCH_PATH).map(Into::into)
}

#[cfg(not(windows))]
unsafe fn open(path: &Path) -> Result<Library, libloading::Error> {
    Library::new(path)
}

pub struct VoiceFingerprinter {
    api: Api,
    extractor: Handle,
    dimension: usize,
}

// SAFETY: the extractor is not tied to the thread that made it, and it is not
// `Sync`, so only one thread uses it at a time.
unsafe impl Send for VoiceFingerprinter {}

impl VoiceFingerprinter {
    /// Loads the library and its model. Slow; not for the async threads.
    pub fn load(library: &Path, model: &Path) -> Result<Self, VoiceFingerprintError> {
        let api = Api::load(library)?;
        let model = CString::new(model.to_string_lossy().as_bytes())
            .map_err(|_| VoiceFingerprintError::Model)?;
        let config = ExtractorConfig {
            model: model.as_ptr(),
            num_threads: 1,
            debug: 0,
            provider: c"cpu".as_ptr(),
        };
        // SAFETY: the strings outlive the call, which copies them.
        let extractor = unsafe { (api.create)(&config) };
        if extractor.is_null() {
            return Err(VoiceFingerprintError::Model);
        }
        // SAFETY: `extractor` was just created and is not null.
        let dimension = unsafe { (api.dimension)(extractor) };
        Ok(Self {
            api,
            extractor,
            dimension: usize::try_from(dimension).unwrap_or_default(),
        })
    }

    /// `None` when there is too little sound. The result has length 1, so the
    /// similarity of two voices is the sum of their products.
    pub fn fingerprint(&self, samples: &[f32], sample_rate: u32) -> Option<Vec<f32>> {
        let count = i32::try_from(samples.len()).ok()?;
        let rate = i32::try_from(sample_rate).ok()?;
        // SAFETY: every pointer comes from the library, is checked for null
        // and is freed once; `samples` outlives the call that copies it.
        let mut values = unsafe {
            let stream = (self.api.create_stream)(self.extractor);
            if stream.is_null() {
                return None;
            }
            (self.api.accept)(stream, rate, samples.as_ptr(), count);
            (self.api.finish)(stream);
            let result = if (self.api.is_ready)(self.extractor, stream) == 0 {
                std::ptr::null()
            } else {
                (self.api.compute)(self.extractor, stream)
            };
            let values = (!result.is_null()).then(|| {
                let values = std::slice::from_raw_parts(result, self.dimension).to_vec();
                (self.api.destroy_result)(result);
                values
            });
            (self.api.destroy_stream)(stream);
            values?
        };
        let length = values.iter().map(|value| value * value).sum::<f32>().sqrt();
        if !length.is_finite() || length <= f32::EPSILON {
            return None;
        }
        for value in &mut values {
            *value /= length;
        }
        Some(values)
    }
}

impl Drop for VoiceFingerprinter {
    fn drop(&mut self) {
        // SAFETY: created in `load` and freed only here.
        unsafe { (self.api.destroy)(self.extractor) }
    }
}
