//! Runs a downloaded speech model as a server that only this PC can reach.
use std::ffi::OsString;
use std::net::{Ipv4Addr, TcpListener};
use std::time::Duration;

use vrcx_0_host_desktop::helper_process::HelperProcess;
use vrcx_0_integrations::speech_models::{
    SpeechModel, SpeechRunner, SpeechRunnerKind, SpeechStore,
};
use vrcx_0_integrations::transcription::{local_server_ready, TranscriptionTarget};

const READY_POLL: Duration = Duration::from_millis(300);
/// The largest model is over 2 GB and may have to come from a slow disk.
const READY_TIMEOUT: Duration = Duration::from_secs(180);
const API_PATH: &str = "/v1";

pub(super) struct LocalSpeechServer {
    process: HelperProcess,
    pub(super) target: TranscriptionTarget,
}

fn free_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}

fn server_args(store: &SpeechStore, model: &SpeechModel, port: u16) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["-m".into(), store.model_path(&model.model).into()];
    if let Some(audio) = &model.audio {
        args.push("--mmproj".into());
        args.push(store.model_path(audio).into());
    }
    let port = port.to_string();
    args.extend(["--host", "127.0.0.1", "--port", &port].map(OsString::from));
    match model.runner {
        SpeechRunnerKind::LlamaCpp => args.extend(
            [
                "--alias",
                model.id,
                "--parallel",
                "1",
                "--no-ui",
                "--offline",
            ]
            .map(OsString::from),
        ),
        SpeechRunnerKind::WhisperCpp => args.extend(
            ["--inference-path", "/v1/audio/transcriptions", "-l", "auto"].map(OsString::from),
        ),
        // A library, never started as a program.
        SpeechRunnerKind::SherpaOnnx => {}
    }
    args
}

impl LocalSpeechServer {
    pub(super) async fn start(
        store: &SpeechStore,
        model: &SpeechModel,
        runner: &SpeechRunner,
        language: String,
    ) -> Result<Self, String> {
        let port = free_port().map_err(|error| error.to_string())?;
        // Other programs on this PC cannot use the server without this key.
        // whisper.cpp has no such option.
        let key = uuid::Uuid::new_v4().simple().to_string();
        let mut server = Self {
            process: HelperProcess::spawn(
                &store.runner_program(runner),
                &server_args(store, model, port),
                &[("LLAMA_API_KEY", &key)],
            )
            .map_err(|error| format!("{} could not be started: {error}", runner.name))?,
            target: TranscriptionTarget {
                address: format!("http://127.0.0.1:{port}{API_PATH}"),
                api_key: key,
                model: model.id.into(),
                language,
                name_automatic_language: model.runner == SpeechRunnerKind::WhisperCpp,
                ..Default::default()
            },
        };
        let ready = async {
            while !local_server_ready(port).await {
                if !server.is_running() {
                    return Err(format!("{} stopped while loading the model", runner.name));
                }
                tokio::time::sleep(READY_POLL).await;
            }
            Ok(())
        };
        tokio::time::timeout(READY_TIMEOUT, ready)
            .await
            .map_err(|_| format!("{} took too long to load the model", runner.name))??;
        Ok(server)
    }

    pub(super) fn is_running(&mut self) -> bool {
        self.process.is_running()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use vrcx_0_integrations::speech_models::{speech_model, DEFAULT_SPEECH_MODEL};

    use super::*;

    fn args(model: &str) -> Vec<String> {
        server_args(
            &SpeechStore::new(Path::new("data")),
            speech_model(model).unwrap(),
            4321,
        )
        .into_iter()
        .map(|arg| arg.into_string().unwrap())
        .collect()
    }

    #[test]
    fn servers_only_listen_on_this_pc() {
        for model in [DEFAULT_SPEECH_MODEL, "whisper-base"] {
            let args = args(model);
            let host = args.iter().position(|arg| arg == "--host").unwrap();
            assert_eq!(args[host + 1], "127.0.0.1");
        }
    }

    #[test]
    fn each_runner_gets_its_own_options() {
        let llama = args(DEFAULT_SPEECH_MODEL);
        assert!(llama.contains(&"--mmproj".to_string()));
        assert!(llama.contains(&"--offline".to_string()));
        let whisper = args("whisper-base");
        assert!(!whisper.contains(&"--mmproj".to_string()));
        assert!(whisper.contains(&"/v1/audio/transcriptions".to_string()));
    }
}
