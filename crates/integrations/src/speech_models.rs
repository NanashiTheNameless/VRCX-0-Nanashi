//! Fork: local speech recognition programs and models for live subtitles.
//!
//! The app contains only this list. A file is downloaded when the user turns
//! subtitles on, picks a local model and confirms, always at the exact version
//! below, and is thrown away unless its size and SHA-256 match.
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use vrcx_0_http_client::{Policy, RequestBuilderExt};

/// Folder inside the app's data folder that holds everything downloaded here.
pub const SPEECH_FOLDER: &str = "speech";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const READ_TIMEOUT: Duration = Duration::from_secs(60);
/// No runner unpacks to anything near this; a larger archive is not ours.
const MAX_UNPACKED_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum SpeechModelError {
    #[error("the download failed: {0}")]
    Download(String),
    #[error("{0} does not match its expected checksum, so it was discarded")]
    Mismatch(String),
    #[error("the download was canceled")]
    Canceled,
    #[error("the file could not be saved: {0}")]
    Storage(#[from] io::Error),
    #[error("the downloaded program could not be unpacked: {0}")]
    Archive(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoteFile {
    pub name: &'static str,
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

/// A program that serves a model over HTTP on this PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeechRunner {
    pub id: &'static str,
    pub name: &'static str,
    pub source: &'static str,
    pub license: &'static str,
    pub archive: RemoteFile,
    /// Path of the server inside the unpacked archive.
    pub program: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechRunnerKind {
    LlamaCpp,
    WhisperCpp,
    /// Not a program: a library the app loads to tell voices apart.
    SherpaOnnx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeechModel {
    pub id: &'static str,
    pub name: &'static str,
    pub source: &'static str,
    pub license: &'static str,
    pub runner: SpeechRunnerKind,
    pub model: RemoteFile,
    /// The audio part, which llama.cpp loads from a second file.
    pub audio: Option<RemoteFile>,
    /// Languages it was trained on; empty means about 100.
    pub languages: &'static [&'static str],
}

const COHERE_LANGUAGES: &[&str] = &[
    "ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh",
];

const QWEN_LANGUAGES: &[&str] = &[
    "ar", "cs", "da", "de", "el", "en", "es", "fa", "fi", "fil", "fr", "hi", "hu", "id", "it",
    "ja", "ko", "mk", "ms", "nl", "pl", "pt", "ro", "ru", "sv", "th", "tr", "vi", "yue", "zh",
];

pub const DEFAULT_SPEECH_MODEL: &str = "cohere-transcribe-2-nano";

pub const SPEECH_MODELS: &[SpeechModel] = &[
    SpeechModel {
        id: DEFAULT_SPEECH_MODEL,
        name: "Cohere Transcribe 2 Nano",
        source: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF",
        license: "Apache-2.0",
        runner: SpeechRunnerKind::LlamaCpp,
        model: RemoteFile {
            name: "cohere-transcribe-2.0-nano-Q8_0.gguf",
            url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/cohere-transcribe-2.0-nano-Q8_0.gguf",
            bytes: 89_564_544,
            sha256: "f74c2d3aad7fd4d21a35d4f073c52f773174f23f08e45714310defbc5ca711b7",
        },
        audio: Some(RemoteFile {
            name: "mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf",
            url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf",
            bytes: 383_457_888,
            sha256: "8d63b09ac86cea21f190e35a3e7dabd0a1357499590fa9c7984c6e72c51ef90c",
        }),
        languages: COHERE_LANGUAGES,
    },
    SpeechModel {
        id: "cohere-transcribe-2",
        name: "Cohere Transcribe 2",
        source: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF",
        license: "Apache-2.0",
        runner: SpeechRunnerKind::LlamaCpp,
        model: RemoteFile {
            name: "cohere-transcribe-2.0-Q8_0.gguf",
            url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/cohere-transcribe-2.0-Q8_0.gguf",
            bytes: 160_930_880,
            sha256: "5f116bff673ecc27741874ee67d1a21e81afac19ea6bdf0444a49d91dbf1077b",
        },
        audio: Some(RemoteFile {
            name: "mmproj-cohere-transcribe-2.0-Q8_0.gguf",
            url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/mmproj-cohere-transcribe-2.0-Q8_0.gguf",
            bytes: 2_105_130_240,
            sha256: "0e454afa0be67a1bd0b9bd9ee04ddd3edaec613a0ba709d0ef9b067000b94a7a",
        }),
        languages: COHERE_LANGUAGES,
    },
    SpeechModel {
        id: "qwen3-asr-0.6b",
        name: "Qwen3 ASR 0.6B",
        source: "https://huggingface.co/ggml-org/Qwen3-ASR-0.6B-GGUF",
        license: "Apache-2.0",
        runner: SpeechRunnerKind::LlamaCpp,
        model: RemoteFile {
            name: "Qwen3-ASR-0.6B-Q8_0.gguf",
            url: "https://huggingface.co/ggml-org/Qwen3-ASR-0.6B-GGUF/resolve/b98bf4381df3b400b929dcaff0dc83b6dafe221b/Qwen3-ASR-0.6B-Q8_0.gguf",
            bytes: 804_749_536,
            sha256: "05c9e10cecb37f6fc0cac0e786195dba82f12c15021f0b8a09473dbf3b6f090d",
        },
        audio: Some(RemoteFile {
            name: "mmproj-Qwen3-ASR-0.6B-Q8_0.gguf",
            url: "https://huggingface.co/ggml-org/Qwen3-ASR-0.6B-GGUF/resolve/b98bf4381df3b400b929dcaff0dc83b6dafe221b/mmproj-Qwen3-ASR-0.6B-Q8_0.gguf",
            bytes: 214_392_544,
            sha256: "3b5e371a03e7d14bc1b5a66f38ff3c5eec3a99b3f96deb72b3814da9adafb16d",
        }),
        languages: QWEN_LANGUAGES,
    },
    SpeechModel {
        id: "qwen3-asr-1.7b",
        name: "Qwen3 ASR 1.7B",
        source: "https://huggingface.co/ggml-org/Qwen3-ASR-1.7B-GGUF",
        license: "Apache-2.0",
        runner: SpeechRunnerKind::LlamaCpp,
        model: RemoteFile {
            name: "Qwen3-ASR-1.7B-Q8_0.gguf",
            url: "https://huggingface.co/ggml-org/Qwen3-ASR-1.7B-GGUF/resolve/3b2c29585c2180452ccb14d3b6b58127f352400d/Qwen3-ASR-1.7B-Q8_0.gguf",
            bytes: 2_165_035_232,
            sha256: "cd5f5ce9d7c9c03ff47d54d7f2726e63a39e61e3001640c5d08b6e4d3aed1e6d",
        },
        audio: Some(RemoteFile {
            name: "mmproj-Qwen3-ASR-1.7B-Q8_0.gguf",
            url: "https://huggingface.co/ggml-org/Qwen3-ASR-1.7B-GGUF/resolve/3b2c29585c2180452ccb14d3b6b58127f352400d/mmproj-Qwen3-ASR-1.7B-Q8_0.gguf",
            bytes: 355_709_376,
            sha256: "24eaf9a96fa94fe36ed0c1de68d44cccdb3f2229ee614e5b1b5bab951bc37883",
        }),
        languages: QWEN_LANGUAGES,
    },
    whisper_model(
        "whisper-tiny",
        "Whisper Tiny",
        RemoteFile {
            name: "ggml-tiny-q8_0.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-tiny-q8_0.bin",
            bytes: 43_537_433,
            sha256: "c2085835d3f50733e2ff6e4b41ae8a2b8d8110461e18821b09a15c40c42d1cca",
        },
    ),
    whisper_model(
        "whisper-base",
        "Whisper Base",
        RemoteFile {
            name: "ggml-base-q8_0.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base-q8_0.bin",
            bytes: 81_768_585,
            sha256: "c577b9a86e7e048a0b7eada054f4dd79a56bbfa911fbdacf900ac5b567cbb7d9",
        },
    ),
    whisper_model(
        "whisper-small",
        "Whisper Small",
        RemoteFile {
            name: "ggml-small-q8_0.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q8_0.bin",
            bytes: 264_464_607,
            sha256: "49c8fb02b65e6049d5fa6c04f81f53b867b5ec9540406812c643f177317f779f",
        },
    ),
    whisper_model(
        "whisper-medium",
        "Whisper Medium",
        RemoteFile {
            name: "ggml-medium-q8_0.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-medium-q8_0.bin",
            bytes: 823_369_779,
            sha256: "42a1ffcbe4167d224232443396968db4d02d4e8e87e213d3ee2e03095dea6502",
        },
    ),
    whisper_model(
        "whisper-large-v3-turbo-q5",
        "Whisper Large v3 Turbo (smaller)",
        RemoteFile {
            name: "ggml-large-v3-turbo-q5_0.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin",
            bytes: 574_041_195,
            sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        },
    ),
    whisper_model(
        "whisper-large-v3-turbo",
        "Whisper Large v3 Turbo",
        RemoteFile {
            name: "ggml-large-v3-turbo-q8_0.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q8_0.bin",
            bytes: 874_188_075,
            sha256: "317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1",
        },
    ),
    whisper_model(
        "whisper-large-v3-q5",
        "Whisper Large v3 (smaller)",
        RemoteFile {
            name: "ggml-large-v3-q5_0.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-q5_0.bin",
            bytes: 1_081_140_203,
            sha256: "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1",
        },
    ),
];

/// Turns a voice into numbers that can be compared, so lines can be numbered by
/// voice. Works with every engine and is only downloaded when that is on.
pub const VOICE_MODEL: SpeechModel = SpeechModel {
    id: "voice-separation",
    name: "CAM++ voice model",
    source: "https://github.com/modelscope/3D-Speaker",
    license: "Apache-2.0",
    runner: SpeechRunnerKind::SherpaOnnx,
    model: RemoteFile {
        name: "3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx",
        bytes: 28_281_165,
        sha256: "53cab20ba8f2eb2f6e2d89ecc18e88ef3222169b61b4419cbc13666744a4574b",
    },
    audio: None,
    languages: &[],
};

const fn whisper_model(id: &'static str, name: &'static str, model: RemoteFile) -> SpeechModel {
    SpeechModel {
        id,
        name,
        source: "https://huggingface.co/ggerganov/whisper.cpp",
        license: "MIT",
        runner: SpeechRunnerKind::WhisperCpp,
        model,
        audio: None,
        languages: &[],
    }
}

const LLAMA_VULKAN: SpeechRunner = SpeechRunner {
    id: "llama-b13759-vulkan",
    name: "llama.cpp (graphics card)",
    source: "https://github.com/ggml-org/llama.cpp",
    license: "MIT",
    archive: RemoteFile {
        name: "llama-b13759-bin-win-vulkan-x64.zip",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13759/llama-b13759-bin-win-vulkan-x64.zip",
        bytes: 31_213_082,
        sha256: "fd87831806e9cfb0287c46d0d923fd31fc040abbc57b0e3c72177a800963d8b8",
    },
    program: "llama-server.exe",
};

const LLAMA_CPU: SpeechRunner = SpeechRunner {
    id: "llama-b13759-cpu",
    name: "llama.cpp (processor)",
    source: "https://github.com/ggml-org/llama.cpp",
    license: "MIT",
    archive: RemoteFile {
        name: "llama-b13759-bin-win-cpu-x64.zip",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13759/llama-b13759-bin-win-cpu-x64.zip",
        bytes: 27_809_255,
        sha256: "d19bc55b02fa0d1ed29f3b7b5330b3b710a50a1c8bc63321d8b9d47fa9530027",
    },
    program: "llama-server.exe",
};

const WHISPER_CPU: SpeechRunner = SpeechRunner {
    id: "whisper-b5907-cpu",
    name: "whisper.cpp (processor)",
    source: "https://github.com/ggml-org/whisper.cpp",
    license: "MIT",
    archive: RemoteFile {
        name: "whisper-bin-x64.zip",
        url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip",
        bytes: 9_168_428,
        sha256: "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
    },
    program: "Release/whisper-server.exe",
};

const SHERPA_ONNX: SpeechRunner = SpeechRunner {
    id: "sherpa-onnx-2.0.4",
    name: "sherpa-onnx",
    source: "https://github.com/k2-fsa/sherpa-onnx",
    license: "Apache-2.0",
    // The same files as in its GitHub release, but as a zip.
    archive: RemoteFile {
        name: "org.k2fsa.sherpa.onnx.runtime.win-x64.2.0.4.nupkg",
        url: "https://api.nuget.org/v3-flatcontainer/org.k2fsa.sherpa.onnx.runtime.win-x64/2.0.4/org.k2fsa.sherpa.onnx.runtime.win-x64.2.0.4.nupkg",
        bytes: 9_050_858,
        sha256: "0be6ec94ff038281433a58a7f88d28f44efd33f6b2e7d72d2200e02df3f7d40d",
    },
    program: "runtimes/win-x64/native/sherpa-onnx-c-api.dll",
};

pub const SPEECH_RUNNERS: &[SpeechRunner] = &[LLAMA_VULKAN, LLAMA_CPU, WHISPER_CPU, SHERPA_ONNX];

/// Anything that can be downloaded, the voice model included.
pub fn downloadable_model(id: &str) -> Option<&'static SpeechModel> {
    if id == VOICE_MODEL.id {
        return Some(&VOICE_MODEL);
    }
    speech_model(id)
}

pub fn speech_model(id: &str) -> Option<&'static SpeechModel> {
    SPEECH_MODELS.iter().find(|model| model.id == id)
}

impl SpeechModel {
    pub fn files(&self) -> impl Iterator<Item = &RemoteFile> {
        std::iter::once(&self.model).chain(self.audio.iter())
    }

    /// The one program build this model needs. whisper.cpp publishes no
    /// Windows build for graphics cards that works on every brand.
    pub fn runner(&self, use_gpu: bool) -> &'static SpeechRunner {
        match (self.runner, use_gpu) {
            (SpeechRunnerKind::LlamaCpp, true) => &LLAMA_VULKAN,
            (SpeechRunnerKind::LlamaCpp, false) => &LLAMA_CPU,
            (SpeechRunnerKind::WhisperCpp, _) => &WHISPER_CPU,
            (SpeechRunnerKind::SherpaOnnx, _) => &SHERPA_ONNX,
        }
    }
}

/// The downloaded programs and models of one app data folder.
#[derive(Clone, Debug)]
pub struct SpeechStore {
    root: PathBuf,
}

impl SpeechStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            root: data_dir.join(SPEECH_FOLDER),
        }
    }

    pub fn model_path(&self, file: &RemoteFile) -> PathBuf {
        self.root.join("models").join(file.name)
    }

    fn runner_folder(&self, runner: &SpeechRunner) -> PathBuf {
        self.root.join("runners").join(runner.id)
    }

    pub fn runner_program(&self, runner: &SpeechRunner) -> PathBuf {
        self.runner_folder(runner).join(runner.program)
    }

    fn has_file(&self, file: &RemoteFile) -> bool {
        fs::metadata(self.model_path(file))
            .is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.bytes)
    }

    pub fn has_model(&self, model: &SpeechModel) -> bool {
        model.files().all(|file| self.has_file(file))
    }

    pub fn has_runner(&self, runner: &SpeechRunner) -> bool {
        self.runner_program(runner).is_file()
    }

    pub fn missing_bytes(&self, model: &SpeechModel, runner: &SpeechRunner) -> u64 {
        let runner_bytes = if self.has_runner(runner) {
            0
        } else {
            runner.archive.bytes
        };
        model
            .files()
            .filter(|file| !self.has_file(file))
            .map(|file| file.bytes)
            .sum::<u64>()
            + runner_bytes
    }

    pub fn runner_size(&self, runner: &SpeechRunner) -> u64 {
        folder_size(&self.runner_folder(runner))
    }

    pub fn delete_model(&self, model: &SpeechModel) -> io::Result<()> {
        for file in model.files() {
            remove_if_present(&self.model_path(file), |path| fs::remove_file(path))?;
        }
        Ok(())
    }

    pub fn delete_runner(&self, runner: &SpeechRunner) -> io::Result<()> {
        remove_if_present(&self.runner_folder(runner), |path| fs::remove_dir_all(path))
    }

    /// Downloads whatever `model` still needs. `progress` gets the number of
    /// bytes received so far, out of [`Self::missing_bytes`].
    pub async fn install(
        &self,
        model: &SpeechModel,
        runner: &'static SpeechRunner,
        canceled: &AtomicBool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<(), SpeechModelError> {
        let client = vrcx_0_http_client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .user_agent(vrcx_0_core::user_agent::component_user_agent(
                "speech-models",
            ))
            .build()
            .map_err(|error| SpeechModelError::Download(error.to_string()))?;
        let mut done = 0;
        if !self.has_runner(runner) {
            let archive = self.root.join("runners").join(runner.archive.name);
            fetch(&client, &runner.archive, &archive, canceled, &|bytes| {
                progress(bytes);
            })
            .await?;
            let folder = self.runner_folder(runner);
            let unpacked = tokio::task::spawn_blocking(move || {
                let result = unpack(&archive, &folder);
                let _ = fs::remove_file(&archive);
                result
            })
            .await
            .map_err(|error| SpeechModelError::Archive(error.to_string()))?;
            unpacked?;
            if !self.has_runner(runner) {
                return Err(SpeechModelError::Archive(format!(
                    "{} is missing",
                    runner.program
                )));
            }
            done += runner.archive.bytes;
        }
        for file in model.files() {
            if self.has_file(file) {
                continue;
            }
            let before = done;
            fetch(&client, file, &self.model_path(file), canceled, &|bytes| {
                progress(before + bytes);
            })
            .await?;
            done += file.bytes;
        }
        Ok(())
    }
}

