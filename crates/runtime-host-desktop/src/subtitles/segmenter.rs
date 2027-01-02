//! Splits a stream of sound into phrases at the pauses between them.
use std::collections::VecDeque;

use vrcx_0_host_desktop::voice_capture::VOICE_SAMPLE_RATE;

const FRAME: usize = VOICE_SAMPLE_RATE * 30 / 1000;
/// Kept before the first loud frame so the first sound is not cut off.
const LEAD_FRAMES: usize = 10;
/// Loud frames in a row that start a phrase, so a click does not.
const START_FRAMES: usize = 3;
/// A pause of 360 ms ends a phrase.
const END_FRAMES: usize = 12;
/// Phrases with less than 300 ms of voice are noise.
const MIN_VOICED_FRAMES: usize = 10;
const PREVIEW_FRAMES: usize = 12;
const WORD_GAP_FRAMES: usize = 3;
const LOCAL_MAX_FRAMES: usize = 120;
const SERVER_BREAK_FRAMES: usize = 5;
const SERVER_MIN_FRAMES: usize = 40;
const SERVER_MAX_FRAMES: usize = 60;
const CUT_SEARCH_FRAMES: usize = 10;
const MIN_VOICE_LEVEL: f32 = 0.006;
const VOICE_OVER_BACKGROUND: f32 = 2.5;
/// How fast the background level follows steady sound such as music.
const BACKGROUND_RISE: f32 = 1.004;

pub(super) struct Speech {
    pub samples: Vec<f32>,
    pub last_voiced_frame: u64,
    pub finished: bool,
}

pub(super) struct PhraseSegmenter {
    pending: Vec<f32>,
    lead: VecDeque<Vec<f32>>,
    phrase: Vec<f32>,
    levels: Vec<f32>,
    loud_run: usize,
    quiet_run: usize,
    voiced: usize,
    background: f32,
    speaking: bool,
    local: bool,
    next_preview: usize,
    frame_number: u64,
    last_voiced_frame: u64,
    previewed_through: u64,
}

impl PhraseSegmenter {
    pub(super) fn new(local: bool) -> Self {
        Self {
            pending: Vec::new(),
            lead: VecDeque::new(),
            phrase: Vec::new(),
            levels: Vec::new(),
            loud_run: 0,
            quiet_run: 0,
            voiced: 0,
            background: MIN_VOICE_LEVEL / VOICE_OVER_BACKGROUND,
            speaking: false,
            local,
            next_preview: PREVIEW_FRAMES,
            frame_number: 0,
            last_voiced_frame: 0,
            previewed_through: 0,
        }
    }

    /// Adds sound and returns the phrases that ended in it.
    pub(super) fn push(&mut self, samples: &[f32]) -> Vec<Speech> {
        self.pending.extend_from_slice(samples);
        let whole = self.pending.len() - self.pending.len() % FRAME;
        let frames: Vec<f32> = self.pending.drain(..whole).collect();
        frames
            .chunks(FRAME)
            .filter_map(|frame| {
                self.push_frame(frame).map(|samples| Speech {
                    samples,
                    last_voiced_frame: self.last_voiced_frame,
                    finished: true,
                })
            })
            .collect()
    }

    pub(super) fn take_preview(&mut self) -> Option<Speech> {
        if !self.local
            || !self.speaking
            || self.voiced < MIN_VOICED_FRAMES
            || self.last_voiced_frame == self.previewed_through
        {
            return None;
        }
        let word_gap = self.quiet_run >= WORD_GAP_FRAMES;
        if !word_gap && self.levels.len() < self.next_preview {
            return None;
        }
        self.next_preview = self.levels.len() + PREVIEW_FRAMES;
        self.previewed_through = self.last_voiced_frame;
        Some(Speech {
            samples: self.phrase.clone(),
            last_voiced_frame: self.last_voiced_frame,
            finished: false,
        })
    }

