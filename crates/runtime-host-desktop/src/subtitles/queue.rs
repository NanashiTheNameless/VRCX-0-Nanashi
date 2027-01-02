use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tokio::sync::Notify;

use super::{lock, segmenter::Speech};

const MAX_FINISHED: usize = 4;
const MAX_LAG: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Pending {
    finished: VecDeque<(Instant, Speech)>,
    preview: Option<Speech>,
    skipped: u32,
}

impl Pending {
    fn push(&mut self, speech: Speech, now: Instant) {
        if speech.finished {
            self.preview = None;
            self.finished.push_back((now, speech));
        } else {
            self.preview = Some(speech);
        }
        while self.finished.len() > MAX_FINISHED
            || (self.finished.len() > 1
                && self
                    .finished
                    .front()
                    .is_some_and(|(at, _)| now.duration_since(*at) > MAX_LAG))
        {
            self.finished.pop_front();
            self.skipped = self.skipped.saturating_add(1);
        }
    }

    fn pop(&mut self) -> Option<Speech> {
        self.finished
            .pop_front()
            .map(|(_, speech)| speech)
            .or_else(|| self.preview.take())
    }
}

#[derive(Default)]
pub(super) struct SpeechQueue {
    pending: Mutex<Pending>,
    ready: Notify,
}

impl SpeechQueue {
    pub(super) fn push(&self, speech: Speech) {
        lock(&self.pending).push(speech, Instant::now());
        self.ready.notify_one();
    }

    pub(super) async fn next(&self) -> (Speech, u32) {
        loop {
            {
                let mut pending = lock(&self.pending);
                if let Some(speech) = pending.pop() {
                    return (speech, pending.skipped);
                }
            }
            self.ready.notified().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(frame: u64, finished: bool) -> Speech {
        Speech {
            samples: vec![0.2],
            last_voiced_frame: frame,
            finished,
        }
    }

    #[tokio::test]
    async fn only_the_latest_preview_survives_and_a_final_supersedes_it() {
        let queue = SpeechQueue::default();
        queue.push(speech(1, false));
        queue.push(speech(2, false));
        let (preview, skipped) = queue.next().await;
        assert_eq!(skipped, 0);
        assert!(!preview.finished);
        assert_eq!(preview.last_voiced_frame, 2);
        queue.push(speech(3, false));
        queue.push(speech(4, true));
        let (line, skipped) = queue.next().await;
        assert!(line.finished);
        assert_eq!(line.last_voiced_frame, 4);
        assert_eq!(skipped, 0);
        assert!(lock(&queue.pending).preview.is_none());
    }

    #[test]
    fn a_slow_engine_drops_the_oldest_final_and_preserves_the_next_preview() {
        let mut pending = Pending::default();
        let now = Instant::now();
        for i in 0..=MAX_FINISHED {
            pending.push(speech(i as u64, true), now);
        }
        pending.push(speech(5, false), now);
        for i in 1..=MAX_FINISHED {
            assert_eq!(pending.pop().unwrap().last_voiced_frame, i as u64);
        }
        assert!(!pending.pop().unwrap().finished);
        assert_eq!(pending.skipped, 1);
    }

    #[test]
    fn long_clips_cannot_build_up_seconds_of_old_captions() {
        let mut pending = Pending::default();
        let now = Instant::now();
        pending.push(speech(10, true), now);
        pending.push(speech(20, true), now + Duration::from_secs(3));
        pending.push(speech(30, false), now + Duration::from_secs(6));
        assert_eq!(pending.skipped, 1);
        assert_eq!(pending.pop().unwrap().last_voiced_frame, 20);
        assert_eq!(pending.pop().unwrap().last_voiced_frame, 30);
    }
}