fn remove_if_present(path: &Path, remove: impl Fn(&Path) -> io::Result<()>) -> io::Result<()> {
    match remove(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn folder_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => folder_size(&entry.path()),
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}

fn part_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

/// Downloads to a `.part` file that only gets its real name once it has been
/// checked, so a half-finished or altered file is never used.
async fn fetch(
    client: &reqwest::Client,
    file: &RemoteFile,
    target: &Path,
    canceled: &AtomicBool,
    progress: &(dyn Fn(u64) + Sync),
) -> Result<(), SpeechModelError> {
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder)?;
    }
    let part = part_path(target);
    let result = fetch_part(client, file, &part, canceled, progress).await;
    if result.is_err() {
        let _ = fs::remove_file(&part);
        return result;
    }
    fs::rename(&part, target)?;
    Ok(())
}

async fn fetch_part(
    client: &reqwest::Client,
    file: &RemoteFile,
    part: &Path,
    canceled: &AtomicBool,
    progress: &(dyn Fn(u64) + Sync),
) -> Result<(), SpeechModelError> {
    let download = |error: String| SpeechModelError::Download(error);
    let mut response = client
        .get(file.url)
        .send_with_policy(Policy::public())
        .await
        .map_err(|error| download(error.to_string()))?;
    if !response.status().is_success() {
        return Err(download(format!("{} for {}", response.status(), file.name)));
    }
    let mut output = File::create(part)?;
    let mut hash = Sha256::new();
    let mut received = 0u64;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| download(error.to_string()))?
    {
        if canceled.load(Ordering::Acquire) {
            return Err(SpeechModelError::Canceled);
        }
        received += chunk.len() as u64;
        if received > file.bytes {
            return Err(SpeechModelError::Mismatch(file.name.into()));
        }
        hash.update(&chunk);
        output.write_all(&chunk)?;
        progress(received);
    }
    output.sync_all()?;
    let digest: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if received != file.bytes || digest != file.sha256 {
        return Err(SpeechModelError::Mismatch(file.name.into()));
    }
    Ok(())
}