    fn push_frame(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        let level = (frame.iter().map(|value| value * value).sum::<f32>() / FRAME as f32).sqrt();
        let loud = level > (self.background * VOICE_OVER_BACKGROUND).max(MIN_VOICE_LEVEL);
        self.frame_number += 1;
        if loud {
            self.last_voiced_frame = self.frame_number;
        }
        self.background = if level < self.background {
            level
        } else {
            (self.background * BACKGROUND_RISE).min(level)
        }
        .max(MIN_VOICE_LEVEL / VOICE_OVER_BACKGROUND);

        if !self.speaking {
            self.lead.push_back(frame.to_vec());
            if self.lead.len() > LEAD_FRAMES + START_FRAMES {
                self.lead.pop_front();
            }
            self.loud_run = if loud { self.loud_run + 1 } else { 0 };
            if self.loud_run >= START_FRAMES {
                self.speaking = true;
                self.voiced = self.loud_run;
                self.next_preview = self.lead.len() - self.loud_run + PREVIEW_FRAMES;
                self.quiet_run = 0;
                self.levels = vec![level; self.lead.len()];
                self.phrase = self.lead.drain(..).flatten().collect();
            }
            return None;
        }

        self.phrase.extend_from_slice(frame);
        self.levels.push(level);
        if loud {
            self.voiced += 1;
            self.quiet_run = 0;
        } else {
            self.quiet_run += 1;
        }
        let server_break = !self.local
            && self.quiet_run >= SERVER_BREAK_FRAMES
            && self.levels.len() >= SERVER_MIN_FRAMES;
        if self.quiet_run >= END_FRAMES || server_break {
            let voiced = self.voiced;
            let phrase = std::mem::take(&mut self.phrase);
            self.levels.clear();
            self.speaking = false;
            self.loud_run = 0;
            return (voiced >= MIN_VOICED_FRAMES).then_some(phrase);
        }
        let limit = if self.local {
            LOCAL_MAX_FRAMES
        } else {
            SERVER_MAX_FRAMES
        };
        (self.levels.len() >= limit && self.quiet_run == 0).then(|| self.cut())
    }

