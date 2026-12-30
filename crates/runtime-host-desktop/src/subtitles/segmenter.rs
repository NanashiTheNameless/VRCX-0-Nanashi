//! Splits a stream of sound into phrases at the pauses between them.
use std::collections::VecDeque;

use vrcx_0_host_desktop::voice_capture::VOICE_SAMPLE_RATE;

const FRAME: usize = VOICE_SAMPLE_RATE * 30 / 1000;
/// Kept before the first loud frame so the first sound is not cut off.
const LEAD_FRAMES: usize = 10;
/// Loud frames in a row that start a phrase, so a click does not.
const START_FRAMES: usize = 3;
/// A pause of 600 ms ends a phrase.
const END_FRAMES: usize = 20;
/// Phrases with less than 300 ms of voice are noise.
const MIN_VOICED_FRAMES: usize = 10;
/// Text should not lag far behind, so a phrase is cut after 12 seconds.
const MAX_FRAMES: usize = 400;
/// The cut is made at the quietest frame of the last 3 seconds.
const CUT_SEARCH_FRAMES: usize = 100;
const MIN_VOICE_LEVEL: f32 = 0.006;
const VOICE_OVER_BACKGROUND: f32 = 2.5;
/// How fast the background level follows steady sound such as music.
const BACKGROUND_RISE: f32 = 1.004;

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
}

impl PhraseSegmenter {
    pub(super) fn new() -> Self {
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
        }
    }

    /// Adds sound and returns the phrases that ended in it.
    pub(super) fn push(&mut self, samples: &[f32]) -> Vec<Vec<f32>> {
        self.pending.extend_from_slice(samples);
        let whole = self.pending.len() - self.pending.len() % FRAME;
        let frames: Vec<f32> = self.pending.drain(..whole).collect();
        frames
            .chunks(FRAME)
            .filter_map(|frame| self.push_frame(frame))
            .collect()
    }

    fn push_frame(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        let level = (frame.iter().map(|value| value * value).sum::<f32>() / FRAME as f32).sqrt();
        let loud = level > (self.background * VOICE_OVER_BACKGROUND).max(MIN_VOICE_LEVEL);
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
        if self.quiet_run >= END_FRAMES {
            let voiced = self.voiced;
            let phrase = std::mem::take(&mut self.phrase);
            self.levels.clear();
            self.speaking = false;
            self.loud_run = 0;
            return (voiced >= MIN_VOICED_FRAMES).then_some(phrase);
        }
        (self.levels.len() >= MAX_FRAMES).then(|| self.cut())
    }

    /// Ends a long phrase early and keeps the rest as the start of the next.
    fn cut(&mut self) -> Vec<f32> {
        let from = self.levels.len() - CUT_SEARCH_FRAMES;
        let quietest = self.levels[from..]
            .iter()
            .enumerate()
            .min_by(|(_, left), (_, right)| left.total_cmp(right))
            .map_or(self.levels.len(), |(index, _)| from + index + 1);
        let rest = self.phrase.split_off(quietest * FRAME);
        self.levels.drain(..quietest);
        self.voiced = self.levels.len();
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
        let mut segmenter = PhraseSegmenter::new();
        assert!(segmenter.push(&sound(1000, 0.0)).is_empty());
        assert!(segmenter.push(&sound(1500, 0.2)).is_empty());
        let phrases = segmenter.push(&sound(900, 0.0));
        assert_eq!(phrases.len(), 1);
        // The words, up to 300 ms before them and the pause after them.
        assert!((2_100..=2_500).contains(&millis(&phrases[0])));
        assert!(segmenter.push(&sound(3000, 0.0)).is_empty());
    }

    #[test]
    fn short_gaps_stay_in_one_phrase() {
        let mut segmenter = PhraseSegmenter::new();
        let mut phrases = segmenter.push(&sound(600, 0.2));
        phrases.extend(segmenter.push(&sound(300, 0.0)));
        phrases.extend(segmenter.push(&sound(600, 0.2)));
        assert!(phrases.is_empty());
        assert_eq!(segmenter.push(&sound(900, 0.0)).len(), 1);
    }

    #[test]
    fn clicks_are_ignored() {
        let mut segmenter = PhraseSegmenter::new();
        for _ in 0..5 {
            assert!(segmenter.push(&sound(120, 0.5)).is_empty());
            assert!(segmenter.push(&sound(900, 0.0)).is_empty());
        }
    }

    #[test]
    fn long_speech_is_cut_at_a_quiet_moment_without_losing_sound() {
        let mut segmenter = PhraseSegmenter::new();
        let mut phrases = Vec::new();
        // Louder every time, so the rising background never hides it.
        for part in 0..14 {
            let level = 0.05 * 1.2f32.powi(part);
            phrases.extend(segmenter.push(&sound(960, level.min(1.0))));
            phrases.extend(segmenter.push(&sound(60, 0.001)));
        }
        assert!(!phrases.is_empty());
        for phrase in &phrases {
            assert!(millis(phrase) <= 12_000);
            assert!(millis(phrase) >= 9_000);
        }
    }

    #[test]
    fn steady_background_music_stops_counting_as_speech() {
        let mut segmenter = PhraseSegmenter::new();
        segmenter.push(&sound(60_000, 0.1));
        assert!(!segmenter.speaking);
        segmenter.push(&sound(600, 0.6));
        assert!(segmenter.speaking);
    }
}