fn unpack(archive: &Path, folder: &Path) -> Result<(), SpeechModelError> {
    let part = part_path(folder);
    remove_if_present(&part, |path| fs::remove_dir_all(path))?;
    let result = unpack_into(archive, &part);
    if result.is_err() {
        let _ = fs::remove_dir_all(&part);
        return result;
    }
    remove_if_present(folder, |path| fs::remove_dir_all(path))?;
    fs::rename(&part, folder)?;
    Ok(())
}

fn unpack_into(archive: &Path, folder: &Path) -> Result<(), SpeechModelError> {
    let archive_error = |error: zip::result::ZipError| SpeechModelError::Archive(error.to_string());
    let mut archive = zip::ZipArchive::new(File::open(archive)?).map_err(archive_error)?;
    let mut unpacked = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(archive_error)?;
        let Some(path) = entry.enclosed_name() else {
            return Err(SpeechModelError::Archive("unsafe file name".into()));
        };
        if entry.is_dir() {
            continue;
        }
        unpacked = unpacked.saturating_add(entry.size());
        if unpacked > MAX_UNPACKED_BYTES {
            return Err(SpeechModelError::Archive("it is too large".into()));
        }
        let target = folder.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(&mut entry, &mut File::create(target)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn temp_store(name: &str) -> SpeechStore {
        let folder =
            std::env::temp_dir().join(format!("vrcx-speech-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        SpeechStore::new(&folder)
    }

    #[test]
    fn every_download_is_pinned_to_one_version_with_a_checksum() {
        let files = SPEECH_MODELS
            .iter()
            .chain([&VOICE_MODEL])
            .flat_map(SpeechModel::files)
            .chain(SPEECH_RUNNERS.iter().map(|runner| &runner.archive));
        let mut names = HashSet::new();
        for file in files {
            assert!(names.insert(file.name), "{} is listed twice", file.name);
            assert!(file.url.starts_with("https://"), "{}", file.url);
            assert!(file.url.ends_with(file.name), "{}", file.url);
            assert!(!file.url.contains("/main/"), "{}", file.url);
            assert!(!file.url.contains("/latest/"), "{}", file.url);
            assert_eq!(file.sha256.len(), 64);
            assert!(file.bytes > 0);
        }
        assert!(speech_model(DEFAULT_SPEECH_MODEL).is_some());
    }

    #[test]
    fn nothing_counts_as_installed_until_every_file_is_complete() {
        let store = temp_store("installed");
        let model = speech_model("whisper-base").unwrap();
        let runner = model.runner(true);
        assert!(!store.has_model(model));
        assert_eq!(
            store.missing_bytes(model, runner),
            model.model.bytes + runner.archive.bytes
        );
        let path = store.model_path(&model.model);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"cut off").unwrap();
        assert!(!store.has_model(model));
        File::create(&path)
            .unwrap()
            .set_len(model.model.bytes)
            .unwrap();
        assert!(store.has_model(model));
        store.delete_model(model).unwrap();
        assert!(!store.has_model(model));
        store.delete_model(model).unwrap();
        fs::remove_dir_all(&store.root).unwrap();
    }

    #[test]
    fn only_llama_has_a_graphics_card_build() {
        let nano = speech_model(DEFAULT_SPEECH_MODEL).unwrap();
        assert_ne!(nano.runner(true).id, nano.runner(false).id);
        let whisper = speech_model("whisper-small").unwrap();
        assert_eq!(whisper.runner(true).id, whisper.runner(false).id);
    }
}