    /// Ends a long phrase early and keeps the rest as the start of the next.
    fn cut(&mut self) -> Vec<f32> {
        let from = self.levels.len() - CUT_SEARCH_FRAMES;
        let quietest = self.levels[from..]
            .iter()
            .enumerate()
            .rev()
            .min_by(|(_, left), (_, right)| left.total_cmp(right))
            .map_or(self.levels.len(), |(index, _)| from + index + 1);
        let rest = self.phrase.split_off(quietest * FRAME);
        self.levels.drain(..quietest);
        self.voiced = self.levels.len();
        self.next_preview = PREVIEW_FRAMES;
        std::mem::replace(&mut self.phrase, rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(ms: usize, level: f32) -> Vec<f32> {
        (0..VOICE_SAMPLE_RATE * ms / 1000)
            .map(|index| if index % 2 == 0 { level } else { -level })
            .collect()
    }

    fn millis(phrase: &[f32]) -> usize {
        phrase.len() * 1000 / VOICE_SAMPLE_RATE
    }

    #[test]
    fn a_pause_ends_a_phrase() {
        let mut segmenter = PhraseSegmenter::new(true);
        assert!(segmenter.push(&sound(1000, 0.0)).is_empty());
        assert!(segmenter.push(&sound(1500, 0.2)).is_empty());
        let phrases = segmenter.push(&sound(900, 0.0));
        assert_eq!(phrases.len(), 1);
        // The words, up to 300 ms before them and the pause after them.
        assert!((2_100..=2_190).contains(&millis(&phrases[0].samples)));
        assert!(segmenter.push(&sound(3000, 0.0)).is_empty());
    }

    #[test]
    fn short_gaps_stay_in_one_phrase() {
        let mut segmenter = PhraseSegmenter::new(true);
        let mut phrases = segmenter.push(&sound(600, 0.2));
        phrases.extend(segmenter.push(&sound(300, 0.0)));
        phrases.extend(segmenter.push(&sound(600, 0.2)));
        assert!(phrases.is_empty());
        assert_eq!(segmenter.push(&sound(900, 0.0)).len(), 1);
    }

    #[test]
    fn clicks_are_ignored() {
        let mut segmenter = PhraseSegmenter::new(true);
        for _ in 0..5 {
            assert!(segmenter.push(&sound(120, 0.5)).is_empty());
            assert!(segmenter.push(&sound(900, 0.0)).is_empty());
        }
    }

    #[test]
    fn long_speech_is_cut_at_a_quiet_moment_without_losing_sound() {
        let mut segmenter = PhraseSegmenter::new(true);
        let mut phrases = Vec::new();
        // Louder every time, so the rising background never hides it.
        for part in 0..14 {
            let level = 0.05 * 1.2f32.powi(part);
            phrases.extend(segmenter.push(&sound(960, level.min(1.0))));
            phrases.extend(segmenter.push(&sound(60, 0.001)));
        }
        assert!(!phrases.is_empty());
        for phrase in &phrases {
            assert!((3_300..=3_660).contains(&millis(&phrase.samples)));
        }
    }

    #[test]
    fn previews_grow_during_speech_and_reset_after_a_pause() {
        let mut segmenter = PhraseSegmenter::new(true);
        let speech = sound(600, 0.2);
        assert!(segmenter.push(&speech).is_empty());
        assert_eq!(segmenter.take_preview().unwrap().samples, speech);
        assert!(segmenter.take_preview().is_none());
        assert!(segmenter.push(&speech).is_empty());
        let preview = segmenter.take_preview().unwrap();
        assert_eq!(millis(&preview.samples), 1200);
        let finished = segmenter.push(&sound(360, 0.0));
        assert_eq!(finished.len(), 1);
        assert!(finished[0].samples.starts_with(&preview.samples));
        assert!(segmenter.take_preview().is_none());
        segmenter.push(&speech);
        assert_eq!(segmenter.take_preview().unwrap().samples, speech);
    }

    #[test]
    fn quiet_lead_in_does_not_trigger_a_preview_and_word_gaps_count_toward_refresh() {
        let mut segmenter = PhraseSegmenter::new(true);
        segmenter.push(&sound(300, 0.0));
        segmenter.push(&sound(300, 0.2));
        assert!(segmenter.take_preview().is_none());
        segmenter.push(&sound(150, 0.0));
        segmenter.push(&sound(150, 0.2));
        assert_eq!(millis(&segmenter.take_preview().unwrap().samples), 900);
    }

    #[test]
    fn continuous_speech_gets_a_preview_every_360_ms() {
        let mut segmenter = PhraseSegmenter::new(true);
        for frame in 1..=60 {
            assert!(segmenter.push(&sound(30, 0.2)).is_empty());
            let preview = segmenter.take_preview();
            assert_eq!(preview.is_some(), frame % 12 == 0);
            if let Some(preview) = preview {
                assert!(!preview.finished);
                assert_eq!(preview.last_voiced_frame, frame);
            }
        }
    }

    #[test]
    fn a_short_word_is_previewed_once_before_the_pause_ends() {
        let mut segmenter = PhraseSegmenter::new(true);
        segmenter.push(&sound(300, 0.2));
        segmenter.push(&sound(90, 0.0));
        let word = segmenter.take_preview().unwrap();
        assert!(segmenter.push(&sound(240, 0.0)).is_empty());
        assert!(segmenter.take_preview().is_none());
        let finished = segmenter.push(&sound(30, 0.0));
        assert_eq!(finished.len(), 1);
        assert!(finished[0].finished);
        assert_eq!(finished[0].last_voiced_frame, word.last_voiced_frame);
        segmenter.push(&sound(360, 0.2));
        assert_ne!(
            segmenter.take_preview().unwrap().last_voiced_frame,
            word.last_voiced_frame
        );
    }

    #[test]
    fn server_clips_arrive_during_speech_without_repeating_audio() {
        let mut segmenter = PhraseSegmenter::new(false);
        let mut input = Vec::new();
        let mut clips = Vec::new();
        for i in 0..7 {
            let samples = sound(600, 0.2 + i as f32 * 0.01);
            input.extend_from_slice(&samples);
            clips.extend(segmenter.push(&samples));
            assert!(segmenter.take_preview().is_none());
            if i == 2 {
                assert_eq!(clips.len(), 1);
            }
        }
        let pause = sound(360, 0.0);
        input.extend_from_slice(&pause);
        clips.extend(segmenter.push(&pause));
        assert_eq!(
            clips
                .into_iter()
                .flat_map(|clip| clip.samples)
                .collect::<Vec<_>>(),
            input
        );
    }

    #[test]
    fn server_sends_on_a_word_break_and_keeps_the_next_word_separate() {
        let mut segmenter = PhraseSegmenter::new(false);
        let first = sound(1200, 0.2);
        let gap = sound(150, 0.0);
        assert!(segmenter.push(&first).is_empty());
        let clips = segmenter.push(&gap);
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].samples, [first, gap].concat());
        let second = sound(600, 0.15);
        assert!(segmenter.push(&second).is_empty());
        let pause = sound(360, 0.0);
        let clips = segmenter.push(&pause);
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].samples, [second, pause].concat());
    }

    #[test]
    fn steady_background_music_stops_counting_as_speech() {
        let mut segmenter = PhraseSegmenter::new(true);
        segmenter.push(&sound(60_000, 0.1));
        assert!(!segmenter.speaking);
        segmenter.push(&sound(600, 0.6));
        assert!(segmenter.speaking);
    }
}
