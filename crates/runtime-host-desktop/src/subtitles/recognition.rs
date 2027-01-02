use std::future::Future;
use std::time::{Duration, Instant};

use vrcx_0_integrations::transcription::{SpokenPart, TranscriptionError};

use super::segmenter::Speech;

const PREVIEW_TIMEOUT: Duration = Duration::from_millis(1500);
const PREVIEW_BACKOFF: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Recognition {
    preview: Option<(u64, Vec<SpokenPart>)>,
    retry_after: Option<Instant>,
}

impl Recognition {
    pub(super) async fn recognize(
        &mut self,
        speech: &Speech,
        request: impl Future<Output = Result<Vec<SpokenPart>, TranscriptionError>>,
    ) -> Result<Vec<SpokenPart>, TranscriptionError> {
        if speech.finished {
            if let Some((through, parts)) = self.preview.take() {
                if through == speech.last_voiced_frame {
                    return Ok(parts);
                }
            }
            return request.await;
        }

        if self.retry_after.is_some_and(|until| Instant::now() < until) {
            return Ok(Vec::new());
        }
        match tokio::time::timeout(PREVIEW_TIMEOUT, request).await {
            Ok(Ok(parts)) => {
                if !parts.is_empty() {
                    self.preview = Some((speech.last_voiced_frame, parts.clone()));
                }
                Ok(parts)
            }
            Ok(Err(_)) | Err(_) => {
                self.retry_after = Some(Instant::now() + PREVIEW_BACKOFF);
                Ok(Vec::new())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subtitles::segmenter::PhraseSegmenter;
    use vrcx_0_host_desktop::voice_capture::VOICE_SAMPLE_RATE;

    fn answer(text: &str) -> Vec<SpokenPart> {
        vec![SpokenPart {
            text: text.into(),
            range: None,
        }]
    }

    #[tokio::test]
    async fn a_pause_finalizes_the_displayed_words_without_another_request() {
        let mut recognizer = Recognition::default();
        let mut segmenter = PhraseSegmenter::new(true);
        segmenter.push(&vec![0.2; VOICE_SAMPLE_RATE * 36 / 100]);
        let preview = segmenter.take_preview().unwrap();
        let words = recognizer
            .recognize(&preview, async { Ok(answer("Hello")) })
            .await
            .unwrap();
        let finished = segmenter.push(&vec![0.0; VOICE_SAMPLE_RATE * 36 / 100]);
        let result = recognizer
            .recognize(&finished[0], async { panic!("duplicate request") })
            .await
            .unwrap();
        assert_eq!(result, words);
        assert!(recognizer.preview.is_none());
    }

    #[tokio::test]
    async fn a_short_unpreviewed_ending_still_gets_recognized() {
        let mut recognizer = Recognition::default();
        let mut segmenter = PhraseSegmenter::new(true);
        segmenter.push(&vec![0.2; VOICE_SAMPLE_RATE * 36 / 100]);
        let preview = segmenter.take_preview().unwrap();
        recognizer
            .recognize(&preview, async { Ok(answer("Good")) })
            .await
            .unwrap();
        segmenter.push(&vec![0.2; VOICE_SAMPLE_RATE * 18 / 100]);
        let finished = segmenter.push(&vec![0.0; VOICE_SAMPLE_RATE * 36 / 100]);
        let result = recognizer
            .recognize(&finished[0], async { Ok(answer("Good night")) })
            .await
            .unwrap();
        assert_eq!(result, answer("Good night"));
    }

    #[tokio::test]
    async fn a_stalled_preview_cannot_block_the_final_for_the_full_http_timeout() {
        let mut recognizer = Recognition::default();
        let mut speech = Speech {
            samples: Vec::new(),
            last_voiced_frame: 10,
            finished: false,
        };
        let stalled = recognizer.recognize(&speech, std::future::pending());
        assert!(tokio::time::timeout(Duration::from_secs(4), stalled)
            .await
            .unwrap()
            .unwrap()
            .is_empty());
        speech.finished = true;
        assert_eq!(
            recognizer
                .recognize(&speech, async { Ok(answer("Done")) })
                .await
                .unwrap(),
            answer("Done")
        );
    }

    #[tokio::test]
    async fn failed_previews_back_off_but_finals_keep_working() {
        let mut recognizer = Recognition::default();
        let mut speech = Speech {
            samples: Vec::new(),
            last_voiced_frame: 10,
            finished: false,
        };
        assert!(recognizer
            .recognize(&speech, async { Err(TranscriptionError::Unauthorized) })
            .await
            .unwrap()
            .is_empty());
        assert!(recognizer
            .recognize(&speech, async { panic!("preview during backoff") })
            .await
            .unwrap()
            .is_empty());
        speech.finished = true;
        assert_eq!(
            recognizer
                .recognize(&speech, async { Ok(answer("Hello")) })
                .await
                .unwrap(),
            answer("Hello")
        );
    }
}
